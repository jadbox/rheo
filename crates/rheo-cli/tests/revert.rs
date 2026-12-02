//! A construct whose body does not compile must leave the file as it was.
//!
//! The mutation is applied before the compiler speaks, so a rejected body is
//! restored from the plan's backup; the file stays byte-identical and the
//! command exits non-zero.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LIB: &str = r#"pub struct Note {
    pub title: String,
    pub body: String,
    pub pinned: bool,
}

pub mod filter;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_exists() {
        let note = Note { title: "a".to_string(), body: "b".to_string(), pinned: true };
        assert!(note.pinned);
    }
}
"#;

const FILTER: &str = "use crate::Note;\n\npub fn titles(notes: &[Note]) -> Vec<String> { notes.iter().map(|note| note.title.clone()).collect() }\n";

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-revert-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"notes\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), LIB).unwrap();
    fs::write(dir.join("src/filter.rs"), FILTER).unwrap();
    dir
}

#[test]
fn a_rejected_body_leaves_the_file_byte_identical() {
    let dir = fixture("pinned");
    let target = dir.join("src/filter.rs");
    let before = fs::read(&target).unwrap();
    // A boolean projection into a `Vec<String>`: the writer emits the map it
    // was asked for, and no compiler fix exists for the element type.
    let prompt = format!(
        "add a function named flags(notes: &[Note]) -> Vec<String> that maps each note in notes to note.pinned to {}",
        target.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["-y", "--root"])
        .arg(&dir)
        .args(["-p", &prompt])
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "a rejected body must fail: {stdout} {stderr}"
    );
    assert!(
        stdout.contains("reverted") || stderr.contains("reverted"),
        "the revert is reported: {stdout} {stderr}"
    );
    assert_eq!(
        fs::read(&target).unwrap(),
        before,
        "the rejected body must not remain:\n{}",
        fs::read_to_string(&target).unwrap()
    );
    // The crate still compiles: the revert restored a valid tree.
    let checked = Command::new(env!("CARGO"))
        .arg("check")
        .current_dir(&dir)
        .output()
        .expect("cargo check");
    assert!(
        checked.status.success(),
        "{}{}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_ambiguous_owned_filter_is_refused_before_writing() {
    // `keeps each note` into `Vec<Note>` from `&[Note]` needs a copy form the
    // sentence does not state. The engine refuses by name; nothing is written.
    let dir = fixture("cloned");
    let target = dir.join("src/filter.rs");
    let before = fs::read(&target).unwrap();
    let prompt = format!(
        "add a function named pinned(notes: &[Note]) -> Vec<Note> that keeps each note in notes when note.pinned to {}",
        target.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["-y", "--root"])
        .arg(&dir)
        .args(["-p", &prompt])
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stdout} {stderr}");
    assert!(
        stdout.contains("state `cloned`") || stderr.contains("state `cloned`"),
        "the refusal names the missing form: {stdout} {stderr}"
    );
    assert_eq!(fs::read(&target).unwrap(), before, "nothing is written");
    let _ = fs::remove_dir_all(&dir);
}
