//! S2.3 normative gate: the pinned Rust Reference sections state each
//! definition once, so factor_document finds no repeated clean definition. A
//! group here is either a real repetition (update the measurement) or a false
//! positive (fix the reader).

use rheo_read::query::prose::{factor_document, read_document};
use std::path::Path;

fn section(name: &str) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/normative")
        .join(name);
    std::fs::read_to_string(path).ok()
}

#[test]
fn a_normative_reference_states_no_repeated_definition() {
    let is = |word: &str| matches!(word, "is" | "are");
    for name in ["expressions.md", "boolean.md"] {
        let Some(text) = section(name) else {
            continue;
        };
        let document = read_document(name, &text, &is);
        let groups = factor_document(&document, &is);
        println!(
            "normative {name}: specs={} groups={}",
            document.specs.len(),
            groups.len()
        );
        assert!(
            groups.is_empty(),
            "{name} yielded a group; inspect it: {groups:?}"
        );
    }
}
