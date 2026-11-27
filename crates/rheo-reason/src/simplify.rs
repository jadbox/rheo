//! Logic compaction projection over `.rhl` programs.
//!
//! Promotes `scripts/self-simplify.py`'s rule-classification logic into pure
//! Rust and pairs it with [`ProofGraph::minimal`] for query-scoped core
//! extraction.
//!
//! Every rule in a program is partitioned into one of four disjoint states:
//! - [`RuleState::Duplicate`]: another rule in the same program shares its
//!   canonical key.
//! - [`RuleState::Redundant`]: the rule fires (`witnesses >= 1`), its key is
//!   unique, and deleting it preserves `pointwise_hash`, `facts`, and `inferred`.
//! - [`RuleState::Unwitnessed`]: the rule fires nowhere (`witnesses == 0`).
//!   Deleting it is a coverage gap, not dead weight, and is refused.
//! - [`RuleState::LoadBearing`]: deleting it changes `pointwise_hash` (or
//!   `facts`/`inferred`).

use crate::aliases::TermAliases;
use crate::canonical::{constant_key, ground};
use crate::fold::FoldView;
use crate::json::Json;
use crate::proof::{NodeId, Support};
use crate::reason::{Answer, Knowledge, evaluate};
use crate::syntax::{Atom, Program, Term, parse_atom, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Classification of a single `.rhl` rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleState {
    Duplicate,
    Redundant,
    Unwitnessed,
    LoadBearing,
}

impl RuleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Duplicate => "duplicate",
            Self::Redundant => "redundant",
            Self::Unwitnessed => "unwitnessed",
            Self::LoadBearing => "load-bearing",
        }
    }
}

impl fmt::Display for RuleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Classification record for one source rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleClassification {
    /// 1-based source line number.
    pub line: usize,
    /// Trimmed source text of the rule line.
    pub rule: String,
    pub state: RuleState,
    /// Number of ground proof instances attributed to this rule's key.
    pub witnesses: usize,
    /// Canonical variable-erased rule key.
    pub canonical_key: String,
}

/// Aggregate counts across [`RuleState`] partitions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleCounts {
    pub duplicate: usize,
    pub redundant: usize,
    pub unwitnessed: usize,
    pub load_bearing: usize,
    pub total: usize,
}

/// Full rule-classification report for a `.rhl` program.
#[derive(Debug, Clone)]
pub struct SimplifyReport {
    pub source: String,
    pub pointwise_hash: u64,
    pub facts: usize,
    pub inferred: usize,
    pub engine_rules: usize,
    pub engine_subsumed: usize,
    /// True when removing all `Redundant` rules together preserves the model.
    pub joint_redundant_safe: bool,
    pub rules: Vec<RuleClassification>,
}

impl SimplifyReport {
    pub fn counts(&self) -> RuleCounts {
        let mut counts = RuleCounts {
            total: self.rules.len(),
            ..RuleCounts::default()
        };
        for item in &self.rules {
            match item.state {
                RuleState::Duplicate => counts.duplicate += 1,
                RuleState::Redundant => counts.redundant += 1,
                RuleState::Unwitnessed => counts.unwitnessed += 1,
                RuleState::LoadBearing => counts.load_bearing += 1,
            }
        }
        counts
    }

    /// Check whether deleting the rule at 1-based `line` is permitted.
    ///
    /// `Unwitnessed` and `LoadBearing` rules are explicitly refused.
    pub fn check_deletion(&self, line: usize) -> Result<(), String> {
        let Some(entry) = self.rules.iter().find(|rule| rule.line == line) else {
            return Err(format!("no rule at line {line}"));
        };
        match entry.state {
            RuleState::Duplicate | RuleState::Redundant => Ok(()),
            RuleState::Unwitnessed => Err(format!(
                "refused: rule at line {line} is unwitnessed (0 instances); deleting it is a coverage gap, not dead weight"
            )),
            RuleState::LoadBearing => Err(format!(
                "refused: rule at line {line} is load-bearing; deleting it changes the model"
            )),
        }
    }

    /// Emit a compacted `.rhl` program removing only `Duplicate` (after the
    /// first representative of each key) and `Redundant` rules, then verify
    /// that the compacted program parses, evaluates to the exact same
    /// `pointwise_hash` and `(facts, inferred)` counts, and passes
    /// [`ProofGraph::verify`].
    pub fn render_compacted(&self) -> Result<String, String> {
        let mut drop_lines: BTreeSet<usize> = BTreeSet::new();
        let mut seen_duplicate_keys: BTreeSet<&str> = BTreeSet::new();
        let mut redundant_lines: Vec<usize> = Vec::new();

        for item in &self.rules {
            match item.state {
                RuleState::Duplicate => {
                    if !seen_duplicate_keys.insert(item.canonical_key.as_str()) {
                        drop_lines.insert(item.line);
                    }
                }
                RuleState::Redundant => {
                    redundant_lines.push(item.line);
                }
                RuleState::Unwitnessed | RuleState::LoadBearing => {}
            }
        }

        if self.joint_redundant_safe {
            drop_lines.extend(redundant_lines);
        } else {
            for line in redundant_lines {
                let mut trial = drop_lines.clone();
                trial.insert(line);
                let candidate = without_lines(&self.source, &trial);
                if self.matches_baseline(&candidate).is_ok() {
                    drop_lines = trial;
                }
            }
        }

        let compacted = without_lines(&self.source, &drop_lines);
        self.matches_baseline(&compacted)?;
        Ok(compacted)
    }

    fn matches_baseline(&self, candidate: &str) -> Result<(), String> {
        let program = parse_program(candidate).map_err(|err| err.to_string())?;
        let knowledge = evaluate(&program).map_err(|err| err.to_string())?;
        knowledge.proofs.verify()?;
        let got = model_signature(&knowledge);
        let want = (self.pointwise_hash, self.facts, self.inferred);
        if got != want {
            return Err(format!(
                "refused: compacted model differs (got hash={:016x} facts={} inferred={}, want hash={:016x} facts={} inferred={})",
                got.0, got.1, got.2, want.0, want.1, want.2
            ));
        }
        Ok(())
    }

    pub fn format_text(&self) -> String {
        let counts = self.counts();
        let mut out = format!(
            "{} rules, engine subsumed {}\n",
            counts.total, self.engine_subsumed
        );
        let mut notable = false;
        for item in &self.rules {
            if item.state != RuleState::LoadBearing {
                notable = true;
                out.push_str(&format!(
                    "  {:<12} witnesses={} line {}: {}\n",
                    item.state.as_str(),
                    item.witnesses,
                    item.line,
                    item.rule
                ));
            }
        }
        if !notable {
            out.push_str("  all load-bearing\n");
        }
        if !self.joint_redundant_safe {
            out.push_str("  (removing every redundant rule together changes the model)\n");
        }
        out.push_str(&format!(
            "{} duplicate, {} redundant, {} unwitnessed, {} load-bearing",
            counts.duplicate, counts.redundant, counts.unwitnessed, counts.load_bearing
        ));
        out
    }

    pub fn to_json(&self) -> Json {
        let counts = self.counts();
        let rows = self
            .rules
            .iter()
            .map(|item| {
                Json::object(vec![
                    ("line", Json::number(item.line)),
                    ("rule", Json::string(&item.rule)),
                    ("state", Json::string(item.state.as_str())),
                    ("witnesses", Json::number(item.witnesses)),
                    ("canonical_key", Json::string(&item.canonical_key)),
                ])
            })
            .collect();
        Json::object(vec![
            (
                "pointwise_hash",
                Json::string(format!("{:016x}", self.pointwise_hash)),
            ),
            ("facts", Json::number(self.facts)),
            ("inferred", Json::number(self.inferred)),
            ("engine_rules", Json::number(self.engine_rules)),
            ("engine_subsumed", Json::number(self.engine_subsumed)),
            (
                "joint_redundant_safe",
                Json::bool(self.joint_redundant_safe),
            ),
            ("rules", Json::array(rows)),
            (
                "totals",
                Json::object(vec![
                    ("duplicate", Json::number(counts.duplicate)),
                    ("redundant", Json::number(counts.redundant)),
                    ("unwitnessed", Json::number(counts.unwitnessed)),
                    ("load-bearing", Json::number(counts.load_bearing)),
                ]),
            ),
        ])
    }
}

/// Irreducible core program for a specific query, paired with
/// [`ProofGraph::minimal`].
#[derive(Debug, Clone)]
pub struct MinimalProgramReport {
    pub query: String,
    pub supports_before: usize,
    pub supports_after: usize,
    pub root_signature: u64,
    pub verified: bool,
    pub irreducible: bool,
    pub core_program: String,
    pub kept_rules: usize,
    pub total_rules: usize,
}

impl MinimalProgramReport {
    pub fn to_json(&self) -> Json {
        Json::object(vec![
            ("query", Json::string(&self.query)),
            ("supports_before", Json::number(self.supports_before)),
            ("supports_after", Json::number(self.supports_after)),
            (
                "root_signature",
                Json::string(format!("{:016x}", self.root_signature)),
            ),
            ("check", Json::bool(self.verified)),
            ("irreducible", Json::bool(self.irreducible)),
            ("kept_rules", Json::number(self.kept_rules)),
            ("total_rules", Json::number(self.total_rules)),
            ("core_program", Json::string(&self.core_program)),
        ])
    }
}

/// Classify every rule in a `.rhl` program as `Duplicate`, `Redundant`,
/// `Unwitnessed`, or `LoadBearing`.
pub fn simplify_program(source: &str) -> Result<SimplifyReport, String> {
    let program = parse_program(source).map_err(|err| err.to_string())?;
    let knowledge = evaluate(&program).map_err(|err| err.to_string())?;
    knowledge.proofs.verify()?;

    let want = model_signature(&knowledge);
    let witnesses = witness_counts(&knowledge)?;

    let source_lines: Vec<&str> = source.lines().collect();
    let rule_keys: Vec<String> = program
        .rules
        .iter()
        .map(|rule| rule_identity_key(&rule.head, &rule.body))
        .collect();
    let mut key_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for key in &rule_keys {
        *key_counts.entry(key.as_str()).or_insert(0) += 1;
    }

    let mut classifications = Vec::with_capacity(program.rules.len());
    for (rule, ident) in program.rules.iter().zip(rule_keys.iter()) {
        let drop = BTreeSet::from([rule.line]);
        let trial_source = without_lines(source, &drop);
        let same = match parse_program(&trial_source).and_then(|prog| {
            evaluate(&prog).map_err(|err| crate::syntax::ParseError {
                line: 0,
                message: err.to_string(),
            })
        }) {
            Ok(trial_knowledge) => {
                trial_knowledge.proofs.verify().is_ok() && model_signature(&trial_knowledge) == want
            }
            Err(_) => false,
        };

        let hit = witnesses.get(ident.as_str()).copied().unwrap_or(0);
        let state = if key_counts.get(ident.as_str()).copied().unwrap_or(0) > 1 {
            RuleState::Duplicate
        } else if hit > 0 && same {
            RuleState::Redundant
        } else if hit == 0 {
            RuleState::Unwitnessed
        } else {
            RuleState::LoadBearing
        };

        let rule_text = source_lines
            .get(rule.line.saturating_sub(1))
            .map(|line| line.trim().to_string())
            .unwrap_or_default();

        classifications.push(RuleClassification {
            line: rule.line,
            rule: rule_text,
            state,
            witnesses: hit,
            canonical_key: ident.clone(),
        });
    }

    let redundant_lines: BTreeSet<usize> = classifications
        .iter()
        .filter(|item| item.state == RuleState::Redundant)
        .map(|item| item.line)
        .collect();
    let joint_redundant_safe = if redundant_lines.is_empty() {
        true
    } else {
        let candidate = without_lines(source, &redundant_lines);
        parse_program(&candidate)
            .ok()
            .and_then(|prog| evaluate(&prog).ok())
            .is_some_and(|trial| trial.proofs.verify().is_ok() && model_signature(&trial) == want)
    };

    Ok(SimplifyReport {
        source: source.to_string(),
        pointwise_hash: want.0,
        facts: want.1,
        inferred: want.2,
        engine_rules: knowledge.stats.rules,
        engine_subsumed: knowledge.stats.subsumed_rules,
        joint_redundant_safe,
        rules: classifications,
    })
}

/// Pair [`ProofGraph::minimal`] with rule/fact filtering to emit the
/// irreducible core `.rhl` program for `query`.
pub fn minimal_for_query(source: &str, query: &str) -> Result<MinimalProgramReport, String> {
    let program = parse_program(source).map_err(|err| err.to_string())?;
    let knowledge = evaluate(&program).map_err(|err| err.to_string())?;
    knowledge.proofs.verify()?;

    let atom = parse_atom(query).map_err(|err| err.to_string())?;
    let is_ground = atom.args.iter().all(|term| !term.is_var());

    let roots: Vec<NodeId> = if is_ground {
        let ground_atom =
            ground(&atom, &BTreeMap::new()).ok_or_else(|| "query is not ground".to_string())?;
        match knowledge.answer(&ground_atom) {
            Answer::Proven { root, .. } => vec![root],
            Answer::Unknown { .. } => return Err(format!("query `{query}` is unknown")),
            Answer::Contradiction { .. } => {
                return Err(format!("query `{query}` is contradictory"));
            }
        }
    } else {
        let matches = knowledge.query(&atom).map_err(|err| err.to_string())?;
        if matches.is_empty() {
            return Err(format!("query `{query}` has no proven matches"));
        }
        matches.into_iter().map(|m| m.root).collect()
    };

    let mut minimal_graphs = Vec::with_capacity(roots.len());
    for root in &roots {
        let min = knowledge.proofs.minimal(*root)?;
        minimal_graphs.push(min);
    }

    let primary = &minimal_graphs[0];
    let supports_before = primary.supports_before;
    let supports_after = primary.supports_after;
    let root_signature = primary.root_signature;
    let all_verified = minimal_graphs.iter().all(|m| m.graph.verify().is_ok());
    let all_irreducible = minimal_graphs
        .iter()
        .all(|m| m.graph.is_irreducible(m.root));

    let mut needed_facts: BTreeSet<(String, String)> = BTreeSet::new();
    let mut needed_rule_indices: BTreeSet<usize> = BTreeSet::new();
    for min in &minimal_graphs {
        for node in &min.graph.nodes {
            match &node.support {
                Support::Fact(span) => {
                    needed_facts.insert((span.source.to_string(), node.atom.key()));
                }
                Support::Rule { rule, .. } => {
                    needed_rule_indices.insert(*rule);
                }
            }
        }
    }

    let core_program = build_core_program(
        source,
        &program,
        &knowledge,
        &needed_facts,
        &needed_rule_indices,
    );

    // Verify the emitted core program parses, evaluates, passes ProofGraph::verify,
    // and still proves the query.
    let core_parsed = parse_program(&core_program).map_err(|err| err.to_string())?;
    let core_knowledge = evaluate(&core_parsed).map_err(|err| err.to_string())?;
    core_knowledge.proofs.verify()?;

    if is_ground {
        let ground_atom =
            ground(&atom, &BTreeMap::new()).ok_or_else(|| "query is not ground".to_string())?;
        match core_knowledge.answer(&ground_atom) {
            Answer::Proven { root, .. } => {
                if !core_knowledge.proofs.is_irreducible(root) {
                    return Err("core program proof is not irreducible".to_string());
                }
                if core_knowledge.proofs.len() != supports_after {
                    return Err(format!(
                        "core program proof size {} != minimal supports_after {}",
                        core_knowledge.proofs.len(),
                        supports_after
                    ));
                }
            }
            _ => return Err("core program no longer proves query".to_string()),
        }
    } else {
        let core_matches = core_knowledge.query(&atom).map_err(|err| err.to_string())?;
        if core_matches.is_empty() {
            return Err("core program no longer proves open query".to_string());
        }
    }

    Ok(MinimalProgramReport {
        query: query.to_string(),
        supports_before,
        supports_after,
        root_signature,
        verified: all_verified,
        irreducible: all_irreducible,
        core_program,
        kept_rules: needed_rule_indices.len(),
        total_rules: program.rules.len(),
    })
}

fn build_core_program(
    source: &str,
    program: &Program,
    knowledge: &Knowledge,
    needed_facts: &BTreeSet<(String, String)>,
    needed_rule_indices: &BTreeSet<usize>,
) -> String {
    let aliases = TermAliases::from_aliases(&program.aliases);
    let mut keep_lines: BTreeSet<usize> = BTreeSet::new();

    for fact in &program.facts {
        if let Some(ground_atom) = ground(&aliases.canonical_atom(&fact.atom), &BTreeMap::new())
            && needed_facts.contains(&(fact.span.source.to_string(), ground_atom.key()))
        {
            keep_lines.insert(fact.line);
        }
    }
    for assumed in &program.assumptions {
        if let Some(ground_atom) = ground(&aliases.canonical_atom(&assumed.atom), &BTreeMap::new())
            && needed_facts.contains(&(assumed.span.source.to_string(), ground_atom.key()))
        {
            keep_lines.insert(assumed.line);
        }
    }
    for valid in &program.valids {
        if let Some(ground_atom) = ground(&aliases.canonical_atom(&valid.atom), &BTreeMap::new())
            && needed_facts.contains(&(valid.start.source.to_string(), ground_atom.key()))
        {
            keep_lines.insert(valid.line);
        }
    }

    // Keep one source rule per needed CanonicalRule index.
    let mut rule_by_span_and_key: BTreeMap<(String, String), usize> = BTreeMap::new();
    for rule in &program.rules {
        let canonical = aliases.canonical_rule(rule);
        let key = rule_identity_key(&canonical.head, &canonical.body);
        rule_by_span_and_key
            .entry((rule.span.source.to_string(), key))
            .or_insert(rule.line);
    }
    for &rule_idx in needed_rule_indices {
        if let Some(canonical_rule) = knowledge.canonical_rules().get(rule_idx) {
            let key = rule_identity_key(&canonical_rule.head, &canonical_rule.body);
            let mut matched = false;
            for span in &canonical_rule.spans {
                if let Some(&line) =
                    rule_by_span_and_key.get(&(span.source.to_string(), key.clone()))
                {
                    keep_lines.insert(line);
                    matched = true;
                    break;
                }
            }
            if !matched {
                // Fallback: match any source rule with the same canonical key.
                for rule in &program.rules {
                    let canonical = aliases.canonical_rule(rule);
                    if rule_identity_key(&canonical.head, &canonical.body) == key {
                        keep_lines.insert(rule.line);
                        break;
                    }
                }
            }
        }
    }

    let fact_or_rule_lines: BTreeSet<usize> = program
        .facts
        .iter()
        .map(|f| f.line)
        .chain(program.assumptions.iter().map(|f| f.line))
        .chain(program.valids.iter().map(|f| f.line))
        .chain(program.rules.iter().map(|r| r.line))
        .collect();

    let mut out = String::new();
    for (idx, line) in source.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        if fact_or_rule_lines.contains(&line_no) && !keep_lines.contains(&line_no) {
            continue;
        }
        out.push_str(line);
    }
    out
}

fn model_signature(knowledge: &Knowledge) -> (u64, usize, usize) {
    (
        knowledge.pointwise_hash(),
        knowledge.stats.facts,
        knowledge.stats.inferred,
    )
}

fn witness_counts(knowledge: &Knowledge) -> Result<BTreeMap<String, usize>, String> {
    let fold_view = FoldView::build(knowledge).map_err(|err| err.to_string())?;
    let mut counts = BTreeMap::new();
    for fold in &fold_view.folds {
        let canonical = knowledge
            .canonical_rules()
            .get(fold.rule)
            .ok_or_else(|| format!("missing canonical rule {}", fold.rule))?;
        let ident = rule_identity_key(&canonical.head, &canonical.body);
        *counts.entry(ident).or_insert(0) += fold.instances.len();
    }
    Ok(counts)
}

fn rule_identity_key(head: &Atom, body: &[Atom]) -> String {
    let mut body_keys: Vec<String> = body.iter().map(erased_atom_key).collect();
    body_keys.sort();
    format!("{}:-{}", erased_atom_key(head), body_keys.join(","))
}

fn erased_atom_key(atom: &Atom) -> String {
    let args = atom
        .args
        .iter()
        .map(|term| match term {
            Term::Const(name) => constant_key(name),
            Term::Var(_) => "*".to_string(),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}{}({})",
        if atom.negated { "!" } else { "" },
        atom.pred,
        args
    )
}

fn without_lines(source: &str, drop_lines: &BTreeSet<usize>) -> String {
    let mut out = String::with_capacity(source.len());
    for (idx, line) in source.split_inclusive('\n').enumerate() {
        let line_no = idx + 1;
        if !drop_lines.contains(&line_no) {
            out.push_str(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_four_states_and_refuses_unwitnessed_or_load_bearing() {
        let src = r#"
sort item.
pred p(item).
pred q(item).
pred r(item).
pred s(item).
pred t(item).
pred u(item).
pred dead(item).

fact @src("f1") p(a).
fact @src("f2") s(a).

rule @src("r1") q(?x) :- p(?x).
rule @src("r2") q(?y) :- p(?y).
rule @src("r3") r(?x) :- s(?x).
rule @src("r4") r(?x) :- p(?x).
rule @src("r5") dead(?x) :- u(?x).
rule @src("r6") t(?x) :- p(?x).
"#;
        let report = simplify_program(src).unwrap();
        let counts = report.counts();
        assert_eq!(counts.duplicate, 2);
        assert_eq!(counts.redundant, 1);
        assert_eq!(counts.unwitnessed, 1);
        assert_eq!(counts.load_bearing, 2);

        let r3 = report.rules.iter().find(|r| r.rule.contains("r3")).unwrap();
        assert_eq!(r3.state, RuleState::Redundant);
        assert!(report.check_deletion(r3.line).is_ok());

        let r6 = report.rules.iter().find(|r| r.rule.contains("r6")).unwrap();
        assert_eq!(r6.state, RuleState::LoadBearing);
        assert!(report.check_deletion(r6.line).is_err());

        let r5 = report.rules.iter().find(|r| r.rule.contains("r5")).unwrap();
        assert_eq!(r5.state, RuleState::Unwitnessed);
        assert!(report.check_deletion(r5.line).is_err());

        let compacted = report.render_compacted().unwrap();
        assert!(compacted.contains("r1"));
        assert!(!compacted.contains("r2"));
        assert!(compacted.contains("r5"));
        assert!(compacted.contains("r6"));
    }

    #[test]
    fn minimal_for_query_emits_irreducible_core() {
        let src = r#"
sort item.
pred p(item).
pred r(item).
pred q(item).
pred dead1(item).
pred dead2(item).
fact @src("a") p(x).
fact @src("b") r(x).
fact @src("c") dead1(y).
rule @src("r1") q(?x) :- p(?x), r(?x).
rule @src("r2") dead2(?x) :- dead1(?x).
"#;
        let min = minimal_for_query(src, "q(x)").unwrap();
        assert_eq!(min.supports_before, 5);
        assert_eq!(min.supports_after, 3);
        assert!(min.verified);
        assert!(min.irreducible);
        assert_eq!(min.kept_rules, 1);
        assert_eq!(min.total_rules, 2);
        assert!(min.core_program.contains("r1"));
        assert!(!min.core_program.contains("r2"));
        assert!(!min.core_program.contains("dead1(y)"));
    }

    #[test]
    fn an_empty_simplify_report_formats_and_serializes() {
        let report = SimplifyReport {
            source: String::new(),
            rules: Vec::new(),
            engine_rules: 0,
            engine_subsumed: 0,
            joint_redundant_safe: true,
            pointwise_hash: 0,
            facts: 0,
            inferred: 0,
        };
        let text = report.format_text();
        assert!(text.contains("0 rules"), "{text}");
        let json = report.to_json();
        assert!(json.render().contains("\"facts\":0"));
        let minimal = MinimalProgramReport {
            query: "p(a)".to_string(),
            supports_before: 1,
            supports_after: 1,
            root_signature: 0,
            verified: true,
            irreducible: true,
            core_program: String::new(),
            kept_rules: 0,
            total_rules: 0,
        };
        assert!(minimal.to_json().render().contains("\"query\":\"p(a)\""));
    }
}
