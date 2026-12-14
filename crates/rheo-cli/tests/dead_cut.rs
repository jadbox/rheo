//! Optimize's certified dead-code deletion: preview, versioned write, undo,
//! and refusals for unversioned/dirty trees.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn live_enabled() -> bool {
    if rust_analyzer_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
    }
    eprintln!("skip: rust-analyzer not installed");
    false
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-dead-cut-cli-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"dead_cut_cli\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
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

fn commit_base(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["add", "."]);
    git(
        dir,
        &[
            "-c",
            "user.email=a@b",
            "-c",
            "user.name=a",
            "commit",
            "-qm",
            "base",
        ],
    );
}

#[test]
fn optimize_deletes_certified_dead_function_and_file_with_undo() {
    if !live_enabled() {
        return;
    }
    let dir = scratch("delete");
    let lib = dir.join("src/lib.rs");
    let dead_file = dir.join("src/dead_file.rs");
    let lib_before =
        "mod dead_file;\n\nfn dead_fn() -> i32 {\n    1\n}\n\npub fn live() -> i32 {\n    2\n}\n";
    let file_before = "fn dead_file_fn() -> i32 {\n    3\n}\n";
    fs::write(&lib, lib_before).unwrap();
    fs::write(&dead_file, file_before).unwrap();
    commit_base(&dir);

    let preview = Command::new(binary())
        .args(["optimize", dir.to_str().unwrap()])
        .output()
        .expect("preview");
    let preview_out = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.status.success(), "{preview_out}");
    assert!(preview_out.contains("removable"), "{preview_out}");
    assert!(preview_out.contains("dead_fn"), "{preview_out}");
    assert!(preview_out.contains("dead_file"), "{preview_out}");
    assert_eq!(fs::read_to_string(&lib).unwrap(), lib_before);
    assert!(dead_file.is_file());

    let write = Command::new(binary())
        .args(["optimize", dir.to_str().unwrap(), "--write"])
        .output()
        .expect("write");
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&write.stdout),
        String::from_utf8_lossy(&write.stderr)
    );
    assert!(write.status.success(), "{out}");
    assert!(out.contains("removed function"), "{out}");
    assert!(out.contains("removed file"), "{out}");
    assert!(out.contains("version control is durable recovery"), "{out}");
    assert!(!fs::read_to_string(&lib).unwrap().contains("dead_fn"));
    assert!(fs::read_to_string(&lib).unwrap().contains("pub fn live"));
    assert!(!dead_file.exists());

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().unwrap(),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    let undo_out = String::from_utf8_lossy(&undo.stdout);
    assert!(undo.status.success(), "{undo_out}");
    assert_eq!(fs::read_to_string(&lib).unwrap(), lib_before);
    assert_eq!(fs::read_to_string(&dead_file).unwrap(), file_before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn optimize_refuses_unversioned_and_dirty_cuts() {
    if !live_enabled() {
        return;
    }
    let nongit = scratch("nongit");
    let lib = nongit.join("src/lib.rs");
    let original = "fn dead_fn() -> i32 {\n    1\n}\n\npub fn live() -> i32 {\n    2\n}\n";
    fs::write(&lib, original).unwrap();
    let write = Command::new(binary())
        .args(["optimize", nongit.to_str().unwrap(), "--write"])
        .output()
        .expect("nongit write");
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&write.stdout),
        String::from_utf8_lossy(&write.stderr)
    );
    assert!(write.status.success(), "{out}");
    assert!(
        out.contains("removable (unversioned; not deleted)"),
        "{out}"
    );
    assert_eq!(fs::read_to_string(&lib).unwrap(), original);

    let dirty = scratch("dirty");
    let dirty_lib = dirty.join("src/lib.rs");
    let committed = "fn dead_fn() -> i32 {\n    1\n}\n\npub fn live() -> i32 {\n    2\n}\n";
    fs::write(&dirty_lib, committed).unwrap();
    commit_base(&dirty);
    let modified = format!("// dirty\n{committed}");
    fs::write(&dirty_lib, &modified).unwrap();
    let write = Command::new(binary())
        .args(["optimize", dirty.to_str().unwrap(), "--write"])
        .output()
        .expect("dirty write");
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&write.stdout),
        String::from_utf8_lossy(&write.stderr)
    );
    assert!(write.status.success(), "{out}");
    assert!(
        out.contains("removable (unversioned; not deleted)"),
        "{out}"
    );
    assert_eq!(fs::read_to_string(&dirty_lib).unwrap(), modified);
    let _ = fs::remove_dir_all(&nongit);
    let _ = fs::remove_dir_all(&dirty);
}
