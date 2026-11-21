//! `rheo-llm ask`: profile-driven narrative pilot and claims mode.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const TEXT: &str = "=== page 1 ===\nTest Book\nLeto and Ghanima are the twins. Alia watches Paul. Paul is dead.\n\u{c}=== page 2 ===\nNamri's body hit him. Duncan Idaho sagged onto the blade.\n\u{c}=== page 3 ===\nAlia struck the steps far below.\n";
const CHARACTERS: &str = "leto\tLeto\tLeto\nghanima\tGhanima\tGhanima\nalia\tAlia\tAlia\npaul\tPaul\tPaul\nnamri\tNamri\tNamri|Namri's\nduncan\tDuncan Idaho\tDuncan Idaho|Duncan|Idaho\n";
const EVENTS: &str = "paul\tdeath\t1\tPaul is dead\nnamri\tdeath\t2\tNamri's body hit him\nduncan\tdeath\t2\tIdaho sagged onto the blade\nalia\tdeath\t3\tAlia struck the steps far below\n";
const SCENES: &str = "a\t1\t1\t1\nb\t2\t2\t2\nc\t3\t3\t3\n";
const NARRATIVE: &str = "sort entity.\nsort scene.\nsort event.\nsort kind.\nsort count.\nsort value.\npred entity(entity).\npred display(entity, value).\npred mention(entity, count).\npred scene(scene).\npred scene_order(scene, count).\npred scene_pages(scene, count, count).\npred event(event).\npred event_entity(event, entity).\npred event_kind(event, kind).\npred event_page(event, count).\npred event_scene(event, scene).\npred event_order(event, count).\npred event_quote(event, value).\npred coverage(kind, count).\nfact @src(\"test:profile\") entity(leto).\nfact @src(\"test:profile\") display(leto, \"Leto\").\nfact @src(\"test:mentions\") mention(leto, \"1\").\nfact @src(\"test:profile\") entity(ghanima).\nfact @src(\"test:profile\") display(ghanima, \"Ghanima\").\nfact @src(\"test:mentions\") mention(ghanima, \"1\").\nfact @src(\"test:profile\") entity(alia).\nfact @src(\"test:profile\") display(alia, \"Alia\").\nfact @src(\"test:mentions\") mention(alia, \"2\").\nfact @src(\"test:profile\") entity(paul).\nfact @src(\"test:profile\") display(paul, \"Paul\").\nfact @src(\"test:mentions\") mention(paul, \"2\").\nfact @src(\"test:profile\") entity(namri).\nfact @src(\"test:profile\") display(namri, \"Namri\").\nfact @src(\"test:mentions\") mention(namri, \"1\").\nfact @src(\"test:profile\") entity(duncan).\nfact @src(\"test:profile\") display(duncan, \"Duncan Idaho\").\nfact @src(\"test:mentions\") mention(duncan, \"1\").\nfact @src(\"test:profile\") scene(a).\nfact @src(\"test:profile\") scene_order(a, \"1\").\nfact @src(\"test:profile\") scene_pages(a, \"1\", \"1\").\nfact @src(\"test:profile\") scene(b).\nfact @src(\"test:profile\") scene_order(b, \"2\").\nfact @src(\"test:profile\") scene_pages(b, \"2\", \"2\").\nfact @src(\"test:profile\") scene(c).\nfact @src(\"test:profile\") scene_order(c, \"3\").\nfact @src(\"test:profile\") scene_pages(c, \"3\", \"3\").\nfact @src(\"test:p1\") event(e_paul).\nfact @src(\"test:p1\") event_entity(e_paul, paul).\nfact @src(\"test:p1\") event_kind(e_paul, death).\nfact @src(\"test:p1\") event_page(e_paul, \"1\").\nfact @src(\"test:p1\") event_scene(e_paul, a).\nfact @src(\"test:p1\") event_order(e_paul, \"1\").\nfact @src(\"test:p1\") event_quote(e_paul, \"Paul is dead\").\nfact @src(\"test:p2\") event(e_namri).\nfact @src(\"test:p2\") event_entity(e_namri, namri).\nfact @src(\"test:p2\") event_kind(e_namri, death).\nfact @src(\"test:p2\") event_page(e_namri, \"2\").\nfact @src(\"test:p2\") event_scene(e_namri, b).\nfact @src(\"test:p2\") event_order(e_namri, \"2\").\nfact @src(\"test:p2\") event_quote(e_namri, \"Namri's body hit him\").\nfact @src(\"test:p2\") event(e_duncan).\nfact @src(\"test:p2\") event_entity(e_duncan, duncan).\nfact @src(\"test:p2\") event_kind(e_duncan, death).\nfact @src(\"test:p2\") event_page(e_duncan, \"2\").\nfact @src(\"test:p2\") event_scene(e_duncan, b).\nfact @src(\"test:p2\") event_order(e_duncan, \"2\").\nfact @src(\"test:p2\") event_quote(e_duncan, \"Idaho sagged onto the blade\").\nfact @src(\"test:p3\") event(e_alia).\nfact @src(\"test:p3\") event_entity(e_alia, alia).\nfact @src(\"test:p3\") event_kind(e_alia, death).\nfact @src(\"test:p3\") event_page(e_alia, \"3\").\nfact @src(\"test:p3\") event_scene(e_alia, c).\nfact @src(\"test:p3\") event_order(e_alia, \"3\").\nfact @src(\"test:p3\") event_quote(e_alia, \"Alia struck the steps far below\").\nfact @src(\"test:profile\") coverage(entity, \"6\").\nfact @src(\"test:profile\") coverage(scene, \"3\").\nfact @src(\"test:profile\") coverage(event, \"4\").\n";

const PROFILE: &str = "title\tTest Book\nmatch\ttest book\nnarrative\tnarrative.rhl\nentities\tcharacters.tsv\nevents\tevents.tsv\nscopes\tscenes.tsv\nsalience\tmentions\nlimit\t3\nentity_label\tmain characters\nevent_label\texplicit deaths\nintersection_label\tof the main characters\nintent\tmain\tmain character|central character|protagonist\tentities:salience\nintent\tdeaths\tdied|dies|dead|death\tevents:death\nintent\tleads\twho leads|leading\tentities:salience\nevent\tdeath\tdied|dead|killed|body|struck|blade|sagged\n";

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
    fs::write(profile.join("narrative.rhl"), NARRATIVE).expect("narrative");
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

#[test]
fn narrative_mismatch_refuses() {
    let (text, profile) = setup("narrative-mismatch");
    let path = profile.join("narrative.rhl");
    let source = fs::read_to_string(&path).expect("narrative");
    fs::write(
        &path,
        source.replace("mention(alia, \"2\")", "mention(alia, \"99\")"),
    )
    .expect("narrative");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who are the main characters?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("mention mismatch for `alia`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}
