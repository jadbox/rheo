//! A dependency tree is not the project's source: the census reads the
//! project's own files and skips the vendored, cached, and installed copies,
//! so `optimize ./` does not spend its time on third-party libraries.
//!
//! The fixture places the same file under `src/`, `vendor/`, `.cargo/registry/`,
//! `node_modules/`, `target/`, and `third_party/`; only `src/` may be counted.

use std::fs;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-third-party-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn a_vendored_dependency_is_not_project_source() {
    let dir = temp("census");
    let body = "pub fn dep_one(a: u32) -> u32 {\n    a + 2\n}\n";
    for sub in [
        "src",
        "vendor/dep/src",
        ".cargo/registry/src",
        "node_modules/pkg",
        "target/debug/build",
        "third_party/dep/src",
    ] {
        let path = dir.join(sub);
        fs::create_dir_all(&path).expect("dir");
        fs::write(path.join("lib.rs"), body).expect("file");
    }
    let bodies = rheo_rust::census::bodies(&dir);
    assert_eq!(
        bodies.len(),
        1,
        "{:?}",
        bodies.iter().map(|b| &b.file).collect::<Vec<_>>()
    );
    assert!(
        bodies[0].file.ends_with("src/lib.rs"),
        "the counted file is the project's own: {:?}",
        bodies[0].file
    );
    let _ = fs::remove_dir_all(&dir);
}
