//! Dogfood: `rheo ask <file.rs> "is fn X illogical?"` judges the documented
//! contract against the body over the shared effect IR.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"/// returns 1 when x > 10; otherwise 0
pub fn classify(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

/// returns 2 when x > 10; otherwise 0
pub fn wrong(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

/// adds two numbers
pub fn plain(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

/// returns the sum of xs
pub fn total(xs: &[i64]) -> i64 {
    let mut sum = 0;
    for value in xs { sum += value; }
    sum
}

pub fn doubled(x: i64) -> i64 { x * 2 }

pub fn broken(x: i64) -> i64 { x + 1 }

#[test]
fn values() {
    assert_eq!(doubled(3), 6);
    assert_eq!(broken(2), 4);
}
"#;

fn fixture() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-logic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lib.rs");
    fs::write(&path, SOURCE).unwrap();
    path
}

fn ask(path: &PathBuf, question: &str) -> (String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(path)
        .arg(question)
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_documented_contract_is_judged_against_its_body() {
    let path = fixture();
    let (stdout, code) = ask(&path, "is fn classify illogical?");
    assert!(stdout.contains("yes:"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");

    let (stdout, code) = ask(&path, "is fn wrong illogical?");
    assert!(stdout.contains("no:"), "{stdout}");
    // The diagnosis names the arm: contract 2, body 1.
    assert!(
        stdout.contains("contract arm `x > 10` returns `2`"),
        "{stdout}"
    );
    assert!(stdout.contains("body returns `1`"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");

    // A loop sum and a `returns the sum of xs` contract are one mechanism.
    let (stdout, code) = ask(&path, "is fn total illogical?");
    assert!(stdout.contains("yes:"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");

    // No mechanism doc: the function's own tests are the contract.
    let (stdout, code) = ask(&path, "is fn doubled illogical?");
    assert!(stdout.contains("yes:"), "{stdout}");
    assert!(stdout.contains("literal-argument test"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");

    let (stdout, code) = ask(&path, "is fn broken illogical?");
    assert!(stdout.contains("no:"), "{stdout}");
    assert!(stdout.contains("broken(2) = 3"), "{stdout}");
    assert!(stdout.contains("expects `4`"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");

    let (stdout, code) = ask(&path, "is fn plain illogical?");
    assert!(stdout.contains("refused:"), "{stdout}");
    assert!(stdout.contains("literal-argument test"), "{stdout}");
    assert_eq!(code, Some(1), "{stdout}");

    let (stdout, code) = ask(&path, "is fn missing illogical?");
    assert!(stdout.contains("no function"), "{stdout}");
    assert_eq!(code, Some(1), "{stdout}");

    let (stdout, code) = ask(&path, "is this function illogical?");
    assert!(stdout.contains("name the function"), "{stdout}");
    assert_eq!(code, Some(1), "{stdout}");

    let _ = fs::remove_dir_all(path.parent().unwrap());
}
