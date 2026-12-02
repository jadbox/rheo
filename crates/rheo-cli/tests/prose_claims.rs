//! The prose audit asks the claim reader first: a document whose sentences
//! yield no claim in the declared lexicon refuses by name, while an English
//! document still reports its numeric pair.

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

fn have_lexicon() -> bool {
    std::env::var("RHEO_LEXICONS")
        .ok()
        .is_some_and(|dir| Path::new(&dir).join("wordnet-3.1/dict").is_dir())
        || root().join("training/lexicons/wordnet-3.1/dict").is_dir()
}

/// A missing lexicon is a skip; the strict gate turns it into a failure.
fn require_lexicon() -> bool {
    if have_lexicon() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1, but WordNet is not installed");
    }
    eprintln!("skip: WordNet not installed");
    false
}

fn fixture(tag: &str, body: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-prose-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fixture dir");
    let path = dir.join("doc.md");
    fs::write(&path, body).expect("fixture file");
    path
}

fn audit(path: &Path) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit {}", path.display()))
        .output()
        .expect("run rheo");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_document_with_no_claim_in_the_lexicon_refuses() {
    if !require_lexicon() {
        return;
    }
    // `Le` is an article, `budget`/`reserve` are also WordNet verb lemmas: the
    // numeric audit bound both quantities to `le` and invented a subject.
    let path = fixture(
        "french",
        "# Budget\n\nLe budget est 150 EUR et la reserve est 100 EUR.\n",
    );
    let (stdout, stderr, code) = audit(&path);
    assert_eq!(code, Some(3), "{stdout:?} {stderr:?}");
    assert!(
        stderr.contains("no claim in the declared verb lexicon"),
        "{stderr}"
    );
    assert!(
        stderr.contains("a non-English document is not read as English"),
        "{stderr}"
    );
    assert!(!stdout.contains("disagreement"), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn an_english_pair_still_reports() {
    if !require_lexicon() {
        return;
    }
    let path = fixture(
        "english",
        "# Release\nThe bundle has 3 binaries.\nThe bundle has 201 binaries.\n",
    );
    let (stdout, stderr, code) = audit(&path);
    assert_eq!(code, Some(2), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("disagreement: `bundle` states 3 binary and 201 binary"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn an_irregular_past_is_still_a_finite_claim() {
    if !require_lexicon() {
        return;
    }
    let path = fixture("irregular", "# Review\nCritics gave the film 5 stars.\n");
    let (stdout, stderr, code) = audit(&path);
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(!stderr.contains("no claim"), "{stderr}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}
