//! The order field: one carrier, one movement, one law, many projections.
//!
//! Bohm & Hiley (*The Undivided Universe*) treat the whole movement as prior
//! to its separable parts: a distinction is a cut in a context, not a
//! pre-given atom, and an explicit projection is a partial view of the field.
//! This module is the small engineering carrier for that ontology.
//!
//! - [`Cell`] is one content-addressed distinction: an order path, label,
//!   polarity, provenance tier, scope, and support. Its identity excludes
//!   support, so repeated observations are one form with many spans.
//! - [`Cell::grid`] lowers a cell to the shared [`DistinctionGrid`], where
//!   polarity, tier, scope, and label are part of the contact value.
//! - [`Field`] is one append-only movement of observe/admit/retract events;
//!   its materialized cells are a projection, rebuildable by [`Field::replay`].
//!
//! Formulas, specs, claims, proofs, and envelopes are views over cells, not
//! separate semantic stores. The book is an engineering analogy, not a claim
//! that this module implements quantum theory.

use crate::canonical::fnv1a64;
use crate::complex::Tier;
use crate::order::DistinctionGrid;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Positive,
    Negative,
}

impl Polarity {
    pub fn code(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
        }
    }
}

/// Explicit scope of a distinction: context, guards, exclusions, falsifier.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scope {
    pub context: Vec<String>,
    pub guards: Vec<String>,
    pub exclusions: Vec<String>,
    pub falsifier: Option<String>,
}

impl Scope {
    pub fn key(&self) -> String {
        encode_parts(&[
            encode_list(&self.context),
            encode_list(&self.guards),
            encode_list(&self.exclusions),
            self.falsifier.clone().unwrap_or_default(),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellSpan {
    pub source: String,
    pub line: usize,
}

impl CellSpan {
    pub fn new(source: impl Into<String>, line: usize) -> Self {
        Self {
            source: source.into(),
            line,
        }
    }
}

/// Evidence for a distinction. Support is excluded from cell identity.
/// `laws` names every admitted enfoldment that contributed to the cell.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Support {
    pub spans: Vec<CellSpan>,
    pub premises: Vec<String>,
    pub laws: BTreeSet<String>,
}

impl Support {
    pub fn merge(&mut self, other: &Support) {
        for span in &other.spans {
            if !self.spans.contains(span) {
                self.spans.push(span.clone());
            }
        }
        for premise in &other.premises {
            if !self.premises.contains(premise) {
                self.premises.push(premise.clone());
            }
        }
        self.laws.extend(other.laws.iter().cloned());
    }

    fn key(&self) -> String {
        let spans = self
            .spans
            .iter()
            .map(|span| format!("{}@{}", span.source, span.line))
            .collect::<Vec<_>>();
        let laws: Vec<String> = self.laws.iter().cloned().collect();
        encode_parts(&[
            encode_list(&spans),
            encode_list(&self.premises),
            encode_list(&laws),
        ])
    }
}

/// One distinction in the order field.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    /// Order address: a prefix path of contexts/roles, rooted at the field.
    pub path: Vec<String>,
    pub label: String,
    pub contact: bool,
    pub polarity: Polarity,
    pub tier: Tier,
    pub scope: Scope,
    pub support: Support,
}

impl Cell {
    pub fn new(path: Vec<String>, label: impl Into<String>) -> Self {
        Self {
            path,
            label: label.into(),
            contact: true,
            polarity: Polarity::Positive,
            tier: Tier::Observed,
            scope: Scope::default(),
            support: Support::default(),
        }
    }

    pub fn with_contact(mut self, contact: bool) -> Self {
        self.contact = contact;
        self
    }

    pub fn with_polarity(mut self, polarity: Polarity) -> Self {
        self.polarity = polarity;
        self
    }

    pub fn with_tier(mut self, tier: Tier) -> Self {
        self.tier = tier;
        self
    }

    pub fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    pub fn with_support(mut self, support: Support) -> Self {
        self.support = support;
        self
    }

    pub fn with_span(mut self, source: impl Into<String>, line: usize) -> Self {
        self.support.spans.push(CellSpan::new(source, line));
        self
    }

    pub fn with_law(mut self, law: impl Into<String>) -> Self {
        self.support.laws.insert(law.into());
        self
    }

    pub fn with_laws(mut self, laws: impl IntoIterator<Item = String>) -> Self {
        self.support.laws.extend(laws);
        self
    }

    /// One admitted parser/frame law in the same carrier as the reading it
    /// organizes. It is non-contact structure; the laws it supports are the
    /// cells' `Support::laws`.
    pub fn enfoldment(law: impl Into<String>, premises: Vec<String>, span: CellSpan) -> Self {
        let law = law.into();
        let mut support = Support {
            spans: vec![span],
            premises,
            ..Support::default()
        };
        support.laws.insert(law.clone());
        Self {
            path: vec!["enfoldment".to_string(), law.clone()],
            label: law,
            contact: false,
            polarity: Polarity::Positive,
            tier: Tier::Observed,
            scope: Scope::default(),
            support,
        }
    }

    /// Replace support spans for a projection onto a named source.
    pub fn respan(mut self, source: &str, line: usize) -> Self {
        self.support.spans = vec![CellSpan::new(source, line)];
        self
    }

    /// Content-addressed form identity, excluding support. Repetition adds
    /// spans, not another cell.
    pub fn key(&self) -> String {
        let payload = encode_parts(&[
            encode_list(&self.path),
            self.label.clone(),
            self.contact.to_string(),
            self.polarity.code().to_string(),
            self.tier.label().to_string(),
            self.scope.key(),
        ]);
        format!("cell_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// Full materialized record identity, including support.
    pub fn digest(&self) -> String {
        let payload = encode_parts(&[self.key(), self.support.key()]);
        format!("record_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// Lower this cell to the one shared distinction grid. The contact atom
    /// carries polarity, tier, scope, and label so qualifiers cannot silently
    /// join with opposite ones.
    pub fn grid(&self) -> DistinctionGrid {
        let leaf = self.contact_value();
        let mut grid = DistinctionGrid::new();
        if self.path.is_empty() {
            grid.insert(&[], leaf, self.contact);
            return grid;
        }
        grid.insert(&[], "field", false);
        let mut path = Vec::new();
        for segment in &self.path {
            path.push(segment.clone());
            let is_leaf = path.len() == self.path.len();
            let value = if is_leaf {
                leaf.clone()
            } else {
                segment.clone()
            };
            grid.insert_owned(path.clone(), value, is_leaf && self.contact);
        }
        grid
    }

    fn contact_value(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.polarity.code(),
            self.tier.label(),
            self.scope.key(),
            self.label
        )
    }
}

/// Receipt for a proposed field law (learned rewrite/frame). A law is admitted
/// only when the counterfactual projection digest changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawAdmission {
    pub law: String,
    pub admitted: bool,
    pub receipt: CounterfactualReceipt,
}

/// One active-information comparison: only a changed projection digest is
/// causal; changed artifacts are cleared when the digest is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterfactualReceipt {
    pub candidate: String,
    pub status: String,
    pub causal: bool,
    pub baseline_digest: String,
    pub counterfactual_digest: String,
    pub changed_artifacts: Vec<String>,
    pub witness: String,
}

impl CounterfactualReceipt {
    pub fn measure<F>(
        candidate: impl Into<String>,
        baseline_digest: impl Into<String>,
        counterfactual_digest: impl Into<String>,
        changed_artifacts: Vec<String>,
        witness: F,
    ) -> Self
    where
        F: FnOnce(bool, &str, &str) -> String,
    {
        let baseline_digest = baseline_digest.into();
        let counterfactual_digest = counterfactual_digest.into();
        let causal = baseline_digest != counterfactual_digest;
        let changed_artifacts = if causal {
            changed_artifacts
        } else {
            Vec::new()
        };
        let witness = witness(causal, &baseline_digest, &counterfactual_digest);
        Self {
            candidate: candidate.into(),
            status: if causal { "causal" } else { "advisory" }.to_string(),
            causal,
            baseline_digest,
            counterfactual_digest,
            changed_artifacts,
            witness,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self.status.as_str() {
            "causal" => {
                self.causal
                    && self.baseline_digest != self.counterfactual_digest
                    && !self.changed_artifacts.is_empty()
            }
            "advisory" => {
                !self.causal
                    && self.baseline_digest == self.counterfactual_digest
                    && self.changed_artifacts.is_empty()
            }
            _ => false,
        }
    }
}

/// One step in a replayable proof/witness: a law applied to premise cell keys
/// producing one conclusion cell key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WitnessStep {
    pub rule: String,
    pub premises: Vec<String>,
    pub conclusion: String,
}

/// One proof/witness projection over a field movement. It carries no second
/// semantic store: `Witness::from_field` rebuilds every step from the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    pub kind: String,
    pub conclusion: String,
    pub steps: Vec<WitnessStep>,
    pub digest: String,
}

impl Witness {
    pub fn from_field(
        field: &Field,
        kind: impl Into<String>,
        conclusion: impl Into<String>,
    ) -> Self {
        let mut steps = Vec::new();
        for event in field.events() {
            match event {
                FieldEvent::Enfold {
                    law,
                    premises,
                    cell,
                } => steps.push(WitnessStep {
                    rule: law.clone(),
                    premises: premises.clone(),
                    conclusion: cell.key(),
                }),
                FieldEvent::Admit { cell, law } => steps.push(WitnessStep {
                    rule: law.clone(),
                    premises: cell.support.premises.clone(),
                    conclusion: cell.key(),
                }),
                FieldEvent::Observe { cell } => {
                    if cell.support.laws.is_empty() {
                        steps.push(WitnessStep {
                            rule: "observe".to_string(),
                            premises: cell.support.premises.clone(),
                            conclusion: cell.key(),
                        });
                    } else {
                        for law in &cell.support.laws {
                            steps.push(WitnessStep {
                                rule: law.clone(),
                                premises: cell.support.premises.clone(),
                                conclusion: cell.key(),
                            });
                        }
                    }
                }
                FieldEvent::Retract { cell, .. } => {
                    steps.retain(|step| step.conclusion != *cell);
                }
            }
        }
        Self::seal(kind.into(), conclusion.into(), steps)
    }

    pub fn seal(kind: String, conclusion: String, mut steps: Vec<WitnessStep>) -> Self {
        steps.sort();
        steps.dedup();
        let encoded_steps: Vec<String> = steps
            .iter()
            .map(|step| {
                encode_parts(&[
                    step.rule.clone(),
                    encode_list(&step.premises),
                    step.conclusion.clone(),
                ])
            })
            .collect();
        let payload = encode_parts(&[
            kind.clone(),
            conclusion.clone(),
            encode_list(&encoded_steps),
        ]);
        let digest = format!("witness_{:016x}", fnv1a64(payload.as_bytes()));
        Self {
            kind,
            conclusion,
            steps,
            digest,
        }
    }

    /// True when the digest matches the witness's own sealed content.
    pub fn is_intact(&self) -> bool {
        Self::seal(
            self.kind.clone(),
            self.conclusion.clone(),
            self.steps.clone(),
        ) == *self
    }

    /// A witness is valid iff it is intact and replaying it from the same
    /// field reproduces the exact steps, conclusion, and digest.
    pub fn verify(&self, field: &Field) -> bool {
        self.is_intact() && Self::from_field(field, &self.kind, &self.conclusion) == *self
    }
}

/// One event in the append-only movement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    Observe {
        cell: Cell,
    },
    Admit {
        cell: Cell,
        law: String,
    },
    Enfold {
        law: String,
        premises: Vec<String>,
        cell: Cell,
    },
    Retract {
        cell: String,
        reason: String,
    },
}

/// One movement: events are authoritative; cells are a rebuildable projection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    cells: BTreeMap<String, Cell>,
    events: Vec<FieldEvent>,
}

impl Field {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&Cell> {
        self.cells.get(key)
    }

    pub fn cells(&self) -> impl Iterator<Item = (&String, &Cell)> {
        self.cells.iter()
    }

    pub fn events(&self) -> &[FieldEvent] {
        &self.events
    }

    pub fn observe(&mut self, cell: Cell) -> String {
        let key = Self::insert(&mut self.cells, &cell);
        self.events.push(FieldEvent::Observe { cell });
        key
    }

    pub fn admit(&mut self, cell: Cell, law: impl Into<String>) -> String {
        let law = law.into();
        let mut cell = cell;
        cell.support.laws.insert(law.clone());
        let key = Self::insert(&mut self.cells, &cell);
        self.events.push(FieldEvent::Admit { cell, law });
        key
    }

    /// Admit one enfoldment law cell with explicit premise cells.
    pub fn enfold(
        &mut self,
        law: impl Into<String>,
        premises: Vec<String>,
        mut cell: Cell,
    ) -> String {
        let law = law.into();
        cell.support.laws.insert(law.clone());
        for premise in &premises {
            if !cell.support.premises.contains(premise) {
                cell.support.premises.push(premise.clone());
            }
        }
        let key = Self::insert(&mut self.cells, &cell);
        self.events.push(FieldEvent::Enfold {
            law,
            premises,
            cell,
        });
        key
    }

    pub fn retract(&mut self, key: &str, reason: impl Into<String>) -> bool {
        if self.cells.remove(key).is_none() {
            return false;
        }
        self.events.push(FieldEvent::Retract {
            cell: key.to_string(),
            reason: reason.into(),
        });
        true
    }

    /// Retract one cell and every cell whose support transitively names it as
    /// a premise. The cascade is one movement: every removed key has a
    /// `Retract` event, and replay reconstructs the same field. A key that is
    /// already absent removes nothing and starts no cascade.
    pub fn retract_cascade(&mut self, key: &str, reason: impl Into<String>) -> BTreeSet<String> {
        let reason = reason.into();
        let mut removed = BTreeSet::new();
        let mut pending = vec![key.to_string()];
        while let Some(current) = pending.pop() {
            if removed.contains(&current) || self.cells.remove(&current).is_none() {
                continue;
            }
            removed.insert(current.clone());
            self.events.push(FieldEvent::Retract {
                cell: current.clone(),
                reason: reason.clone(),
            });
            let dependents: Vec<String> = self
                .cells
                .iter()
                .filter(|(_, cell)| {
                    cell.support
                        .premises
                        .iter()
                        .any(|premise| premise == &current)
                })
                .map(|(key, _)| key.clone())
                .collect();
            pending.extend(dependents);
        }
        removed
    }

    /// Absorb another movement into this field, preserving events, support,
    /// and laws. Replaying the result reconstructs the same cells.
    pub fn absorb(&mut self, other: &Field) {
        for event in other.events() {
            match event {
                FieldEvent::Observe { cell }
                | FieldEvent::Admit { cell, .. }
                | FieldEvent::Enfold { cell, .. } => {
                    Self::insert(&mut self.cells, cell);
                }
                FieldEvent::Retract { cell, .. } => {
                    self.cells.remove(cell);
                }
            }
            self.events.push(event.clone());
        }
    }

    /// Rebuild the materialized cells from the movement.
    pub fn replay(events: &[FieldEvent]) -> Self {
        let mut cells = BTreeMap::new();
        for event in events {
            match event {
                FieldEvent::Observe { cell }
                | FieldEvent::Admit { cell, .. }
                | FieldEvent::Enfold { cell, .. } => {
                    Self::insert(&mut cells, cell);
                }
                FieldEvent::Retract { cell, .. } => {
                    cells.remove(cell);
                }
            }
        }
        Self {
            cells,
            events: events.to_vec(),
        }
    }

    /// Propose one law cell. The projection callback observes a real consumer
    /// of the field; only a changed digest admits the law. An unchanged
    /// proposal is advisory and leaves the movement untouched.
    pub fn propose_law<F>(&mut self, proposal: Cell, project: F) -> LawAdmission
    where
        F: Fn(&Field) -> String,
    {
        let law = proposal
            .support
            .laws
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| proposal.label.clone());
        let baseline = project(self);
        let mut candidate = self.clone();
        candidate.observe(proposal.clone());
        let counterfactual = project(&candidate);
        let admitted = baseline != counterfactual;
        let changed = if admitted {
            vec![format!("law:{law}")]
        } else {
            Vec::new()
        };
        let receipt = CounterfactualReceipt::measure(
            format!("law:{law}"),
            baseline,
            counterfactual,
            changed,
            |causal, baseline, counterfactual| {
                if causal {
                    format!(
                        "proposed law `{law}` changed the projection ({baseline} -> {counterfactual})"
                    )
                } else {
                    format!("proposed law `{law}` left the projection unchanged ({baseline})")
                }
            },
        );
        if admitted {
            self.admit(proposal, law.clone());
        }
        LawAdmission {
            law,
            admitted,
            receipt,
        }
    }

    /// Retract a law, every cell supported by it, and every dependent cell
    /// (named falsification through one cascade).
    pub fn retract_law(&mut self, law: &str, reason: impl Into<String>) -> usize {
        let keys: Vec<String> = self
            .cells
            .iter()
            .filter(|(_, cell)| cell.support.laws.contains(law))
            .map(|(key, _)| key.clone())
            .collect();
        let reason = reason.into();
        let mut removed = BTreeSet::new();
        for key in keys {
            removed.extend(self.retract_cascade(&key, reason.clone()));
        }
        removed.len()
    }

    /// Counterfactual projection with one law masked. Any cell supported by
    /// the law is withheld; an unused law leaves the projection unchanged.
    pub fn masked_by_law(&self, law: &str) -> Field {
        let mut cells = BTreeMap::new();
        let mut events = Vec::new();
        for event in &self.events {
            match event {
                FieldEvent::Observe { cell }
                | FieldEvent::Admit { cell, .. }
                | FieldEvent::Enfold { cell, .. } => {
                    if cell.support.laws.contains(law) {
                        continue;
                    }
                    Self::insert(&mut cells, cell);
                    events.push(event.clone());
                }
                FieldEvent::Retract { cell, .. } => {
                    if cells.remove(cell).is_some() {
                        events.push(event.clone());
                    }
                }
            }
        }
        Self { cells, events }
    }

    /// One active-information counterfactual over a named law: changed field
    /// digest is causal; unchanged is advisory.
    pub fn law_receipt(&self, law: &str) -> CounterfactualReceipt {
        let baseline = self.digest();
        let masked = self.masked_by_law(law);
        let counterfactual = masked.digest();
        let changed = if baseline != counterfactual {
            vec![format!("field:law:{law}")]
        } else {
            Vec::new()
        };
        CounterfactualReceipt::measure(
            format!("law:{law}"),
            baseline,
            counterfactual,
            changed,
            |causal, baseline, counterfactual| {
                if causal {
                    format!(
                        "masking law `{law}` changed the field digest ({baseline} -> {counterfactual})"
                    )
                } else {
                    format!("masking law `{law}` left the field digest unchanged ({baseline})")
                }
            },
        )
    }

    /// Deterministic digest of the materialized state, including support.
    pub fn digest(&self) -> String {
        let payload = self
            .cells
            .iter()
            .map(|(key, cell)| format!("{key}:{}", cell.digest()))
            .collect::<Vec<_>>()
            .join("|");
        format!("field_{:016x}", fnv1a64(payload.as_bytes()))
    }

    fn insert(cells: &mut BTreeMap<String, Cell>, cell: &Cell) -> String {
        let key = cell.key();
        if let Some(existing) = cells.get_mut(&key) {
            existing.support.merge(&cell.support);
        } else {
            cells.insert(key.clone(), cell.clone());
        }
        key
    }
}

fn encode_list(items: &[String]) -> String {
    let mut out = format!("{}[", items.len());
    for item in items {
        out.push_str(&format!("{}:{};", item.len(), item));
    }
    out.push(']');
    out
}

fn encode_parts(parts: &[String]) -> String {
    encode_list(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(label: &str) -> Cell {
        Cell::new(
            vec!["effect".to_string(), "0".to_string(), "kind".to_string()],
            label,
        )
        .with_span("p1", 1)
    }

    #[test]
    fn repeated_observation_is_one_form_with_many_spans() {
        let mut field = Field::new();
        let first = field.observe(cell("predicate"));
        let second = field.observe(cell("predicate").with_span("p2", 2));
        assert_eq!(first, second);
        assert_eq!(field.len(), 1);
        let stored = field.get(&first).expect("cell");
        assert_eq!(
            stored.support.spans,
            vec![CellSpan::new("p1", 1), CellSpan::new("p2", 2)]
        );
        assert_eq!(field.events().len(), 2);
        assert_eq!(Field::replay(field.events()), field);
    }

    #[test]
    fn field_is_append_only_and_retraction_is_named() {
        let mut field = Field::new();
        let key = field.admit(cell("predicate"), "formula_effect");
        let digest = field.digest();
        assert!(field.retract(&key, "removed by a later source"));
        assert!(field.is_empty());
        assert_ne!(field.digest(), digest);
        assert!(!field.retract(&key, "already gone"));
        assert_eq!(Field::replay(field.events()), field);
    }

    #[test]
    fn cascade_retraction_removes_dependents_and_replays() {
        let mut field = Field::new();
        let root = field.observe(cell("predicate"));
        let middle = field.enfold(
            "rule:middle",
            vec![root.clone()],
            Cell::new(vec!["middle".to_string()], "middle"),
        );
        let leaf = field.enfold(
            "rule:leaf",
            vec![middle.clone()],
            Cell::new(vec!["leaf".to_string()], "leaf"),
        );
        let keep = field.observe(Cell::new(vec!["keep".to_string()], "keep"));
        let removed = field.retract_cascade(&root, "source withdrawn");
        assert!(removed.contains(&root));
        assert!(removed.contains(&middle));
        assert!(removed.contains(&leaf));
        assert!(!removed.contains(&keep));
        assert_eq!(field.len(), 1);
        assert!(field.get(&keep).is_some());
        assert_eq!(Field::replay(field.events()), field);
        let replay = Field::replay(field.events());
        assert!(replay.get(&leaf).is_none());
    }

    #[test]
    fn law_mask_is_a_causal_or_advisory_counterfactual() {
        let mut field = Field::new();
        let ef = Cell::enfoldment(
            "rule:relative_object_class",
            vec!["guard:x:animal".to_string()],
            CellSpan::new("p1", 1),
        );
        field.enfold(
            "rule:relative_object_class",
            ef.support.premises.clone(),
            ef,
        );
        let used = field.law_receipt("rule:relative_object_class");
        assert!(used.causal && used.is_valid());
        let unused = field.law_receipt("rule:donkey_conditional");
        assert!(!unused.causal && unused.is_valid());
        assert_eq!(field.masked_by_law("rule:donkey_conditional"), field);
    }

    #[test]
    fn proposal_is_admitted_only_when_a_real_projection_changes_and_retracts() {
        let mut field = Field::new();
        field.observe(Cell::new(vec!["consumer".to_string()], "answer").with_law("base"));
        let cell = Cell::new(vec!["probe".to_string(), "law".to_string()], "value")
            .with_law("learned:probe");
        let consumer_projection = |field: &Field| {
            field
                .cells()
                .filter(|(_, cell)| cell.path.first().map(String::as_str) == Some("consumer"))
                .map(|(_, cell)| cell.label.clone())
                .collect::<Vec<_>>()
                .join("|")
        };
        let unused = field.propose_law(cell.clone(), consumer_projection);
        assert!(!unused.admitted && !unused.receipt.causal);
        assert!(field.get(&cell.key()).is_none());
        let probe_projection = |field: &Field| {
            field
                .cells()
                .filter(|(_, cell)| cell.path.first().map(String::as_str) == Some("probe"))
                .map(|(_, cell)| cell.label.clone())
                .collect::<Vec<_>>()
                .join("|")
        };
        let admitted = field.propose_law(cell.clone(), probe_projection);
        assert!(admitted.admitted && admitted.receipt.causal);
        assert!(field.get(&cell.key()).is_some());
        assert!(field.retract_law("learned:probe", "falsified") >= 1);
        assert!(field.get(&cell.key()).is_none());
    }

    #[test]
    fn witness_projects_field_movement_and_replays() {
        let mut field = Field::new();
        let premise =
            Cell::new(vec!["effect".to_string(), "0".to_string()], "cat").with_span("p1", 1);
        let premise_key = field.observe(premise);
        let conclusion =
            Cell::new(vec!["effect".to_string(), "1".to_string()], "animal").with_span("p1", 1);
        field.enfold("frame:class_phrase", vec![premise_key], conclusion);
        let witness = Witness::from_field(&field, "test", "query");
        assert!(!witness.steps.is_empty());
        assert!(witness.verify(&field));
        let mut changed = field.clone();
        changed.observe(Cell::new(
            vec!["effect".to_string(), "2".to_string()],
            "mammal",
        ));
        assert!(!witness.verify(&changed));
    }

    #[test]
    fn cell_grid_is_rooted_prefix_closed_and_qualifiers_are_contact() {
        let grid = cell("predicate").grid();
        assert!(grid.is_rooted());
        assert!(grid.is_prefix_closed());
        assert_eq!(grid.atoms().len(), 1);
        let positive = cell("predicate").grid();
        let negative = cell("predicate").with_polarity(Polarity::Negative).grid();
        assert_ne!(positive.atoms(), negative.atoms());
        let guarded = cell("predicate")
            .with_scope(Scope {
                guards: vec!["guard:animal".to_string()],
                ..Scope::default()
            })
            .grid();
        assert_ne!(positive.atoms(), guarded.atoms());
    }
}
