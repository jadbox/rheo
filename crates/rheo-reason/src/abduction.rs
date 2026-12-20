//! S2.4: abductive counterfactual inquiry over `BranchView`.
//!
//! When deduction returns `Unknown`, the inquiry tries candidate premises in a
//! shared `BranchView`. The base `Knowledge` is never mutated, and the branch
//! is discarded. A premise that contradicts the base is skipped; a premise set
//! that answers the query returns `Found` with the consequence tier
//! (`Hypothetical` under a `Hypothesized` assumption). Nothing is admitted.

use crate::canonical::GroundAtom;
use crate::compaction::CanonicalRule;
use crate::complex::Tier;
use crate::field::{Cell, Field};
use crate::field_views::FieldProjection;
use crate::local_frame::{MissingLink, MissingLinkKind};
use crate::reason::{Answer, BranchDelta, BranchView, Knowledge};
use crate::syntax::{Span, Term};
use std::collections::BTreeMap;

/// The outcome of one abductive inquiry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abduction {
    /// The query already deducts; there is nothing to assume.
    AlreadyProven { tier: Tier },
    /// The query is already a contradiction; an assumption cannot repair it.
    Refused { reason: String },
    /// A minimal missing-premise set makes the query proven in the branch.
    Found {
        missing: Vec<GroundAtom>,
        consequence: Tier,
        /// True when the branch is a shared overlay, not a full snapshot.
        shared: bool,
    },
    /// No set of up to `depth` candidates answers the query consistently.
    NoPremiseSet { tried: usize, depth: usize },
}

/// The typed next step an inquiry owes. A `Found` premise is not a request to
/// guess: it is a lookup in a document or manifest, a deterministic property
/// probe, or an exact question about a distinction the text does not state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The premise is a ground fact: look it up in the cited source.
    Lookup { missing: Vec<GroundAtom> },
    /// The premise is an algebraic obligation: run the numeric probe.
    Probe { property: String },
    /// The premise is not ground or not a known obligation: ask exactly.
    Question { missing: Vec<GroundAtom> },
}

impl Action {
    pub fn kind(&self) -> &'static str {
        match self {
            Action::Lookup { .. } => "lookup",
            Action::Probe { .. } => "probe",
            Action::Question { .. } => "question",
        }
    }

    pub fn missing(&self) -> Vec<GroundAtom> {
        match self {
            Action::Lookup { missing } | Action::Question { missing } => missing.clone(),
            Action::Probe { .. } => Vec::new(),
        }
    }

    pub fn property(&self) -> Option<&str> {
        match self {
            Action::Probe { property } => Some(property),
            _ => None,
        }
    }
}

/// The typed shape of an abductive probe. It is a question about the field,
/// never an assertion admitted into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProbeKind {
    Lookup,
    Probe,
    Question,
}

impl ProbeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lookup => "lookup",
            Self::Probe => "probe",
            Self::Question => "question",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "lookup" => Some(Self::Lookup),
            "probe" => Some(Self::Probe),
            "question" => Some(Self::Question),
            _ => None,
        }
    }
}

/// One abductive probe derived from an `Unknown` gap. The probe is a
/// `Hypothetical` distinction in the field: it names what would close the gap
/// (lookup, deterministic property probe, or exact question) and never becomes
/// an observed fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbductiveProbe {
    pub id: String,
    pub query: String,
    pub gap: String,
    pub kind: ProbeKind,
    pub missing: Vec<String>,
    pub property: Option<String>,
    pub tier: Tier,
    pub witness: String,
}

impl AbductiveProbe {
    fn seal(mut self) -> Self {
        let payload = format!(
            "{}|{}|{}|{}|{}|{}",
            self.query,
            self.gap,
            self.kind.label(),
            self.missing.join(","),
            self.property.as_deref().unwrap_or(""),
            self.witness
        );
        self.id = format!(
            "probe_{:016x}",
            crate::canonical::fnv1a64(payload.as_bytes())
        );
        self
    }

    pub fn lookup(
        query: impl Into<String>,
        gap: impl Into<String>,
        missing: Vec<String>,
        witness: impl Into<String>,
    ) -> Self {
        Self {
            id: String::new(),
            query: query.into(),
            gap: gap.into(),
            kind: ProbeKind::Lookup,
            missing,
            property: None,
            tier: Tier::Hypothetical,
            witness: witness.into(),
        }
        .seal()
    }

    pub fn probe(
        query: impl Into<String>,
        gap: impl Into<String>,
        property: impl Into<String>,
        witness: impl Into<String>,
    ) -> Self {
        Self {
            id: String::new(),
            query: query.into(),
            gap: gap.into(),
            kind: ProbeKind::Probe,
            missing: Vec::new(),
            property: Some(property.into()),
            tier: Tier::Hypothetical,
            witness: witness.into(),
        }
        .seal()
    }

    pub fn question(
        query: impl Into<String>,
        gap: impl Into<String>,
        missing: Vec<String>,
        witness: impl Into<String>,
    ) -> Self {
        Self {
            id: String::new(),
            query: query.into(),
            gap: gap.into(),
            kind: ProbeKind::Question,
            missing,
            property: None,
            tier: Tier::Hypothetical,
            witness: witness.into(),
        }
        .seal()
    }

    pub fn from_action(
        query: impl Into<String>,
        gap: impl Into<String>,
        action: &Action,
        witness: impl Into<String>,
    ) -> Self {
        let query = query.into();
        let gap = gap.into();
        let witness = witness.into();
        match action {
            Action::Probe { property } => {
                Self::probe(query, gap, property.clone(), witness)
            }
            Action::Lookup { missing } => Self::lookup(
                query,
                gap,
                missing.iter().map(GroundAtom::key).collect(),
                witness,
            ),
            Action::Question { missing } => Self::question(
                query,
                gap,
                missing.iter().map(GroundAtom::key).collect(),
                witness,
            ),
        }
    }

    /// A typed question/probe derived from one first-order `Unknown` gap.
    pub fn from_missing_link(query: &str, link: &MissingLink) -> Self {
        let witness = format!(
            "missing_link:{}:{}",
            link.kind.code(),
            link.frame_keys.join(",")
        );
        let haystack = format!("{} {}", link.detail, link.frame_keys.join(" ")).to_ascii_lowercase();
        if let Some(property) = PROBE_PREDICATES
            .iter()
            .find(|property| haystack.contains(**property))
        {
            return Self::probe(query, link.detail.clone(), *property, witness);
        }
        match link.kind {
            MissingLinkKind::QueryOnlyFrame => {
                Self::lookup(query, link.detail.clone(), link.frame_keys.clone(), witness)
            }
            MissingLinkKind::ModelDifference => {
                Self::question(query, link.detail.clone(), link.frame_keys.clone(), witness)
            }
        }
    }

    /// A generic exact question for an `Unknown` with no typed missing link.
    pub fn from_unknown(
        query: &str,
        gap: impl Into<String>,
        witness: impl Into<String>,
    ) -> Self {
        Self::question(
            query.to_string(),
            gap,
            vec![query.to_string()],
            witness,
        )
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "query": self.query,
            "gap": self.gap,
            "kind": self.kind.label(),
            "missing": self.missing,
            "property": self.property,
            "tier": self.tier.label(),
            "witness": self.witness,
        })
    }

    fn cell(&self, attr: &str, value: impl Into<String>) -> Cell {
        Cell::new(
            vec![
                "abduction".to_string(),
                "probe".to_string(),
                self.id.clone(),
                attr.to_string(),
            ],
            value,
        )
        .with_contact(false)
        .with_tier(Tier::Hypothetical)
        .with_law("abduction:probe")
    }
}

impl FieldProjection for AbductiveProbe {
    fn project_into(&self, field: &mut Field) {
        field.observe(self.cell("query", self.query.clone()));
        field.observe(self.cell("gap", self.gap.clone()));
        field.observe(self.cell("kind", self.kind.label()));
        field.observe(self.cell("tier", self.tier.label()));
        field.observe(self.cell("witness", self.witness.clone()));
        if let Some(property) = &self.property {
            field.observe(self.cell("property", property.clone()));
        }
        for (index, item) in self.missing.iter().enumerate() {
            field.observe(self.cell(&format!("missing/{index}"), item.clone()));
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let probes = probes_from_field(field)?;
        if probes.len() != 1 {
            return Err(format!(
                "abductive probe: expected one probe, found {}",
                probes.len()
            ));
        }
        Ok(probes.into_iter().next().expect("one probe"))
    }
}

/// An aggregate of abductive probes projected into one field movement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AbductiveProbes {
    pub query: String,
    pub probes: Vec<AbductiveProbe>,
}

impl AbductiveProbes {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            probes: Vec::new(),
        }
    }

    pub fn push(&mut self, probe: AbductiveProbe) {
        if !self.probes.contains(&probe) {
            self.probes.push(probe);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.probes.is_empty()
    }

    pub fn len(&self) -> usize {
        self.probes.len()
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "query": self.query,
            "probes": self.probes.iter().map(AbductiveProbe::to_json).collect::<Vec<_>>(),
        })
    }
}

impl FieldProjection for AbductiveProbes {
    fn project_into(&self, field: &mut Field) {
        if !self.query.is_empty() {
            field.observe(
                Cell::new(
                    vec!["abduction".to_string(), "query".to_string()],
                    self.query.clone(),
                )
                .with_contact(false)
                .with_tier(Tier::Hypothetical)
                .with_law("abduction:query"),
            );
        }
        for probe in &self.probes {
            probe.project_into(field);
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let probes = probes_from_field(field)?;
        let query_cell = field.cells().find_map(|(_, cell)| {
            (cell.path.len() == 2
                && cell.path[0] == "abduction"
                && cell.path[1] == "query")
                .then(|| cell.label.clone())
        });
        let query = match (query_cell, probes.first()) {
            (Some(query), Some(probe)) if query != probe.query => {
                return Err(
                    "abductive probes: field query disagrees with probe query".to_string(),
                );
            }
            (Some(query), _) => query,
            (None, Some(probe)) => probe.query.clone(),
            (None, None) => return Err("abductive probes: missing query".to_string()),
        };
        Ok(Self { query, probes })
    }
}

fn probes_from_field(field: &Field) -> Result<Vec<AbductiveProbe>, String> {
    let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
    for (_, cell) in field.cells() {
        if cell.path.first().map(String::as_str) != Some("abduction") {
            continue;
        }
        if cell.path.len() == 2 && cell.path[1] == "query" {
            continue;
        }
        if let Some(existing) = cells.insert(cell.path.clone(), cell)
            && existing.label != cell.label
        {
            return Err(format!(
                "abductive probes: conflicting cells at `{:?}`",
                cell.path
            ));
        }
    }
    let mut by_id: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (path, cell) in cells {
        if path.len() < 4 || path[1] != "probe" {
            return Err(format!("abductive probes: malformed path `{path:?}`"));
        }
        let id = path[2].clone();
        let attr = path[3..].join("/");
        by_id.entry(id).or_default().insert(attr, cell.label.clone());
    }
    let mut probes = Vec::new();
    for (id, attrs) in by_id {
        let scalar = |name: &str| attrs.get(name).cloned();
        let query = scalar("query")
            .ok_or_else(|| "abductive probe: missing query".to_string())?;
        let gap = scalar("gap").ok_or_else(|| "abductive probe: missing gap".to_string())?;
        let kind = ProbeKind::from_label(
            scalar("kind")
                .ok_or_else(|| "abductive probe: missing kind".to_string())?
                .as_str(),
        )
        .ok_or_else(|| "abductive probe: unknown kind".to_string())?;
        let tier_label = scalar("tier")
            .ok_or_else(|| "abductive probe: missing tier".to_string())?;
        let tier = Tier::from_label(&tier_label)
            .ok_or_else(|| "abductive probe: unknown tier".to_string())?;
        if tier != Tier::Hypothetical {
            return Err("abductive probe: cannot upgrade above hypothetical".to_string());
        }
        let witness =
            scalar("witness").ok_or_else(|| "abductive probe: missing witness".to_string())?;
        let mut missing = BTreeMap::new();
        for (name, value) in &attrs {
            if let Some(index) = name.strip_prefix("missing/") {
                let index = index
                    .parse::<usize>()
                    .map_err(|_| "abductive probe: invalid missing index".to_string())?;
                missing.insert(index, value.clone());
            }
        }
        let mut list = Vec::new();
        for index in 0..missing.len() {
            list.push(
                missing
                    .get(&index)
                    .cloned()
                    .ok_or_else(|| "abductive probe: gap in missing list".to_string())?,
            );
        }
        let probe = AbductiveProbe {
            id,
            query,
            gap,
            kind,
            missing: list,
            property: scalar("property"),
            tier,
            witness,
        };
        let expected_id = (AbductiveProbe {
            id: String::new(),
            ..probe.clone()
        })
        .seal()
        .id;
        if probe.id != expected_id {
            return Err("abductive probe: id does not match content".to_string());
        }
        probes.push(probe);
    }
    Ok(probes)
}

/// The predicates a deterministic numeric probe can discharge. `pure` is a
/// code fact, but the probe table names the obligations the engine can test
/// without a process; a lookup is the fallback for a fact.
const PROBE_PREDICATES: [&str; 4] = ["associative", "commutative", "idempotent", "pure"];

/// The typed action for an inquiry, or `None` when there is nothing to ask.
pub fn typed_action(abduction: &Abduction) -> Option<Action> {
    match abduction {
        Abduction::Found { missing, .. } => Some(classify(missing)),
        _ => None,
    }
}

/// Classify a missing-premise set: an algebraic predicate is a probe, a
/// ground fact is a lookup, and a premise that still carries a variable is a
/// question. The order is the engine's: probe, lookup, question.
pub fn classify(missing: &[GroundAtom]) -> Action {
    if let Some(property) = missing.iter().find_map(|atom| {
        PROBE_PREDICATES
            .iter()
            .find(|predicate| **predicate == atom.pred)
            .copied()
    }) {
        return Action::Probe {
            property: property.to_string(),
        };
    }
    if missing
        .iter()
        .all(|atom| atom.args.iter().all(|arg| !arg.starts_with('?')))
    {
        Action::Lookup {
            missing: missing.to_vec(),
        }
    } else {
        Action::Question {
            missing: missing.to_vec(),
        }
    }
}

/// The fixed sample grid for the associativity probe. It includes the
/// magnitudes where `f64` addition loses a small addend, so the probe has a
/// real counterexample rather than a tautology.
pub const PROBE_SAMPLES: [f64; 5] = [0.0, 1.0, 1e16, -1e16, 0.1];

/// A deterministic property-probe verdict.
#[derive(Clone, Debug, PartialEq)]
pub enum Probe {
    Holds { cases: usize },
    Falsified { left: f64, right: f64, third: f64 },
}

/// Test `op(op(a, b), c) == op(a, op(b, c))` over the sample grid.
///
/// This is the numeric half of S2.4's "sandboxed property probe" without an
/// external sandbox: a deterministic function over `f64`, so the verdict is
/// reproducible. `f64` addition and subtraction are falsified; an associative
/// operation holds.
pub fn probe_associativity(op: fn(f64, f64) -> f64, samples: &[f64]) -> Probe {
    let mut cases = 0usize;
    for &a in samples {
        for &b in samples {
            for &c in samples {
                cases += 1;
                let left = op(op(a, b), c);
                let right = op(a, op(b, c));
                if left != right && !(left.is_nan() && right.is_nan()) {
                    return Probe::Falsified { left: a, right: b, third: c };
                }
            }
        }
    }
    Probe::Holds { cases }
}

/// One missing premise (the single-premise slice).
pub fn abduce(
    knowledge: &Knowledge,
    query: &GroundAtom,
    candidates: &[GroundAtom],
) -> Result<Abduction, String> {
    knowledge.abduce(query, candidates)
}

/// A minimal missing-premise set of up to `depth` candidates.
pub fn abduce_set(
    knowledge: &Knowledge,
    query: &GroundAtom,
    candidates: &[GroundAtom],
    depth: usize,
) -> Result<Abduction, String> {
    knowledge.abduce_set(query, candidates, depth)
}

impl Knowledge {
    /// One missing premise (the single-premise slice).
    pub fn abduce(
        &self,
        query: &GroundAtom,
        candidates: &[GroundAtom],
    ) -> Result<Abduction, String> {
        self.abduce_set(query, candidates, 1)
    }

    /// A minimal missing-premise set of up to `depth` candidates. The search
    /// is smallest-first, so a one-premise repair never returns a pair. The base
    /// is immutable and the assumption is never admitted.
    pub fn abduce_set(
        &self,
        query: &GroundAtom,
        candidates: &[GroundAtom],
        depth: usize,
    ) -> Result<Abduction, String> {
        if depth == 0 {
            return Err("depth must be at least one".to_string());
        }
        match self.answer(query) {
            Answer::Proven { tier, .. } => return Ok(Abduction::AlreadyProven { tier }),
            Answer::Contradiction { .. } => {
                return Ok(Abduction::Refused {
                    reason: "the query is already a contradiction".to_string(),
                });
            }
            Answer::Unknown { .. } => {}
        }
        let span = self.fresh_span("abduce");
        let usable: Vec<GroundAtom> = candidates
            .iter()
            .filter(|candidate| **candidate != *query && consistent(self, candidate))
            .cloned()
            .collect();
        let tried = usable.len();
        for size in 1..=depth {
            for combo in combinations(&usable, size) {
                let view = BranchView::new(self, delta(&combo, &span));
                let all_hold = combo.iter().all(|assumed| {
                    matches!(view.answer(assumed), Ok(Answer::Proven { .. }))
                });
                if !all_hold {
                    continue;
                }
                if let Ok(Answer::Proven { tier, .. }) = view.answer(query) {
                    return Ok(Abduction::Found {
                        missing: combo,
                        consequence: tier,
                        shared: view.is_shared(),
                    });
                }
            }
        }
        Ok(Abduction::NoPremiseSet { tried, depth })
    }
}

/// A candidate is usable when it is neither already proven nor contradicted by
/// the base, so the branch stays consistent.
fn consistent(knowledge: &Knowledge, candidate: &GroundAtom) -> bool {
    let mut negative = candidate.clone();
    negative.negated = !negative.negated;
    !matches!(
        knowledge.answer(candidate),
        Answer::Proven { .. } | Answer::Contradiction { .. }
    ) && !matches!(knowledge.answer(&negative), Answer::Proven { .. })
}

fn delta(combo: &[GroundAtom], span: &Span) -> BranchDelta {
    let mut delta = BranchDelta::new();
    for atom in combo {
        delta = delta.assume(atom.clone(), span.clone());
    }
    delta
}


impl Knowledge {
    /// What would make an unknown query provable, derived from the rules whose
    /// head it instantiates. The candidates are the body atoms grounded by the
    /// head binding; a rule with an unbound body variable is skipped (a named
    /// gap, not a guess). The base is immutable.
    pub fn abduce_unknown(
        &self,
        query: &GroundAtom,
        depth: usize,
    ) -> Result<Abduction, String> {
        let mut candidates = Vec::new();
        for rule in self.canonical_rules() {
            if let Some(mut body) = grounded_body(rule, query) {
                candidates.append(&mut body);
            }
        }
        candidates.sort_by_key(GroundAtom::key);
        candidates.dedup();
        self.abduce_set(query, &candidates, depth)
    }

    /// The same inquiry with the typed next step it owes. The action is a
    /// classification of the premise, never a promotion: the consequence stays
    /// `Hypothetical`.
    pub fn abduce_action(
        &self,
        query: &GroundAtom,
        depth: usize,
    ) -> Result<Option<Action>, String> {
        Ok(typed_action(&self.abduce_unknown(query, depth)?))
    }

    /// A typed probe for an unknown query, derived from the rule body as in
    /// [`Knowledge::abduce_unknown`]. The base is immutable and the probe is
    /// `Hypothetical`; `NoPremiseSet` has no probe to propose.
    pub fn abduce_probe(
        &self,
        query: &GroundAtom,
        depth: usize,
    ) -> Result<Option<AbductiveProbe>, String> {
        match self.abduce_unknown(query, depth)? {
            Abduction::Found { missing, .. } => {
                let action = classify(&missing);
                let gap = format!("missing premise(s) for {}", query.key());
                Ok(Some(AbductiveProbe::from_action(
                    query.key(),
                    gap,
                    &action,
                    format!("abduction:{}", query.key()),
                )))
            }
            Abduction::AlreadyProven { .. }
            | Abduction::Refused { .. }
            | Abduction::NoPremiseSet { .. } => Ok(None),
        }
    }

    /// Project the unknown query's abductive probe into a field movement.
    pub fn abduce_probe_into_field(
        &self,
        query: &GroundAtom,
        depth: usize,
        field: &mut Field,
    ) -> Result<Option<AbductiveProbe>, String> {
        let probe = self.abduce_probe(query, depth)?;
        if let Some(probe) = &probe {
            probe.project_into(field);
        }
        Ok(probe)
    }
}

/// The rule body grounded by the query: the head unifies with the query, and
/// every body variable is bound. An unbound body variable refuses the rule, so
/// a join that needs an existential is a gap, not an invented premise.
fn grounded_body(rule: &CanonicalRule, query: &GroundAtom) -> Option<Vec<GroundAtom>> {
    if rule.head.pred != query.pred || rule.head.args.len() != query.args.len() {
        return None;
    }
    let mut binding: BTreeMap<&str, &str> = BTreeMap::new();
    for (term, value) in rule.head.args.iter().zip(&query.args) {
        match term {
            Term::Const(constant) if constant != value => return None,
            Term::Const(_) => {}
            Term::Var(name) => {
                if let Some(existing) = binding.get(name.as_str()) {
                    if *existing != value.as_str() {
                        return None;
                    }
                } else {
                    binding.insert(name.as_str(), value.as_str());
                }
            }
        }
    }
    let mut out = Vec::new();
    for atom in &rule.body {
        if atom.negated {
            continue;
        }
        let mut args = Vec::with_capacity(atom.args.len());
        for term in &atom.args {
            match term {
                Term::Const(constant) => args.push(constant.clone()),
                Term::Var(name) => args.push(binding.get(name.as_str())?.to_string()),
            }
        }
        out.push(GroundAtom::new(atom.pred.clone(), args));
    }
    Some(out)
}

fn combinations(items: &[GroundAtom], size: usize) -> Vec<Vec<GroundAtom>> {
    fn walk(
        items: &[GroundAtom],
        size: usize,
        start: usize,
        current: &mut Vec<GroundAtom>,
        out: &mut Vec<Vec<GroundAtom>>,
    ) {
        if current.len() == size {
            out.push(current.clone());
            return;
        }
        for index in start..items.len() {
            current.push(items[index].clone());
            walk(items, size, index + 1, current, out);
            current.pop();
        }
    }
    let mut out = Vec::new();
    walk(items, size, 0, &mut Vec::new(), &mut out);
    out
}
