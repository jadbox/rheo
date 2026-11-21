//! `rheo-llm ask`: profile-driven narrative pilot and claims mode.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const TEXT: &str = "=== page 1 ===\nTest Book\nLeto and Ghanima are the twins. Alia watches Paul. Paul is dead.\n\u{c}=== page 2 ===\nNamri's body hit him. Duncan Idaho sagged onto the blade.\n\u{c}=== page 3 ===\nAlia struck the steps far below.\n";
const CHARACTERS: &str = "leto\tLeto\tLeto\nghanima\tGhanima\tGhanima\nalia\tAlia\tAlia\npaul\tPaul\tPaul\nnamri\tNamri\tNamri\nduncan\tDuncan Idaho\tDuncan Idaho|Duncan|Idaho\n";
const EVENTS: &str = "paul\tdeath\t1\tPaul is dead\nnamri\tdeath\t2\tNamri's body hit him\nduncan\tdeath\t2\tIdaho sagged onto the blade\nalia\tdeath\t3\tAlia struck the steps far below\n";
const SCENES: &str = "a\t1\t1\t1\nb\t2\t2\t2\nc\t3\t3\t3\n";
const PROFILE: &str = "title\tTest Book\nmatch\ttest book\nentities\tcharacters.tsv\nevents\tevents.tsv\nscopes\tscenes.tsv\nsalience\tmentions\nlimit\t3\nentity_label\tmain characters\nevent_label\texplicit deaths\nintersection_label\tof the main characters\nintent\tmain\tmain character|central character|protagonist\tentities:salience\nintent\tdeaths\tdied|dies|dead|death\tevents:death\nintent\tleads\twho leads|leading\tentities:salience\nevent\tdeath\tdied|dead|killed|body|struck|blade|sagged\n";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-ask-{name}-{}", std::process::id()))
}

fn setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("profile")).expect("ask temp");
    let text = dir.join("book.txt");
    fs::write(&text, TEXT).expect("text");
    let profile = dir.join("profile");
    fs::write(profile.join("characters.tsv"), CHARACTERS).expect("characters");
    fs::write(profile.join("events.tsv"), EVENTS).expect("events");
    fs::write(profile.join("scenes.tsv"), SCENES).expect("scenes");
    fs::write(profile.join("profile.tsv"), PROFILE).expect("profile");
    (text, profile)
}

fn ask(name: &str, question: &str, extra: &[&str]) -> (std::process::Output, PathBuf) {
    let (text, profile) = setup(name);
    let mut command = Command::new(binary());
    command
        .arg("ask")
        .arg(&text)
        .arg(question)
        .arg("--profile")
        .arg(&profile);
    command.args(extra);
    let output = command.output().expect("ask");
    (output, text.parent().expect("parent").to_path_buf())
}

#[test]
fn main_entities_use_the_profile_proxy() {
    let (output, dir) = ask("main", "who are the main characters?", &["--limit", "3"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("main characters (mentions proxy)"),
        "{stdout}"
    );
    assert!(stdout.contains("Alia — 2 mentions"), "{stdout}");
    assert!(
        stdout.contains("`main characters` uses a `mentions` proxy"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn profile_intents_are_not_hardcoded() {
    let (output, dir) = ask("leads", "who leads?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("main characters (mentions proxy)"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn explicit_events_are_attested_with_pages() {
    let (output, dir) = ask("events", "who died by the end?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("explicit deaths (source-attested)"),
        "{stdout}"
    );
    assert!(stdout.contains("Paul — p1"), "{stdout}");
    assert!(stdout.contains("Alia — p3"), "{stdout}");
    assert!(
        stdout.contains("absence is not evidence of absence"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn both_queries_intersect_entities_and_events() {
    let (output, dir) = ask(
        "both",
        "who are the main characters and who died by the end?",
        &[],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("main characters (mentions proxy)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("explicit deaths (source-attested)"),
        "{stdout}"
    );
    assert!(stdout.contains("of the main characters:"), "{stdout}");
    assert!(stdout.contains("Paul"), "{stdout}");
    assert!(stdout.contains("Alia"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn json_uses_generic_rows() {
    let (output, dir) = ask("json", "who died?", &["--json"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"entities\""), "{stdout}");
    assert!(stdout.contains("\"events\""), "{stdout}");
    assert!(stdout.contains("\"intersection\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"admitted\""), "{stdout}");
    assert!(stdout.contains("\"scope\""), "{stdout}");
    assert!(stdout.contains("\"gate\""), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn unsupported_questions_refuse() {
    let (output, dir) = ask("unsupported", "what is the weather?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("can answer"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn missing_profile_refuses() {
    let dir = temp("missing-profile");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = dir.join("book.txt");
    fs::write(&text, "=== page 1 ===\nNot a profiled book.\n").expect("text");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no profile matched"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn bad_event_attestation_refuses() {
    let (text, profile) = setup("bad-event");
    fs::write(
        profile.join("events.tsv"),
        "paul\tdeath\t1\tThis quote is not on the page\n",
    )
    .expect("events");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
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
fn through_page_scopes_events() {
    let (output, dir) = ask("through-page", "who died?", &["--through-page", "1"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("scope: through p1 (scope a)"), "{stdout}");
    assert!(stdout.contains("Paul — p1"), "{stdout}");
    assert!(!stdout.contains("Namri"), "{stdout}");
    assert!(!stdout.contains("Alia — p3"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn through_scope_scopes_events() {
    let (output, dir) = ask("through-scope", "who died?", &["--through-scope", "b"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("scope: through p2 (scope b)"), "{stdout}");
    assert!(stdout.contains("Paul — p1"), "{stdout}");
    assert!(stdout.contains("Namri — p2"), "{stdout}");
    assert!(!stdout.contains("Alia — p3"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn scope_options_conflict() {
    let (output, dir) = ask(
        "scope-conflict",
        "who died?",
        &["--through-page", "1", "--through-scope", "b"],
    );
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mutually exclusive"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn unknown_scope_refuses() {
    let (output, dir) = ask(
        "unknown-scope",
        "who died?",
        &["--through-scope", "missing"],
    );
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown scope `missing`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn ask_help_lists_profiles() {
    let output = Command::new(binary())
        .args(["ask", "--help"])
        .output()
        .expect("help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("usage: rheo-llm ask"), "{stdout}");
    assert!(stdout.contains("--profile"), "{stdout}");
    assert!(!stdout.contains("--characters"), "{stdout}");
    assert!(!stdout.contains("--deaths"), "{stdout}");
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
