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
    let rules = conditionals("expressions.md", &text);
    for rule in &rules {
        println!(
            "conditional {}: if {} then {}",
            rule.span, rule.condition, rule.conclusion
        );
    }
    assert_eq!(rules.len(), 2, "{rules:?}");
}
