//! `check --json` is one envelope: status, target, source, reason, rows.

use std::process::Command;

fn repo_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn check_json_is_one_envelope() {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(repo_root())
        .args(["ask", "check crates/rheo-effect/src", "--json"])
        .output()
        .expect("check");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{text}");
    for key in [
        "\"status\":\"ok\"",
        "\"target\":\"crates/rheo-effect/src\"",
        "\"source\":{\"kind\":\"explicit\"",
        "\"reason_code\"",
        "\"reason\"",
        "\"next\":[",
        "\"rows\":[{",
        "tests not run",
    ] {
        assert!(text.contains(key), "missing {key} in {text}");
    }
}
