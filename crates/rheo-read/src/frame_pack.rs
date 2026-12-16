//! Declared lexical pack for clause frames: attribute values, predicate
//! attributes, event role aliases, term aliases, and kinds.
//!
//! The table is authored data (`corpora/packs/frames.tsv`), included at build
//! time. It is exact lookup only: no stemming, similarity, or embedding.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Default)]
pub struct FramePack {
    /// value -> attributes (`brown -> color`).
    attributes_of_value: BTreeMap<String, BTreeSet<String>>,
    /// attribute -> values.
    values_of_attribute: BTreeMap<String, BTreeSet<String>>,
    /// predicate lemma -> attribute (`weigh -> weight`).
    attribute_of_predicate: BTreeMap<String, String>,
    /// role alias -> canonical role.
    canonical_role: BTreeMap<String, String>,
    /// term alias -> canonical term.
    canonical_term: BTreeMap<String, String>,
    /// kind -> declared members.
    members_of_kind: BTreeMap<String, BTreeSet<String>>,
    /// member -> declared kinds.
    kinds_of_member: BTreeMap<String, BTreeSet<String>>,
}

const PACK_TEXT: &str = include_str!("../../../corpora/packs/frames.tsv");

fn static_pack() -> &'static FramePack {
    static PACK: OnceLock<FramePack> = OnceLock::new();
    PACK.get_or_init(FramePack::default_pack)
}

impl FramePack {
    pub fn default_pack() -> Self {
        Self::parse(PACK_TEXT).expect("declared frame pack")
    }

    /// The process-wide declared pack.
    pub fn declared() -> &'static Self {
        static_pack()
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut pack = Self::default();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 3 {
                return Err(format!(
                    "frames.tsv:{}: expected kind, left, right",
                    index + 1
                ));
            }
            let kind = fields[0].trim().to_lowercase();
            let left = fields[1].trim().to_lowercase();
            let right = fields[2].trim().to_lowercase();
            if left.is_empty() || right.is_empty() {
                return Err(format!(
                    "frames.tsv:{}: empty left or right",
                    index + 1
                ));
            }
            match kind.as_str() {
                "attribute" => {
                    pack.attributes_of_value
                        .entry(left.clone())
                        .or_default()
                        .insert(right.clone());
                    pack.values_of_attribute
                        .entry(right)
                        .or_default()
                        .insert(left);
                }
                "predicate" => {
                    pack.attribute_of_predicate.insert(left, right);
                }
                "role" => {
                    pack.canonical_role.insert(left, right);
                }
                "alias" => {
                    pack.canonical_term.insert(left, right);
                }
                "kind" => {
                    pack.members_of_kind
                        .entry(left.clone())
                        .or_default()
                        .insert(right.clone());
                    pack.kinds_of_member.entry(right).or_default().insert(left);
                }
                other => {
                    return Err(format!(
                        "frames.tsv:{}: unknown kind `{other}`",
                        index + 1
                    ));
                }
            }
        }
        Ok(pack)
    }

    pub fn value_has_attribute(&self, value: &str, attribute: &str) -> bool {
        let value = value.trim().to_lowercase();
        let attribute = attribute.trim().to_lowercase();
        self.attributes_of_value
            .get(&value)
            .is_some_and(|attributes| attributes.contains(&attribute))
    }

    pub fn attribute_of_predicate(&self, predicate: &str) -> Option<&str> {
        self.attribute_of_predicate
            .get(&predicate.trim().to_lowercase())
            .map(String::as_str)
    }

    pub fn role(&self, role: &str) -> String {
        let role = role.trim().to_lowercase();
        self.canonical_role.get(&role).cloned().unwrap_or(role)
    }

    pub fn canonical(&self, term: &str) -> String {
        let term = term.trim().to_lowercase();
        self.canonical_term.get(&term).cloned().unwrap_or(term)
    }

    pub fn member_of_kind(&self, term: &str, kind: &str) -> bool {
        let term = self.canonical(term);
        let kind = kind.trim().to_lowercase();
        self.kinds_of_member
            .get(&term)
            .is_some_and(|kinds| kinds.contains(&kind))
    }

    pub fn kind_is_declared(&self, kind: &str) -> bool {
        self.members_of_kind.contains_key(kind.trim().to_lowercase().as_str())
    }

    pub fn loads_entry(&self, kind: &str, left: &str, right: &str) -> bool {
        match kind {
            "attribute" => self.value_has_attribute(left, right),
            "predicate" => self.attribute_of_predicate(left) == Some(right),
            "role" => self.role(left) == right,
            "alias" => self.canonical(left) == right,
            "kind" => self.member_of_kind(right, left),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_pack_is_exact_and_has_no_fallback() {
        let pack = FramePack::declared();
        assert!(pack.value_has_attribute("brown", "color"));
        assert!(!pack.value_has_attribute("brown", "size"));
        assert!(!pack.value_has_attribute("chartreuse", "color"));
        assert_eq!(pack.attribute_of_predicate("weigh"), Some("weight"));
        assert_eq!(pack.role("actor"), "agent");
        assert_eq!(pack.role("theme"), "patient");
        assert_eq!(pack.canonical("hepatic"), "liver");
        assert!(pack.member_of_kind("liver", "organ"));
        assert!(!pack.member_of_kind("glycogen", "organ"));
    }

    #[test]
    fn an_unknown_pack_kind_refuses() {
        let bad = "mystery\ta\tb\n";
        assert!(FramePack::parse(bad).is_err());
    }
}
