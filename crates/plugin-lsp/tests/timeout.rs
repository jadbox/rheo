//! A cold language server hits the configured budget and falls back to the
//! local structural scan, with no partial write.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent")
        .join(format!("lsp-timeout-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create scratch dir");
    root
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, text).expect("write file");
}

#[test]
fn a_cold_lsp_hits_the_budget_and_falls_back_without_writing() {
    let root = scratch("cold");
    let _cleanup = Cleanup(root.clone());

    // A server that accepts the handshake and never answers.
    let server = root.join("hung-server");
    // Drain stdin so the parent's write never blocks, and keep stdout open so
    // the server looks alive but cold.
    write(&server, "#!/bin/sh\nwhile IFS= read -r line; do :; done\n");
    let mut permissions = fs::metadata(&server).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&server, permissions).expect("chmod");

    let project = root.join("project");
    write(
        &project.join("Cargo.toml"),
        "[package]\nname = \"cold_lsp\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    let source = "pub fn active() -> i32 {\n    1\n}\n";
    write(&project.join("src/lib.rs"), source);

    // This test binary owns the process; set the server override before any
    // session starts.
    unsafe {
        std::env::set_var("RHEO_RUST_ANALYZER", &server);
    }

    let started = Instant::now();
    let report =
        plugin_lsp::compact_workspace_with(&project, true, Some(Duration::from_millis(300)))
            .expect("a timeout falls back, it does not fail the audit");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "the cold server was not bounded: {:?}",
        started.elapsed()
    );
    assert!(!report.lsp_used, "a hung server is not an LSP result");
    let notes = report.notes.join("\n");
    assert!(
        notes.contains("phase=lsp-"),
        "the refusal names no LSP phase: {notes}"
    );
    assert!(
        notes.contains("elapsed="),
        "the refusal names no elapsed time: {notes}"
    );
    assert!(
        report.total_functions >= 1,
        "the structural fallback did not run: {report:?}"
    );
    assert_eq!(
        fs::read_to_string(project.join("src/lib.rs")).expect("source"),
        source,
        "a timeout wrote the source"
    );
}
