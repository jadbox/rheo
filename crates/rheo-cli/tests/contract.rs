//! The `explain` verb states the documented contract (what the function
//! requires and refuses), checked against the body, not only its clause echo.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"/// # Panics
///
/// Panics if the slice is empty.
pub fn first(xs: &[i64]) -> i64 {
    if xs.is_empty() {
        panic!("empty");
    }
    xs[0]
}

/// # Panics
///
/// Panics if the slice is empty.
pub fn quiet(_xs: &[i64]) -> i64 {
    0
}

/// # Safety
///
/// The caller must pass a valid pointer.
pub fn safe_but_documented(x: i64) -> i64 {
    x
}
"#;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-contract-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fixture dir");
    let path = dir.join("contract.rs");
    fs::write(&path, SOURCE).expect("source");
    path
}

fn explain(path: &std::path::Path, name: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("explain {}:{name}", path.display()))
        .output()
        .expect("run rheo");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_panic_contract_holds_and_a_quiet_body_violates_it() {
    let path = fixture("panics");
    let (stdout, stderr, code) = explain(&path, "first");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("contract: holds"), "{stdout}");
    let (stdout, stderr, code) = explain(&path, "quiet");
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("contract: violated `panics`"),
        "{stdout}"
    );
    assert!(stdout.contains("no panic site"), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_safety_heading_on_a_safe_function_is_a_violation() {
    let path = fixture("safety");
    let (stdout, stderr, code) = explain(&path, "safe_but_documented");
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("contract: violated `safety`"),
        "{stdout}"
    );
    assert!(stdout.contains("is safe"), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
const TS: &str = r#"interface Store {
  append(value: number): void;
}

export function replay(store: Store, inputs: number[]): number {
  let count = 0;
  for (const input of inputs) {
    store.append(input);
    count += 1;
  }
  return count;
}

export function safeReplay(store: Store, inputs: number[]): number {
  let count = 0;
  try {
    for (const input of inputs) {
      store.append(input);
      count += 1;
    }
  } catch (error) {
    return count;
  }
  return count;
}
"#;

#[test]
fn a_loop_call_without_a_handler_states_the_partial_failure() {
    let dir = std::env::temp_dir().join(format!("rheo-contract-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fixture dir");
    let path = dir.join("replay.ts");
    fs::write(&path, TS).expect("source");
    let (stdout, stderr, code) = explain(&path, "replay");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("a failure at `store.append(input)` is not caught here"),
        "{stdout}"
    );
    assert!(
        stdout.contains("the earlier iterations are not undone by this body"),
        "{stdout}"
    );
    let (stdout, _, _) = explain(&path, "safeReplay");
    assert!(!stdout.contains("not caught here"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

