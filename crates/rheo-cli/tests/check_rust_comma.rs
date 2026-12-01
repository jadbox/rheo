//! `rheo ask "check <dir>"` on Rust: a trailing comma before `}` is optional
//! punctuation, so `None => g()` and `None => g(),` are the same arm.

use std::fs;
use std::process::Command;

#[test]
fn a_missing_trailing_arm_comma_is_not_a_difference() {
    let dir = std::env::temp_dir().join(format!("rheo-comma-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        "pub fn pick<T, E>(x: Option<T>, g: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    match x {
        Some(v) => Ok(v),
        None => g()
    }
}
",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.display()))
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    assert!(
        !text
            .lines()
            .any(|line| line.contains("not exact: the body")),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
