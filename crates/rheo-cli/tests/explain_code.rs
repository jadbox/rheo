//! Dogfood: `rheo ask <file.rs> "explain <name>"` answers code→prose from the
//! body's syntax, and refuses with the engine's reason otherwise.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

pub fn classify(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

pub fn total(xs: &[i64]) -> i64 {
    xs.iter().copied().sum()
}

pub fn opaque(name: &str) -> usize {
    for part in name.split('-') {
        if part.is_empty() { return 0; }
    }
    1
}
"#;

fn fixture() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-explain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lib.rs");
    fs::write(&path, SOURCE).unwrap();
    path
}

fn ask(path: &PathBuf, question: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(path)
        .arg(question)
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_function_is_explained_from_its_body() {
    let path = fixture();
    for (question, expected) in [
        ("what does fn add do?", "`add` returns `a + b`."),
        (
            "what does fn classify do?",
            "`classify` returns `1` when `x > 10`; otherwise `0`.",
        ),
        ("explain total", "`total` returns the sum of `xs`."),
    ] {
        let (stdout, stderr, code) = ask(&path, question);
        assert!(stdout.contains(expected), "{question}: {stdout:?} {stderr}");
        assert_eq!(code, Some(0), "{question}: {stdout:?} {stderr}");
        assert!(
            !stderr.contains("use a compaction or audit prompt"),
            "{question}: {stderr}"
        );
    }
    // A loop with a guarded early return is a bracketed block clause now.
    let (stdout, _, code) = ask(&path, "what does fn opaque do?");
    assert!(stdout.contains("for each `part`"), "{stdout}");
    assert!(stdout.contains("then `return 0`"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
