//! Dogfood: `rheo ask <file.ts> "explain <name>"` reads TypeScript with the
//! same sentences as Rust. The identifier keeps its case; a shape outside the
//! laws refuses with a name.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"export function sumOf(values: number[]): number {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function positives(values: number[]): number[] {
  return values.filter((value) => value > 0);
}

export function doubled(values: number[]): number[] {
  return values.map((value) => value * 2);
}

export function sign(x: number): number {
  if (x < 0) {
    return -1;
  }
  return 1;
}

export function opaque(text: string): number {
  return text.split("\n").length - 1;
}
"#;

fn fixture() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("math.ts");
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
fn typescript_functions_explain_with_the_shared_sentences() {
    let path = fixture();
    for (question, expected) in [
        (
            "explain sumOf",
            "`sumOf` binds `let total` to `0`; for each `value` in `values`, adds `value` to `total`; returns `total`.",
        ),
        (
            "explain positives",
            "`positives` keeps each `value` in `values` when `value > 0`.",
        ),
        (
            "explain doubled",
            "`doubled` maps each `value` in `values` to `value * 2`.",
        ),
        (
            "what does fn sign do?",
            "`sign` returns `-1` when `x < 0`; otherwise `1`.",
        ),
    ] {
        let (stdout, stderr, code) = ask(&path, question);
        assert!(stdout.contains(expected), "{question}: {stdout:?} {stderr}");
        assert_eq!(code, Some(0), "{question}: {stdout:?} {stderr}");
    }
    // A code-shaped value is read even when no law names it: the span is
    // quoted, so the explanation has provenance without inventing a law.
    let (stdout, _, code) = ask(&path, "explain opaque");
    assert!(stdout.contains("returns `text.split"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
