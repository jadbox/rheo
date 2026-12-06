//! A sibling `rheo-read` that predates the envelope handshake is a named
//! refusal with a next step, never a silent answer in the old shape.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn a_reader_without_the_contract_handshake_refuses_with_a_next() {
    let dir = std::env::temp_dir().join(format!("rheo-stale-reader-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("note.md");
    fs::write(&doc, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = dir.join("rheo-read");
    fs::write(
        &fake,
        "#!/bin/sh\necho 'rheo-read: unknown option --contract-version' >&2\nexit 3\n",
    )
    .expect("script");
    let mut permissions = fs::metadata(&fake).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("chmod");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .env("RHEO_READ_BIN", &fake)
        .args([
            "ask",
            doc.to_str().expect("path"),
            "what is the pump?",
            "--json",
        ])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(parsed["status"], "refused", "{stdout}");
    assert_eq!(parsed["reason_code"], "stale_reader", "{stdout}");
    let next = parsed["next"].as_array().expect("next array");
    assert!(!next.is_empty(), "{stdout}");
    assert!(
        next[0]
            .as_str()
            .is_some_and(|step| step.contains("rheo-read")),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}
