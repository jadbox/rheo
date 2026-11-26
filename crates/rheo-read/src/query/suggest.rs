//! Ledger-grounded suggestions (`Hypothesized` projections, never `Observed`).
//!
//! Two projections of one law:
//! - **S1 (`queries` / `for_unknown`):** derive candidate questions from the
//!   document's `FieldReport`, `IndexReport`, and `GraphReport`, and keep only
//!   candidates that actually answer with citations through `reply_with_text`.
//! - **S2 (`for_reply`):** inspect cited `Verdict::Passages` rows for attested
//!   command/code templates, instantiate any user-quoted literal (`"hello cat"`)
//!   into redirection/stdin slots, and record the exact `basis` (`src:p…`) plus
//!   every unattested `substitution`.

use super::{
    Reply, Verdict, extract_quotes, extract_unattested_target, reply_with_text, strip_how_to_prefix,
};
use crate::field::FieldReport;
use crate::graph::GraphReport;
use crate::index::IndexReport;
use crate::query::reply::Evidence;
use crate::reader::{pages, tokenize};
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub kind: &'static str,
    pub text: String,
    pub reason: String,
    pub basis: Vec<Evidence>,
    pub substitutions: Vec<String>,
}

/// S1: concrete, answerable questions grounded in the document's own ledger.
/// Every returned suggestion is verified against `reply_with_text`.
pub fn queries(
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: &str,
    limit: usize,
) -> Vec<Suggestion> {
    let candidates = gather_candidates(index, graph, document);
    verify_candidates(candidates, index, graph, wordnet, document, limit)
}

/// S1 on failure: rank verified ledger queries by token overlap with the
/// unanswered question, then fill up to `limit` with top verified queries.
pub fn for_unknown(
    question: &str,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: &str,
    limit: usize,
) -> Vec<Suggestion> {
    let q_tokens: BTreeSet<String> = tokenize(&question.to_lowercase())
        .into_iter()
        .filter(|token| {
            token.len() > 2
                && !crate::reader::stopword(token)
                && !matches!(
                    token.as_str(),
                    "how"
                        | "what"
                        | "who"
                        | "whom"
                        | "whose"
                        | "which"
                        | "where"
                        | "when"
                        | "why"
                        | "many"
                        | "much"
                        | "does"
                        | "did"
                )
        })
        .collect();
    let mut candidates = gather_candidates(index, graph, document);
    candidates.sort_by_key(|(prompt, _)| {
        let p_tokens: BTreeSet<String> = tokenize(&prompt.to_lowercase()).into_iter().collect();
        let overlap = p_tokens.intersection(&q_tokens).count();
        std::cmp::Reverse(overlap)
    });
    verify_candidates(candidates, index, graph, wordnet, document, limit)
}

/// S2: instantiate attested command/code templates from cited `Passages` rows.
/// Never invents a template from un-cited pages; always records `basis` and
/// any unattested `substitutions`.
pub fn for_reply(
    question: &str,
    reply: &Reply,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: &str,
    limit: usize,
) -> Vec<Suggestion> {
    if reply.verdict.is_failure() {
        return for_unknown(question, index, graph, wordnet, document, limit);
    }
    let Verdict::Passages { .. } = &reply.verdict else {
        return Vec::new();
    };
    let cited = reply.rows();
    if cited.is_empty() {
        return Vec::new();
    }
    let all_pages = pages(document);
    let page_map: BTreeMap<usize, String> = all_pages
        .iter()
        .map(|page| (page.number, page.text.clone()))
        .collect();
    let quotes = extract_quotes(question);
    let mut unattested: Vec<String> = quotes
        .into_iter()
        .filter(|q| {
            let needle = q.to_lowercase();
            !page_map
                .values()
                .any(|text| text.to_lowercase().contains(&needle))
        })
        .collect();
    let q_lower = question.to_lowercase();
    if let Some(body) = strip_how_to_prefix(&q_lower) {
        let mut tokens = tokenize(body);
        if tokens.len() >= 4
            && matches!(
                tokens[tokens.len() - 2].as_str(),
                "in" | "on" | "under" | "using"
            )
            && !matches!(tokens[tokens.len() - 1].as_str(), "a" | "an" | "the")
        {
            tokens.truncate(tokens.len() - 2);
        }
        if let Some((_, target)) = extract_unattested_target(question, &tokens, &all_pages)
            && !unattested.contains(&target)
        {
            unattested.push(target);
        }
    }

    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for evidence in &cited {
        let Some(page_text) = page_map.get(&evidence.page) else {
            continue;
        };
        for template in extract_templates(&evidence.quote, page_text) {
            let (text, reason, subs) = instantiate_template(&template, &unattested, evidence.page);
            if seen.insert(text.clone()) {
                out.push(Suggestion {
                    kind: "template",
                    text,
                    reason,
                    basis: vec![evidence.clone()],
                    substitutions: subs,
                });
            }
        }
    }
    out.sort_by_key(|item| std::cmp::Reverse(!item.substitutions.is_empty()));
    out.truncate(limit);
    out
}

fn gather_candidates(
    index: &IndexReport,
    graph: &GraphReport,
    document: &str,
) -> Vec<(String, String)> {
    let field = FieldReport::build(index, graph, document);
    let mut candidates: Vec<(String, String)> = Vec::new();
    let mut seen_prompts = BTreeSet::new();
    let mut push = |prompt: String, reason: String| {
        if seen_prompts.insert(prompt.to_lowercase()) {
            candidates.push((prompt, reason));
        }
    };

    // Interleave definitions, entities, kinds, and scoped queries so small
    // `--limit` values show the breadth of the ledger.
    let mut defs: Vec<(String, String)> = Vec::new();
    for region in &field.regions {
        for site in &region.definitions {
            if is_clean_def_term(&site.term) {
                defs.push((
                    format!("What is {}?", site.term),
                    format!("attested definition on p{}", site.page),
                ));
            }
        }
    }
    let mut entities: Vec<_> = index
        .admitted()
        .filter(|entity| !entity.display.contains(['\'', '’']))
        .collect();
    entities.sort_by(|a, b| {
        b.mentions
            .len()
            .cmp(&a.mentions.len())
            .then(a.display.cmp(&b.display))
    });
    let ent_prompts: Vec<(String, String)> = entities
        .into_iter()
        .take(6)
        .map(|entity| {
            (
                format!("Who is {}?", entity.display),
                format!("admitted entity ({} mentions)", entity.mentions.len()),
            )
        })
        .collect();

    let mut kind_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for event in graph.admitted() {
        *kind_counts.entry(event.kind.as_str()).or_default() += 1;
    }
    let mut ranked_kinds: Vec<(&str, usize)> = kind_counts.into_iter().collect();
    ranked_kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let kind_prompts: Vec<(String, String)> = ranked_kinds
        .iter()
        .take(6)
        .map(|(kind, count)| {
            (
                format!("How many {kind} events?"),
                format!("attested kind ({count} events)"),
            )
        })
        .collect();

    let mut scoped_prompts = Vec::new();
    if let Some(scope) = index.structure.first()
        && let Some((kind, _)) = ranked_kinds.first()
    {
        scoped_prompts.push((
            format!(
                "How many {kind} events in {} {}?",
                scope.level, scope.number
            ),
            format!("scoped to {} {}", scope.level, scope.number),
        ));
    }

    for round in 0..6 {
        if let Some((p, r)) = defs.get(round) {
            push(p.clone(), r.clone());
        }
        if let Some((p, r)) = ent_prompts.get(round) {
            push(p.clone(), r.clone());
        }
        if let Some((p, r)) = kind_prompts.get(round) {
            push(p.clone(), r.clone());
        }
        if let Some((p, r)) = scoped_prompts.get(round) {
            push(p.clone(), r.clone());
        }
    }

    candidates
}

fn verify_candidates(
    candidates: Vec<(String, String)>,
    index: &IndexReport,
    graph: &GraphReport,
    wordnet: &WordNet,
    document: &str,
    limit: usize,
) -> Vec<Suggestion> {
    let mut verified = Vec::new();
    for (prompt, reason) in candidates {
        let Ok(reply) = reply_with_text(&prompt, index, graph, wordnet, None, Some(document))
        else {
            continue;
        };
        if reply.verdict.status() != "answer" {
            continue;
        }
        let mut basis = reply.rows();
        if basis.is_empty() {
            continue;
        }
        basis.truncate(2);
        verified.push(Suggestion {
            kind: "query",
            text: prompt,
            reason,
            basis,
            substitutions: Vec::new(),
        });
        if verified.len() >= limit {
            break;
        }
    }
    verified
}

fn is_clean_def_term(term: &str) -> bool {
    let words: Vec<String> = tokenize(term);
    if words.is_empty() || words.len() > 4 {
        return false;
    }
    !words.iter().any(|w| {
        matches!(
            w.as_str(),
            "who" | "whom" | "whose" | "which" | "that" | "what" | "him" | "her" | "them" | "it"
        )
    })
}

/// Extract literal command/code lines from a cited passage (or the immediately
/// following lines on the same page when the passage introduces a code block).
fn extract_templates(quote: &str, page_text: &str) -> Vec<String> {
    let mut lines: Vec<&str> = quote.lines().map(str::trim).collect();
    if let Some(pos) = page_text.find(quote.lines().next().unwrap_or(quote).trim()) {
        let before = &page_text[..pos];
        for prev in before.lines().rev().take(3) {
            let trimmed = prev.trim();
            if is_code_template(trimmed) {
                lines.push(trimmed);
            }
        }
        let tail = &page_text[pos..];
        for extra in tail.lines().skip(quote.lines().count()).take(14) {
            let trimmed = extra.trim();
            if trimmed.is_empty() {
                continue;
            }
            lines.push(trimmed);
        }
    }
    let mut out = Vec::new();
    for line in lines {
        if is_code_template(line) {
            let cleaned = line.strip_prefix("$ ").unwrap_or(line).trim().to_string();
            if !cleaned.is_empty() && !out.contains(&cleaned) {
                out.push(cleaned);
            }
        } else if let Some(inline) = extract_inline_macro(line)
            && !out.contains(&inline)
        {
            out.push(inline);
        }
    }
    out
}

fn extract_inline_macro(line: &str) -> Option<String> {
    let start = line.find("vec![")?;
    let rest = &line[start..];
    let end = rest.find(']')?;
    Some(rest[..=end].to_string())
}

fn is_code_template(line: &str) -> bool {
    if line.len() < 4 || line.len() > 120 {
        return false;
    }
    if line.starts_with("</") {
        return false;
    }
    if line.starts_with("$ ")
        || line.starts_with("cat >")
        || line.starts_with("cat >>")
        || line.starts_with("cd ")
        || line.starts_with("cd:")
        || line.starts_with("echo ")
        || line.starts_with("chmod ")
        || line.starts_with("let ")
        || line.starts_with("var ")
        || line.starts_with("const ")
        || line.starts_with("vec![")
        || (line.starts_with('<') && line.ends_with('>') && line.contains(' '))
    {
        return true;
    }
    // Single-line redirection command (`date > now`, `command > filename`)
    let tokens: Vec<&str> = line.split_whitespace().collect();
    tokens.len() >= 3
        && tokens.len() <= 6
        && tokens.iter().any(|t| matches!(*t, ">" | ">>"))
        && !line.ends_with('.')
}

fn instantiate_template(
    template: &str,
    unattested: &[String],
    page: usize,
) -> (String, String, Vec<String>) {
    if let Some(payload) = unattested.first() {
        let lower = template.to_lowercase();
        if lower.starts_with("cd:") || lower.starts_with("cd ") {
            return (
                format!("cd {payload}"),
                format!("instantiated from attested `{template}` on p{page}"),
                vec![payload.clone()],
            );
        }
        if lower.starts_with("cat >") || lower.starts_with("cat >>") {
            let target = template
                .split_whitespace()
                .nth(2)
                .unwrap_or("file")
                .trim_start_matches('$');
            let target = if target.is_empty() || target.contains("msgfile") {
                "file"
            } else {
                target
            };
            let instantiated = format!("cat > {target} <<'EOF'\n{payload}\nEOF");
            return (
                instantiated,
                format!("instantiated from attested `{template}` on p{page}"),
                vec![payload.clone()],
            );
        }
        if template.contains(" > ") {
            let target = template
                .split(" > ")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .unwrap_or("file");
            let instantiated = format!("printf '%s\\n' \"{payload}\" > {target}");
            return (
                instantiated,
                format!("instantiated from attested redirection `{template}` on p{page}"),
                vec![payload.clone()],
            );
        }
    }
    (
        template.to_string(),
        format!("attested template on p{page}"),
        Vec::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::GraphReport;
    use crate::index::IndexReport;

    #[test]
    fn an_empty_document_yields_no_suggestions() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let index = IndexReport {
            document_hash: 0,
            pages: 0,
            sentences: 0,
            entities: Vec::new(),
            identity_candidates: Vec::new(),
            terms: Vec::new(),
            pronouns: Vec::new(),
            structure: Vec::new(),
        };
        let graph = GraphReport {
            document_hash: 0,
            events: Vec::new(),
            claims: Vec::new(),
        };
        assert!(queries(&index, &graph, &wordnet, "", 5).is_empty());
    }
}
