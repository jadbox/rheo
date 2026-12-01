//! `where is <name> used`: a text reference search, never an LSP query.

use std::fs;
use std::process::Command;
use std::time::Instant;

#[test]
fn where_is_names_the_lines_and_never_uses_the_library_or_lsp() {
    let dir = std::env::temp_dir().join(format!("rheo-where-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        "pub fn helper() -> i64 {\n    1\n}\n\nfn caller() -> i64 {\n    helper()\n}\n\npub fn orphan() -> i64 {\n    2\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("where is helper used")
        .current_dir(&dir)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("lib.rs:1"), "{stdout}");
    assert!(stdout.contains("lib.rs:6"), "{stdout}");
    assert!(stdout.contains("helper: 2 line(s)"), "{stdout}");
    assert!(!stdout.contains("orphan"), "{stdout}");
    assert!(
        !format!("{stdout}{stderr}").contains("library:"),
        "{stdout}{stderr}"
    );

    // A3's p95: a single-file text search is far under the wall-clock gate.
    let mut times = Vec::new();
    for _ in 0..30 {
        let start = Instant::now();
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("ask")
            .arg("where is helper used")
            .current_dir(&dir)
            .output()
            .expect("run");
        assert!(output.status.success());
        times.push(start.elapsed().as_millis() as u64);
    }
    times.sort_unstable();
    let p95 = times[times.len() * 95 / 100];
    eprintln!("where-used p95: {p95}ms over {} runs", times.len());
    assert!(p95 < 1_000, "p95 {p95}ms");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn where_json_is_one_envelope() {
    let dir = std::env::temp_dir().join(format!("rheo-where-json-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        "pub fn helper() -> i64 {\n    helper()\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--json", "where is helper used"])
        .current_dir(&dir)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.starts_with('{'), "{stdout}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"rows\""), "{stdout}");
    assert!(stdout.contains("lib.rs:1"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}
