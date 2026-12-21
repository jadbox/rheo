//! A multi-file source patch containing WGSL is a content witness, not an
//! unchecked manifest: the Rust side keeps its red-before witness while the
//! shader rides the same gated transaction.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-diff-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_patch_with_rust_and_wgsl_writes_without_an_unchecked_refusal() {
    let dir = temp("mixed");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"wgsl_diff_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let rust_before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let rust_after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let shader_before = "fn shade() -> f32 {\n    1.0\n}\n";
    let shader_after = "fn shade() -> f32 {\n    2.0\n}\n";
    fs::write(dir.join("src/lib.rs"), rust_before).expect("lib");
    fs::write(dir.join("src/room.wgsl"), shader_before).expect("shader");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(
        &dir,
        &[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "base",
        ],
    );
    fs::write(dir.join("src/lib.rs"), rust_after).expect("lib after");
    fs::write(dir.join("src/room.wgsl"), shader_after).expect("shader after");
    let patch = {
        let output = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["diff"])
            .output()
            .expect("git diff");
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    git(&dir, &["checkout", "--", "."]);
    let patch_path = dir.join("change.patch");
    fs::write(&patch_path, patch).expect("patch");

    let output = Command::new(binary())
        .args([
            "heal",
            "--diff",
            patch_path.to_str().expect("patch"),
            "--root",
            dir.to_str().expect("root"),
            "--write",
            "--json",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(!text.contains("unchecked files"), "{text}");
    assert!(text.contains("\"status\": \"written\""), "{text}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("lib"),
        rust_after
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/room.wgsl")).expect("shader"),
        shader_after
    );
    let _ = fs::remove_dir_all(&dir);
}
