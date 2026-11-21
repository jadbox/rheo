//! The reasoner: a semi-naive delta closure over the fragment, with a proof DAG
//! and a three-way answer. Ground observed body literals are lifted out of the
//! join as static guards (R2); an absent or inferred ground literal stays in the
//! join so the closure remains sound.

use crate::aliases::TermAliases;
use crate::canonical::{GroundAtom, ground};
use crate::compaction::{CanonicalRule, canonicalize_rules, raw_rules, subsume_rules};
use crate::complex::{Complex, Tier};
use crate::overlay::Overlay;
use crate::proof::{NodeId, ProofGraph, ProofNode, RootEntry, Support};
use crate::syntax::{Atom, Interval, Program, Span, Term};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Stats {
    pub facts: usize,
    pub observed: usize,
    pub inferred: usize,
    pub predicted: usize,
    pub hypothesized: usize,
    pub hypothetical: usize,
    /// Canonical rules used by the closure (raw count in `raw_rules`).
    pub rules: usize,
    pub raw_rules: usize,
    pub subsumed_rules: usize,
    pub declared_facts: usize,
    pub observed_atoms: usize,
    pub raw_body_literals: usize,
    pub canonical_body_literals: usize,
    /// Ground observed body literals lifted out of the join (R2).
    pub propagated_guards: usize,
    /// Body literals that still need a join, after guard propagation.
    pub join_body_literals: usize,
    /// Partial join states materialized during the closure.
    pub join_nodes: usize,
    pub alias_edges: usize,
    pub merged_terms: usize,
    pub iterations: usize,
    pub term_components: usize,
    pub elapsed_ms: f64,
}

impl Stats {
    pub fn clause_nodes_raw(&self) -> usize {
        self.declared_facts + self.raw_rules + self.raw_body_literals
    }

    pub fn clause_nodes_canonical(&self) -> usize {
        self.observed_atoms + self.rules + self.canonical_body_literals
    }

    pub fn clause_reduction(&self) -> f64 {
        ratio(self.clause_nodes_raw(), self.clause_nodes_canonical())
    }

    pub fn fact_reduction(&self) -> f64 {
        ratio(self.declared_facts, self.observed_atoms)
    }

    pub fn rule_reduction(&self) -> f64 {
        ratio(self.raw_rules, self.rules)
    }

    pub fn body_reduction(&self) -> f64 {
        ratio(self.raw_body_literals, self.canonical_body_literals)
    }

    pub fn join_reduction(&self) -> f64 {
        ratio(self.canonical_body_literals, self.join_body_literals)
    }
}

fn ratio(raw: usize, canonical: usize) -> f64 {
    if canonical == 0 {
        1.0
    } else {
        raw as f64 / canonical as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compaction {
    Off,
    On,
}

/// Unit propagation: lift ground, observed body literals out of the join and
/// carry them as static proof premises. `Off` is the reference path for the
/// closure-equality gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Propagation {
    Off,
    On,
}

#[derive(Debug, Clone)]
pub struct Knowledge {
    pub complex: Complex,
    pub proofs: ProofGraph,
    pub aliases: TermAliases,
    pub stats: Stats,
    seeds: Vec<SeedFact>,
    rules: Vec<CanonicalRule>,
    closed: BTreeSet<(String, usize)>,
    propagation: Propagation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeedFact {
    pub(crate) atom: Arc<GroundAtom>,
    pub(crate) span: Span,
    pub(crate) interval: Interval,
    pub(crate) tier: Tier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RebuildMode {
    /// Reference path used by the local/full equality tests.
    #[allow(dead_code)]
    Full,
    Local,
}

#[derive(Debug, Clone)]
pub struct Retraction {
    pub retracted: usize,
    pub affected_predicates: Vec<String>,
    pub deleted_inferred: usize,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone)]
pub struct QueryMatch {
    pub atom: GroundAtom,
    pub binding: BTreeMap<String, String>,
    pub tier: Tier,
    pub root: NodeId,
}

/// A branch delta: assumptions become `Predicted` seeds; retractions remove
/// seeds from the branch copy. The base `Knowledge` is never mutated.
#[derive(Debug, Clone, Default)]
pub struct BranchDelta {
    assumptions: Vec<(GroundAtom, Span)>,
    retractions: Vec<GroundAtom>,
}

impl BranchDelta {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assume(mut self, atom: GroundAtom, span: Span) -> Self {
        self.assumptions.push((atom, span));
        self
    }

    pub fn retract(mut self, atom: GroundAtom) -> Self {
        self.retractions.push(atom);
        self
    }

    pub(crate) fn assumptions(&self) -> &[(GroundAtom, Span)] {
        &self.assumptions
    }

    pub(crate) fn retractions(&self) -> &[GroundAtom] {
        &self.retractions
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Proven { tier: Tier, root: NodeId },
    Unknown { missing: GroundAtom },
    Contradiction { positive: NodeId, negative: NodeId },
}

impl Knowledge {
    pub(crate) fn seeds(&self) -> &[SeedFact] {
        &self.seeds
    }

    pub(crate) fn rules(&self) -> &[CanonicalRule] {
        &self.rules
    }

    pub(crate) fn closed(&self) -> &BTreeSet<(String, usize)> {
        &self.closed
    }

    pub(crate) fn is_closed(&self, name: &str, arity: usize) -> bool {
        self.closed.contains(&(name.to_string(), arity))
    }

    /// Rebuild a knowledge snapshot from serialized parts. Used by `.rheom`;
    /// the caller has already verified structure and hashes.
    pub(crate) fn from_snapshot(
        complex: Complex,
        proofs: ProofGraph,
        aliases: TermAliases,
        stats: Stats,
        seeds: Vec<SeedFact>,
        rules: Vec<CanonicalRule>,
        closed: BTreeSet<(String, usize)>,
    ) -> Self {
        let mut proofs = proofs;
        proofs.canonicalize_roots();
        Self {
            complex,
            proofs,
            aliases,
            stats,
            seeds,
            rules,
            closed,
            propagation: Propagation::On,
        }
    }

    /// Answer after the discourse, where open facts still hold and bounded
    /// intervals have expired.
    pub fn answer(&self, query: &GroundAtom) -> Answer {
        self.answer_at(query, usize::MAX)
    }

    /// Answer a ground query at a discourse point. The contradiction check is
    /// symmetric: a query for `p` or `!p` returns both proofs when both
    /// orientations are valid at the point.
    pub fn answer_at(&self, query: &GroundAtom, as_of: usize) -> Answer {
        let query = self.aliases.canonical_ground_atom(query);
        let queried = query.clone();
        if let Some((positive_interval, negative_interval)) =
            self.complex.contradiction_at(&query, as_of)
        {
            let positive_atom = if query.negated {
                query.negated()
            } else {
                query.clone()
            };
            let negative_atom = positive_atom.negated();
            let positive = self
                .proofs
                .root(&positive_atom, positive_interval)
                .expect("contradiction has a positive proof");
            let negative = self
                .proofs
                .root(&negative_atom, negative_interval)
                .expect("contradiction has a negative proof");
            return Answer::Contradiction { positive, negative };
        }
        if let Some(interval) = self.complex.interval_at(&queried, as_of) {
            let root = self
                .proofs
                .root(&queried, interval)
                .expect("present fact has a proof");
            return Answer::Proven {
                tier: self
                    .complex
                    .get(&queried)
                    .expect("queried fact exists")
                    .tier,
                root,
            };
        }
        Answer::Unknown {
            missing: query.clone(),
        }
    }

    /// Open-query table path: resolve an atom with variables against the
    /// materialized closure. The closure is the table; no separate SLG solver
    /// is needed while the closure is finite and fully materialized.
    pub fn query(&self, atom: &Atom) -> Result<Vec<QueryMatch>, String> {
        self.query_at(atom, usize::MAX)
    }

    pub fn query_at(&self, atom: &Atom, as_of: usize) -> Result<Vec<QueryMatch>, String> {
        let empty = BTreeMap::new();
        let mut out = Vec::new();
        for fact in candidates_for(&self.complex, atom, &empty) {
            let Some(binding) = unify(atom, fact, &empty) else {
                continue;
            };
            let Some(interval) = self.complex.interval_at(fact, as_of) else {
                continue;
            };
            let root = self
                .proofs
                .root(fact, interval)
                .ok_or_else(|| format!("no proof root for `{}`", fact.key()))?;
            let support = self
                .complex
                .get(fact)
                .ok_or_else(|| format!("no support for `{}`", fact.key()))?;
            out.push(QueryMatch {
                atom: fact.as_ref().clone(),
                binding,
                tier: support.tier,
                root,
            });
        }
        Ok(out)
    }

    pub fn state_hash(&self) -> u64 {
        self.complex.state_hash()
    }

    /// The pointwise truth closure. Use this for subsumption, which may widen
    /// an interval while preserving truth at every discourse point.
    pub fn pointwise_hash(&self) -> u64 {
        self.complex.pointwise_hash()
    }

    pub fn proof_hash(&self) -> u64 {
        self.proofs.proof_hash()
    }

    /// The first seed interval for `atom` that contains `as_of`. Seeds are
    /// inserted before branch assumptions and derived intervals, so this is
    /// the order a full rebuild uses for point answers.
    pub(crate) fn seed_interval_at(&self, atom: &GroundAtom, as_of: usize) -> Option<&Interval> {
        self.seeds
            .iter()
            .filter(|seed| seed.atom.as_ref() == atom)
            .map(|seed| &seed.interval)
            .find(|interval| interval.contains(as_of))
    }

    /// Allocate a branch span after every existing seed/rule span.
    pub fn fresh_span(&self, source: impl Into<Arc<str>>) -> Span {
        let mut max = 0usize;
        for seed in &self.seeds {
            max = max.max(seed.interval.start_order());
            if let Some(end) = &seed.interval.end {
                max = max.max(end.order);
            }
        }
        for rule in &self.rules {
            for span in &rule.spans {
                max = max.max(span.order);
            }
        }
        Span::at(source, max + 1)
    }

    /// Build a counterfactual branch. The base state is not mutated; assumptions
    /// enter as `Hypothesized` seeds and rule consequences under them are
    /// `Hypothetical`. Observed facts never downgrade.
    pub fn branch(&self, delta: &BranchDelta) -> Result<Knowledge, String> {
        let started = Instant::now();
        let mut seeds = self.seeds.clone();
        for atom in &delta.retractions {
            let atom = self.aliases.canonical_ground_atom(atom);
            seeds.retain(|seed| seed.atom.as_ref() != &atom);
        }
        for (atom, span) in &delta.assumptions {
            let atom = self.aliases.canonical_ground_atom(atom);
            seeds.push(SeedFact {
                atom: Arc::new(atom),
                span: span.clone(),
                interval: Interval::open(span.clone()),
                tier: Tier::Hypothesized,
            });
        }
        let Derivation {
            complex,
            proofs,
            iterations,
            propagated_guards,
            join_body_literals,
            join_nodes,
        } = derive(&seeds, &self.rules, self.propagation)?;
        let observed = complex.observed_count();
        let inferred = complex.inferred_count();
        let predicted = complex.predicted_count();
        let hypothesized = complex.hypothesized_count();
        let hypothetical = complex.hypothetical_count();
        let mut stats = self.stats.clone();
        stats.facts = complex.len();
        stats.observed = observed;
        stats.inferred = inferred;
        stats.predicted = predicted;
        stats.hypothesized = hypothesized;
        stats.hypothetical = hypothetical;
        stats.observed_atoms = observed;
        stats.declared_facts = seeds.len();
        stats.iterations = iterations;
        stats.propagated_guards = propagated_guards;
        stats.join_body_literals = join_body_literals;
        stats.join_nodes = join_nodes;
        stats.term_components = complex.term_graph()?.component_count();
        stats.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        Ok(Knowledge {
            complex,
            proofs,
            aliases: self.aliases.clone(),
            stats,
            seeds,
            rules: self.rules.clone(),
            closed: self.closed.clone(),
            propagation: self.propagation,
        })
    }

    /// Retract every observed support for `atom`, over-delete the affected
    /// predicate slice, and rederive the slice.
    pub fn retract_atom(&mut self, atom: &GroundAtom) -> Result<Retraction, String> {
        self.retract_atom_mode(atom, RebuildMode::Local)
    }

    fn retract_atom_mode(
        &mut self,
        atom: &GroundAtom,
        mode: RebuildMode,
    ) -> Result<Retraction, String> {
        let atom = self.aliases.canonical_ground_atom(atom);
        let roots: Vec<NodeId> = self
            .seeds
            .iter()
            .filter(|fact| fact.atom.as_ref() == &atom)
            .filter_map(|fact| self.proofs.root(fact.atom.as_ref(), &fact.interval))
            .collect();
        if roots.is_empty() {
            return Err(format!("`{}` has no observed support", atom.key()));
        }
        let affected = self.affected_predicates(&roots);
        let before = self.seeds.len();
        self.seeds.retain(|fact| fact.atom.as_ref() != &atom);
        let retracted = before - self.seeds.len();
        match mode {
            RebuildMode::Full => self.rebuild(retracted, affected),
            RebuildMode::Local => self.rebuild_local(retracted, affected),
        }
    }

    /// Retract every observed fact/valid that cites `source`.
    pub fn retract_span(&mut self, source: &str) -> Result<Retraction, String> {
        self.retract_span_mode(source, RebuildMode::Local)
    }

    fn retract_span_mode(&mut self, source: &str, mode: RebuildMode) -> Result<Retraction, String> {
        let roots: Vec<NodeId> = self
            .seeds
            .iter()
            .filter(|fact| fact.span.source.as_ref() == source)
            .filter_map(|fact| self.proofs.root(fact.atom.as_ref(), &fact.interval))
            .collect();
        if roots.is_empty() {
            return Err(format!("no observed fact at `@src(\"{source}\")`"));
        }
        let affected = self.affected_predicates(&roots);
        let before = self.seeds.len();
        self.seeds
            .retain(|fact| fact.span.source.as_ref() != source);
        let retracted = before - self.seeds.len();
        match mode {
            RebuildMode::Full => self.rebuild(retracted, affected),
            RebuildMode::Local => self.rebuild_local(retracted, affected),
        }
    }

    /// Forward dependency BFS over the proof DAG. The roots are the proof nodes
    /// of the retracted observed facts; every dependent head predicate is in the
    /// over-delete slice.
    fn affected_predicates(&self, roots: &[NodeId]) -> Vec<String> {
        let mut reverse: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for (id, node) in self.proofs.nodes.iter().enumerate() {
            if let Support::Rule { premises, .. } = &node.support {
                for &premise in premises {
                    reverse.entry(premise).or_default().push(id);
                }
            }
        }
        let mut seen = BTreeSet::new();
        let mut queue: VecDeque<NodeId> = roots.iter().copied().collect();
        let mut predicates = BTreeSet::new();
        while let Some(id) = queue.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            if let Some(node) = self.proofs.get(id) {
                predicates.insert(node.atom.pred.clone());
            }
            if let Some(dependents) = reverse.get(&id) {
                queue.extend(dependents.iter().copied());
            }
        }
        // The proof DAG is instance-specific; the over-delete slice is
        // predicate-level. Close the set over rule bodies so an unaffected head
        // that reads a rederived predicate is rederived too.
        loop {
            let before = predicates.len();
            for rule in &self.rules {
                if rule.body.iter().any(|atom| predicates.contains(&atom.pred)) {
                    predicates.insert(rule.head.pred.clone());
                }
            }
            if predicates.len() == before {
                return predicates.into_iter().collect();
            }
        }
    }

    fn rebuild(&mut self, retracted: usize, affected: Vec<String>) -> Result<Retraction, String> {
        let started = Instant::now();
        let affected_set: BTreeSet<String> = affected.iter().cloned().collect();
        let deleted_inferred = self.complex.remove_inferred_predicates(&affected_set);
        let Derivation {
            complex,
            proofs,
            iterations,
            propagated_guards,
            join_body_literals,
            join_nodes,
        } = derive(&self.seeds, &self.rules, self.propagation)?;
        self.complex = complex;
        self.proofs = proofs;
        let observed = self.complex.observed_count();
        let inferred = self.complex.inferred_count();
        self.stats.facts = self.complex.len();
        self.stats.observed = observed;
        self.stats.inferred = inferred;
        self.stats.predicted = self.complex.predicted_count();
        self.stats.hypothesized = self.complex.hypothesized_count();
        self.stats.hypothetical = self.complex.hypothetical_count();
        self.stats.observed_atoms = observed;
        self.stats.declared_facts = self.seeds.len();
        self.stats.iterations = iterations;
        self.stats.propagated_guards = propagated_guards;
        self.stats.join_body_literals = join_body_literals;
        self.stats.join_nodes = join_nodes;
        self.stats.term_components = self.complex.term_graph()?.component_count();
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.stats.elapsed_ms = elapsed_ms;
        Ok(Retraction {
            retracted,
            affected_predicates: affected,
            deleted_inferred,
            elapsed_ms,
        })
    }

    /// Predicate-local rederive: retain every unaffected fact and proof node,
    /// then run only the rules whose head is in the affected set. The proof
    /// structure is compared with `rebuild` by `structural_proof_hash`.
    fn rebuild_local(
        &mut self,
        retracted: usize,
        affected: Vec<String>,
    ) -> Result<Retraction, String> {
        let started = Instant::now();
        let affected_set: BTreeSet<String> = affected.iter().cloned().collect();
        let deleted_inferred = self
            .complex
            .iter()
            .filter(|(atom, support)| {
                affected_set.contains(&atom.pred) && support.tier != Tier::Observed
            })
            .count();

        // Remaining observed seeds.
        let mut complex = Complex::new();
        let mut proofs = ProofGraph::new();
        for fact in &self.seeds {
            let (_, atom) = complex.insert_shared(
                Arc::clone(&fact.atom),
                fact.tier,
                fact.span.clone(),
                fact.interval.clone(),
            );
            proofs.add_fact(atom, fact.span.clone(), fact.interval.clone(), fact.tier);
        }
        let mut remap: BTreeMap<NodeId, NodeId> = BTreeMap::new();
        for fact in &self.seeds {
            if let Some(old) = self.proofs.root(fact.atom.as_ref(), &fact.interval) {
                let new = proofs
                    .root(fact.atom.as_ref(), &fact.interval)
                    .expect("remaining seed has a fresh proof root");
                remap.insert(old, new);
            }
        }

        // Copy every unaffected derived fact and its proof in the old node
        // order. An unaffected head cannot depend on an affected predicate,
        // so all premises must already be remapped.
        for (old_id, node) in self.proofs.nodes.iter().enumerate() {
            if matches!(node.support, Support::Fact(_)) {
                continue;
            }
            if affected_set.contains(&node.atom.pred) {
                continue;
            }
            if let Some(existing) = proofs.root(&node.atom, &node.interval) {
                remap.insert(old_id, existing);
                continue;
            }
            let support = match &node.support {
                Support::Fact(span) => Support::Fact(span.clone()),
                Support::Rule {
                    rule,
                    premises,
                    span,
                } => {
                    let mut mapped = Vec::with_capacity(premises.len());
                    for premise in premises {
                        let Some(new) = remap.get(premise) else {
                            return Err(format!(
                                "unaffected proof node {} has an affected premise {}",
                                node.atom.key(),
                                premise
                            ));
                        };
                        mapped.push(*new);
                    }
                    Support::Rule {
                        rule: *rule,
                        premises: mapped,
                        span: span.clone(),
                    }
                }
            };
            let new_id = proofs.nodes.len();
            proofs.nodes.push(ProofNode {
                atom: Arc::clone(&node.atom),
                support,
                interval: node.interval.clone(),
                tier: node.tier,
            });
            match proofs.roots.entry(Arc::clone(&node.atom)) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(RootEntry::One(node.interval.clone(), new_id));
                }
                std::collections::btree_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().push(node.interval.clone(), new_id);
                }
            }
            remap.insert(old_id, new_id);
            if let Some(old_support) = self.complex.get(&node.atom) {
                for span in &old_support.spans {
                    for interval in &old_support.intervals {
                        complex.insert_shared(
                            Arc::clone(&node.atom),
                            old_support.tier,
                            span.clone(),
                            interval.clone(),
                        );
                    }
                }
            }
        }

        // Local fixpoint over affected heads. The unaffected facts are already
        // present, so this is a naive closure over the smaller rule set.
        let mut propagated_guards = 0usize;
        let mut join_body_literals = 0usize;
        for rule in &self.rules {
            if !affected_set.contains(&rule.head.pred) {
                continue;
            }
            let guards = match self.propagation {
                Propagation::On => ground_guards(rule, &complex, &proofs)?,
                Propagation::Off => Vec::new(),
            };
            propagated_guards += guards.len();
            join_body_literals += rule.body.len() - guards.len();
        }
        let strata = strata(&self.rules)?;
        let max_stratum = strata.values().copied().max().unwrap_or(0);
        let mut join_nodes = 0usize;
        let mut iterations = 0usize;
        for stratum in 0..=max_stratum {
            loop {
                let mut changed = false;
                for (rule_index, rule) in self.rules.iter().enumerate() {
                    if !affected_set.contains(&rule.head.pred)
                        || strata.get(&rule.head.pred).copied().unwrap_or(0) != stratum
                    {
                        continue;
                    }
                    let guards = match self.propagation {
                        Propagation::On => ground_guards(rule, &complex, &proofs)?,
                        Propagation::Off => Vec::new(),
                    };
                    let matches = match_body(
                        &rule.body,
                        &complex,
                        &proofs,
                        None,
                        &guards,
                        &mut join_nodes,
                    )?;
                    for matched in matches {
                        if apply_rule_match(rule, rule_index, &matched, &mut complex, &mut proofs)?
                            .is_some()
                        {
                            changed = true;
                        }
                    }
                }
                iterations += 1;
                if !changed {
                    break;
                }
                if iterations > 10_000 {
                    return Err("local closure did not converge after 10000 iterations".to_string());
                }
            }
        }
        proofs.verify()?;

        self.complex = complex;
        self.proofs = proofs;
        let observed = self.complex.observed_count();
        let inferred = self.complex.inferred_count();
        self.stats.facts = self.complex.len();
        self.stats.observed = observed;
        self.stats.inferred = inferred;
        self.stats.predicted = self.complex.predicted_count();
        self.stats.hypothesized = self.complex.hypothesized_count();
        self.stats.hypothetical = self.complex.hypothetical_count();
        self.stats.observed_atoms = observed;
        self.stats.declared_facts = self.seeds.len();
        self.stats.iterations = iterations;
        self.stats.join_body_literals = join_body_literals;
        self.stats.propagated_guards = propagated_guards;
        self.stats.join_nodes = join_nodes;
        self.stats.term_components = self.complex.term_graph()?.component_count();
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.stats.elapsed_ms = elapsed_ms;
        Ok(Retraction {
            retracted,
            affected_predicates: affected,
            deleted_inferred,
            elapsed_ms,
        })
    }
}

/// A lazily materialized branch over an immutable base.
///
/// A query whose predicate cannot be affected by the delta answers from the
/// base without allocating a branch closure. Any other query, or any hash
/// request, materializes the full branch through [`Knowledge::branch`]. The
/// base is borrowed immutably, so shared pages cannot alias mutable state.
pub struct BranchView<'a> {
    base: &'a Knowledge,
    delta: BranchDelta,
    affected: BTreeSet<String>,
    materialized: OnceLock<Result<Knowledge, String>>,
    shared: OnceLock<Result<Overlay, String>>,
    shareable: bool,
}

impl<'a> BranchView<'a> {
    pub fn new(base: &'a Knowledge, delta: BranchDelta) -> Self {
        let affected = affected_predicates(base, &delta);
        // Removal and absence repair stay on the full snapshot path. A
        // positive assumption over positive rules is a monotone overlay.
        let shareable = delta.retractions().is_empty()
            && delta.assumptions().iter().all(|(atom, _)| !atom.negated)
            && base
                .rules()
                .iter()
                .all(|rule| rule.body.iter().all(|atom| !atom.negated));
        Self {
            base,
            delta,
            affected,
            materialized: OnceLock::new(),
            shared: OnceLock::new(),
            shareable,
        }
    }

    /// Predicates whose facts or derivations the delta can change.
    pub fn affected(&self) -> &BTreeSet<String> {
        &self.affected
    }

    /// True once either a shared overlay or a full snapshot is available.
    pub fn is_materialized(&self) -> bool {
        self.materialized.get().is_some()
            || self.shared.get().is_some_and(|overlay| overlay.is_ok())
    }

    /// True when the branch is a shared delta over the base rather than a copy.
    pub fn is_shared(&self) -> bool {
        self.shared.get().is_some_and(|overlay| overlay.is_ok())
    }

    /// Why a branch could not take the shared path, if it tried.
    pub fn shared_error(&self) -> Option<String> {
        match self
            .shared
            .get_or_init(|| Overlay::build(self.base, &self.delta))
        {
            Ok(_) => None,
            Err(error) => Some(error.clone()),
        }
    }

    fn shared(&self) -> Result<&Overlay, String> {
        match self
            .shared
            .get_or_init(|| Overlay::build(self.base, &self.delta))
        {
            Ok(overlay) => Ok(overlay),
            Err(error) => Err(error.clone()),
        }
    }

    /// Materialize the full branch closure, reusing it on later calls. This is
    /// the snapshot path; shared branches answer without it.
    pub fn materialize(&self) -> Result<&Knowledge, String> {
        match self
            .materialized
            .get_or_init(|| self.base.branch(&self.delta))
        {
            Ok(knowledge) => Ok(knowledge),
            Err(error) => Err(error.clone()),
        }
    }

    pub fn answer(&self, query: &GroundAtom) -> Result<Answer, String> {
        if !self.affected.contains(&query.pred) {
            return Ok(self.base.answer(query));
        }
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.answer_at(self.base, query, usize::MAX));
        }
        Ok(self.materialize()?.answer(query))
    }

    pub fn answer_at(&self, query: &GroundAtom, as_of: usize) -> Result<Answer, String> {
        if !self.affected.contains(&query.pred) {
            return Ok(self.base.answer_at(query, as_of));
        }
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.answer_at(self.base, query, as_of));
        }
        Ok(self.materialize()?.answer_at(query, as_of))
    }

    pub fn query(&self, atom: &Atom) -> Result<Vec<QueryMatch>, String> {
        if !self.affected.contains(&atom.pred) {
            return self.base.query(atom);
        }
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return overlay.query_at(self.base, atom, usize::MAX);
        }
        self.materialize()?.query(atom)
    }

    pub fn state_hash(&self) -> Result<u64, String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.state_hash(self.base));
        }
        Ok(self.materialize()?.state_hash())
    }

    pub fn pointwise_hash(&self) -> Result<u64, String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.pointwise_hash(self.base));
        }
        Ok(self.materialize()?.pointwise_hash())
    }

    pub fn proof_hash(&self) -> Result<u64, String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.proof_hash(self.base));
        }
        Ok(self.materialize()?.proof_hash())
    }

    pub fn fact_count(&self) -> Result<usize, String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.fact_count(self.base));
        }
        Ok(self.materialize()?.complex.len())
    }

    pub fn proof_count(&self) -> Result<usize, String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return Ok(overlay.proof_count(self.base));
        }
        Ok(self.materialize()?.proofs.len())
    }

    pub fn render(&self, root: NodeId) -> String {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return overlay.render(self.base, root);
        }
        if let Some(Ok(knowledge)) = self.materialized.get() {
            return knowledge.proofs.render(root);
        }
        self.base.proofs.render(root)
    }

    pub fn verify_shared(&self) -> Result<(), String> {
        if self.shareable
            && let Ok(overlay) = self.shared()
        {
            return overlay.verify(self.base);
        }
        self.materialize()?.proofs.verify()
    }
}

/// Transitive predicate closure of a branch delta through rule bodies. An
/// unaffected predicate cannot depend on the delta, so the base answer is
/// exact for it.
fn affected_predicates(base: &Knowledge, delta: &BranchDelta) -> BTreeSet<String> {
    let mut affected: BTreeSet<String> = delta
        .assumptions
        .iter()
        .map(|(atom, _)| atom.pred.clone())
        .chain(delta.retractions.iter().map(|atom| atom.pred.clone()))
        .collect();
    loop {
        let before = affected.len();
        for rule in base.rules() {
            if rule.body.iter().any(|atom| affected.contains(&atom.pred)) {
                affected.insert(rule.head.pred.clone());
            }
        }
        if affected.len() == before {
            return affected;
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Match {
    binding: BTreeMap<String, String>,
    premises: Vec<NodeId>,
    interval: Option<Interval>,
    predicted: bool,
    hypothetical: bool,
}

/// Evaluate the program to a fixpoint. The closure is finite because the
/// fragment is function-free; the iteration bound is a guard against a future
/// extension that forgets that.
pub fn evaluate(program: &Program) -> Result<Knowledge, String> {
    evaluate_with(program, Compaction::On)
}

/// Evaluate an owned program. Facts, valids, and assumptions move their
/// predicate/argument strings into the seeds; the parsed Program is consumed
/// instead of remaining as a second copy of the input.
pub fn evaluate_owned(program: Program) -> Result<Knowledge, String> {
    evaluate_owned_with_plan(program, Compaction::On, Propagation::On)
}

/// Evaluate with or without canonical compaction. `Compaction::Off` is the
/// reference path for the closure-hash gate.
pub fn evaluate_with(program: &Program, compaction: Compaction) -> Result<Knowledge, String> {
    evaluate_with_plan(program, compaction, Propagation::On)
}

/// Evaluate with independent compaction and propagation controls.
pub fn evaluate_with_plan(
    program: &Program,
    compaction: Compaction,
    propagation: Propagation,
) -> Result<Knowledge, String> {
    let started = Instant::now();
    let aliases = TermAliases::from_aliases(&program.aliases);
    let canonical_rules: Vec<_> = program
        .rules
        .iter()
        .map(|rule| aliases.canonical_rule(rule))
        .collect();
    let (rules, subsumed_rules): (Vec<CanonicalRule>, usize) = match compaction {
        Compaction::On => {
            let mut rules = canonicalize_rules(&canonical_rules);
            let dropped = subsume_rules(&mut rules);
            (rules, dropped)
        }
        Compaction::Off => (raw_rules(&canonical_rules), 0),
    };
    let raw_rule_count = program.rules.len();
    let raw_body_literals = program.rules.iter().map(|rule| rule.body.len()).sum();
    let mut seeds = Vec::new();

    for fact in &program.facts {
        let atom = ground(&aliases.canonical_atom(&fact.atom), &BTreeMap::new())
            .ok_or_else(|| format!("fact `{}` is not ground", fact.atom.pred))?;
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span: fact.span.clone(),
            interval: Interval::open(fact.span.clone()),
            tier: Tier::Observed,
        });
    }

    for valid in &program.valids {
        let atom = ground(&aliases.canonical_atom(&valid.atom), &BTreeMap::new())
            .ok_or_else(|| format!("valid fact `{}` is not ground", valid.atom.pred))?;
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span: valid.start.clone(),
            interval: Interval::new(valid.start.clone(), valid.end.clone()),
            tier: Tier::Observed,
        });
    }

    for assumed in &program.assumptions {
        let atom = ground(&aliases.canonical_atom(&assumed.atom), &BTreeMap::new())
            .ok_or_else(|| format!("assumed fact `{}` is not ground", assumed.atom.pred))?;
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span: assumed.span.clone(),
            interval: Interval::open(assumed.span.clone()),
            tier: Tier::Hypothesized,
        });
    }

    finish(
        Build {
            seeds,
            rules,
            aliases,
            closed: program
                .closed
                .iter()
                .map(|decl| (decl.name.clone(), decl.arity))
                .collect(),
            subsumed_rules,
            raw_rules: raw_rule_count,
            raw_body_literals,
            propagation,
        },
        started,
    )
}

/// Owned variant of [`evaluate_with`].
pub fn evaluate_owned_with(program: Program, compaction: Compaction) -> Result<Knowledge, String> {
    evaluate_owned_with_plan(program, compaction, Propagation::On)
}

/// Owned variant of [`evaluate_with_plan`].
pub fn evaluate_owned_with_plan(
    program: Program,
    compaction: Compaction,
    propagation: Propagation,
) -> Result<Knowledge, String> {
    let started = Instant::now();
    let Program {
        facts,
        assumptions,
        valids,
        aliases: alias_decls,
        rules: raw_rule_vec,
        closed,
        ..
    } = program;
    let aliases = TermAliases::from_aliases(&alias_decls);
    let canonical_rules: Vec<_> = raw_rule_vec
        .iter()
        .map(|rule| aliases.canonical_rule(rule))
        .collect();
    let (rules, subsumed_rules): (Vec<CanonicalRule>, usize) = match compaction {
        Compaction::On => {
            let mut rules = canonicalize_rules(&canonical_rules);
            let dropped = subsume_rules(&mut rules);
            (rules, dropped)
        }
        Compaction::Off => (raw_rules(&canonical_rules), 0),
    };
    let raw_rule_count = raw_rule_vec.len();
    let raw_body_literals = raw_rule_vec.iter().map(|rule| rule.body.len()).sum();
    let mut seeds = Vec::with_capacity(facts.len() + valids.len() + assumptions.len());

    for fact in facts {
        let atom =
            take_ground(&aliases, fact.atom).ok_or_else(|| "fact is not ground".to_string())?;
        let span = fact.span;
        let interval = Interval::open(span.clone());
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span,
            interval,
            tier: Tier::Observed,
        });
    }

    for valid in valids {
        let atom = take_ground(&aliases, valid.atom)
            .ok_or_else(|| "valid fact is not ground".to_string())?;
        let start = valid.start;
        let interval = Interval::new(start.clone(), valid.end);
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span: start,
            interval,
            tier: Tier::Observed,
        });
    }

    for assumed in assumptions {
        let atom = take_ground(&aliases, assumed.atom)
            .ok_or_else(|| "assumed fact is not ground".to_string())?;
        let span = assumed.span;
        let interval = Interval::open(span.clone());
        seeds.push(SeedFact {
            atom: Arc::new(atom),
            span,
            interval,
            tier: Tier::Hypothesized,
        });
    }

    finish(
        Build {
            seeds,
            rules,
            aliases,
            closed: closed
                .into_iter()
                .map(|decl| (decl.name, decl.arity))
                .collect(),
            subsumed_rules,
            raw_rules: raw_rule_count,
            raw_body_literals,
            propagation,
        },
        started,
    )
}

fn take_ground(aliases: &TermAliases, atom: Atom) -> Option<GroundAtom> {
    if !aliases.is_empty() {
        return ground(&aliases.canonical_atom(&atom), &BTreeMap::new());
    }
    let mut args = Vec::with_capacity(atom.args.len());
    for term in atom.args {
        match term {
            Term::Const(value) => args.push(value),
            Term::Var(_) => return None,
        }
    }
    Some(GroundAtom {
        pred: atom.pred,
        args,
        negated: atom.negated,
    })
}

struct Build {
    seeds: Vec<SeedFact>,
    rules: Vec<CanonicalRule>,
    aliases: TermAliases,
    closed: BTreeSet<(String, usize)>,
    subsumed_rules: usize,
    raw_rules: usize,
    raw_body_literals: usize,
    propagation: Propagation,
}

fn finish(build: Build, started: Instant) -> Result<Knowledge, String> {
    let Build {
        seeds,
        rules,
        aliases,
        closed,
        subsumed_rules,
        raw_rules,
        raw_body_literals,
        propagation,
    } = build;
    let Derivation {
        complex,
        proofs,
        iterations,
        propagated_guards,
        join_body_literals,
        join_nodes,
    } = derive(&seeds, &rules, propagation)?;
    let term_components = complex.term_graph()?.component_count();
    let observed_count = complex.observed_count();
    let inferred = complex.inferred_count();
    let canonical_body_literals = rules.iter().map(|rule| rule.body.len()).sum();
    let merged_terms = aliases.merged_terms();
    let stats = Stats {
        facts: complex.len(),
        observed: observed_count,
        inferred,
        predicted: complex.predicted_count(),
        hypothesized: complex.hypothesized_count(),
        hypothetical: complex.hypothetical_count(),
        rules: rules.len(),
        raw_rules,
        subsumed_rules,
        declared_facts: seeds.len(),
        observed_atoms: observed_count,
        raw_body_literals,
        canonical_body_literals,
        propagated_guards,
        join_body_literals,
        join_nodes,
        alias_edges: aliases.len(),
        merged_terms,
        iterations,
        term_components,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    };
    Ok(Knowledge {
        complex,
        proofs,
        aliases,
        stats,
        seeds,
        rules,
        closed,
        propagation,
    })
}

struct Derivation {
    complex: Complex,
    proofs: ProofGraph,
    iterations: usize,
    propagated_guards: usize,
    join_body_literals: usize,
    join_nodes: usize,
}

/// An observed ground body literal removed from the join. Its support is
/// static, so every interval is a fixed proof premise carried into each match.
#[derive(Debug, Clone)]
struct Guard {
    position: usize,
    intervals: Vec<(Interval, NodeId)>,
}

enum Plan {
    /// Every positive body literal is a guard. Fire once in its stratum.
    Unit(Vec<Guard>),
    /// Join the residual literals, then expand the guards.
    Join(Vec<Guard>),
}

/// Assign the least predicate strata for stratified negation.
///
/// A positive body edge requires `stratum(head) >= stratum(body)`; a negative
/// body edge requires `stratum(head) > stratum(body)`. Relaxing the edges to a
/// fixpoint terminates unless a negative dependency cycle exists. The error
/// names the predicates that still violate their edge after `n` passes.
pub fn strata(rules: &[CanonicalRule]) -> Result<BTreeMap<String, usize>, String> {
    let mut predicates = BTreeSet::new();
    let mut edges = Vec::new();
    for rule in rules {
        predicates.insert(rule.head.pred.clone());
        for atom in &rule.body {
            predicates.insert(atom.pred.clone());
            edges.push((rule.head.pred.clone(), atom.pred.clone(), atom.negated));
        }
    }
    let mut levels: BTreeMap<String, usize> =
        predicates.iter().map(|pred| (pred.clone(), 0)).collect();
    for _ in 0..=predicates.len() {
        let mut changed = false;
        for (head, body, negative) in &edges {
            let candidate = levels[body] + usize::from(*negative);
            if levels[head] < candidate {
                levels.insert(head.clone(), candidate);
                changed = true;
            }
        }
        if !changed {
            return Ok(levels);
        }
    }
    let mut cycle = BTreeSet::new();
    for (head, body, negative) in &edges {
        if levels[head] < levels[body] + usize::from(*negative) {
            cycle.insert(head.clone());
            cycle.insert(body.clone());
        }
    }
    Err(format!(
        "negative dependency cycle among: {}",
        cycle.into_iter().collect::<Vec<_>>().join(", ")
    ))
}

fn derive(
    observed: &[SeedFact],
    rules: &[CanonicalRule],
    propagation: Propagation,
) -> Result<Derivation, String> {
    let strata = strata(rules)?;
    let max_stratum = strata.values().copied().max().unwrap_or(0);
    let mut complex = Complex::new();
    let mut proofs = ProofGraph::new();
    let mut delta: Vec<(GroundAtom, Interval)> = Vec::new();

    for fact in observed {
        let (inserted, atom) = complex.insert_shared(
            Arc::clone(&fact.atom),
            fact.tier,
            fact.span.clone(),
            fact.interval.clone(),
        );
        if inserted {
            delta.push((atom.as_ref().clone(), fact.interval.clone()));
        }
        proofs.add_fact(atom, fact.span.clone(), fact.interval.clone(), fact.tier);
    }

    let mut propagated_guards = 0usize;
    let mut join_body_literals = 0usize;
    let mut join_nodes = 0usize;
    let mut plans = Vec::with_capacity(rules.len());

    for rule in rules {
        let guards = match propagation {
            Propagation::On => ground_guards(rule, &complex, &proofs)?,
            Propagation::Off => Vec::new(),
        };
        let positive = rule.body.iter().filter(|atom| !atom.negated).count();
        let plan = if positive > 0 && guards.len() == positive {
            Plan::Unit(guards)
        } else {
            Plan::Join(guards)
        };
        match &plan {
            Plan::Unit(guards) => propagated_guards += guards.len(),
            Plan::Join(guards) => {
                propagated_guards += guards.len();
                join_body_literals += positive - guards.len();
            }
        }
        plans.push(plan);
    }

    let mut iterations = 0usize;
    for stratum in 0..=max_stratum {
        // The first stratum is driven by the observed seeds; later strata see
        // every lower-stratum fact as new.
        let mut stratum_delta: Vec<(GroundAtom, Interval)> = if stratum == 0 {
            delta.clone()
        } else {
            complex
                .iter()
                .flat_map(|(atom, support)| {
                    support
                        .intervals
                        .iter()
                        .map(|interval| (atom.clone(), interval.clone()))
                })
                .collect()
        };

        // Unit rules are local to their stratum: their negative literals must
        // see the completed lower strata.
        for (rule_index, rule) in rules.iter().enumerate() {
            if strata.get(&rule.head.pred).copied().unwrap_or(0) != stratum {
                continue;
            }
            let Plan::Unit(guards) = &plans[rule_index] else {
                continue;
            };
            join_nodes += 1;
            let matches = expand_guards(vec![Match::default()], guards, &mut join_nodes);
            let matches = apply_negatives(matches, &rule.body, &complex)?;
            for matched in matches {
                if let Some(item) =
                    apply_rule_match(rule, rule_index, &matched, &mut complex, &mut proofs)?
                {
                    stratum_delta.push(item);
                }
            }
        }

        loop {
            let mut next_delta: Vec<(GroundAtom, Interval)> = Vec::new();
            for (rule_index, rule) in rules.iter().enumerate() {
                if strata.get(&rule.head.pred).copied().unwrap_or(0) != stratum {
                    continue;
                }
                let Plan::Join(guards) = &plans[rule_index] else {
                    continue;
                };
                for position in 0..rule.body.len() {
                    if rule.body[position].negated
                        || guards.iter().any(|guard| guard.position == position)
                    {
                        continue;
                    }
                    let matches = match_body(
                        &rule.body,
                        &complex,
                        &proofs,
                        Some((stratum_delta.as_slice(), position)),
                        guards,
                        &mut join_nodes,
                    )?;
                    for matched in matches {
                        if let Some(item) =
                            apply_rule_match(rule, rule_index, &matched, &mut complex, &mut proofs)?
                        {
                            next_delta.push(item);
                        }
                    }
                }
            }
            iterations += 1;
            if next_delta.is_empty() {
                break;
            }
            stratum_delta = next_delta;
            if iterations > 10_000 {
                return Err("closure did not converge after 10000 iterations".to_string());
            }
        }
    }

    proofs.normalize_tiers(&complex);
    proofs.canonicalize_roots();
    proofs.verify()?;
    Ok(Derivation {
        complex,
        proofs,
        iterations,
        propagated_guards,
        join_body_literals,
        join_nodes,
    })
}

/// Lift every body literal that is ground and currently observed. An absent or
/// inferred ground literal stays in the join: it may become true later, and
/// dropping it would make the closure unsound.
fn ground_guards(
    rule: &CanonicalRule,
    complex: &Complex,
    proofs: &ProofGraph,
) -> Result<Vec<Guard>, String> {
    let mut guards = Vec::new();
    for (position, atom) in rule.body.iter().enumerate() {
        if atom.negated || atom.args.iter().any(Term::is_var) {
            continue;
        }
        let guard_atom = ground(atom, &BTreeMap::new())
            .ok_or_else(|| format!("guard `{}` is not ground", atom.pred))?;
        let Some(support) = complex.get(&guard_atom) else {
            continue;
        };
        if support.tier != Tier::Observed {
            continue;
        }
        let intervals: Vec<(Interval, NodeId)> = support
            .intervals
            .iter()
            .filter_map(|interval| {
                proofs
                    .root(&guard_atom, interval)
                    .map(|node| (interval.clone(), node))
            })
            .collect();
        if intervals.is_empty() {
            continue;
        }
        guards.push(Guard {
            position,
            intervals,
        });
    }
    Ok(guards)
}

fn apply_rule_match(
    rule: &CanonicalRule,
    rule_index: usize,
    matched: &Match,
    complex: &mut Complex,
    proofs: &mut ProofGraph,
) -> Result<Option<(GroundAtom, Interval)>, String> {
    let head = ground(&rule.head, &matched.binding)
        .ok_or_else(|| format!("rule #{rule_index} head is not ground"))?;
    let Some(interval) = matched.interval.clone() else {
        return Ok(None);
    };
    let tier = if matched.hypothetical {
        Tier::Hypothetical
    } else if matched.predicted {
        Tier::Predicted
    } else {
        Tier::Inferred
    };
    let Some(display_span) = rule.spans.first().cloned() else {
        return Ok(None);
    };
    let mut inserted = false;
    let mut head_atom = None;
    for rule_span in &rule.spans {
        let (changed, atom) = complex.insert_shared(
            Arc::new(head.clone()),
            tier,
            rule_span.clone(),
            interval.clone(),
        );
        if changed {
            inserted = true;
        }
        if head_atom.is_none() {
            head_atom = Some(atom);
        }
    }
    let Some(atom) = head_atom else {
        return Ok(None);
    };
    proofs.add_rule(
        atom,
        rule_index,
        matched.premises.clone(),
        display_span,
        interval.clone(),
        tier,
    );
    Ok(if inserted {
        Some((head, interval))
    } else {
        None
    })
}

fn expand_guards(mut matches: Vec<Match>, guards: &[Guard], nodes: &mut usize) -> Vec<Match> {
    for guard in guards {
        if let [(interval, node)] = guard.intervals.as_slice() {
            // The common case: one support interval. Narrow the existing
            // binding in place; no new join node is materialized.
            matches.retain_mut(|state| {
                let merged = match &state.interval {
                    None => Some(interval.clone()),
                    Some(existing) => existing.intersect(interval),
                };
                let Some(merged) = merged else {
                    return false;
                };
                state.interval = Some(merged);
                state.premises.push(*node);
                true
            });
            continue;
        }
        let mut next = Vec::with_capacity(matches.len());
        for state in &matches {
            for (interval, node) in &guard.intervals {
                let merged = match &state.interval {
                    None => Some(interval.clone()),
                    Some(existing) => existing.intersect(interval),
                };
                let Some(merged) = merged else {
                    continue;
                };
                let mut premises = state.premises.clone();
                premises.push(*node);
                next.push(Match {
                    binding: state.binding.clone(),
                    premises,
                    interval: Some(merged),
                    predicted: state.predicted,
                    hypothetical: state.hypothetical,
                });
                *nodes += 1;
            }
        }
        matches = next;
    }
    matches
}

fn candidates_for<'a>(
    complex: &'a Complex,
    atom: &Atom,
    binding: &BTreeMap<String, String>,
) -> &'a [Arc<GroundAtom>] {
    let mut best: Option<&'a [Arc<GroundAtom>]> = None;
    for (index, term) in atom.args.iter().enumerate() {
        let value = match term {
            Term::Const(value) => Some(value.as_str()),
            Term::Var(name) => binding.get(name).map(String::as_str),
        };
        let Some(value) = value else {
            continue;
        };
        let bucket = complex.candidates_arg(&atom.pred, atom.args.len(), index, value);
        if bucket.is_empty() {
            return bucket;
        }
        if best.is_none_or(|current| bucket.len() < current.len()) {
            best = Some(bucket);
        }
    }
    best.unwrap_or_else(|| complex.candidates(&atom.pred, atom.args.len()))
}

fn match_body(
    body: &[Atom],
    complex: &Complex,
    proofs: &ProofGraph,
    delta: Option<(&[(GroundAtom, Interval)], usize)>,
    guards: &[Guard],
    nodes: &mut usize,
) -> Result<Vec<Match>, String> {
    *nodes += 1;
    let mut matches = vec![Match::default()];
    // The delta atom drives the join: put it first so the other atoms are
    // bound-variable index lookups instead of a delta x predicate cross-product.
    // Guarded literals are static and never drive a delta.
    let guard_positions: BTreeSet<usize> = guards.iter().map(|guard| guard.position).collect();
    let mut order: Vec<usize> = (0..body.len())
        .filter(|position| !body[*position].negated)
        .filter(|position| !guard_positions.contains(position))
        .collect();
    if let Some((_, delta_position)) = delta {
        if body[delta_position].negated || guard_positions.contains(&delta_position) {
            return Ok(Vec::new());
        }
        order.retain(|&position| position != delta_position);
        order.insert(0, delta_position);
    }

    for position in order {
        let atom = &body[position];
        let delta_here = match delta {
            Some((delta_facts, delta_position)) if delta_position == position => Some(delta_facts),
            _ => None,
        };
        let mut next = Vec::new();
        for current in &matches {
            if let Some(delta_facts) = delta_here {
                for (fact, interval) in delta_facts {
                    if fact.negated || fact.pred != atom.pred || fact.args.len() != atom.args.len()
                    {
                        continue;
                    }
                    let Some(binding) = unify(atom, fact, &current.binding) else {
                        continue;
                    };
                    let node = proofs.root(fact, interval).ok_or_else(|| {
                        format!("no proof root for `{}` at {interval}", fact.key())
                    })?;
                    let premise_tier = complex
                        .get(fact)
                        .map(|support| support.tier)
                        .unwrap_or(Tier::Hypothetical);
                    if let Some(matched) =
                        extend_match(current, binding, interval, node, premise_tier)
                    {
                        next.push(matched);
                        *nodes += 1;
                    }
                }
            } else {
                for fact in candidates_for(complex, atom, &current.binding) {
                    if fact.negated {
                        continue;
                    }
                    let Some(binding) = unify(atom, fact, &current.binding) else {
                        continue;
                    };
                    let support = complex.get(fact).expect("indexed fact exists");
                    let premise_tier = support.tier;
                    for interval in &support.intervals {
                        let node = proofs.root(fact, interval).ok_or_else(|| {
                            format!("no proof root for `{}` at {interval}", fact.key())
                        })?;
                        if let Some(matched) =
                            extend_match(current, binding.clone(), interval, node, premise_tier)
                        {
                            next.push(matched);
                            *nodes += 1;
                        }
                    }
                }
            }
        }
        matches = next;
        if matches.is_empty() {
            break;
        }
    }
    let matches = expand_guards(matches, guards, nodes);
    apply_negatives(matches, body, complex)
}

/// Stratified negation-as-failure. A negative literal holds only when its
/// positive atom has no support in the lower-stratum complex. The absence is
/// global to the complex, not a per-interval complement; the derived interval
/// is the positive premises' intersection.
fn apply_negatives(
    matches: Vec<Match>,
    body: &[Atom],
    complex: &Complex,
) -> Result<Vec<Match>, String> {
    let negatives: Vec<&Atom> = body.iter().filter(|atom| atom.negated).collect();
    if negatives.is_empty() {
        return Ok(matches);
    }
    let mut out = Vec::with_capacity(matches.len());
    for matched in matches {
        let mut keep = true;
        for atom in negatives.iter().copied() {
            let grounded = ground(atom, &matched.binding)
                .ok_or_else(|| format!("negative literal `{}` is not ground", atom.pred))?;
            let positive = grounded.negated();
            if complex.get(&positive).is_some() {
                keep = false;
                break;
            }
        }
        if keep {
            out.push(matched);
        }
    }
    Ok(out)
}

fn extend_match(
    current: &Match,
    binding: BTreeMap<String, String>,
    interval: &Interval,
    node: NodeId,
    premise_tier: Tier,
) -> Option<Match> {
    let candidate = match &current.interval {
        None => interval.clone(),
        Some(existing) => existing.intersect(interval)?,
    };
    let mut premises = current.premises.clone();
    premises.push(node);
    Some(Match {
        binding,
        premises,
        interval: Some(candidate),
        predicted: current.predicted || premise_tier == Tier::Predicted,
        hypothetical: current.hypothetical || premise_tier.is_hypothesis(),
    })
}

pub(crate) fn unify(
    pattern: &Atom,
    fact: &GroundAtom,
    binding: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    if pattern.pred != fact.pred
        || pattern.args.len() != fact.args.len()
        || pattern.negated != fact.negated
    {
        return None;
    }
    let mut out = binding.clone();
    for (term, value) in pattern.args.iter().zip(&fact.args) {
        match term {
            Term::Const(name) => {
                if name != value {
                    return None;
                }
            }
            Term::Var(name) => match out.get(name) {
                Some(existing) if existing != value => return None,
                Some(_) => {}
                None => {
                    out.insert(name.clone(), value.clone());
                }
            },
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_program;

    const PROGRAM: &str = r#"
        sort agent.
        sort artifact.
        sort document.
        pred possess(agent, artifact).
        pred unsigned(document).
        pred sign(agent, document).

        fact @src("ch2:p03") possess(bob, seal).
        fact @src("ch1:p14") unsigned(treaty).
        rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).
    "#;

    #[test]
    fn derives_the_expected_head() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "sign",
            vec!["bob".to_string(), "treaty".to_string()],
        );
        match knowledge.answer(&query) {
            Answer::Proven { tier, root } => {
                assert_eq!(tier, Tier::Inferred);
                let text = knowledge.proofs.render(root);
                assert!(text.contains("possess(bob,seal)"));
                assert!(text.contains("unsigned(treaty)"));
            }
            other => panic!("expected a proof, got {other:?}"),
        }
    }

    #[test]
    fn unknown_when_the_body_is_missing() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "sign",
            vec!["alice".to_string(), "treaty".to_string()],
        );
        assert!(matches!(knowledge.answer(&query), Answer::Unknown { .. }));
    }

    #[test]
    fn contradiction_needs_both_orientations() {
        let input = r#"
            pred p(agent).
            fact @src("a") p(bob).
            fact @src("b") !p(bob).
        "#;
        let program = parse_program(input).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new("p", vec!["bob".to_string()]);
        assert!(matches!(
            knowledge.answer(&query),
            Answer::Contradiction { .. }
        ));
    }

    #[test]
    fn observed_facts_keep_their_tier() {
        let program = parse_program(PROGRAM).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let query = crate::canonical::GroundAtom::new(
            "possess",
            vec!["bob".to_string(), "seal".to_string()],
        );
        match knowledge.answer(&query) {
            Answer::Proven { tier, .. } => assert_eq!(tier, Tier::Observed),
            other => panic!("expected observed, got {other:?}"),
        }
    }

    #[test]
    fn evaluation_is_deterministic() {
        let program = parse_program(PROGRAM).unwrap();
        let first = evaluate(&program).unwrap();
        let second = evaluate(&program).unwrap();
        assert_eq!(first.state_hash(), second.state_hash());
        assert_eq!(first.proof_hash(), second.proof_hash());
    }

    #[test]
    fn a_negative_query_does_not_prove_the_positive() {
        let input = r#"
            pred p(agent).
            fact @src("a") p(bob).
        "#;
        let program = parse_program(input).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let positive = crate::canonical::GroundAtom::new("p", vec!["bob".to_string()]);
        assert!(matches!(
            knowledge.answer(&positive.negated()),
            Answer::Unknown { .. }
        ));
    }

    #[test]
    fn state_change_is_an_interval_boundary() {
        let input = r#"
            sort agent.
            sort artifact.
            sort document.
            pred possess(agent, artifact).
            pred unsigned(document).
            pred signed(document).
            pred sign(agent, document).

            fact @src("ch2:p03") possess(bob, seal).
            valid unsigned(treaty) @src("ch1:p14") .. @src("ch4:p21").
            fact @src("ch4:p21") signed(treaty).
            rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).
        "#;
        let program = parse_program(input).unwrap();
        let knowledge = evaluate(&program).unwrap();
        let unsigned = crate::canonical::GroundAtom::new("unsigned", vec!["treaty".to_string()]);
        let signed = crate::canonical::GroundAtom::new("signed", vec!["treaty".to_string()]);
        let sign = crate::canonical::GroundAtom::new(
            "sign",
            vec!["bob".to_string(), "treaty".to_string()],
        );
        let start = program.span_order("ch1:p14").unwrap();
        let boundary = program.span_order("ch4:p21").unwrap();

        assert!(matches!(
            knowledge.answer_at(&unsigned, start),
            Answer::Proven {
                tier: Tier::Observed,
                ..
            }
        ));
        assert!(matches!(
            knowledge.answer_at(&signed, start),
            Answer::Unknown { .. }
        ));
        assert!(matches!(
            knowledge.answer_at(&unsigned, boundary),
            Answer::Unknown { .. }
        ));
        assert!(matches!(
            knowledge.answer_at(&signed, boundary),
            Answer::Proven {
                tier: Tier::Observed,
                ..
            }
        ));
        assert!(matches!(
            knowledge.answer_at(&sign, start),
            Answer::Proven {
                tier: Tier::Inferred,
                ..
            }
        ));
        assert!(matches!(
            knowledge.answer_at(&sign, boundary),
            Answer::Unknown { .. }
        ));

        let interval = knowledge.complex.interval_at(&sign, start).unwrap();
        assert_eq!(interval.start_order(), start);
        assert_eq!(interval.end_order(), boundary);
    }

    fn test_atom(pred: &str, arg: &str) -> GroundAtom {
        GroundAtom::new(pred, vec![arg.to_string()])
    }

    #[test]
    fn local_retraction_matches_a_full_rebuild() {
        let input = r#"
            sort agent.
            pred p(agent).
            pred q(agent).
            pred h(agent).
            fact @src("a") p(bob).
            fact @src("b") q(bob).
            rule @src("r-p") h(?x) :- p(?x).
            rule @src("r-q") h(?x) :- q(?x).
        "#;
        let query = test_atom("p", "bob");
        let mut local = evaluate(&parse_program(input).unwrap()).unwrap();
        let local_retraction = local.retract_atom(&query).unwrap();
        let mut full = evaluate(&parse_program(input).unwrap()).unwrap();
        let full_retraction = full.retract_atom_mode(&query, RebuildMode::Full).unwrap();

        assert_eq!(local.state_hash(), full.state_hash());
        assert_eq!(local.pointwise_hash(), full.pointwise_hash());
        assert_eq!(local.proof_hash(), full.proof_hash());
        assert_eq!(local.proof_hash(), full.proof_hash());
        assert_eq!(local_retraction.retracted, full_retraction.retracted);
        assert_eq!(
            local_retraction.deleted_inferred,
            full_retraction.deleted_inferred
        );
    }

    #[test]
    fn local_retraction_matches_the_proof_structure_when_rules_interleave() {
        let input = r#"
            sort agent.
            pred p(agent).
            pred q(agent).
            pred r(agent).
            pred s(agent).
            fact @src("a") p(bob).
            fact @src("b") q(bob).
            rule @src("r0") r(?x) :- p(?x).
            rule @src("r1") r(?x) :- q(?x).
            rule @src("r2") s(?x) :- q(?x).
        "#;
        let query = test_atom("p", "bob");
        let mut local = evaluate(&parse_program(input).unwrap()).unwrap();
        local.retract_atom(&query).unwrap();
        let mut full = evaluate(&parse_program(input).unwrap()).unwrap();
        full.retract_atom_mode(&query, RebuildMode::Full).unwrap();

        assert_eq!(local.state_hash(), full.state_hash());
        assert_eq!(local.pointwise_hash(), full.pointwise_hash());
        assert_eq!(local.proof_hash(), full.proof_hash());
        assert!(
            local.stats.join_nodes < full.stats.join_nodes,
            "local join nodes {} should be below full {}",
            local.stats.join_nodes,
            full.stats.join_nodes
        );
        assert!(matches!(
            local.answer(&test_atom("r", "bob")),
            Answer::Proven { .. }
        ));
        assert!(matches!(
            local.answer(&test_atom("s", "bob")),
            Answer::Proven { .. }
        ));
    }

    #[test]
    fn local_retraction_closes_the_affected_set_over_rule_bodies() {
        let input = r#"
            sort agent.
            pred p(agent).
            pred q(agent).
            pred u(agent).
            fact @src("a") p(alice).
            fact @src("b") q(bob).
            rule @src("rp") p(?x) :- q(?x).
            rule @src("ru") u(?x) :- p(?x).
        "#;
        let query = test_atom("p", "alice");
        let mut local = evaluate(&parse_program(input).unwrap()).unwrap();
        let retraction = local.retract_atom(&query).unwrap();
        let mut full = evaluate(&parse_program(input).unwrap()).unwrap();
        full.retract_atom_mode(&query, RebuildMode::Full).unwrap();

        assert!(retraction.affected_predicates.contains(&"u".to_string()));
        assert_eq!(local.state_hash(), full.state_hash());
        assert_eq!(local.pointwise_hash(), full.pointwise_hash());
        assert_eq!(local.proof_hash(), full.proof_hash());
        assert!(matches!(
            local.answer(&test_atom("p", "bob")),
            Answer::Proven { .. }
        ));
        assert!(matches!(
            local.answer(&test_atom("u", "bob")),
            Answer::Proven { .. }
        ));
    }
}
