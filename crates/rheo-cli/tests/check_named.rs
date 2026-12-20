//! `check <file>:<fn>` is the file's read-only report narrowed to one body:
//! a name `explain` prints is a name `check` accepts (law 15).

use std::fs;
use std::process::Command;

fn temp_file(tag: &str, source: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-check-named-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.py");
    fs::write(&file, source).unwrap();
    file
}

fn run(prompt: &str) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(prompt)
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

const SAMPLE: &str = "def first(items):\n    total = 0\n    for item in items:\n        total += item\n    return total\n\n\ndef second(items):\n    out = []\n    for item in items:\n        out.append(item)\n    return out\n";

#[test]
fn check_names_one_python_body() {
    let file = temp_file("one", SAMPLE);
    let (ok, text) = run(&format!("check {}:second", file.display()));
    assert!(ok, "{text}");
    assert!(text.contains("`second` in"), "{text}");
    assert!(text.contains(": exact"), "{text}");
    assert!(
        text.contains("scope: round-trip and documented contract only; tests not run"),
        "{text}"
    );
    assert!(text.contains("sample.py"), "{text}");
    // The selection is one body, not the file's census.
    assert!(!text.contains("first"), "{text}");
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn check_without_a_name_still_reports_every_body() {
    let file = temp_file("all", SAMPLE);
    let (ok, text) = run(&format!("check {}", file.display()));
    assert!(ok, "{text}");
    assert!(text.contains("2 functions, 2 exact"), "{text}");
    assert!(
        text.contains("scope: round-trip fidelity only; tests not run"),
        "{text}"
    );
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn check_reports_the_contract_verdict_beside_round_trip() {
    // `exact` alone is the round-trip verdict (the body re-emits); agents
    // read it as "contract holds". The labelled contract line is the
    // second verdict, and a violated contract fails the check.
    let dir = std::env::temp_dir().join(format!("rheo-check-contract-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    let red = "/// Returns `true` if `energy >= 1.8`.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.75\n}\n";
    fs::write(&file, red).unwrap();
    let (ok, text) = run(&format!("check {}:cleave", file.display()));
    assert!(!ok, "{text}");
    assert!(text.contains(": exact"), "{text}");
    assert!(text.contains("contract: violated"), "{text}");
    assert!(text.contains("1.8"), "{text}");
    // The finding leads: `exact` is the round-trip, not the verdict.
    assert!(
        text.trim_start().starts_with("contract: violated"),
        "{text}"
    );
    let green = "/// Returns `true` if `energy >= 1.8`.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.8\n}\n";
    fs::write(&file, green).unwrap();
    let (ok, text) = run(&format!("check {}:cleave", file.display()));
    assert!(ok, "{text}");
    assert!(text.contains("contract: holds"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_a_python_raises_contract() {
    let source = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    if not text:\n        raise ValueError(\"empty\")\n    return text\n";
    let file = temp_file("py-contract", source);
    let (ok, text) = run(&format!("check {}:parse", file.display()));
    assert!(ok, "{text}");
    assert!(text.contains("contract: holds"), "{text}");
    let quiet = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    return text\n";
    fs::write(&file, quiet).unwrap();
    let (ok, text) = run(&format!("check {}:parse", file.display()));
    assert!(!ok, "{text}");
    assert!(text.contains("contract: violated"), "{text}");
    assert!(text.contains("def parse has no raise site"), "{text}");
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_missing_name_is_not_a_function() {
    let file = temp_file("miss", SAMPLE);
    let (ok, text) = run(&format!("check {}:nope", file.display()));
    assert!(!ok, "{text}");
    assert!(text.contains("`nope` is not a function"), "{text}");
    assert!(text.contains("sample.py"), "{text}");
    let _ = fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn check_reports_an_opposite_presence_doc_contract() {
    let dir = std::env::temp_dir().join(format!("rheo-check-presence-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    let red = "/// Returns true when text is nonempty.\npub fn is_blank(text: &str) -> bool {\n    text.trim().is_empty()\n}\n";
    fs::write(&file, red).unwrap();
    let (ok, text) = run(&format!("check {}:is_blank", file.display()));
    assert!(!ok, "{text}");
    assert!(text.contains("contract: violated"), "{text}");
    let (ok, text) = run(&format!("check {}", file.display()));
    assert!(!ok, "{text}");
    assert!(text.contains("contract: violated"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
