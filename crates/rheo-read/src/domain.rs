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
    }
    out.into_values().collect()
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
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir()))
                .expect("wordnet"),
        )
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
        let pack =
            bootstrap_aliases("taxonomy", "taxonomy.md", text, &wordnet).expect("a pack");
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
