//! `review <doc> against <code>`: a document claim about a function meets the
//! declaration, and a mismatch names the field and both spans.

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

fn require_lexicon() -> Option<PathBuf> {
    let lexicon = lexicon();
    if lexicon.is_none() && std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1, but WordNet is not installed");
    }
    lexicon
}

const DOC: &str = "# Contract\n\nThe `first_word` function returns a string.\n";
const STR: &str = "fn first_word(s: &String) -> &str {\n    &s[..]\n}\n";
const LEN: &str = "fn first_word(s: &String) -> usize {\n    s.len()\n}\n";

fn fixture(tag: &str, code: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(
        &format!("doc-{tag}"),
        &[("contract.md", DOC), ("lib.rs", code)],
    )
}

fn review(dir: &Path, lexicon: &Path, doc: &str, code: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("review {doc} against {code}"))
        .current_dir(dir)
        .env("RHEO_LEXICONS", lexicon)
        .output()
        .expect("run rheo");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_document_claim_matches_the_declaration() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = fixture("match", STR);
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.rs");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("match contract.md:3"), "{stdout}");
    assert!(stdout.contains("1 match"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_return_mismatch_names_the_field_and_both_spans() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = fixture("mismatch", LEN);
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.rs");
    assert_eq!(code, Some(2), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("return says `string`, code says `number`"),
        "{stdout}"
    );
    assert!(stdout.contains("contract.md:3"), "{stdout}");
    assert!(stdout.contains("line 1"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_python_document_claim_matches_and_contradicts_its_declaration() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = fixture("py", STR);
    fs::write(
        dir.join("lib.py"),
        "def first_word(s: str) -> str:\n    return s\n",
    )
    .expect("py");
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.py");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("match contract.md:3"), "{stdout}");
    assert!(stdout.contains("1 match"), "{stdout}");
    fs::write(
        dir.join("lib.py"),
        "def first_word(s: str) -> int:\n    return len(s)\n",
    )
    .expect("py mismatch");
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.py");
    assert_eq!(code, Some(2), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("return says `string`, code says `number`"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn another_language_names_the_missing_contract_adapter() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = fixture("wgsl", STR);
    fs::write(dir.join("lib.wgsl"), "fn first_word() -> i32 { 0 }\n").expect("wgsl");
    let (_, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.wgsl");
    assert_eq!(code, Some(3), "{stderr}");
    assert!(stderr.contains("needs a declaration contract"), "{stderr}");
    assert!(stderr.contains("WGSL has no contract adapter"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}

const TS_OPTION: &str =
    "export function parseTaskLine(line: string): ParsedTask | null {\n  return null;\n}\n";
const TS_NUMBER: &str = "export function skipSpaces(text: string): number {\n  return 0;\n}\n";
const TS_RECORD: &str =
    "export function readTaskInput(row: unknown): Record<string, number> {\n  return {};\n}\n";

fn ts_fixture(tag: &str, doc: &str, code: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-doc-ts-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fixture dir");
    fs::write(dir.join("contract.md"), doc).expect("doc");
    fs::write(dir.join("parse.ts"), code).expect("code");
    dir
}

#[test]
fn a_typescript_claim_matches_the_declaration() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = ts_fixture(
        "match",
        "# Contract\n\nThe `parseTaskLine` function returns an option.\n",
        TS_OPTION,
    );
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "parse.ts");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("match contract.md:3"), "{stdout}");
    assert!(stdout.contains("1 match"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_typescript_return_mismatch_names_the_field_and_both_spans() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = ts_fixture(
        "mismatch",
        "# Contract\n\nThe `skipSpaces` function returns a string.\n",
        TS_NUMBER,
    );
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "parse.ts");
    assert_eq!(code, Some(2), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("return says `string`, code says `number`"),
        "{stdout}"
    );
    assert!(stdout.contains("contract.md:3"), "{stdout}");
    assert!(stdout.contains("line 1"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_typescript_type_outside_the_kind_table_refuses() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = ts_fixture(
        "record",
        "# Contract\n\nThe `readTaskInput` function returns a number.\n",
        TS_RECORD,
    );
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "parse.ts");
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("refused contract.md:3: the source type is not in the kind table"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}
const PACK: &str = "fn pack() -> Option<i32> {\n    Some(1)\n}\n";
const BAD: &str = "fn pack() -> Option<i32> {\n    Some(\"x\")\n}\n";

#[test]
fn a_body_that_constructs_another_payload_is_a_finding() {
    let Some(lexicon) = require_lexicon() else {
        return;
    };
    let dir = fixture("body", PACK);
    fs::write(
        dir.join("contract.md"),
        "# Contract\n\nThe `pack` function returns a number.\n",
    )
    .expect("contract");
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.rs");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("body 1 agree"), "{stdout}");
    fs::write(dir.join("lib.rs"), BAD).expect("bad body");
    let (stdout, stderr, code) = review(&dir, &lexicon, "contract.md", "lib.rs");
    assert_eq!(code, Some(2), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("body mismatch"), "{stdout}");
    assert!(stdout.contains("constructs `string`"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}
