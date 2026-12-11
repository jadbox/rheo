//! S3.1: bootstrap a domain pack from a document's attested definitions.
//!
//! The pack law lives in `rheo_reason::domain_pack`; this module is the prose
//! projection. An admitted definitional claim `X is Y` becomes an `is_a` alias
//! with the claim's own citation, so the same bootstrap serves any domain: no
//! engine code names the subject, the predicate, or the document.

use crate::graph;
use crate::index;
use crate::wordnet::WordNet;
use rheo_reason::domain_pack::{Alias, DomainPack};
use std::collections::BTreeMap;

/// The admitted definitional claims, one alias per `(from, to)` and cited by
/// the first page that stated it. A repeated definition is one atom with many
/// spans (rule 8), so the pack keeps the first citation.
pub fn aliases(label: &str, text: &str, wordnet: &WordNet) -> Vec<Alias> {
    let index = index::build_filtered(text, None, Some(wordnet));
    let report = graph::build(text, &index, wordnet);
    let mut out: BTreeMap<(String, String), Alias> = BTreeMap::new();
    for claim in &report.claims {
        if claim.status != "admitted" || claim.pattern != "definition" {
            continue;
        }
        out.entry((claim.subject.clone(), claim.object.clone()))
            .or_insert_with(|| Alias {
                from: claim.subject.clone(),
                to: claim.object.clone(),
                span: format!("{label}:p{}", claim.page),
            });
        // A guide may pack several definitions into one sentence's object
        // (`Geometry and light are dual faces: a surface is a distinction, a
        // field is its flux, a camera is an observer idempotent`). The graph
        // stores the object without its punctuation, so the clauses are read
        // by their article-anchored subjects: each `X is Y` inside the object
        // is an alias of its own.
        for (from, to) in appositive_aliases(&claim.object) {
            out.entry((from.clone(), to.clone()))
                .or_insert_with(|| Alias {
                    from,
                    to,
                    span: format!("{label}:p{}", claim.page),
                });
        }
    }
    out.into_values().collect()
}

/// The `X is Y` clauses packed into one definition object. The first clause's
/// subject is the object's leading phrase; every later subject is the
/// article-anchored tail of its segment (`a field`, `a camera`), and the
/// preceding clause's object stops where that subject starts.
fn appositive_aliases(object: &str) -> Vec<(String, String)> {
    let segments: Vec<&str> = object.split(" is ").collect();
    if segments.len() < 2 {
        return Vec::new();
    }
    let article_tail = |text: &str| -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        let at = words
            .iter()
            .rposition(|word| matches!(*word, "a" | "an" | "the"))
            .unwrap_or(0);
        words[at..].join(" ")
    };
    // Every segment but the last ends at an `is`, so its subject is its own
    // article-anchored tail; the last segment is a clause's object.
    let subjects: Vec<String> = segments
        .iter()
        .map(|segment| article_tail(segment))
        .collect();
    let mut out = Vec::new();
    for (index, subject) in subjects.iter().enumerate().take(segments.len() - 1) {
        // The segment after the last subject is the final object itself; an
        // earlier one carries the next clause's subject as well.
        let object = if index + 2 == segments.len() {
            segments[index + 1].trim().to_string()
        } else {
            let next = &subjects[index + 1];
            let rest = segments[index + 1].trim();
            rest.strip_suffix(next.as_str())
                .unwrap_or(rest)
                .trim()
                .to_string()
        };
        // The first segment's words are the subject only when it carries no
        // `is`; otherwise it is the first clause's own subject phrase.
        let subject = subject
            .trim()
            .trim_start_matches("a ")
            .trim_start_matches("an ")
            .trim_start_matches("the ")
            .trim()
            .trim_end_matches('.')
            .to_string();
        // An article is not part of the distinction the pack names.
        let object = object
            .trim_end_matches('.')
            .trim_start_matches("a ")
            .trim_start_matches("an ")
            .trim_start_matches("the ")
            .trim()
            .to_string();
        if subject.is_empty() || object.is_empty() {
            continue;
        }
        if subject.split_whitespace().count() > 4 {
            continue;
        }
        out.push((subject, object));
    }
    out
}

/// Compile the pack for a document. The same call serves every domain; the
/// document supplies the aliases and the citations, and the pack supplies the
/// hash and the one program.
pub fn bootstrap_aliases(
    name: &str,
    label: &str,
    text: &str,
    wordnet: &WordNet,
) -> Result<DomainPack, String> {
    DomainPack::compile(name, &aliases(label, text, wordnet), &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn wordnet() -> Option<WordNet> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            return None;
        }
        Some(
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet"),
        )
    }

    /// A guide may pack three definitions into one object; the clause chain
    /// is read by its article-anchored subjects.
    #[test]
    fn an_appositive_definition_object_reads_its_clauses() {
        let object = "dual explicate faces a surface is a distinction a field is its flux a camera is an observer idempotent";
        let aliases = appositive_aliases(object);
        assert!(
            aliases.contains(&("surface".to_string(), "distinction".to_string())),
            "{aliases:?}"
        );
        assert!(
            aliases.contains(&("field".to_string(), "its flux".to_string())),
            "{aliases:?}"
        );
        assert!(
            aliases.contains(&("camera".to_string(), "observer idempotent".to_string())),
            "{aliases:?}"
        );
    }

    #[test]
    fn a_definitional_document_bootstraps_its_aliases() {
        let Some(wordnet) = wordnet() else {
            return;
        };
        let text = "A dog is a mammal. A mammal is an animal.";
        let aliases = aliases("taxonomy.md", text, &wordnet);
        assert!(
            aliases
                .iter()
                .any(|alias| alias.from == "dog" && alias.to == "mammal"),
            "{aliases:?}"
        );
        let pack = bootstrap_aliases("taxonomy", "taxonomy.md", text, &wordnet).expect("a pack");
        assert!(pack.check());
        let knowledge = rheo_reason::evaluate(&pack.program().expect("program")).expect("eval");
        let query =
            rheo_reason::GroundAtom::new("is_a", vec!["dog".to_string(), "mammal".to_string()]);
        assert!(matches!(
            knowledge.answer(&query),
            rheo_reason::Answer::Proven { .. }
        ));
    }
}
