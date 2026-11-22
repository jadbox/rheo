//! `anno` candidate adapter: heuristic NER and rule-based coreference.
//!
//! `default-features = false`: no ONNX, no native inference runtime, no model
//! downloads. These are candidates; the exact gate still decides.

use crate::reader::{pages, sentences};
use anno::backends::coref::simple::{CorefConfig, SimpleCorefResolver};
use anno::{EntityType, Model, StackedNER};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NlpMention {
    pub surface: String,
    pub kind: String,
    pub page: usize,
    pub sentence: String,
    pub canonical: String,
}

pub fn annotate(text: &str) -> Vec<NlpMention> {
    let model = StackedNER::default();
    let resolver = SimpleCorefResolver::new(CorefConfig::default());
    let mut out = Vec::new();
    for page in pages(text) {
        let entities = model.extract_entities(&page.text, None).unwrap_or_default();
        let entities: Vec<anno::Entity> = entities
            .into_iter()
            .filter(|entity| {
                matches!(
                    entity.entity_type,
                    EntityType::Person | EntityType::Organization | EntityType::Location
                )
            })
            .collect();
        let resolved = resolver.resolve_entities(&entities);
        let page_sentences = sentences(&page.text);
        for entity in resolved {
            let Some(sentence) = page_sentences
                .iter()
                .find(|sentence| sentence.contains(&entity.text))
                .cloned()
            else {
                continue;
            };
            let canonical = entity
                .canonical_id
                .map(|id| format!("nlp_{id:?}"))
                .unwrap_or_else(|| normalize(&entity.text));
            out.push(NlpMention {
                surface: entity.text.clone(),
                kind: kind(&entity.entity_type),
                page: page.number,
                sentence,
                canonical,
            });
        }
    }
    out
}

fn kind(kind: &EntityType) -> String {
    match kind {
        EntityType::Person => "person",
        EntityType::Organization => "group",
        EntityType::Location => "place",
        _ => "unknown",
    }
    .to_string()
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == ' ' {
                ch
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_is_available_without_onnx() {
        let result = annotate("Sophie Wilson designed the ARM processor. She worked at IBM.");
        assert!(!result.is_empty(), "{result:?}");
    }
}
