//! The reasoner: a naive fixpoint closure over the fragment, with a proof DAG
//! and a three-way answer.
//!
//! This is the R1 scaffold, not the R1 gate. The matcher is a straightforward
//! join over the current fact set; semi-naive evaluation and tabling replace it
//! without changing the public `evaluate`/`answer` contract.

use crate::aliases::TermAliases;
use crate::canonical::{GroundAtom, ground};
use crate::compaction::{CanonicalRule, canonicalize_rules, raw_rules, subsume_rules};
use crate::complex::{Complex, Tier};
use crate::proof::{NodeId, ProofGraph, Support};
use crate::syntax::{Atom, Interval, Program, Span, Term};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Stats {
    pub facts: usize,
    pub observed: usize,
    pub inferred: usize,
    pub predicted: usize,
    /// Canonical rules used by the closure (raw count in `raw_rules`).
    pub rules: usize,
    pub raw_rules: usize,
    pub subsumed_rules: usize,
    pub declared_facts: usize,
    pub observed_atoms: usize,
    pub raw_body_literals: usize,
    pub canonical_body_literals: usize,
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

#[derive(Debug, Clone)]
pub struct Knowledge {
    pub complex: Complex,
    pub proofs: ProofGraph,
    pub aliases: TermAliases,
    pub stats: Stats,
    seeds: Vec<SeedFact>,
    rules: Vec<CanonicalRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeedFact {
    pub(crate) atom: Arc<GroundAtom>,
    pub(crate) span: Span,
    pub(crate) interval: Interval,
    pub(crate) tier: Tier,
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

    /// Rebuild a knowledge snapshot from serialized parts. Used by `.rheom`;
    /// the caller has already verified structure and hashes.
    pub(crate) fn from_snapshot(
        complex: Complex,
        proofs: ProofGraph,
        aliases: TermAliases,
        stats: Stats,
        seeds: Vec<SeedFact>,
        rules: Vec<CanonicalRule>,
    ) -> Self {
        Self {
            complex,
            proofs,
            aliases,
            stats,
            seeds,
            rules,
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
    /// enter as `Predicted` seeds and derived facts inherit `Predicted` when any
    /// premise is predicted. Observed facts never downgrade.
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
                tier: Tier::Predicted,
            });
        }
        let (complex, proofs, iterations) = derive(&seeds, &self.rules)?;
        let observed = complex.observed_count();
        let inferred = complex.inferred_count();
        let predicted = complex.predicted_count();
        let mut stats = self.stats.clone();
        stats.facts = complex.len();
        stats.observed = observed;
        stats.inferred = inferred;
        stats.predicted = predicted;
        stats.observed_atoms = observed;
        stats.declared_facts = seeds.len();
        stats.iterations = iterations;
        stats.term_components = complex.term_graph()?.component_count();
        stats.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        Ok(Knowledge {
            complex,
            proofs,
            aliases: self.aliases.clone(),
            stats,
            seeds,
            rules: self.rules.clone(),
        })
    }

    /// Retract every observed support for `atom`, over-delete the affected
    /// predicate slice, and rederive from the remaining observed facts.
    pub fn retract_atom(&mut self, atom: &GroundAtom) -> Result<Retraction, String> {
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
        self.rebuild(retracted, affected)
    }

    /// Retract every observed fact/valid that cites `source`.
    pub fn retract_span(&mut self, source: &str) -> Result<Retraction, String> {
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
        self.rebuild(retracted, affected)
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
        predicates.into_iter().collect()
    }

    fn rebuild(&mut self, retracted: usize, affected: Vec<String>) -> Result<Retraction, String> {
        let started = Instant::now();
        let affected_set: BTreeSet<String> = affected.iter().cloned().collect();
        let deleted_inferred = self.complex.remove_inferred_predicates(&affected_set);
        let (complex, proofs, iterations) = derive(&self.seeds, &self.rules)?;
        self.complex = complex;
        self.proofs = proofs;
        let observed = self.complex.observed_count();
        let inferred = self.complex.inferred_count();
        self.stats.facts = self.complex.len();
        self.stats.observed = observed;
        self.stats.inferred = inferred;
        self.stats.predicted = self.complex.predicted_count();
        self.stats.observed_atoms = observed;
        self.stats.declared_facts = self.seeds.len();
        self.stats.iterations = iterations;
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

#[derive(Debug, Clone)]
struct Match {
    binding: BTreeMap<String, String>,
    premises: Vec<NodeId>,
    interval: Option<Interval>,
    predicted: bool,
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
    evaluate_owned_with(program, Compaction::On)
}

/// Evaluate with or without canonical compaction. `Compaction::Off` is the
/// reference path for the closure-hash gate.
pub fn evaluate_with(program: &Program, compaction: Compaction) -> Result<Knowledge, String> {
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
            tier: Tier::Predicted,
        });
    }

    finish(
        seeds,
        rules,
        aliases,
        subsumed_rules,
        raw_rule_count,
        raw_body_literals,
        started,
    )
}

/// Owned variant of [`evaluate_with`].
pub fn evaluate_owned_with(program: Program, compaction: Compaction) -> Result<Knowledge, String> {
    let started = Instant::now();
    let Program {
        facts,
        assumptions,
        valids,
        aliases: alias_decls,
        rules: raw_rule_vec,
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
            tier: Tier::Predicted,
        });
    }

    finish(
        seeds,
        rules,
        aliases,
        subsumed_rules,
        raw_rule_count,
        raw_body_literals,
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

fn finish(
    seeds: Vec<SeedFact>,
    rules: Vec<CanonicalRule>,
    aliases: TermAliases,
    subsumed_rules: usize,
    raw_rules: usize,
    raw_body_literals: usize,
    started: Instant,
) -> Result<Knowledge, String> {
    let (complex, proofs, iterations) = derive(&seeds, &rules)?;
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
        rules: rules.len(),
        raw_rules,
        subsumed_rules,
        declared_facts: seeds.len(),
        observed_atoms: observed_count,
        raw_body_literals,
        canonical_body_literals,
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
    })
}

fn derive(
    observed: &[SeedFact],
    rules: &[CanonicalRule],
) -> Result<(Complex, ProofGraph, usize), String> {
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

    let mut iterations = 0usize;
    loop {
        let mut next_delta: Vec<(GroundAtom, Interval)> = Vec::new();
        for (rule_index, rule) in rules.iter().enumerate() {
            let Some(display_span) = rule.spans.first().cloned() else {
                continue;
            };
            for position in 0..rule.body.len() {
                let matches = match_body(
                    &rule.body,
                    &complex,
                    &proofs,
                    Some((delta.as_slice(), position)),
                )?;
                for matched in matches {
                    let head = ground(&rule.head, &matched.binding)
                        .ok_or_else(|| format!("rule #{} head is not ground", rule_index))?;
                    let Some(interval) = matched.interval else {
                        continue;
                    };
                    let tier = if matched.predicted {
                        Tier::Predicted
                    } else {
                        Tier::Inferred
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
                    if inserted {
                        next_delta.push((head, interval.clone()));
                    }
                    if let Some(atom) = head_atom {
                        proofs.add_rule(
                            atom,
                            rule_index,
                            matched.premises,
                            display_span.clone(),
                            interval,
                            tier,
                        );
                    }
                }
            }
        }
        iterations += 1;
        if next_delta.is_empty() {
            break;
        }
        delta = next_delta;
        if iterations > 10_000 {
            return Err("closure did not converge after 10000 iterations".to_string());
        }
    }

    proofs.verify()?;
    Ok((complex, proofs, iterations))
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
) -> Result<Vec<Match>, String> {
    let mut matches = vec![Match {
        binding: BTreeMap::new(),
        premises: Vec::new(),
        interval: None,
        predicted: false,
    }];
    // The delta atom drives the join: put it first so the other atoms are
    // bound-variable index lookups instead of a delta x predicate cross-product.
    let mut order: Vec<usize> = (0..body.len()).collect();
    if let Some((_, delta_position)) = delta {
        order.retain(|&position| position != delta_position);
        order.insert(0, delta_position);
    }

    for position in order {
        let atom = &body[position];
        if atom.negated {
            return Err("negated body literals are not implemented in v0.1".to_string());
        }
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
                    let predicted = complex
                        .get(fact)
                        .is_some_and(|support| support.tier == Tier::Predicted);
                    if let Some(matched) = extend_match(current, binding, interval, node, predicted)
                    {
                        next.push(matched);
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
                    let predicted = support.tier == Tier::Predicted;
                    for interval in &support.intervals {
                        let node = proofs.root(fact, interval).ok_or_else(|| {
                            format!("no proof root for `{}` at {interval}", fact.key())
                        })?;
                        if let Some(matched) =
                            extend_match(current, binding.clone(), interval, node, predicted)
                        {
                            next.push(matched);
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
    Ok(matches)
}

fn extend_match(
    current: &Match,
    binding: BTreeMap<String, String>,
    interval: &Interval,
    node: NodeId,
    premise_predicted: bool,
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
        predicted: current.predicted || premise_predicted,
    })
}

fn unify(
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
}
