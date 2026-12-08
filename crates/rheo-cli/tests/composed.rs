//! P5.1 slice 2: a multi-sentence spec composes through the CLI construct
//! path — one impl block, one generated test per clause — and a clause that
//! refuses refuses the whole request by name, writing nothing.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-composed-cli-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe-composed\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn placeholder() {}\n",
    )
    .unwrap();
    dir
}

fn run(dir: &PathBuf, prompt: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(dir)
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run rheo")
}

const SPEC: &str = "If the compiler finds no declaration, it reports an undeclared error. \
The compiler turns on when the pressure is below 10. \
The compiler runs every 2 seconds.";

#[test]
fn a_multi_sentence_spec_composes_into_one_impl_with_clause_tests() {
    let dir = fixture("write");
    let file = dir.join("src/compiler.rs");
    let prompt = format!("add a function that {SPEC} to {}", file.display());
    let output = run(&dir, &prompt);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).expect("composed file written");
    assert!(text.contains("pub struct Compiler;"), "{text}");
    assert!(text.contains("impl Compiler"), "{text}");
    for clause in ["clause_1", "clause_2", "clause_3"] {
        assert!(text.contains(clause), "missing {clause} test in:\n{text}");
    }
    // Wire the new module in, as a user would, then the crate's tests run.
    let mut lib = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    lib.push_str("\npub mod compiler;\n");
    fs::write(dir.join("src/lib.rs"), lib).unwrap();
    let cargo = Command::new("cargo")
        .arg("test")
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .output()
        .expect("cargo test");
    assert!(
        cargo.status.success(),
        "composed crate tests green:\n{}",
        String::from_utf8_lossy(&cargo.stderr)
    );
    // Re-running the same composed spec refuses to duplicate the struct.
    let again = run(&dir, &prompt);
    assert!(
        !again.status.success(),
        "duplicate composed spec must refuse"
    );
}

#[test]
fn a_refusing_clause_refuses_the_whole_composed_request() {
    let dir = fixture("refuse");
    let file = dir.join("src/nope.rs");
    let prompt = format!(
        "add a function that If the compiler finds no declaration, it reports an undeclared error. \
The compiler blorps the fluxgate. to {}",
        file.display()
    );
    let output = run(&dir, &prompt);
    assert!(!output.status.success(), "nonsense clause must refuse");
    assert!(!file.exists(), "a refused composition writes nothing");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stderr.contains("clause 2") || stdout.contains("clause 2"),
        "refusal names the clause:\n{stderr}{stdout}"
    );
}
