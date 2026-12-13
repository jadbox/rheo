//! Every gold test skips when its inputs are absent. That keeps the suite green
//! on a fresh checkout and hides a real failure on CI. `RHEO_REQUIRE_INPUTS=1`
//! turns a missing input into a failure.
//!
//!   RHEO_REQUIRE_INPUTS=1 cargo test --workspace

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn require(name: &str, path: &Path) {
    assert!(
        path.exists(),
        "{name} is missing: {} (set RHEO_REQUIRE_INPUTS=0 to skip)",
        path.display()
    );
}

#[test]
fn the_gate_has_its_inputs() {
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_none() {
        return;
    }
    let root = root();
    require(
        "WordNet 3.1",
        &root.join("../../training/lexicons/wordnet-3.1/dict/data.noun"),
    );
    require(
        "VerbNet 3.3",
        &root.join("../../training/lexicons/verbnet-3.3"),
    );
    eprintln!("gate inputs: present");
}
