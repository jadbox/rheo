//! S3.2: the Reference's boolean rules are probed or named unmodeled.

use rheo_read::schemas::{Verdict, conditionals, equivalences, probe};
use std::path::PathBuf;

fn type_pack() -> rheo_reason::domain_pack::DomainPack {
    use rheo_reason::domain_pack::{
        DomainPack, Fact, Key, PackParts, Relation, RuleDecl, Term,
    };
    DomainPack::compile_parts(
        "rust-types",
        &PackParts {
            terms: &[
                Term {
                    name: "copy".to_string(),
                    kind: "trait".to_string(),
                    span: "docs/types.md:1".to_string(),
                },
                Term {
                    name: "sized".to_string(),
                    kind: "trait".to_string(),
                    span: "docs/types.md:2".to_string(),
                },
            ],
            keys: &[Key {
                relation: "type_of".to_string(),
                span: "docs/types.md:3".to_string(),
            }],
            relations: &[
                Relation {
                    name: "type_of".to_string(),
                    arity: 2,
                    span: "docs/types.md:4".to_string(),
                },
                Relation {
                    name: "implements".to_string(),
                    arity: 2,
                    span: "docs/types.md:5".to_string(),
                },
                Relation {
                    name: "copied".to_string(),
                    arity: 1,
                    span: "docs/types.md:6".to_string(),
                },
                Relation {
                    name: "movable".to_string(),
                    arity: 1,
                    span: "docs/types.md:7".to_string(),
                },
            ],
            facts: &[
                Fact {
                    pred: "type_of".to_string(),
                    args: vec!["handle".to_string(), "i32".to_string()],
                    span: "docs/types.md:8".to_string(),
                },
                Fact {
                    pred: "implements".to_string(),
                    args: vec!["i32".to_string(), "copy".to_string()],
                    span: "docs/types.md:9".to_string(),
                },
                Fact {
                    pred: "type_of".to_string(),
                    args: vec!["buf".to_string(), "u32".to_string()],
                    span: "docs/types.md:10".to_string(),
                },
                Fact {
                    pred: "implements".to_string(),
                    args: vec!["u32".to_string(), "sized".to_string()],
                    span: "docs/types.md:11".to_string(),
                },
            ],
            rules: &[
                RuleDecl {
                    text: "copied(?v) :- type_of(?v, ?t), implements(?t, copy).".to_string(),
                    span: "expressions.md:200".to_string(),
                    premise: String::new(),
                    conclusion: String::new(),
                },
                RuleDecl {
                    text: "movable(?v) :- type_of(?v, ?t), implements(?t, sized).".to_string(),
                    span: "expressions.md:203".to_string(),
                    premise: String::new(),
                    conclusion: String::new(),
                },
            ],
            ..PackParts::default()
        },
    )
    .expect("the type pack")
}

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
    // The pack gives the two antecedents their terms and states the two rules
    // the sentences license; without it the schema is extracted and unmodeled.
    let pack = type_pack();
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
    // The pack's rules use the same terms; the engine derives over its model.
    assert!(pack.derives("copied", &["handle"]));
    assert!(pack.derives("movable", &["buf"]));
    assert!(!pack.derives("copied", &["buf"]));
}
