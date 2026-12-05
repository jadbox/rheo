//! P2 8.1: a CLI document answer is the reader's envelope, carrying the one
//! outer key set the service returns. The fixture is shared with the service
//! test, so the key set is a witness, not two coincidences.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const ENVELOPE: &str = include_str!("../../rheo-effect/tests/fixtures/parity-envelope.json");

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn the_cli_returns_the_shared_outer_envelope() {
    let dir = std::env::temp_dir().join(format!("rheo-envelope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("note.md");
    fs::write(&doc, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = dir.join("rheo-read");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *--json*) printf '%s\\n' '{ENVELOPE}' ;; *) printf 'reader answer\\n' ;; esac\n"
    );
    fs::write(&fake, script).expect("script");
    let mut permissions = fs::metadata(&fake).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("chmod");

    let prompt = format!("@{} who was possessed?", doc.display());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .env("RHEO_READ_BIN", &fake)
        .args(["ask", &prompt, "--json"])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not one envelope: {stdout}"));

    let mut keys: Vec<String> = value
        .as_object()
        .expect("an envelope object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    let mut expected: Vec<String> = rheo_effect::ENVELOPE_KEYS
        .iter()
        .map(|key| key.to_string())
        .collect();
    expected.sort();
    assert_eq!(keys, expected, "{stdout}");
    assert_eq!(value["status"], "ok", "{stdout}");
    assert_eq!(value["rows"][0]["detail"], "three deaths", "{stdout}");

    let _ = fs::remove_dir_all(&dir);
}
