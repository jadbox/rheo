//! The simple forms: `rheo "<question>"` and `rheo -p "<question>"`.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-simple-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("notes.txt"), "The treaty was signed by Bob.\n").expect("notes");
    dir
}

fn run(args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(args)
        .output()
        .expect("rheo");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

#[test]
fn a_bare_question_reads_the_named_document_under_root() {
    let dir = scratch();
    let root = dir.to_str().unwrap();
    let (code, stdout) = run(&[
        "--root",
        root,
        "what does notes.txt say about the treaty?",
    ]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("The treaty was signed by Bob."), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_p_form_is_the_same_question() {
    let dir = scratch();
    let root = dir.to_str().unwrap();
    let (code, stdout) = run(&[
        "-p",
        "what does notes.txt say about the treaty?",
        "--root",
        root,
    ]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("The treaty was signed by Bob."), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}
