//! The Python construct: the same request model, the language's compiler as
//! the oracle.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-py-construct-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.py"), "def seed():\n    return 0\n").unwrap();
    dir
}

#[test]
fn a_python_fallback_constructs_and_reads_back() {
    if Command::new("python3").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("python3 is required for the Python construct test");
        }
        return;
    }
    let dir = fixture("fallback");
    let file = dir.join("a.py");
    let prompt = format!(
        "add a function named pick that returns `a` when present; otherwise `b` when present; otherwise `\"none\"` to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("def pick(a, b):"), "{text}");
    assert!(text.contains("return a or b or \"none\""), "{text}");
    assert_eq!(text.matches("def pick").count(), 1, "{text}");
    assert!(text.contains("def seed()"), "{text}");
    let check = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-p")
        .arg(format!("check {}", file.display()))
        .output()
        .expect("check");
    let out = String::from_utf8_lossy(&check.stdout);
    assert!(
        out.contains("2 functions, 2 exact (2 byte-exact), 0 not exact, 0 refused"),
        "{out}"
    );
}

#[test]
fn a_python_append_previews_without_writing_and_refuses_garbage() {
    if Command::new("python3").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("python3 is required for the Python construct test");
        }
        return;
    }
    let dir = fixture("preview");
    let file = dir.join("a.py");
    let before = fs::read_to_string(&file).unwrap();
    // Preview (no -y): the claim and generated source print, nothing writes.
    let prompt =
        "add a function named word_total(text) that returns the number of words in text to a.py";
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["-p", prompt])
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(text.contains("preview: would append"), "{text}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before, "{text}");
    // A mechanism outside the declared table refuses by name, unwritten.
    let prompt =
        "add a function named uniques(text) that returns the number of unique words in text to a.py";
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["-y", "-p", prompt])
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.status.success(), "{text}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before, "{text}");
    let _ = fs::remove_dir_all(&dir);
}
