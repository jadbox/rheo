//! Shared integration-test fixtures (P7.3): one temp-crate writer for every
//! crate's tests instead of a copied `fixture()` per file. Behind the
//! `test-support` feature; dev-dependents opt in.

use std::path::PathBuf;

/// A fresh temp directory `rheo-{tag}-{pid}` populated with `files`
/// ((relative path, content) pairs), parent directories created.
pub fn temp_crate(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture dir");
    for (relative, content) in files {
        let path = dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("fixture dir");
        }
        std::fs::write(&path, content).expect("fixture file");
    }
    dir
}

/// The standard throwaway crate manifest: a package outside any workspace.
pub fn cargo_toml(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n")
}
