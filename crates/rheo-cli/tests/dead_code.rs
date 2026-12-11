//! `audit --dead-code`: a read-only, evidence-bearing candidate report.

use std::fs;
use std::process::Command;

#[test]
fn dead_code_names_an_unreferenced_function() {
    let dir = std::env::temp_dir().join(format!("rheo-dead-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        // `pub` is the crate's API surface, a test attribute is the harness, and
        // a proc-macro test is the harness too: none is a dead candidate. A
        // private function nobody calls is.
        "pub fn used() -> i64 {\n    1\n}\n\npub fn api_only() -> i64 {\n    9\n}\n\nfn unused() -> i64 {\n    2\n}\n\nfn caller() -> i64 {\n    used()\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit --dead-code {}", dir.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("lib.rs:unused  candidate"), "{stdout}");
    assert!(!stdout.contains("lib.rs:used  candidate"), "{stdout}");
    assert!(!stdout.contains("lib.rs:api_only  candidate"), "{stdout}");
    assert!(stdout.contains("unreferenced candidate"), "{stdout}");
    // No manifest above a temp dir: the report says it is the name scan.
    assert!(stdout.contains("name scan"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn live_tests_enabled() -> bool {
    std::env::var_os("RHEO_LIVE_TESTS").is_some()
        || std::env::var_os("RHEO_REQUIRE_INPUTS").is_some()
}

#[test]
fn the_lsp_reference_verdict_names_a_dead_function() {
    if !live_tests_enabled() {
        eprintln!("skip: live LSP test (set RHEO_LIVE_TESTS=1 to run)");
        return;
    }
    if !rust_analyzer_available() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
        }
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-lsp-dead-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"lsp-dead\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn used() -> i64 {\n    1\n}\n\npub fn caller() -> i64 {\n    used()\n}\n\nfn dead() -> i64 {\n    2\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit --dead-code {}", dir.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("dead  candidate"), "{stdout}");
    assert!(!stdout.contains("used  candidate"), "{stdout}");
    assert!(stdout.contains("LSP workspace"), "{stdout}");
    assert!(
        stdout.contains("oracle: lsp proves") && stdout.contains("0 references from rust-analyzer"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compact_over_a_code_path_names_the_precise_verbs() {
    let dir = std::env::temp_dir().join(format!("rheo-compact-refuse-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    fs::write(&file, "pub fn one() -> i64 {\n    1\n}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("compact {}", file.display()))
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("simplify"), "{stderr}");
    assert!(stderr.contains("audit --dead-code"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}
