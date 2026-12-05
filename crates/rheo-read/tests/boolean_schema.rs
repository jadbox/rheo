//! S3.2: the Reference's boolean rules are probed or named unmodeled.

use rheo_read::schemas::{Verdict, conditionals, equivalences, probe};
use std::path::PathBuf;

#[test]
fn the_boolean_equivalences_are_live() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/normative/boolean.md");
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let schemas = equivalences("boolean.md", &text);
    let mut live = 0usize;
    for schema in &schemas {
        let verdict = probe(schema);
        println!("{}: {} => {verdict:?}", schema.span, schema.left);
        if matches!(verdict, Verdict::Live { .. }) {
            live += 1;
        }
    }
    assert_eq!(schemas.len(), 4, "{schemas:?}");
    assert_eq!(live, 4, "{schemas:?}");

    // The conditionals live in the expressions section, not in boolean.md.
    let expressions = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/normative/expressions.md");
    let Ok(text) = std::fs::read_to_string(expressions) else {
        return;
    };
    // The pack gives the two antecedents their terms; without it the schema is
    // extracted and left unmodeled.
    let pack = rheo_reason::domain_pack::DomainPack::compile_parts(
        "rust-types",
        &rheo_reason::domain_pack::PackParts {
            terms: &[
                rheo_reason::domain_pack::Term {
                    name: "copy".to_string(),
                    kind: "trait".to_string(),
                    span: "docs/types.md:1".to_string(),
                },
                rheo_reason::domain_pack::Term {
                    name: "sized".to_string(),
                    kind: "trait".to_string(),
                    span: "docs/types.md:2".to_string(),
                },
            ],
            ..rheo_reason::domain_pack::PackParts::default()
        },
    )
    .expect("the type pack");
    let unmodeled = conditionals("expressions.md", &text, None);
    assert!(unmodeled.iter().all(|rule| rule.terms.is_empty()));
    let rules = conditionals("expressions.md", &text, Some(&pack));
    for rule in &rules {
        println!(
            "conditional {}: if {} then {} terms={:?}",
            rule.span, rule.condition, rule.conclusion, rule.terms
        );
    }
    assert_eq!(rules.len(), 2, "{rules:?}");
    assert_eq!(rules[0].terms, vec!["copy".to_string()], "{rules:?}");
    assert_eq!(rules[1].terms, vec!["sized".to_string()], "{rules:?}");
}
