//! `rheo-llm ask`: cited narrative pilot on a page-marked text fixture.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const TEXT: &str = "=== page 1 ===\nLeto and Ghanima are the twins. Alia watches Paul. Paul is dead.\n\u{c}=== page 2 ===\nNamri's body hit him. Duncan Idaho sagged onto the blade.\n\u{c}=== page 3 ===\nAlia struck the steps far below.\n";
const CHARACTERS: &str = "leto\tLeto\tLeto\nghanima\tGhanima\tGhanima\nalia\tAlia\tAlia\npaul\tPaul\tPaul\nnamri\tNamri\tNamri\nduncan\tDuncan Idaho\tDuncan Idaho|Duncan|Idaho\n";
const DEATHS: &str = "paul\t1\tPaul is dead\nnamri\t2\tNamri's body hit him\nduncan\t2\tIdaho sagged onto the blade\nalia\t3\tAlia struck the steps far below\n";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-ask-{name}-{}", std::process::id()))
}

fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("ask temp");
    let text = dir.join("book.txt");
    let characters = dir.join("characters.tsv");
    let deaths = dir.join("deaths.tsv");
    fs::write(&text, TEXT).expect("text");
    fs::write(&characters, CHARACTERS).expect("characters");
    fs::write(&deaths, DEATHS).expect("deaths");
    (text, characters, deaths)
}

fn ask(name: &str, question: &str, extra: &[&str]) -> (std::process::Output, PathBuf) {
    let (text, characters, deaths) = setup(name);
    let mut command = Command::new(binary());
    command
        .arg("ask")
        .arg(&text)
        .arg(question)
        .arg("--characters")
        .arg(&characters)
        .arg("--deaths")
        .arg(&deaths);
    command.args(extra);
    let output = command.output().expect("ask");
    (output, text.parent().expect("parent").to_path_buf())
}

#[test]
fn main_characters_use_a_mention_proxy() {
    let (output, dir) = ask("main", "who are the main characters?", &["--top", "3"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("main characters (mention-count proxy)"),
        "{stdout}"
    );
    assert!(stdout.contains("Alia — 2 mentions"), "{stdout}");
    assert!(
        stdout.contains("\"main\" is a mention-count proxy"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn explicit_deaths_are_attested_with_pages() {
    let (output, dir) = ask("deaths", "who died by the end?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("explicit deaths (source-attested)"),
        "{stdout}"
    );
    assert!(stdout.contains("Paul — p1 — \"Paul is dead\""), "{stdout}");
    assert!(
        stdout.contains("Alia — p3 — \"Alia struck the steps far below\""),
        "{stdout}"
    );
    assert!(stdout.contains("absence is not survival"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn both_questions_intersect_main_and_deaths() {
    let (output, dir) = ask(
        "both",
        "who are the main characters and who died by the end?",
        &[],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("main characters (mention-count proxy)"),
        "{stdout}"
    );
    assert!(stdout.contains("of the main characters:"), "{stdout}");
    assert!(stdout.contains("Paul"), "{stdout}");
    assert!(stdout.contains("Duncan Idaho"), "{stdout}");
    assert!(stdout.contains("Alia"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn json_contains_rows_and_caveats() {
    let (output, dir) = ask("json", "who died by the end?", &["--json"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"deaths\""), "{stdout}");
    assert!(stdout.contains("\"main_deaths\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"attested\""), "{stdout}");
    assert!(stdout.contains("\"caveats\""), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn unsupported_questions_refuse() {
    let (output, dir) = ask("unsupported", "what is the weather?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("I can answer"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn missing_character_lexicon_refuses() {
    let dir = temp("missing-lexicon");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = dir.join("book.txt");
    fs::write(&text, "=== page 1 ===\nA book.\n").expect("text");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no character lexicon"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn bad_death_attestation_refuses() {
    let (text, characters, _) = setup("bad-death");
    let deaths = text.parent().expect("parent").join("bad-deaths.tsv");
    fs::write(&deaths, "paul\t1\tThis quote is not on the page\n").expect("deaths");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--characters")
        .arg(&characters)
        .arg("--deaths")
        .arg(&deaths)
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("not found on page 1"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn ask_help_is_available() {
    let output = Command::new(binary())
        .args(["ask", "--help"])
        .output()
        .expect("help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("usage: rheo-llm ask"), "{stdout}");
    assert!(stdout.contains("mention-count proxy"), "{stdout}");
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn claims_mode_renders_hiley_claims() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("tests/gold/hiley-claims.rhl"))
        .arg("what are the main claims?")
        .arg("--lexicon")
        .arg(root().join("corpora/lexicon/hiley.lex"))
        .output()
        .expect("claims");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("claims:"), "{stdout}");
    assert_eq!(
        stdout.matches("The text asserts that").count(),
        13,
        "{stdout}"
    );
    assert!(
        stdout.contains("process is the primitive notion"),
        "{stdout}"
    );
    assert!(stdout.contains("@src(\"hiley:p1\")"), "{stdout}");
}

#[test]
fn claims_mode_filters_by_term() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("tests/gold/hiley-claims.rhl"))
        .arg("what does it say about process?")
        .arg("--lexicon")
        .arg(root().join("corpora/lexicon/hiley.lex"))
        .output()
        .expect("claims");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("process is the primitive notion"),
        "{stdout}"
    );
    assert!(!stdout.contains("idempotent"), "{stdout}");
}

#[test]
fn claims_mode_requires_a_lexicon() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("tests/gold/hiley-claims.rhl"))
        .arg("what are the main claims?")
        .output()
        .expect("claims");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("requires `--lexicon"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn claims_json_has_spans() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("tests/gold/hiley-claims.rhl"))
        .arg("what does it say about groupoid?")
        .arg("--lexicon")
        .arg(root().join("corpora/lexicon/hiley.lex"))
        .arg("--json")
        .output()
        .expect("claims");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"claims\""), "{stdout}");
    assert!(stdout.contains("\"span\":\"hiley:p5\""), "{stdout}");
}
