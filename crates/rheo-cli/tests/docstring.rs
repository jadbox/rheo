//! `audit <file.py> --docstring`: a docstring is a document surface. Its
//! sentences are claims with source lines, or a named refusal at the line;
//! a file with no docstring refuses by name.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn lexicon() -> Option<PathBuf> {
    let candidate = std::env::var_os("RHEO_LEXICONS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("training/lexicons"));
    candidate
        .join("wordnet-3.1/dict")
        .is_dir()
        .then_some(candidate)
}

/// A missing lexicon is a skip; the strict gate turns it into a failure.
fn require_lexicon() -> Option<PathBuf> {
    let lexicon = lexicon();
    if lexicon.is_none() && std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1, but WordNet is not installed");
    }
    lexicon
}

fn fixture(tag: &str, body: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(&format!("docstring-{tag}"), &[("sample.py", body)])
        .join("sample.py")
}

fn audit(path: &Path, lexicon: Option<&Path>) -> (String, String, Option<i32>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command
        .arg("ask")
        .arg(format!("audit {} --docstring", path.display()));
    if let Some(lexicon) = lexicon {
        command.env("RHEO_LEXICONS", lexicon);
    }
    let output = command.output().expect("run rheo");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

const CLAIMED: &str = "\
\"\"\"The module reads a record and returns a value.\"\"\"

def helper():
    \"\"\"For callers.\"\"\"
    return 1
";

const NONE: &str = "\
def add(a, b):
    return a + b
";

#[test]
fn a_claim_is_read_with_its_line_and_a_claim_free_docstring_refuses() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let path = fixture("claimed", CLAIMED);
    let (stdout, stderr, code) = audit(&path, Some(&lexicon));
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    let label = path.display();
    assert!(stdout.contains("<module> · line 1 · 1 claims"), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "claim {label}:1: The module reads a record and returns a value."
        )),
        "{stdout}"
    );
    // The function docstring carries no finite-verb claim: refused at its own
    // line, not dropped.
    assert!(stdout.contains("helper · line 4"), "{stdout}");
    assert!(
        stdout.contains("refused: `helper` docstring at line 4 carries no claim"),
        "{stdout}"
    );
    assert!(stdout.contains("docstring: 1 claims"), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_raises_section_is_a_contract_not_a_prose_claim() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let body = "\
def parse(text):
    \"\"\"Parse the input.

    Raises:
        ValueError: if empty.
    \"\"\"
    if not text:
        raise ValueError(\"empty\")
    return text
";
    let path = fixture("contract", body);
    let (stdout, _stderr, _code) = audit(&path, Some(&lexicon));
    assert!(stdout.contains("parse · line 2"), "{stdout}");
    assert!(
        !stdout.contains(&format!("claim {}", path.display())),
        "{stdout}"
    );
    assert!(!stdout.contains("Raises:"), "{stdout}");
    assert!(
        stdout.contains("refused: `parse` docstring at line 2 carries no claim"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_file_with_no_docstring_refuses_by_name() {
    let path = fixture("none", NONE);
    let (stdout, stderr, code) = audit(&path, None);
    assert_ne!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(
        stderr.contains("refused: no module, class or function docstring"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
