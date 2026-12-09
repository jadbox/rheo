//! One definition of the whitespace collapse: contract and reader_cert
//! carried identical canonical/normalize helpers.
//!
//! The implementation moved to `plugin-api` (rule 249) and `block` re-exports
//! it. The gate follows the law, not the old location: the collapse is defined
//! once, no reader path carries a private copy, and the engine reaches it
//! through its own module.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_whitespace_collapse_has_one_definition() {
    assert!(
        !source("contract.rs").contains("fn canonical(text: &str) -> String"),
        "contract.rs still defines the free canonical"
    );
    assert!(
        !source("reader_cert.rs").contains("fn normalize(text: &str) -> String"),
        "reader_cert.rs still defines normalize"
    );
    // The law lives in `plugin-api`; `block` re-exports it. A real second
    // definition anywhere in the engine or the shared crate is the regression.
    let plugin_api = std::fs::read_to_string(root().join("crates/plugin-api/src/lib.rs"))
        .expect("plugin-api lib");
    assert!(
        plugin_api.contains("pub fn collapse_whitespace("),
        "plugin-api no longer defines the collapse"
    );
    let block = source("block.rs");
    assert!(
        block.contains("use plugin_api::collapse_whitespace"),
        "block.rs no longer re-exports collapse_whitespace"
    );
    let adapter = source("adapter.rs");
    assert!(
        adapter.contains("crate::block::collapse_whitespace"),
        "the adapter seam no longer forwards to the engine's collapse"
    );
}
