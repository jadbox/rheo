//! Typed construction: one sentence becomes a composed artifact.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn builds_lists_and_nested_rust_artifacts() {
    let dir = root()
        .join("tmpagent")
        .join(format!("build-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("build root");

    let report = Command::new(binary())
        .args([
            "-p",
            "make an html list with items cat, dog, fish",
            "--root",
        ])
        .arg(&dir)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("build report");
    let stdout = String::from_utf8_lossy(&report.stdout);
    assert!(report.status.success(), "{stdout}");
    assert!(stdout.contains("<li>cat</li>"), "{stdout}");
    assert!(stdout.contains("constructed, not observed"), "{stdout}");
    assert!(!dir.join("list.html").exists());

    let write = Command::new(binary())
        .args([
            "-p",
            "make an html list with items cat, dog, fish in list.html",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("build write");
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    let html = fs::read_to_string(dir.join("list.html")).expect("list.html");
    assert!(html.contains("<ul>"), "{html}");
    assert!(html.contains("<li>fish</li>"), "{html}");

    let rust = Command::new(binary())
        .args([
            "-p",
            "make a rust function named list_html that returns a string that contains an html list with items cat, dog in src/lib.rs",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("build rust");
    assert!(
        rust.status.success(),
        "{}",
        String::from_utf8_lossy(&rust.stderr)
    );
    let source = fs::read_to_string(dir.join("src/lib.rs")).expect("src/lib.rs");
    assert!(source.contains("fn list_html() -> String"), "{source}");
    assert!(source.contains("<li>dog</li>"), "{source}");

    let _ = fs::remove_dir_all(&dir);
}
