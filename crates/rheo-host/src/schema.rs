//! Declarative structural schema registry for document/domain induction.
//!
//! One table owns the schema route, upper-ontology kind, role expectation,
//! allowed concept kinds, header/bullet cue aliases, and heading-kind markers.
//! The router, the admission gate, and the extractors read the same rows.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub struct RoleCue {
    pub role: &'static str,
    pub kind: &'static str,
    pub aliases: &'static [&'static str],
}

pub struct KindCue {
    pub kind: &'static str,
    pub markers: &'static [&'static str],
}

pub struct SchemaSpec {
    pub schema: &'static str,
    pub kind: &'static str,
    pub role: &'static str,
    pub role_kind: &'static str,
    pub allowed_kinds: &'static [&'static str],
    pub role_cues: &'static [RoleCue],
    pub kind_cues: &'static [KindCue],
    pub detect_words: &'static [&'static str],
    pub default_kind: &'static str,
}

const SHELL_CUES: [RoleCue; 3] = [
    RoleCue {
        role: "command",
        kind: "operation",
        aliases: &["command", "commands"],
    },
    RoleCue {
        role: "option",
        kind: "operation",
        aliases: &["option", "options"],
    },
    RoleCue {
        role: "function",
        kind: "function",
        aliases: &["function", "functions"],
    },
];
const LANGUAGE_CUES: [RoleCue; 2] = [
    RoleCue {
        role: "type",
        kind: "type",
        aliases: &["type", "types"],
    },
    RoleCue {
        role: "function",
        kind: "function",
        aliases: &["function", "functions"],
    },
];
const MARKUP_CUES: [RoleCue; 2] = [
    RoleCue {
        role: "element",
        kind: "type",
        aliases: &["element", "elements"],
    },
    RoleCue {
        role: "attribute",
        kind: "type",
        aliases: &["attribute", "attributes"],
    },
];
const LOGIC_CUES: [RoleCue; 1] = [RoleCue {
    role: "proposition",
    kind: "type",
    aliases: &["proposition", "propositions"],
}];
const MATH_CUES: [RoleCue; 1] = [RoleCue {
    role: "function",
    kind: "function",
    aliases: &["function", "functions"],
}];
const LAW_CUES: [RoleCue; 1] = [RoleCue {
    role: "norm",
    kind: "law",
    aliases: &["law", "laws", "constitution", "constitutional"],
}];

const SHELL_KINDS: [KindCue; 3] = [
    KindCue {
        kind: "operation",
        markers: &[
            "command",
            "option",
            "argument",
            "pipeline",
            "redirect",
            "operator",
            "quoting",
            "expansion",
            "substitution",
        ],
    },
    KindCue {
        kind: "component",
        markers: &["variable", "parameter", "array"],
    },
    KindCue {
        kind: "function",
        markers: &["function", "script"],
    },
];
const LANGUAGE_KINDS: [KindCue; 4] = [
    KindCue {
        kind: "type",
        markers: &[
            "type", "scalar", "vector", "matrix", "array", "struct", "pointer", "atomic",
        ],
    },
    KindCue {
        kind: "function",
        markers: &["function", "call", "entry"],
    },
    KindCue {
        kind: "component",
        markers: &[
            "attribute",
            "binding",
            "buffer",
            "texture",
            "uniform",
            "storage",
        ],
    },
    KindCue {
        kind: "operation",
        markers: &[
            "expression",
            "operator",
            "variable",
            "control",
            "statement",
            "loop",
            "switch",
            "for",
            "if",
            "while",
            "let",
            "const",
            "override",
        ],
    },
];

pub static SCHEMAS: [SchemaSpec; 7] = [
    SchemaSpec {
        schema: "markup",
        kind: "markup_language",
        role: "element",
        role_kind: "type",
        allowed_kinds: &["type", "element", "attribute", "recipe", "relation"],
        role_cues: &MARKUP_CUES,
        kind_cues: &[],
        detect_words: &[
            "element",
            "attribute",
            "tag",
            "markup",
            "html",
            "css",
            "selector",
            "stylesheet",
            "dom",
        ],
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "language",
        kind: "programming_language",
        role: "type",
        role_kind: "type",
        allowed_kinds: &[
            "type",
            "function",
            "operation",
            "component",
            "structure",
            "relation",
        ],
        role_cues: &LANGUAGE_CUES,
        kind_cues: &LANGUAGE_KINDS,
        detect_words: &[
            "function",
            "type",
            "struct",
            "module",
            "package",
            "variable",
            "expression",
            "statement",
            "borrow",
            "interface",
        ],
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "shell",
        kind: "shell",
        role: "command",
        role_kind: "operation",
        allowed_kinds: &[
            "operation",
            "component",
            "function",
            "topic",
            "command",
            "option",
            "relation",
        ],
        role_cues: &SHELL_CUES,
        kind_cues: &SHELL_KINDS,
        detect_words: &[
            "command",
            "option",
            "pipeline",
            "redirection",
            "shell",
            "script",
            "quoting",
            "subshell",
            "job",
            "exit",
            "alias",
            "history",
        ],
        default_kind: "topic",
    },
    SchemaSpec {
        schema: "logic",
        kind: "formal_logic",
        role: "proposition",
        role_kind: "type",
        allowed_kinds: &["type", "proposition", "structure", "relation", "law"],
        role_cues: &LOGIC_CUES,
        kind_cues: &[],
        detect_words: &[
            "argument",
            "premise",
            "conclusion",
            "valid",
            "invalid",
            "sound",
            "proposition",
            "sentence",
            "entail",
            "tautology",
            "contradiction",
            "connective",
            "quantifier",
            "inference",
        ],
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "mathematics",
        kind: "mathematics",
        role: "function",
        role_kind: "function",
        allowed_kinds: &[
            "function",
            "type",
            "structure",
            "relation",
            "operation",
            "law",
        ],
        role_cues: &MATH_CUES,
        kind_cues: &[],
        detect_words: &[
            "function",
            "limit",
            "derivative",
            "integral",
            "theorem",
            "lemma",
            "equation",
            "variable",
            "graph",
            "continuity",
            "series",
            "sequence",
            "vector",
            "matrix",
        ],
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "law",
        kind: "legal_system",
        role: "norm",
        role_kind: "law",
        allowed_kinds: &["law", "structure", "relation", "type"],
        role_cues: &LAW_CUES,
        kind_cues: &[],
        detect_words: &[
            "law",
            "article",
            "section",
            "constitution",
            "court",
            "statute",
            "right",
            "obligation",
            "jurisdiction",
            "contract",
            "crime",
            "tort",
            "plaintiff",
            "defendant",
        ],
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "system",
        kind: "system",
        role: "component",
        role_kind: "component",
        allowed_kinds: &["component", "structure", "relation", "type"],
        role_cues: &[],
        kind_cues: &[],
        detect_words: &[
            "component",
            "process",
            "system",
            "module",
            "state",
            "interface",
            "protocol",
        ],
        default_kind: "structure",
    },
];

pub fn spec(schema: &str) -> Option<&'static SchemaSpec> {
    SCHEMAS.iter().find(|spec| spec.schema == schema)
}

/// Heading/bullet kind from the declarative markers; explicit rows win over
/// the schema default.
pub fn heading_kind(title: &str, schema: &str) -> String {
    let Some(spec) = spec(schema) else {
        return "structure".to_string();
    };
    let lower = title.to_ascii_lowercase();
    for cue in spec.kind_cues {
        if cue.markers.iter().any(|marker| lower.contains(marker)) {
            return cue.kind.to_string();
        }
    }
    spec.default_kind.to_string()
}

pub fn role_cues(schema: &str) -> &'static [RoleCue] {
    spec(schema).map(|spec| spec.role_cues).unwrap_or(&[])
}

/// Structural predicates the learner reserves for the compiler. Built-in
/// pack relations come from `DomainPack`'s one table.
pub fn is_reserved_term(name: &str) -> bool {
    rheo_reason::domain_pack::is_builtin_relation(name)
        || matches!(
            name,
            "uses" | "has_component" | "has_attribute" | "has_option"
        )
}

pub fn schema_kinds(schema: &str) -> &'static [&'static str] {
    spec(schema).map(|spec| spec.allowed_kinds).unwrap_or(&[])
}

pub fn route(schema: &str) -> Option<(&'static str, &'static str, &'static str)> {
    spec(schema).map(|spec| (spec.kind, spec.role, spec.role_kind))
}

/// Curated vocabulary cues for a schema: role aliases plus supplemental
/// detection words, deduplicated from the one table.
pub fn cue_words(schema: &str) -> Vec<&'static str> {
    let Some(spec) = spec(schema) else {
        return Vec::new();
    };
    let mut words = BTreeSet::new();
    for cue in spec.role_cues {
        words.extend(cue.aliases.iter().copied());
    }
    words.extend(spec.detect_words.iter().copied());
    words.into_iter().collect()
}

/// Distinct schema cue words present in lines. One pass over the text, and a
/// repeated word is one cue, not stronger evidence.
pub fn detect_vocabulary(lines: &[&str]) -> BTreeMap<&'static str, Vec<String>> {
    static LOOKUP: OnceLock<BTreeMap<String, Vec<&'static str>>> = OnceLock::new();
    let lookup = LOOKUP.get_or_init(|| {
        let mut map: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
        for spec in &SCHEMAS {
            for word in cue_words(spec.schema) {
                let schemas = map.entry(word.to_string()).or_default();
                if !schemas.contains(&spec.schema) {
                    schemas.push(spec.schema);
                }
            }
        }
        map
    });
    let mut matched: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    for line in lines {
        let lower = line.to_ascii_lowercase();
        for token in lower.split(|ch: char| !ch.is_ascii_alphanumeric()) {
            if token.is_empty() {
                continue;
            }
            if let Some(schemas) = lookup.get(token) {
                for schema in schemas {
                    matched
                        .entry(*schema)
                        .or_default()
                        .insert(token.to_string());
                }
            }
        }
    }
    matched
        .into_iter()
        .map(|(schema, cues)| (schema, cues.into_iter().collect()))
        .collect()
}

/// Count lowercased headings whose words hit the schema cue vocabulary.
pub fn heading_cue_hits(titles: &[String], schema: &str) -> u32 {
    let cues: BTreeSet<&'static str> = cue_words(schema).into_iter().collect();
    if cues.is_empty() {
        return 0;
    }
    let mut hits = 0u32;
    for title in titles {
        if title
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|token| !token.is_empty() && cues.contains(token))
        {
            hits = hits.saturating_add(1);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_table_is_the_single_route_and_cue_source() {
        assert_eq!(
            route("markup"),
            Some(("markup_language", "element", "type"))
        );
        assert_eq!(
            route("language"),
            Some(("programming_language", "type", "type"))
        );
        assert_eq!(route("shell"), Some(("shell", "command", "operation")));
        assert_eq!(heading_kind("Concrete scalars", "language"), "type");
        assert_eq!(heading_kind("Pipelines", "shell"), "operation");
        assert!(
            role_cues("language")
                .iter()
                .any(|cue| cue.role == "type" && cue.aliases.contains(&"types"))
        );
        assert!(is_reserved_term("uses"));
        assert!(is_reserved_term("kind"));
        assert!(!is_reserved_term("widget"));
    }

    #[test]
    fn vocabulary_is_distinct_cues_not_repetition() {
        let repeated = vec!["function function function function function"; 20];
        let mixed = vec!["A function uses a type and a package; struct values are values."];
        let repeated = detect_vocabulary(&repeated);
        let mixed = detect_vocabulary(&mixed);
        assert_eq!(repeated["language"], vec!["function".to_string()]);
        assert!(mixed["language"].len() > repeated["language"].len());
        let headings = vec!["functions".to_string(), "prose heading".to_string()];
        assert_eq!(heading_cue_hits(&headings, "language"), 1);
    }
}
