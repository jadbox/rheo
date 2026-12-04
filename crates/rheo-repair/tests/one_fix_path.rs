//! One fix path: the CLI `fix` route is the only repair entry. The standalone
//! `rheo-repair` binary was a narrower duplicate (CompilerProvider only,
//! `frozen: &[]`); it is removed, and this gate keeps it from returning.

use std::path::Path;

#[test]
fn the_repair_binary_is_not_a_second_fix_path() {
    let main = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    assert!(
        !main.exists(),
        "the standalone repair binary returned; use the CLI `fix` route"
    );
}
