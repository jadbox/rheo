//! `rheo gate`: the read-only check on the working diff, at the commit.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-gate-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("dir");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"gate_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n",
    )
    .expect("lib");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    assert!(
        git(
            &dir,
            &[
                "-c",
                "user.email=g@e",
                "-c",
                "user.name=g",
                "commit",
                "-qm",
                "base"
            ]
        )
        .status
        .success()
    );
    dir
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git")
}

fn gate(dir: &Path) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["gate", "--root"])
        .arg(dir)
        .output()
        .expect("gate");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn a_witnessed_change_is_green() {
    let dir = repo("witnessed");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n",
    )
    .expect("after");
    let (code, output) = gate(&dir);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: witnessed"), "{output}");
    assert!(output.contains("red-before: assert"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_weak_test_is_red() {
    let dir = repo("weak");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n",
    )
    .expect("after");
    let (code, output) = gate(&dir);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("UnknownWeakOracle"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_clean_tree_has_nothing_to_gate() {
    let dir = repo("clean");
    let (code, output) = gate(&dir);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("no changes"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}
