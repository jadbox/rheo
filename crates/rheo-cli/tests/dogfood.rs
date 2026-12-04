//! Dogfood: rheo explains its own Rust corpus.
//!
//! `separator_key` is a match over string literals; an escaped quote in one arm
//! used to split the arm and produce `an arm has no `=>``. The reader now
//! respects escapes, and this test keeps the whole file explained.

use std::path::Path;
use std::process::Command;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn rheo_explains_its_own_separator_key() {
    let file = root().join("crates/rheo-reason/src/synth_body.rs");
    if !file.is_file() {
        eprintln!("skip: synth_body.rs not found");
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("receipt")
        .arg("--assess")
        .arg(format!("{}:separator_key", file.display()))
        .arg("--json")
        .current_dir(root())
        .output()
        .expect("run rheo");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("assess JSON");
    assert_eq!(report["refusal"], "none", "{report}");
    let text = report["report"].as_str().expect("report");
    let count = text
        .split(" functions,")
        .next()
        .and_then(|head| head.rsplit(' ').next())
        .expect("function count");
    assert!(
        text.contains(&format!("{count} functions, {count} explained, 0 refused")),
        "{text}"
    );
    assert!(text.contains("separator_key"), "{text}");
}
