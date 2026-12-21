//! Deterministic `.rheom` certificate snapshots.
//!
//! A snapshot carries the discourse spans, aliases, seeds, canonical rules,
//! closed facts, proof DAG, roots, tiers, and intervals. It is not a source
//! dump: [`verify`] checks every rule step, support, root, interval, and hash
//! without re-running the closure.
//!
//! The format is line-oriented and dependency-free. Fields are whitespace
//! separated; span sources are quoted and escaped. Object-like maps are written
//! in canonical order, so `write(read(write(k))) == write(k)`.

use crate::aliases::TermAliases;
use crate::canonical::{GroundAtom, constant_key, ground};
use crate::compaction::{CanonicalRule, atom_key};
use crate::complex::{Complex, FactSupport, Tier};
use crate::proof::{NodeId, ProofGraph, ProofNode, RootEntry, Support};
use crate::reason::{Knowledge, SeedFact, Stats};
use crate::syntax::{Alias, Atom, Interval, Span, Term, parse_atom};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

/// The `.rheom` format marker.
pub const FORMAT: &str = "rheom 3";

/// A parsed snapshot plus the hashes declared in its header.
#[derive(Debug, Clone)]
pub struct Rheom {
    pub knowledge: Knowledge,
    pub state_hash: u64,
    pub pointwise_hash: u64,
    pub proof_hash: u64,
}

impl Rheom {
    /// Verify the certificate body, then the declared hashes.
    pub fn verify(&self) -> Result<(), String> {
        verify_certificate(&self.knowledge)?;
        check_hash("state", self.state_hash, self.knowledge.state_hash())?;
        check_hash(
            "pointwise",
            self.pointwise_hash,
            self.knowledge.pointwise_hash(),
        )?;
        check_hash("proof", self.proof_hash, self.knowledge.proof_hash())?;
        Ok(())
    }
}

fn check_hash(label: &str, declared: u64, actual: u64) -> Result<(), String> {
    if declared == actual {
        Ok(())
    } else {
        Err(format!(
            "{label} hash mismatch: declared {declared:016x}, computed {actual:016x}"
        ))
    }
}

/// Serialize a knowledge snapshot to the deterministic `.rheom` format.
pub fn write_rheom(knowledge: &Knowledge) -> Result<String, String> {
    let spans = collect_spans(knowledge)?;
    let mut out = String::new();
    let _ = writeln!(out, "{FORMAT}");
    let _ = writeln!(out, "state_hash {:016x}", knowledge.state_hash());
    let _ = writeln!(out, "pointwise_hash {:016x}", knowledge.pointwise_hash());
    let _ = writeln!(out, "proof_hash {:016x}", knowledge.proof_hash());

    let _ = writeln!(out, "spans {}", spans.by_order.len());
    for (order, source) in &spans.by_order {
        let _ = writeln!(out, "s {order} {}", quote(source));
    }

    let mut aliases = knowledge.aliases.edges().to_vec();
    aliases.sort_by_key(|alias| (alias.left.clone(), alias.right.clone(), alias.span.order));
    let _ = writeln!(out, "aliases {}", aliases.len());
    for alias in &aliases {
        let _ = writeln!(
            out,
            "alias {} {} {}",
            constant_key(&alias.left),
            constant_key(&alias.right),
            spans.order(&alias.span)?
        );
    }

    let _ = writeln!(out, "closures {}", knowledge.closed().len());
    for (name, arity) in knowledge.closed() {
        let _ = writeln!(out, "closed {name}/{arity}");
    }

    let mut seeds = knowledge.seeds().to_vec();
    seeds.sort_by_key(|seed| {
        (
            seed.atom.key(),
            seed.span.order,
            seed.interval.start_order(),
            seed.interval.end_order(),
            seed.tier as u8,
        )
    });
    let _ = writeln!(out, "seeds {}", seeds.len());
    for seed in &seeds {
        let _ = writeln!(
            out,
            "seed {} {} {} {} {}",
            seed.tier.label(),
            spans.order(&seed.span)?,
            seed.interval.start_order(),
            format_end(&seed.interval),
            seed.atom.key()
        );
    }

    let _ = writeln!(out, "rules {}", knowledge.canonical_rules().len());
    for rule in knowledge.canonical_rules() {
        if rule.spans.is_empty() {
            return Err(format!(
                "rule `{}` has no span; refusing to serialize",
                atom_key(&rule.head)
            ));
        }
        let span_orders = rule
            .spans
            .iter()
            .map(|span| spans.order(span))
            .collect::<Result<Vec<_>, _>>()?;
        let span_field = span_orders
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let _ = write!(
            out,
            "rule {} {} {}",
            rule.raw_body_literals,
            span_field,
            atom_key(&rule.head)
        );
        for atom in &rule.body {
            let _ = write!(out, " {}", atom_key(atom));
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "facts {}", knowledge.complex.len());
    for (atom, support) in knowledge.complex.iter() {
        let mut span_orders = support
            .spans
            .iter()
            .map(|span| spans.order(span))
            .collect::<Result<Vec<_>, _>>()?;
        span_orders.sort_unstable();
        span_orders.dedup();
        if span_orders.is_empty() || support.intervals.is_empty() {
            return Err(format!(
                "fact `{}` has an empty support; refusing to serialize",
                atom.key()
            ));
        }
        let span_field = span_orders
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let mut intervals = support
            .intervals
            .iter()
            .map(|interval| format_interval(interval, &spans))
            .collect::<Result<Vec<_>, _>>()?;
        intervals.sort();
        intervals.dedup();
        let _ = write!(
            out,
            "fact {} {} {}",
            support.tier.label(),
            atom.key(),
            span_field
        );
        for interval in intervals {
            let _ = write!(out, " {interval}");
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "nodes {}", knowledge.proofs.nodes.len());
    for node in &knowledge.proofs.nodes {
        match &node.support {
            Support::Fact(span) => {
                let _ = writeln!(
                    out,
                    "node {} {} F {} {}",
                    node.tier.label(),
                    node.atom.key(),
                    spans.order(span)?,
                    format_interval(&node.interval, &spans)?
                );
            }
            Support::Rule {
                rule,
                premises,
                span,
            } => {
                let premise_field = premises
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                let _ = writeln!(
                    out,
                    "node {} {} R {} {} {} {}",
                    node.tier.label(),
                    node.atom.key(),
                    rule,
                    premise_field,
                    spans.order(span)?,
                    format_interval(&node.interval, &spans)?
                );
            }
        }
    }

    let root_count: usize = knowledge.proofs.roots.values().map(RootEntry::len).sum();
    let _ = writeln!(out, "roots {root_count}");
    for (atom, entry) in &knowledge.proofs.roots {
        let mut sorted = entry.pairs();
        sorted.sort_by_key(|(interval, _)| *interval);
        for (interval, id) in sorted {
            let _ = writeln!(
                out,
                "root {} {} {}",
                atom.key(),
                format_interval(interval, &spans)?,
                id
            );
        }
    }
    let _ = writeln!(out, "end");
    Ok(out)
}

/// Parse a `.rheom` snapshot. Structure is checked here; semantic verification
/// is [`Rheom::verify`].
pub fn parse_rheom(input: &str) -> Result<Rheom, String> {
    let mut lines = input
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with('#')
        })
        .map(|(index, line)| (index + 1, line.trim()));

    let (line_no, header) = lines.next().ok_or("empty .rheom file")?;
    if header != FORMAT {
        return Err(format!("line {line_no}: expected `{FORMAT}`"));
    }

    let mut state_hash = None;
    let mut pointwise_hash = None;
    let mut proof_hash = None;
    let mut spans: BTreeMap<usize, String> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut aliases: Vec<Alias> = Vec::new();
    let mut closed: BTreeSet<(String, usize)> = BTreeSet::new();
    let mut seeds: Vec<SeedFact> = Vec::new();
    let mut rules: Vec<CanonicalRule> = Vec::new();
    let mut facts: Vec<(GroundAtom, FactSupport)> = Vec::new();
    let mut nodes: Vec<ProofNode> = Vec::new();
    let mut roots: Vec<((GroundAtom, Interval), NodeId)> = Vec::new();
    let mut ended = false;

    for (line_no, line) in lines.by_ref() {
        let (keyword, rest) = split_keyword(line);
        match keyword {
            "state_hash" => {
                if state_hash.replace(parse_hash(rest, line_no)?).is_some() {
                    return Err(format!("line {line_no}: duplicate state_hash"));
                }
            }
            "pointwise_hash" => {
                if pointwise_hash.replace(parse_hash(rest, line_no)?).is_some() {
                    return Err(format!("line {line_no}: duplicate pointwise_hash"));
                }
            }
            "proof_hash" => {
                if proof_hash.replace(parse_hash(rest, line_no)?).is_some() {
                    return Err(format!("line {line_no}: duplicate proof_hash"));
                }
            }
            "spans" => set_count(&mut counts, "spans", rest, line_no)?,
            "s" => {
                let (order, source) = split_keyword(rest);
                let order = parse_order(order, line_no)?;
                let source = unquote(source).map_err(|e| format!("line {line_no}: {e}"))?;
                if let Some(existing) = spans.insert(order, source.clone())
                    && existing != source
                {
                    return Err(format!(
                        "line {line_no}: span order {order} already names `{existing}`"
                    ));
                }
            }
            "aliases" => set_count(&mut counts, "aliases", rest, line_no)?,
            "alias" => {
                let fields = fields(rest, 3, line_no)?;
                let span = span_at(&spans, parse_order(fields[2], line_no)?, line_no)?;
                aliases.push(Alias {
                    left: fields[0].to_string(),
                    right: fields[1].to_string(),
                    span,
                    line: 0,
                });
            }
            "closures" => set_count(&mut counts, "closures", rest, line_no)?,
            "closed" => {
                let (name, arity) = parse_closed_item(rest, line_no)?;
                if !closed.insert((name.clone(), arity)) {
                    return Err(format!(
                        "line {line_no}: duplicate closed declaration `{name}/{arity}`"
                    ));
                }
            }
            "seeds" => set_count(&mut counts, "seeds", rest, line_no)?,
            "seed" => {
                let fields = fields(rest, 5, line_no)?;
                let tier = parse_tier(fields[0], line_no)?;
                let span = span_at(&spans, parse_order(fields[1], line_no)?, line_no)?;
                let start = span_at(&spans, parse_order(fields[2], line_no)?, line_no)?;
                let end = parse_optional_end(fields[3], &spans, line_no)?;
                let atom = parse_ground(fields[4], line_no)?;
                let interval = interval_from(start, end);
                seeds.push(SeedFact {
                    atom: Arc::new(atom),
                    span,
                    interval,
                    tier,
                });
            }
            "rules" => set_count(&mut counts, "rules", rest, line_no)?,
            "rule" => {
                if rest.is_empty() {
                    return Err(format!("line {line_no}: rule needs fields"));
                }
                let mut parts = tokens(rest).into_iter();
                let raw = parse_order(
                    parts
                        .next()
                        .ok_or_else(|| format!("line {line_no}: rule needs raw body count"))?,
                    line_no,
                )?;
                let span_field = parts
                    .next()
                    .ok_or_else(|| format!("line {line_no}: rule needs spans"))?;
                let head = parse_positive_atom(
                    parts
                        .next()
                        .ok_or_else(|| format!("line {line_no}: rule needs a head"))?,
                    line_no,
                )?;
                let mut body = Vec::new();
                for atom in parts {
                    body.push(parse_body_atom(atom, line_no)?);
                }
                if body.is_empty() {
                    return Err(format!("line {line_no}: rule body is empty"));
                }
                let spans = parse_span_list(span_field, &spans, line_no)?;
                rules.push(CanonicalRule {
                    head,
                    body,
                    spans,
                    raw_body_literals: raw,
                });
            }
            "facts" => set_count(&mut counts, "facts", rest, line_no)?,
            "fact" => {
                let fields = fields_at_least(rest, 4, line_no)?;
                let tier = parse_tier(fields[0], line_no)?;
                let atom = parse_ground(fields[1], line_no)?;
                let support_spans = parse_span_list(fields[2], &spans, line_no)?;
                let mut intervals = Vec::new();
                for field in &fields[3..] {
                    intervals.push(parse_interval(field, &spans, line_no)?);
                }
                facts.push((
                    atom,
                    FactSupport {
                        tier,
                        spans: support_spans,
                        intervals,
                    },
                ));
            }
            "nodes" => set_count(&mut counts, "nodes", rest, line_no)?,
            "node" => nodes.push(parse_node(rest, &spans, line_no)?),
            "roots" => set_count(&mut counts, "roots", rest, line_no)?,
            "root" => {
                let fields = fields(rest, 3, line_no)?;
                let atom = parse_ground(fields[0], line_no)?;
                let interval = parse_interval(fields[1], &spans, line_no)?;
                let id = parse_order(fields[2], line_no)?;
                roots.push(((atom, interval), id));
            }
            "end" => {
                if !rest.trim().is_empty() {
                    return Err(format!("line {line_no}: trailing text after `end`"));
                }
                ended = true;
                break;
            }
            other => return Err(format!("line {line_no}: unknown directive `{other}`")),
        }
    }
    if !ended {
        return Err("missing `end` line".to_string());
    }
    if lines.next().is_some() {
        return Err("trailing lines after `end`".to_string());
    }
    let state_hash = state_hash.ok_or("missing state_hash")?;
    let pointwise_hash = pointwise_hash.ok_or("missing pointwise_hash")?;
    let proof_hash = proof_hash.ok_or("missing proof_hash")?;
    for label in [
        "spans", "aliases", "closures", "seeds", "rules", "facts", "nodes", "roots",
    ] {
        let expected = counts
            .get(label)
            .ok_or_else(|| format!("missing `{label}` count"))?;
        let actual = match label {
            "spans" => spans.len(),
            "aliases" => aliases.len(),
            "closures" => closed.len(),
            "seeds" => seeds.len(),
            "rules" => rules.len(),
            "facts" => facts.len(),
            "nodes" => nodes.len(),
            "roots" => roots.len(),
            _ => unreachable!(),
        };
        if *expected != actual {
            return Err(format!("`{label}` count says {expected}, parsed {actual}"));
        }
    }

    let aliases = TermAliases::from_aliases(&aliases);
    let mut complex = Complex::new();
    for (atom, support) in facts {
        if complex.insert_support(atom.clone(), support).is_some() {
            return Err(format!("duplicate fact `{}`", atom.key()));
        }
    }
    let mut proofs = ProofGraph {
        nodes,
        ..ProofGraph::default()
    };
    for ((atom, interval), id) in roots {
        match proofs.roots.entry(Arc::new(atom.clone())) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(RootEntry::One(interval, id));
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                entry.get_mut().push_alt(interval, id);
            }
        }
    }
    let stats = stats_for(&complex, &aliases, &seeds, &rules)?;
    let knowledge = Knowledge::from_snapshot(complex, proofs, aliases, stats, seeds, rules, closed);
    Ok(Rheom {
        knowledge,
        state_hash,
        pointwise_hash,
        proof_hash,
    })
}

/// Parse and fully verify a snapshot.
pub fn read_rheom(input: &str) -> Result<Knowledge, String> {
    let rheom = parse_rheom(input)?;
    rheom.verify()?;
    Ok(rheom.knowledge)
}

/// Verify every support and proof step without re-evaluating the source.
pub fn verify_certificate(knowledge: &Knowledge) -> Result<(), String> {
    knowledge.proofs.verify()?;
    let rebuilt_aliases = TermAliases::from_aliases(knowledge.aliases.edges());
    if rebuilt_aliases != knowledge.aliases {
        return Err("alias mapping does not match its edge list".to_string());
    }

    let mut seed_tiers: BTreeMap<GroundAtom, Tier> = BTreeMap::new();
    for seed in knowledge.seeds() {
        if seed.tier == Tier::Inferred {
            return Err(format!(
                "seed `{}` claims Inferred without a rule step",
                seed.atom.key()
            ));
        }
        let support = knowledge
            .complex
            .get(&seed.atom)
            .ok_or_else(|| format!("seed `{}` is missing from the complex", seed.atom.key()))?;
        if !support.spans.contains(&seed.span) {
            return Err(format!(
                "seed `{}` span {} is missing from its support",
                seed.atom.key(),
                seed.span
            ));
        }
        if !support.intervals.contains(&seed.interval) {
            return Err(format!(
                "seed `{}` interval {} is missing from its support",
                seed.atom.key(),
                seed.interval
            ));
        }
        seed_tiers
            .entry(seed.atom.as_ref().clone())
            .and_modify(|tier| *tier = tier.join(seed.tier))
            .or_insert(seed.tier);
    }
    for (atom, tier) in &seed_tiers {
        let support = knowledge
            .complex
            .get(atom)
            .ok_or_else(|| format!("seed atom `{}` is missing", atom.key()))?;
        // A derived support may raise the atom above its seed tier, but it
        // can never lower it.
        if support.tier.join(*tier) != support.tier {
            return Err(format!(
                "seed atom `{}` tier {} is below its seed tier {}",
                atom.key(),
                support.tier.label(),
                tier.label()
            ));
        }
        check_canonical_ground(&knowledge.aliases, atom)?;
    }

    let roots = knowledge
        .proofs
        .roots
        .values()
        .flat_map(|entry| entry.pairs().into_iter().map(|(_, id)| id))
        .collect::<BTreeSet<_>>();
    let mut reachable = BTreeSet::new();
    let mut stack: Vec<NodeId> = roots.iter().copied().collect();
    while let Some(id) = stack.pop() {
        if !reachable.insert(id) {
            continue;
        }
        let node = knowledge
            .proofs
            .nodes
            .get(id)
            .ok_or_else(|| format!("root or premise references missing node {id}"))?;
        if let Support::Rule { premises, .. } = &node.support {
            stack.extend(premises);
        }
    }
    if reachable.len() != knowledge.proofs.nodes.len() {
        return Err("proof graph has an unreachable node".to_string());
    }

    crate::reason::strata(knowledge.canonical_rules())
        .map_err(|error| format!("stratification: {error}"))?;
    for (index, rule) in knowledge.canonical_rules().iter().enumerate() {
        check_canonical_atom(&knowledge.aliases, &rule.head)?;
        for atom in &rule.body {
            check_canonical_atom(&knowledge.aliases, atom)?;
        }
        if rule.head.negated {
            return Err(format!("rule #{index} has a negative head"));
        }
        if rule.body.is_empty() {
            return Err(format!("rule #{index} has an empty body"));
        }
        if rule.spans.is_empty() {
            return Err(format!("rule #{index} has no span"));
        }
        if rule.raw_body_literals < rule.body.len() {
            return Err(format!(
                "rule #{index} raw body count {} is smaller than its body {}",
                rule.raw_body_literals,
                rule.body.len()
            ));
        }
        if !rule.body.iter().any(|atom| !atom.negated) {
            return Err(format!("rule #{index} has no positive body literal"));
        }
        let mut positive_vars = BTreeSet::new();
        for atom in rule.body.iter().filter(|atom| !atom.negated) {
            for term in &atom.args {
                if let Term::Var(name) = term {
                    positive_vars.insert(name.as_str());
                }
            }
        }
        for atom in rule.body.iter().filter(|atom| atom.negated) {
            if !knowledge.is_closed(&atom.pred, atom.args.len()) {
                return Err(format!(
                    "rule #{index} negative literal `!{}/{}` has no closed declaration",
                    atom.pred,
                    atom.args.len()
                ));
            }
            for term in &atom.args {
                if let Term::Var(name) = term
                    && !positive_vars.contains(name.as_str())
                {
                    return Err(format!(
                        "rule #{index} negative variable `?{name}` is not range-restricted"
                    ));
                }
            }
        }
        for term in &rule.head.args {
            if let Term::Var(name) = term
                && !positive_vars.contains(name.as_str())
            {
                return Err(format!(
                    "rule #{index} head variable `?{name}` is not range-restricted"
                ));
            }
        }
    }

    let seed_spans = knowledge
        .seeds()
        .iter()
        .map(|seed| (seed.span.source.clone(), seed.span.order))
        .collect::<BTreeSet<_>>();
    let rule_spans = knowledge
        .canonical_rules()
        .iter()
        .flat_map(|rule| {
            rule.spans
                .iter()
                .map(|span| (span.source.clone(), span.order))
        })
        .collect::<BTreeSet<_>>();

    let mut proof_tiers: BTreeMap<GroundAtom, Tier> = BTreeMap::new();
    for node in &knowledge.proofs.nodes {
        proof_tiers
            .entry(node.atom.as_ref().clone())
            .and_modify(|tier| *tier = tier.join(node.tier))
            .or_insert(node.tier);
    }

    let mut observed_without_seed = Vec::new();
    for (atom, support) in knowledge.complex.iter() {
        check_canonical_ground(&knowledge.aliases, atom)?;
        if support.spans.is_empty() || support.intervals.is_empty() {
            return Err(format!("fact `{}` has an empty support", atom.key()));
        }
        let ledger_tier = proof_tiers
            .get(atom)
            .ok_or_else(|| format!("fact `{}` has no proof node", atom.key()))?;
        if support.tier != *ledger_tier {
            return Err(format!(
                "fact `{}` tier is {}, proof ledger says {}",
                atom.key(),
                support.tier.label(),
                ledger_tier.label()
            ));
        }
        for span in &support.spans {
            let key = (span.source.clone(), span.order);
            if !seed_spans.contains(&key) && !rule_spans.contains(&key) {
                return Err(format!(
                    "fact `{}` cites unattributed span {span}",
                    atom.key()
                ));
            }
        }
        let unique_spans: BTreeSet<_> = support.spans.iter().map(|span| &span.source).collect();
        if unique_spans.len() != support.spans.len() {
            return Err(format!("fact `{}` repeats a span", atom.key()));
        }
        let unique_intervals: BTreeSet<_> = support
            .intervals
            .iter()
            .map(|interval| (interval.start_order(), interval.end_order()))
            .collect();
        if unique_intervals.len() != support.intervals.len() {
            return Err(format!("fact `{}` repeats an interval", atom.key()));
        }
        if !seed_tiers.contains_key(atom) && support.tier == Tier::Observed {
            observed_without_seed.push(atom.key());
        }
        for interval in &support.intervals {
            if knowledge.proofs.root(atom, interval).is_none() {
                return Err(format!(
                    "fact `{}` at {interval} has no proof root",
                    atom.key()
                ));
            }
        }
    }
    if let Some(atom) = observed_without_seed.first() {
        return Err(format!("observed fact `{atom}` has no seed"));
    }

    for (id, node) in knowledge.proofs.nodes.iter().enumerate() {
        check_canonical_ground(&knowledge.aliases, &node.atom)?;
        let support = knowledge
            .complex
            .get(&node.atom)
            .ok_or_else(|| format!("proof node {id} atom is missing from the complex"))?;
        if !support
            .intervals
            .iter()
            .any(|interval| interval.contains_interval(&node.interval))
        {
            return Err(format!(
                "proof node {id} interval {} is not covered by the complex",
                node.interval
            ));
        }
        match &node.support {
            Support::Fact(span) => {
                if !support.spans.contains(span) {
                    return Err(format!(
                        "proof node {id} span {span} is missing from the complex"
                    ));
                }
                let mut tier = None;
                let mut span_matched = false;
                for seed in knowledge.seeds().iter().filter(|seed| {
                    seed.atom.as_ref() == node.atom.as_ref() && seed.interval == node.interval
                }) {
                    tier = Some(tier.map_or(seed.tier, |tier: Tier| tier.join(seed.tier)));
                    if seed.span == *span {
                        span_matched = true;
                    }
                }
                if !span_matched {
                    return Err(format!("proof node {id} span {span} does not match a seed"));
                }
                if tier != Some(node.tier) {
                    return Err(format!(
                        "proof node {id} tier {} does not match its seeds",
                        node.tier.label()
                    ));
                }
            }
            Support::Rule {
                rule,
                premises,
                span,
            } => {
                let rule_def = knowledge
                    .canonical_rules()
                    .get(*rule)
                    .ok_or_else(|| format!("proof node {id} references missing rule #{rule}"))?;
                if rule_def.spans.first() != Some(span) {
                    return Err(format!(
                        "proof node {id} span {span} is not the display span of rule #{rule}"
                    ));
                }
                let positive = rule_def.body.iter().filter(|atom| !atom.negated).count();
                if premises.len() != positive {
                    return Err(format!(
                        "proof node {id} has {} premises for a {}-positive-literal rule",
                        premises.len(),
                        positive
                    ));
                }
                let mut premise_atoms = Vec::with_capacity(premises.len());
                let mut premise_tiers = Vec::with_capacity(premises.len());
                for &premise in premises {
                    let premise_node = knowledge.proofs.get(premise).ok_or_else(|| {
                        format!("proof node {id} references missing premise {premise}")
                    })?;
                    if let Some(support) = knowledge.complex.get(&premise_node.atom) {
                        premise_tiers.push(support.tier);
                    }
                    premise_atoms.push(premise_node.atom.as_ref().clone());
                }
                match_rule(
                    rule_def,
                    node.atom.as_ref(),
                    &premise_atoms,
                    &knowledge.complex,
                )
                .map_err(|error| format!("proof node {id}: {error}"))?;
                let expected = Tier::consequence(premise_tiers);
                if node.tier != expected {
                    return Err(format!(
                        "proof node {id} tier is {}, expected {}",
                        node.tier.label(),
                        expected.label()
                    ));
                }
            }
        }
    }

    Ok(())
}

fn check_canonical_ground(aliases: &TermAliases, atom: &GroundAtom) -> Result<(), String> {
    if aliases.canonical_ground_atom(atom) != *atom {
        return Err(format!("atom `{}` is not alias-canonical", atom.key()));
    }
    Ok(())
}

fn check_canonical_atom(aliases: &TermAliases, atom: &Atom) -> Result<(), String> {
    if aliases.canonical_atom(atom) != *atom {
        return Err(format!(
            "rule atom `{}` is not alias-canonical",
            atom_key(atom)
        ));
    }
    Ok(())
}

fn match_rule(
    rule: &CanonicalRule,
    conclusion: &GroundAtom,
    premises: &[GroundAtom],
    complex: &Complex,
) -> Result<(), String> {
    let mut binding = BTreeMap::new();
    if !match_atom(&rule.head, conclusion, &mut binding) {
        return Err(format!(
            "conclusion `{}` is not an instance of the rule head",
            conclusion.key()
        ));
    }
    let mut used = vec![false; premises.len()];
    if !match_body(&rule.body, premises, &mut used, &mut binding, complex) {
        return Err("premises are not an instance of the rule body".to_string());
    }
    Ok(())
}

fn match_atom(pattern: &Atom, fact: &GroundAtom, binding: &mut BTreeMap<String, String>) -> bool {
    if pattern.pred != fact.pred
        || pattern.args.len() != fact.args.len()
        || pattern.negated != fact.negated
    {
        return false;
    }
    for (term, value) in pattern.args.iter().zip(&fact.args) {
        match term {
            Term::Const(name) if name != value => return false,
            Term::Const(_) => {}
            Term::Var(name) => match binding.get(name) {
                Some(bound) if bound != value => return false,
                Some(_) => {}
                None => {
                    binding.insert(name.clone(), value.clone());
                }
            },
        }
    }
    true
}

fn match_body(
    body: &[Atom],
    premises: &[GroundAtom],
    used: &mut [bool],
    binding: &mut BTreeMap<String, String>,
    complex: &Complex,
) -> bool {
    let positive: Vec<&Atom> = body.iter().filter(|atom| !atom.negated).collect();
    if !match_positive_body(&positive, premises, used, binding) {
        return false;
    }
    for atom in body.iter().filter(|atom| atom.negated) {
        let Some(grounded) = ground(atom, binding) else {
            return false;
        };
        if complex.get(&grounded.negated()).is_some() {
            return false;
        }
    }
    true
}

fn match_positive_body(
    body: &[&Atom],
    premises: &[GroundAtom],
    used: &mut [bool],
    binding: &mut BTreeMap<String, String>,
) -> bool {
    let Some(pattern) = body.first() else {
        return true;
    };
    for (index, premise) in premises.iter().enumerate() {
        if used[index] {
            continue;
        }
        let mut trial = binding.clone();
        if !match_atom(pattern, premise, &mut trial) {
            continue;
        }
        used[index] = true;
        if match_positive_body(&body[1..], premises, used, &mut trial) {
            *binding = trial;
            return true;
        }
        used[index] = false;
    }
    false
}

fn stats_for(
    complex: &Complex,
    aliases: &TermAliases,
    seeds: &[SeedFact],
    rules: &[CanonicalRule],
) -> Result<Stats, String> {
    Ok(Stats {
        facts: complex.len(),
        observed: complex.observed_count(),
        inferred: complex.inferred_count(),
        predicted: complex.predicted_count(),
        hypothesized: complex.hypothesized_count(),
        hypothetical: complex.hypothetical_count(),
        rules: rules.len(),
        raw_rules: rules.len(),
        subsumed_rules: 0,
        declared_facts: seeds.len(),
        observed_atoms: complex.observed_count(),
        raw_body_literals: rules.iter().map(|rule| rule.raw_body_literals).sum(),
        canonical_body_literals: rules.iter().map(|rule| rule.body.len()).sum(),
        propagated_guards: 0,
        join_body_literals: rules.iter().map(|rule| rule.body.len()).sum(),
        join_nodes: 0,
        alias_edges: aliases.len(),
        merged_terms: aliases.merged_terms(),
        iterations: 0,
        term_components: complex
            .term_graph()
            .map_err(|error| format!("term graph: {error}"))?
            .component_count(),
        elapsed_ms: 0.0,
    })
}

#[derive(Debug, Default)]
struct SpanTable {
    by_order: BTreeMap<usize, String>,
    by_source: BTreeMap<String, usize>,
}

impl SpanTable {
    fn add(&mut self, span: &Span) -> Result<(), String> {
        if let Some(existing) = self.by_order.get(&span.order)
            && existing.as_str() != span.source.as_ref()
        {
            return Err(format!(
                "span order {} names both `{existing}` and `{}`",
                span.order, span.source
            ));
        }
        if let Some(existing) = self.by_source.get(span.source.as_ref())
            && *existing != span.order
        {
            return Err(format!(
                "span `{}` appears at orders {existing} and {}",
                span.source, span.order
            ));
        }
        self.by_order.insert(span.order, span.source.to_string());
        self.by_source.insert(span.source.to_string(), span.order);
        Ok(())
    }

    fn order(&self, span: &Span) -> Result<usize, String> {
        match self.by_source.get(span.source.as_ref()) {
            Some(order) if *order == span.order => Ok(*order),
            Some(order) => Err(format!(
                "span `{}` is stored at order {order}, not {}",
                span.source, span.order
            )),
            None => Err(format!("span `{}` was not collected", span.source)),
        }
    }
}

fn collect_spans(knowledge: &Knowledge) -> Result<SpanTable, String> {
    let mut table = SpanTable::default();
    for alias in knowledge.aliases.edges() {
        table.add(&alias.span)?;
    }
    for seed in knowledge.seeds() {
        table.add(&seed.span)?;
        add_interval(&mut table, &seed.interval)?;
    }
    for rule in knowledge.canonical_rules() {
        for span in &rule.spans {
            table.add(span)?;
        }
    }
    for (_, support) in knowledge.complex.iter() {
        for span in &support.spans {
            table.add(span)?;
        }
        for interval in &support.intervals {
            add_interval(&mut table, interval)?;
        }
    }
    for node in &knowledge.proofs.nodes {
        match &node.support {
            Support::Fact(span) => table.add(span)?,
            Support::Rule { span, .. } => table.add(span)?,
        }
        add_interval(&mut table, &node.interval)?;
    }
    for entry in knowledge.proofs.roots.values() {
        for (interval, _) in entry.pairs() {
            add_interval(&mut table, interval)?;
        }
    }
    Ok(table)
}

fn add_interval(table: &mut SpanTable, interval: &Interval) -> Result<(), String> {
    table.add(&interval.start)?;
    if let Some(end) = &interval.end {
        table.add(end)?;
    }
    Ok(())
}

fn format_interval(interval: &Interval, spans: &SpanTable) -> Result<String, String> {
    Ok(format!(
        "{}:{}",
        spans.order(&interval.start)?,
        format_end(interval)
    ))
}

fn format_end(interval: &Interval) -> String {
    interval
        .end
        .as_ref()
        .map_or_else(|| "-".to_string(), |end| end.order.to_string())
}

fn parse_interval(
    text: &str,
    spans: &BTreeMap<usize, String>,
    line: usize,
) -> Result<Interval, String> {
    let (start, end) = text
        .split_once(':')
        .ok_or_else(|| format!("line {line}: interval `{text}` needs `start:end`"))?;
    let start = span_at(spans, parse_order(start, line)?, line)?;
    let end = parse_optional_end(end, spans, line)?;
    Ok(interval_from(start, end))
}

fn interval_from(start: Span, end: Option<Span>) -> Interval {
    match end {
        Some(end) => Interval::new(start, end),
        None => Interval::open(start),
    }
}

fn parse_optional_end(
    text: &str,
    spans: &BTreeMap<usize, String>,
    line: usize,
) -> Result<Option<Span>, String> {
    if text == "-" {
        return Ok(None);
    }
    span_at(spans, parse_order(text, line)?, line).map(Some)
}

fn span_at(spans: &BTreeMap<usize, String>, order: usize, line: usize) -> Result<Span, String> {
    spans
        .get(&order)
        .map(|source| Span::at(source.clone(), order))
        .ok_or_else(|| format!("line {line}: unknown span order {order}"))
}

fn parse_positive_atom(text: &str, line: usize) -> Result<Atom, String> {
    let atom = parse_atom(text).map_err(|error| format!("line {line}: {error}"))?;
    if atom.negated {
        return Err(format!("line {line}: expected a positive atom"));
    }
    Ok(atom)
}

fn parse_body_atom(text: &str, line: usize) -> Result<Atom, String> {
    parse_atom(text).map_err(|error| format!("line {line}: {error}"))
}

fn parse_closed_item(text: &str, line: usize) -> Result<(String, usize), String> {
    let value = text.trim();
    let Some((name, arity)) = value.split_once('/') else {
        return Err(format!("line {line}: expected `closed predicate/arity`"));
    };
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("line {line}: closed predicate name is empty"));
    }
    let arity = arity
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("line {line}: closed arity must be a non-negative integer"))?;
    Ok((name.to_string(), arity))
}

fn parse_ground(text: &str, line: usize) -> Result<GroundAtom, String> {
    let atom = parse_atom(text).map_err(|error| format!("line {line}: {error}"))?;
    if atom.args.iter().any(Term::is_var) {
        return Err(format!("line {line}: expected a ground atom"));
    }
    ground(&atom, &BTreeMap::new()).ok_or_else(|| format!("line {line}: expected a ground atom"))
}

fn parse_span_list(
    text: &str,
    spans: &BTreeMap<usize, String>,
    line: usize,
) -> Result<Vec<Span>, String> {
    if text == "-" {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|order| span_at(spans, parse_order(order, line)?, line))
        .collect()
}

fn parse_tier(text: &str, line: usize) -> Result<Tier, String> {
    Tier::from_label(text).ok_or_else(|| format!("line {line}: unknown tier `{text}`"))
}

fn parse_order(text: &str, line: usize) -> Result<usize, String> {
    text.trim()
        .parse::<usize>()
        .map_err(|_| format!("line {line}: expected an order, got `{text}`"))
}

fn parse_hash(text: &str, line: usize) -> Result<u64, String> {
    let text = text.trim();
    if text.len() != 16 {
        return Err(format!("line {line}: expected 16 hex digits, got `{text}`"));
    }
    u64::from_str_radix(text, 16)
        .map_err(|_| format!("line {line}: expected 16 hex digits, got `{text}`"))
}

fn set_count(
    counts: &mut BTreeMap<String, usize>,
    label: &str,
    text: &str,
    line: usize,
) -> Result<(), String> {
    let value = parse_order(text, line)?;
    if counts.insert(label.to_string(), value).is_some() {
        return Err(format!("line {line}: duplicate `{label}` count"));
    }
    Ok(())
}

/// Split a `.rheom` line into fields. A field may be a quoted alias term or an
/// atom whose quoted constants contain spaces, commas, or parentheses; those
/// are kept in one field.
fn tokens(rest: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in rest.char_indices() {
        if start.is_none() {
            if ch.is_whitespace() {
                continue;
            }
            start = Some(index);
        }
        if in_string {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ch if ch.is_whitespace() && depth == 0 => {
                if let Some(field_start) = start.take() {
                    out.push(&rest[field_start..index]);
                }
            }
            _ => {}
        }
    }
    if let Some(field_start) = start {
        out.push(&rest[field_start..]);
    }
    out
}

fn fields(rest: &str, expected: usize, line: usize) -> Result<Vec<&str>, String> {
    let fields = tokens(rest);
    if fields.len() != expected {
        return Err(format!(
            "line {line}: expected {expected} fields, found {}",
            fields.len()
        ));
    }
    Ok(fields)
}

fn fields_at_least(rest: &str, minimum: usize, line: usize) -> Result<Vec<&str>, String> {
    let fields = tokens(rest);
    if fields.len() < minimum {
        return Err(format!(
            "line {line}: expected at least {minimum} fields, found {}",
            fields.len()
        ));
    }
    Ok(fields)
}

fn parse_node(
    rest: &str,
    spans: &BTreeMap<usize, String>,
    line: usize,
) -> Result<ProofNode, String> {
    let fields = fields_at_least(rest, 5, line)?;
    let tier = parse_tier(fields[0], line)?;
    let atom = parse_ground(fields[1], line)?;
    let support = fields[2];
    match support {
        "F" => {
            if fields.len() != 5 {
                return Err(format!("line {line}: fact node needs span and interval"));
            }
            let span = span_at(spans, parse_order(fields[3], line)?, line)?;
            let interval = parse_interval(fields[4], spans, line)?;
            Ok(ProofNode {
                atom: Arc::new(atom),
                support: Support::Fact(span),
                interval,
                tier,
            })
        }
        "R" => {
            if fields.len() != 7 {
                return Err(format!(
                    "line {line}: rule node needs rule, premises, span, interval"
                ));
            }
            let rule = parse_order(fields[3], line)?;
            let premises = if fields[4] == "-" {
                Vec::new()
            } else {
                fields[4]
                    .split(',')
                    .map(|id| parse_order(id, line))
                    .collect::<Result<Vec<_>, _>>()?
            };
            let span = span_at(spans, parse_order(fields[5], line)?, line)?;
            let interval = parse_interval(fields[6], spans, line)?;
            Ok(ProofNode {
                atom: Arc::new(atom),
                support: Support::Rule {
                    rule,
                    premises,
                    span,
                },
                interval,
                tier,
            })
        }
        other => Err(format!("line {line}: unknown support `{other}`")),
    }
}

fn split_keyword(line: &str) -> (&str, &str) {
    match line.find(char::is_whitespace) {
        Some(index) => (&line[..index], line[index..].trim()),
        None => (line, ""),
    }
}

fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn unquote(value: &str) -> Result<String, String> {
    let value = value.trim();
    let value = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .ok_or("expected a quoted span")?;
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next().ok_or("trailing backslash in quoted span")? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            other => return Err(format!("unknown escape `\\{other}`")),
        }
    }
    Ok(out)
}

impl Knowledge {
    /// Serialize this snapshot as a `.rheom` certificate.
    pub fn to_rheom(&self) -> Result<String, String> {
        write_rheom(self)
    }

    /// Parse and verify a `.rheom` certificate.
    pub fn from_rheom(input: &str) -> Result<Self, String> {
        read_rheom(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_spans_round_trip() {
        let source = "book:p1 \\ \"quoted\"\nnext";
        let encoded = quote(source);
        assert_eq!(unquote(&encoded).unwrap(), source);
    }

    #[test]
    fn unquote_rejects_unknown_escapes() {
        assert!(unquote("\"bad\\q\"").is_err());
        assert!(unquote("unquoted").is_err());
    }
}
