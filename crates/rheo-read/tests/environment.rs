//! The reader's golds skip when WordNet is absent. `RHEO_REQUIRE_INPUTS=1`
//! turns that into a failure, so a green suite cannot mean "nothing ran".

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn the_reader_gate_has_its_inputs() {
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_none() {
        return;
    }
    for (name, path) in [
        (
            "WordNet 3.1",
            root().join("training/lexicons/wordnet-3.1/dict/data.noun"),
        ),
        (
            "identity gold",
            root().join("crates/rheo-reason/tests/gold/dune-mentions.tsv"),
        ),
        (
            "event gold",
            root().join("crates/rheo-reason/tests/gold/event-gold.tsv"),
        ),
        (
            "pattern gold",
            root().join("crates/rheo-reason/tests/gold/pattern-gold.tsv"),
        ),
    ] {
        assert!(
            path.exists(),
            "{name} is missing: {} (set RHEO_REQUIRE_INPUTS=0 to skip)",
            path.display()
        );
    }
    eprintln!("reader gate inputs: present");
}
