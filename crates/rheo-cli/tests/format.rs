//! `format <file>`: one formatter per language, no LSP.

use std::fs;
use std::process::Command;
use std::time::Instant;

#[test]
fn format_rust_uses_rustfmt_and_reports() {
    let dir = std::env::temp_dir().join(format!("rheo-format-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    fs::write(&file, "pub fn messy( ) -> i64 {\n    1+1\n}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("format {}", file.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("1 + 1"), "{text}");
    assert!(stdout.contains("formatted"), "{stdout}");

    let mut times = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("ask")
            .arg(format!("format {}", file.display()))
            .output()
            .expect("run");
        assert!(output.status.success());
        times.push(start.elapsed().as_millis() as u64);
    }
    times.sort_unstable();
    let p95 = times[times.len() * 95 / 100];
    eprintln!("format p95: {p95}ms over {} runs", times.len());
    assert!(p95 < 1_000, "p95 {p95}ms");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn format_refuses_a_missing_formatter_by_name() {
    let dir = std::env::temp_dir().join(format!("rheo-format-py-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("x.py");
    fs::write(&file, "def  x( ):\n    return 1\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("format {}", file.display()))
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let ok = output.status.success();
    // Black may be installed: then the file is formatted. Either way the
    // verb names its formatter, never a silent no-op.
    assert!(ok || stderr.contains("black"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}
