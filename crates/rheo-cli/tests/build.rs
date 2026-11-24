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

    let source = "=== page 1 ===\nChapter 1 First\nAlpha text.\n\u{c}=== page 2 ===\nChapter 2 Second\nBeta text.\n\u{c}=== page 3 ===\nGamma text.\n";
    fs::write(dir.join("doc.txt"), source).expect("doc");
    let page_build = Command::new(binary())
        .args([
            "-p",
            "produce a markdown file from pages 1-2 of doc.txt in notes.md",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("page build");
    assert!(
        page_build.status.success(),
        "{}",
        String::from_utf8_lossy(&page_build.stderr)
    );
    let notes = fs::read_to_string(dir.join("notes.md")).expect("notes");
    assert!(notes.contains("Alpha text"), "{notes}");
    assert!(notes.contains("Beta text"), "{notes}");
    assert!(!notes.contains("Gamma text"), "{notes}");

    let section_build = Command::new(binary())
        .args([
            "-p",
            "develop an html list from the section titles of doc.txt in outline.html",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("section build");
    assert!(
        section_build.status.success(),
        "{}",
        String::from_utf8_lossy(&section_build.stderr)
    );
    let outline = fs::read_to_string(dir.join("outline.html")).expect("outline");
    assert!(outline.contains("Chapter 1 First"), "{outline}");
    assert!(outline.contains("<li>Chapter 2 Second</li>"), "{outline}");

    let outside = dir
        .parent()
        .expect("tmpagent")
        .join(format!("outside-{}.txt", std::process::id()));
    let _ = fs::remove_file(&outside);
    let escape = Command::new(binary())
        .args([
            "-p",
            "make an html list with items cat in ../escape.html",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("escape build");
    assert!(!escape.status.success(), "path traversal was accepted");
    assert!(!dir.parent().expect("tmpagent").join("escape.html").exists());

    let outside_target = dir
        .parent()
        .expect("tmpagent")
        .join(format!("outside-target-{}.txt", std::process::id()));
    fs::write(&outside_target, "outside").expect("outside");
    let link = dir.join("linked.html");
    std::os::unix::fs::symlink(&outside_target, &link).expect("symlink");
    let symlink_build = Command::new(binary())
        .args([
            "-p",
            "make an html list with items cat in linked.html",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("symlink build");
    assert!(
        !symlink_build.status.success(),
        "symlink write was accepted"
    );
    assert_eq!(
        fs::read_to_string(&outside_target).expect("outside"),
        "outside"
    );

    let cargo_root = dir.join("cargo");
    fs::create_dir_all(cargo_root.join("src")).expect("cargo src");
    fs::write(
        cargo_root.join("Cargo.toml"),
        "[package]\nname = \"generated\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let cargo_build = Command::new(binary())
        .args([
            "-p",
            "make a rust function named list_html that returns a string that contains an html list with items cat in src/lib.rs",
            "--root",
        ])
        .arg(&cargo_root)
        .arg("--yes")
        .stdin(std::process::Stdio::null())
        .output()
        .expect("cargo build");
    assert!(
        cargo_build.status.success(),
        "{}",
        String::from_utf8_lossy(&cargo_build.stderr)
    );

    let _ = fs::remove_file(&outside_target);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn overwrite_preview_shows_removed_lines() {
    let dir = root()
        .join("tmpagent")
        .join(format!("build-overwrite-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("overwrite root");
    fs::write(dir.join("page.html"), "<p>old</p>\n").expect("old page");

    let output = Command::new(binary())
        .args([
            "-p",
            "make an html list with items cat in page.html",
            "--yes",
            "--no-verify",
            "--root",
        ])
        .arg(&dir)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("overwrite build");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("--- a/page.html"), "{stdout}");
    assert!(stdout.contains("- <p>old</p>"), "{stdout}");
    assert!(stdout.contains("+ <ul>"), "{stdout}");
    let page = fs::read_to_string(dir.join("page.html")).expect("page");
    assert!(page.contains("<ul>"), "{page}");
    assert!(!page.contains("<p>old</p>"), "{page}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_rust_function_refuses_to_overwrite_an_existing_file() {
    let dir = root()
        .join("tmpagent")
        .join(format!("build-guard-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("guard src");
    let existing = "fn main() { println!(\"hi\"); }\n";
    fs::write(dir.join("src/main.rs"), existing).expect("existing main");

    let output = Command::new(binary())
        .args([
            "-p",
            "make a rust function named health_body that returns a string that contains an html list with items ok in src/main.rs",
            "--yes",
            "--no-verify",
            "--root",
        ])
        .arg(&dir)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("guard build");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stdout}{stderr}");
    assert!(stderr.contains("already has content"), "{stdout}{stderr}");
    let main = fs::read_to_string(dir.join("src/main.rs")).expect("main");
    assert_eq!(main, existing, "main.rs must be unchanged");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rewrites_ordinary_phrasing() {
    let dir = root()
        .join("tmpagent")
        .join(format!("build-rewrite-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("rewrite root");
    fs::write(
        dir.join("doc.txt"),
        "=== page 1 ===\nChapter 1 First\nAlpha text.\n\u{c}=== page 2 ===\nChapter 2 Second\nBeta text.\n\u{c}=== page 3 ===\nGamma text.\n",
    )
    .expect("doc");

    let output = Command::new(binary())
        .args([
            "-p",
            "turn pages 1-2 of doc.txt into markdown in notes.md",
            "--root",
        ])
        .arg(&dir)
        .args(["--yes", "--no-verify"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("rewrite build");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let notes = fs::read_to_string(dir.join("notes.md")).expect("notes");
    assert!(notes.contains("Alpha text."), "{notes}");
    assert!(notes.contains("Beta text."), "{notes}");
    assert!(!notes.contains("Gamma text."), "{notes}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scope_binds_one_document_and_explicit_source_wins() {
    let dir = root()
        .join("tmpagent")
        .join(format!("build-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scope root");
    fs::write(
        dir.join("doc.txt"),
        "=== page 1 ===\nChapter 1 First\nAlpha text.\n\u{c}=== page 2 ===\nChapter 2 Second\nBeta text.\n",
    )
    .expect("doc");
    fs::write(
        dir.join("other.txt"),
        "=== page 1 ===\nChapter 9 Other\nOther text.\n",
    )
    .expect("other");

    let run = |args: &[&str]| {
        Command::new(binary())
            .args(args)
            .arg("--root")
            .arg(&dir)
            .args(["--yes", "--no-verify"])
            .stdin(std::process::Stdio::null())
            .output()
            .expect("scope build")
    };

    let scoped = run(&[
        "--document",
        "doc.txt",
        "-p",
        "turn the section titles into an html list in outline.html",
    ]);
    let stdout = String::from_utf8_lossy(&scoped.stdout);
    let stderr = String::from_utf8_lossy(&scoped.stderr);
    assert_eq!(scoped.status.code(), Some(0), "{stdout}{stderr}");
    let outline = fs::read_to_string(dir.join("outline.html")).expect("outline");
    assert!(outline.contains("Chapter 1 First"), "{outline}");
    assert!(outline.contains("Chapter 2 Second"), "{outline}");

    let unscoped = run(&[
        "-p",
        "turn the section titles into an html list in missing.html",
    ]);
    let stderr = String::from_utf8_lossy(&unscoped.stderr);
    assert_ne!(unscoped.status.code(), Some(0));
    assert!(stderr.contains("needs a source document"), "{stderr}");
    assert!(!dir.join("missing.html").exists());

    let explicit = run(&[
        "--document",
        "other.txt",
        "-p",
        "make an html list from the section titles of doc.txt in explicit.html",
    ]);
    let stdout = String::from_utf8_lossy(&explicit.stdout);
    let stderr = String::from_utf8_lossy(&explicit.stderr);
    assert_eq!(explicit.status.code(), Some(0), "{stdout}{stderr}");
    let explicit_html = fs::read_to_string(dir.join("explicit.html")).expect("explicit");
    assert!(explicit_html.contains("Chapter 1 First"), "{explicit_html}");
    assert!(
        !explicit_html.contains("Chapter 9 Other"),
        "{explicit_html}"
    );

    let _ = fs::remove_dir_all(&dir);
}
