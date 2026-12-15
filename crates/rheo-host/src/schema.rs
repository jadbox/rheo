//! Declarative structural schema registry for document/domain induction.
//!
//! One table owns the schema route, upper-ontology kind, role expectation,
//! allowed concept kinds, header/bullet cue aliases, and heading-kind markers.
//! The router, the admission gate, and the extractors read the same rows.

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
    pub default_kind: &'static str,
}

const SHELL_CUES: [RoleCue; 3] = [
    RoleCue { role: "command", kind: "operation", aliases: &["command", "commands"] },
    RoleCue { role: "option", kind: "operation", aliases: &["option", "options"] },
    RoleCue { role: "function", kind: "function", aliases: &["function", "functions"] },
];
const LANGUAGE_CUES: [RoleCue; 2] = [
    RoleCue { role: "type", kind: "type", aliases: &["type", "types"] },
    RoleCue { role: "function", kind: "function", aliases: &["function", "functions"] },
];
const MARKUP_CUES: [RoleCue; 2] = [
    RoleCue { role: "element", kind: "type", aliases: &["element", "elements"] },
    RoleCue { role: "attribute", kind: "type", aliases: &["attribute", "attributes"] },
];
const LOGIC_CUES: [RoleCue; 1] = [
    RoleCue { role: "proposition", kind: "type", aliases: &["proposition", "propositions"] },
];
const MATH_CUES: [RoleCue; 1] = [
    RoleCue { role: "function", kind: "function", aliases: &["function", "functions"] },
];
const LAW_CUES: [RoleCue; 1] = [
    RoleCue { role: "norm", kind: "law", aliases: &["law", "laws", "constitution", "constitutional"] },
];

const SHELL_KINDS: [KindCue; 3] = [
    KindCue { kind: "operation", markers: &["command", "option", "argument", "pipeline", "redirect", "operator", "quoting", "expansion", "substitution"] },
    KindCue { kind: "component", markers: &["variable", "parameter", "array"] },
    KindCue { kind: "function", markers: &["function", "script"] },
];
const LANGUAGE_KINDS: [KindCue; 4] = [
    KindCue { kind: "type", markers: &["type", "scalar", "vector", "matrix", "array", "struct", "pointer", "atomic"] },
    KindCue { kind: "function", markers: &["function", "call", "entry"] },
    KindCue { kind: "component", markers: &["attribute", "binding", "buffer", "texture", "uniform", "storage"] },
    KindCue { kind: "operation", markers: &["expression", "operator", "variable", "control", "statement", "loop", "switch", "for", "if", "while", "let", "const", "override"] },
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
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "language",
        kind: "programming_language",
        role: "type",
        role_kind: "type",
        allowed_kinds: &["type", "function", "operation", "component", "structure", "relation"],
        role_cues: &LANGUAGE_CUES,
        kind_cues: &LANGUAGE_KINDS,
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "shell",
        kind: "shell",
        role: "command",
        role_kind: "operation",
        allowed_kinds: &["operation", "component", "function", "topic", "command", "option", "relation"],
        role_cues: &SHELL_CUES,
        kind_cues: &SHELL_KINDS,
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
        default_kind: "structure",
    },
    SchemaSpec {
        schema: "mathematics",
        kind: "mathematics",
        role: "function",
        role_kind: "function",
        allowed_kinds: &["function", "type", "structure", "relation", "operation", "law"],
        role_cues: &MATH_CUES,
        kind_cues: &[],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_table_is_the_single_route_and_cue_source() {
        assert_eq!(route("markup"), Some(("markup_language", "element", "type")));
        assert_eq!(route("language"), Some(("programming_language", "type", "type")));
        assert_eq!(route("shell"), Some(("shell", "command", "operation")));
        assert_eq!(heading_kind("Concrete scalars", "language"), "type");
        assert_eq!(heading_kind("Pipelines", "shell"), "operation");
        assert!(role_cues("language")
            .iter()
            .any(|cue| cue.role == "type" && cue.aliases.contains(&"types")));
        assert!(is_reserved_term("uses"));
        assert!(is_reserved_term("kind"));
        assert!(!is_reserved_term("widget"));
    }
}
