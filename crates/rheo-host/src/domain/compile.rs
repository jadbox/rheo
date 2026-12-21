//! Candidate-to-pack compilation: lexicon and theory modes share one path.

use super::{
    Concept, DomainCandidate, DomainLaw, DomainProvenance, DomainScope, calls, normalize_id,
};
use rheo_reason::domain_pack::{DomainPack, Fact, PackParts, Relation, RuleDecl, Term as PackTerm};
use std::collections::BTreeMap;

fn first_provenance(candidate: &DomainCandidate) -> Result<&DomainProvenance, String> {
    candidate
        .provenance
        .first()
        .ok_or_else(|| "candidate has no provenance".to_string())
}

fn rule_predicates(rule: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = calls(rule)
        .into_iter()
        .filter(|(name, _)| !rheo_reason::domain_pack::is_builtin_relation(name))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackMode {
    Lexicon,
    Domain,
}

/// Compile a candidate through one pack path. Lexicon mode preserves typed
/// terms/relations without laws; Domain mode enforces the theory laws,
/// anchored-head/rule checks, lawful derivation, and every rule-head
/// derivation. One compiler means the two modes cannot drift.
fn compile_candidate_pack(
    candidate: &DomainCandidate,
    mode: PackMode,
) -> Result<DomainPack, String> {
    let provenance = first_provenance(candidate)?;
    let span = format!("{}:{}", provenance.source, provenance.locator);
    if candidate.concepts.is_empty() {
        return Err("no_typed_vocabulary".to_string());
    }
    if mode == PackMode::Domain {
        if candidate.laws.is_empty() {
            return Err(if matches!(candidate.scope, DomainScope::Scoped { .. }) {
                "description_only".to_string()
            } else {
                "no_laws".to_string()
            });
        }
        for law in &candidate.laws {
            if law.formula.trim().is_empty() {
                return Err("empty_law".to_string());
            }
            if let Some((left, right)) = law.formula.split_once('=')
                && left.trim() == right.trim()
            {
                return Err("tautology".to_string());
            }
            if law.kind == "rule" && !law.formula.contains(":-") {
                return Err("malformed_rule".to_string());
            }
        }
        if generic_domain_kind(&candidate.kind) {
            return Err("untyped_domain_head".to_string());
        }
        if !candidate
            .laws
            .iter()
            .any(|law| law_is_anchored(&candidate.name, &candidate.kind, &candidate.concepts, law))
        {
            return Err("unanchored_theory".to_string());
        }
    }
    let terms: Vec<PackTerm> = candidate
        .concepts
        .iter()
        .map(|concept| PackTerm {
            name: concept.name.clone(),
            kind: concept.kind.clone(),
            span: span.clone(),
        })
        .collect();
    let mut relation_decls: BTreeMap<String, usize> = BTreeMap::new();
    let mut facts: Vec<Fact> = Vec::new();
    for relation in &candidate.relations {
        let pred = normalize_id(&relation.kind);
        if pred.is_empty() {
            continue;
        }
        relation_decls.entry(pred.clone()).or_insert(2);
        facts.push(Fact {
            pred,
            args: vec![relation.from.clone(), relation.to.clone()],
            span: span.clone(),
        });
    }
    for fact in &candidate.facts {
        let pred = normalize_id(&fact.pred);
        if pred.is_empty() || fact.args.is_empty() {
            continue;
        }
        relation_decls
            .entry(pred.clone())
            .or_insert(fact.args.len());
        facts.push(Fact {
            pred,
            args: fact.args.clone(),
            span: span.clone(),
        });
    }
    let mut rules: Vec<RuleDecl> = Vec::new();
    if mode == PackMode::Domain {
        for law in &candidate.laws {
            if law.kind == "rule" {
                let text = law.formula.trim().trim_end_matches('.').to_string();
                for (pred, arity) in rule_predicates(&text) {
                    relation_decls.entry(pred).or_insert(arity);
                }
                rules.push(RuleDecl {
                    text,
                    span: span.clone(),
                    premise: String::new(),
                    conclusion: String::new(),
                });
            }
            facts.push(Fact {
                pred: "holds_law".to_string(),
                args: vec![candidate.name.clone(), law.name.clone()],
                span: span.clone(),
            });
        }
        relation_decls.insert("holds_law".to_string(), 2);
        relation_decls.insert("lawful".to_string(), 1);
        rules.push(RuleDecl {
            text: "lawful(?x) :- holds_law(?x, ?law)".to_string(),
            span: span.clone(),
            premise: String::new(),
            conclusion: String::new(),
        });
    }
    let relations: Vec<Relation> = relation_decls
        .into_iter()
        .map(|(name, arity)| Relation {
            name,
            arity,
            span: span.clone(),
        })
        .collect();
    let pack_name = match mode {
        PackMode::Lexicon => format!("lexicon-{}", candidate.name),
        PackMode::Domain => format!("domain-{}", candidate.name),
    };
    let pack = DomainPack::compile_parts(
        &pack_name,
        &PackParts {
            terms: &terms,
            relations: &relations,
            facts: &facts,
            rules: &rules,
            ..PackParts::default()
        },
    )
    .map_err(|_| "malformed_pack".to_string())?;
    let parsed = DomainPack::parse(&pack.to_text())?;
    if !parsed.check() || parsed.hash != pack.hash {
        return Err("pack_round_trip".to_string());
    }
    if mode == PackMode::Lexicon {
        return Ok(pack);
    }
    if !pack.derives("lawful", &[candidate.name.as_str()]) {
        return Err("no_derivation".to_string());
    }
    let names: Vec<&str> = candidate
        .concepts
        .iter()
        .map(|concept| concept.name.as_str())
        .collect();
    let mut witness_pairs: Vec<(&str, &str)> = Vec::new();
    for relation in &candidate.relations {
        witness_pairs.push((relation.from.as_str(), relation.to.as_str()));
    }
    for fact in &candidate.facts {
        if fact.args.len() >= 2 {
            witness_pairs.push((fact.args[0].as_str(), fact.args[1].as_str()));
        }
    }
    for concept in &candidate.concepts {
        witness_pairs.push((concept.name.as_str(), concept.kind.as_str()));
    }
    witness_pairs.sort();
    witness_pairs.dedup();
    for law in candidate.laws.iter().filter(|law| law.kind == "rule") {
        let head = law.formula.split(":-").next().unwrap_or("").trim();
        let Some(pred) = head.split('(').next().map(normalize_id) else {
            return Err("malformed_rule".to_string());
        };
        let arity = head
            .find('(')
            .and_then(|at| {
                let tail = &head[at..];
                tail.rfind(')').map(|end| &tail[1..end])
            })
            .map(|args| {
                if args.trim().is_empty() {
                    0
                } else {
                    args.matches(',').count() + 1
                }
            })
            .unwrap_or(0);
        let mut derived = false;
        if arity == 0 {
            derived = pack.derives(&pred, &[]);
        } else if arity == 1 {
            for name in &names {
                if pack.derives(&pred, &[name]) {
                    derived = true;
                    break;
                }
            }
        } else if arity == 2 {
            for (left, right) in &witness_pairs {
                if pack.derives(&pred, &[left, right]) {
                    derived = true;
                    break;
                }
            }
            if !derived && names.len() <= 32 {
                'outer: for left in &names {
                    for right in &names {
                        if pack.derives(&pred, &[left, right]) {
                            derived = true;
                            break 'outer;
                        }
                    }
                }
            }
        }
        if !derived {
            return Err(format!("no_derivation:{pred}"));
        }
    }
    if !matches!(candidate.scope, DomainScope::Scoped { .. })
        && !candidate.licensed_quotes.is_empty()
        && candidate
            .licensed_quotes
            .iter()
            .any(|quote| quote.license.trim().is_empty())
    {
        return Err("unlicensed_source".to_string());
    }
    Ok(pack)
}

pub(super) fn build_lexicon_pack(candidate: &DomainCandidate) -> Result<DomainPack, String> {
    compile_candidate_pack(candidate, PackMode::Lexicon)
}

pub(super) fn generic_domain_kind(kind: &str) -> bool {
    matches!(
        kind,
        "entity" | "thing" | "example" | "great_example" | "term" | "word" | "concept"
    )
}

fn formula_has_ident(formula: &str, ident: &str) -> bool {
    if ident.len() < 2 {
        return false;
    }
    let lower = ident.to_ascii_lowercase();
    formula.match_indices(&lower).any(|(at, _)| {
        let before = formula[..at].chars().next_back();
        let after = formula[at + lower.len()..].chars().next();
        let boundary = |ch: Option<char>| ch.is_none_or(|ch| !ch.is_alphanumeric() && ch != '_');
        boundary(before) && boundary(after)
    })
}

/// A domain law must be about the candidate's named head or a declared
/// non-generic concept/kind. Rule-local prose terms are not anchors; matching
/// is identifier-bounded so concept `a`/`x` cannot match a letter in a word.
pub(super) fn law_is_anchored(
    name: &str,
    kind: &str,
    concepts: &[Concept],
    law: &DomainLaw,
) -> bool {
    let formula = law.formula.to_ascii_lowercase();
    if formula_has_ident(&formula, name)
        || (!generic_domain_kind(kind) && formula_has_ident(&formula, kind))
    {
        return true;
    }
    concepts.iter().any(|concept| {
        !generic_domain_kind(&concept.kind)
            && (formula_has_ident(&formula, &concept.name)
                || formula_has_ident(&formula, &concept.kind))
    })
}

pub(super) fn build_domain_pack(candidate: &DomainCandidate) -> Result<DomainPack, String> {
    compile_candidate_pack(candidate, PackMode::Domain)
}
