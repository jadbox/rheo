//! `rheo ask`: profile-driven narrative pilot and claims mode.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TEXT: &str = "=== page 1 ===\nTest Book\nLeto and Ghanima are the twins. Alia watches Paul. Paul is dead.\n\u{c}=== page 2 ===\nNamri's body hit him. Duncan Idaho sagged onto the blade.\n\u{c}=== page 3 ===\nAlia was possessed by Paul. Alia struck the steps far below.\n";
const CHARACTERS: &str = "leto\tLeto\tLeto\nghanima\tGhanima\tGhanima\nalia\tAlia\tAlia\npaul\tPaul\tPaul\nnamri\tNamri\tNamri|Namri's\nduncan\tDuncan Idaho\tDuncan Idaho|Duncan|Idaho\n";
const EVENTS: &str = "e_paul\tdeath\t1\tPaul is dead\ne_namri\tdeath\t2\tNamri's body hit him\ne_duncan\tdeath\t2\tIdaho sagged onto the blade\ne_alia\tdeath\t3\tAlia struck the steps far below\ne_alia_possession\tpossession\t3\tAlia was possessed by Paul\n";
const ROLES: &str = "e_paul\tpatient\tpaul\ne_namri\tpatient\tnamri\ne_duncan\tpatient\tduncan\ne_alia\tpatient\talia\ne_alia_possession\tpatient\talia\ne_alia_possession\tagent\tpaul\n";
const SCENES: &str = "a\t1\t1\t1\nb\t2\t2\t2\nc\t3\t3\t3\n";
const CUE_LEXICON: &str = "possession\ttaken over\tseed\ndeath\tdie\tseed\n";
const NARRATIVE: &str = "sort entity.\nsort scene.\nsort event.\nsort kind.\nsort count.\nsort value.\nsort role.\npred entity(entity).\npred display(entity, value).\npred mention(entity, count).\npred scene(scene).\npred scene_order(scene, count).\npred scene_pages(scene, count, count).\npred event(event).\npred event_kind(event, kind).\npred event_page(event, count).\npred event_scene(event, scene).\npred event_order(event, count).\npred event_quote(event, value).\npred event_role(event, role, entity).\npred coverage(kind, count).\nfact @src(\"test:profile\") entity(leto).\nfact @src(\"test:profile\") display(leto, \"Leto\").\nfact @src(\"test:mentions\") mention(leto, \"1\").\nfact @src(\"test:profile\") entity(ghanima).\nfact @src(\"test:profile\") display(ghanima, \"Ghanima\").\nfact @src(\"test:mentions\") mention(ghanima, \"1\").\nfact @src(\"test:profile\") entity(alia).\nfact @src(\"test:profile\") display(alia, \"Alia\").\nfact @src(\"test:mentions\") mention(alia, \"3\").\nfact @src(\"test:profile\") entity(paul).\nfact @src(\"test:profile\") display(paul, \"Paul\").\nfact @src(\"test:mentions\") mention(paul, \"3\").\nfact @src(\"test:profile\") entity(namri).\nfact @src(\"test:profile\") display(namri, \"Namri\").\nfact @src(\"test:mentions\") mention(namri, \"1\").\nfact @src(\"test:profile\") entity(duncan).\nfact @src(\"test:profile\") display(duncan, \"Duncan Idaho\").\nfact @src(\"test:mentions\") mention(duncan, \"1\").\nfact @src(\"test:profile\") scene(a).\nfact @src(\"test:profile\") scene_order(a, \"1\").\nfact @src(\"test:profile\") scene_pages(a, \"1\", \"1\").\nfact @src(\"test:profile\") scene(b).\nfact @src(\"test:profile\") scene_order(b, \"2\").\nfact @src(\"test:profile\") scene_pages(b, \"2\", \"2\").\nfact @src(\"test:profile\") scene(c).\nfact @src(\"test:profile\") scene_order(c, \"3\").\nfact @src(\"test:profile\") scene_pages(c, \"3\", \"3\").\nfact @src(\"test:p1\") event(e_paul).\nfact @src(\"test:p1\") event_kind(e_paul, death).\nfact @src(\"test:p1\") event_page(e_paul, \"1\").\nfact @src(\"test:p1\") event_scene(e_paul, a).\nfact @src(\"test:p1\") event_order(e_paul, \"1\").\nfact @src(\"test:p1\") event_quote(e_paul, \"Paul is dead\").\nfact @src(\"test:p1\") event_role(e_paul, patient, paul).\nfact @src(\"test:p2\") event(e_namri).\nfact @src(\"test:p2\") event_kind(e_namri, death).\nfact @src(\"test:p2\") event_page(e_namri, \"2\").\nfact @src(\"test:p2\") event_scene(e_namri, b).\nfact @src(\"test:p2\") event_order(e_namri, \"2\").\nfact @src(\"test:p2\") event_quote(e_namri, \"Namri's body hit him\").\nfact @src(\"test:p2\") event_role(e_namri, patient, namri).\nfact @src(\"test:p2\") event(e_duncan).\nfact @src(\"test:p2\") event_kind(e_duncan, death).\nfact @src(\"test:p2\") event_page(e_duncan, \"2\").\nfact @src(\"test:p2\") event_scene(e_duncan, b).\nfact @src(\"test:p2\") event_order(e_duncan, \"2\").\nfact @src(\"test:p2\") event_quote(e_duncan, \"Idaho sagged onto the blade\").\nfact @src(\"test:p2\") event_role(e_duncan, patient, duncan).\nfact @src(\"test:p3\") event(e_alia).\nfact @src(\"test:p3\") event_kind(e_alia, death).\nfact @src(\"test:p3\") event_page(e_alia, \"3\").\nfact @src(\"test:p3\") event_scene(e_alia, c).\nfact @src(\"test:p3\") event_order(e_alia, \"3\").\nfact @src(\"test:p3\") event_quote(e_alia, \"Alia struck the steps far below\").\nfact @src(\"test:p3\") event_role(e_alia, patient, alia).\nfact @src(\"test:p3\") event(e_alia_possession).\nfact @src(\"test:p3\") event_kind(e_alia_possession, possession).\nfact @src(\"test:p3\") event_page(e_alia_possession, \"3\").\nfact @src(\"test:p3\") event_scene(e_alia_possession, c).\nfact @src(\"test:p3\") event_order(e_alia_possession, \"3\").\nfact @src(\"test:p3\") event_quote(e_alia_possession, \"Alia was possessed by Paul\").\nfact @src(\"test:p3\") event_role(e_alia_possession, patient, alia).\nfact @src(\"test:p3\") event_role(e_alia_possession, agent, paul).\nfact @src(\"test:profile\") coverage(entity, \"6\").\nfact @src(\"test:profile\") coverage(scene, \"3\").\nfact @src(\"test:profile\") coverage(event, \"5\").\n";

const PROFILE: &str = "title\tTest Book\nmatch\ttest book\nnarrative\tnarrative.rhl\nentities\tcharacters.tsv\nevents\tevents.tsv\nroles\troles.tsv\ncue_lexicon\tcues.tsv\nscopes\tscenes.tsv\nsalience\tmentions\nlimit\t3\nentity_label\tmain characters\nintersection_label\tin both\nentity_query\tmain character|central character|protagonist\nnegation\tnot|never|no|nor|without|n't|cannot\nreported\tsaid|says|told|tell|asked|asks|claimed|claims|believed|believes|reported|reports|announced|wrote|writes|allegedly|supposedly\nmodal\tif|unless|suppose|supposing|would|could|might|may|will|shall|should\npronoun\the|him|his|she|her|hers|it|its|they|them|their|theirs|who|whom|which\nclause\tas|while|because|though|although|but|if|unless|when|after|before\npassive\twas|were|is|are|been|being|be|by\nfuture\twill|shall|tomorrow|next|going\nconditional\tif|unless|suppose|supposing|would|could|might|may|should\nrelation\tdeath\texplicit deaths\tdied|dead|death|killed|kill|body|struck|blade|sagged\tpatient\tagent=killed|kill\nrelation\tpossession\tpossession events\tpossessed|possesses|possession\tpatient|agent\tagent=possessed|possess|possesses\n";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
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
    fs::write(profile.join("roles.tsv"), ROLES).expect("roles");
    fs::write(profile.join("cues.tsv"), CUE_LEXICON).expect("cues");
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
fn profile_falls_back_to_discovery_for_other_shapes() {
    // The profile has no entity or definition shape; the general reader does.
    let (output, dir) = ask("fallback", "who is Alia?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Alia —"), "{stdout}");
    assert!(stdout.contains("3 mentions"), "{stdout}");
    assert!(!stdout.contains("can answer:"), "{stdout}");

    let (output, dir2) = ask("fallback2", "what is a kwisatz haderach", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Kwisatz") || stdout.contains("no definition"),
        "{stdout}"
    );
    assert!(!stdout.contains("can answer:"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(dir2);
}

#[test]
fn a_declared_event_without_a_relation_cue_refuses() {
    let (text, profile) = setup("weak-cue");
    // The fixture kept `body` as a death cue for the legacy row. The real
    // Dune profile does not: a quote must contain a cue of its own relation.
    let profile_path = profile.join("profile.tsv");
    let strict = fs::read_to_string(&profile_path).expect("profile").replace(
        "died|dead|death|killed|kill|body|struck|blade|sagged",
        "died|dead|death|killed|kill|struck|sagged",
    );
    fs::write(&profile_path, strict).expect("strict profile");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("quote cites no death cue: Namri's body hit him"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn a_how_question_projects_preceding_context() {
    let (text, profile) = setup("cause");
    // Same page and quote; one sentence before the event explains the manner.
    let caused = TEXT.replace(
        "=== page 2 ===\nNamri's body hit him.",
        "=== page 2 ===\nDuncan came in with his knife aimed for the face. Namri's body hit him.",
    );
    fs::write(&text, caused).expect("caused text");
    let narrative = profile.join("narrative.rhl");
    let counts = fs::read_to_string(&narrative)
        .expect("narrative")
        .replace("mention(duncan, \"1\")", "mention(duncan, \"2\")");
    fs::write(&narrative, counts).expect("narrative counts");

    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("How did Namri die?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("context (preceding, not an assertion):"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Duncan came in with his knife aimed for the face."),
        "{stdout}"
    );
    assert!(
        stdout.contains("origin (subject in context, not an assertion):"),
        "{stdout}"
    );
    assert!(stdout.contains("Duncan Idaho — p2"), "{stdout}");

    // A who-question stays a row list; context is only for manner questions.
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("Who died?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(!stdout.contains("context (preceding"), "{stdout}");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn a_transposed_name_suggests_and_a_conjoined_question_splits() {
    let (output, dir) = ask("typo", "How did Namri die and who killed Narmi?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("question: How did Namri die"), "{stdout}");
    assert!(
        stdout.contains("no entity named `Narmi` in this document; did you mean Namri?"),
        "{stdout}"
    );
    assert!(!stdout.contains("cross-document"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_coordinated_noun_phrase_is_not_split() {
    let (output, dir) = ask("coordination", "Who are Namri and Duncan Idaho?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("question: Who are Namri\n"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

const RETURN_TEXT: &str = "=== page 1 ===\nAlice was alive.\n\u{c}=== page 2 ===\nAlice died.\n\u{c}=== page 3 ===\nAlice returned and was alive.\n";
const RETURN_CHARS: &str = "alice\tAlice\tAlice\n";
const RETURN_EVENTS: &str = "e_alive_1\talive\t1\tAlice was alive\ne_dead\tdead\t2\tAlice died\ne_alive_2\talive\t3\tAlice returned and was alive\n";
const RETURN_ROLES: &str =
    "e_alive_1\tpatient\talice\ne_dead\tpatient\talice\ne_alive_2\tpatient\talice\n";
const RETURN_PROFILE: &str = "title\tReturn\nmatch\talice was alive\nentities\tcharacters.tsv\nevents\tevents.tsv\nroles\troles.tsv\nsalience\tmentions\nentity_label\tmain characters\nnegation\tnot|never|no|nor|without|n't|cannot\nreported\tsaid|says|told|tell|asked|asks|claimed|claims|believed|believes|reported|reports|announced|wrote|writes|allegedly|supposedly\nmodal\tif|unless|suppose|supposing|would|could|might|may|will|shall|should\npronoun\the|him|his|she|her|hers|it|its|they|them|their|theirs|who|whom|which\nclause\tas|while|because|though|although|but|if|unless|when|after|before\npassive\twas|were|is|are|been|being|be|by\nfuture\twill|shall|tomorrow|next|going\nconditional\tif|unless|suppose|supposing|would|could|might|may|should\nstate\talive\talive states\talive|living|returned\tpatient\nstate\tdead\tdead states\tdead|died\tpatient\n";

fn ask_return(name: &str, question: &str, extra: &[&str]) -> (std::process::Output, PathBuf) {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("profile")).expect("return temp");
    let text = dir.join("book.txt");
    fs::write(&text, RETURN_TEXT).expect("text");
    let profile = dir.join("profile");
    fs::write(profile.join("characters.tsv"), RETURN_CHARS).expect("characters");
    fs::write(profile.join("events.tsv"), RETURN_EVENTS).expect("events");
    fs::write(profile.join("roles.tsv"), RETURN_ROLES).expect("roles");
    fs::write(profile.join("profile.tsv"), RETURN_PROFILE).expect("profile");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg(question)
        .arg("--profile")
        .arg(&profile)
        .args(extra)
        .output()
        .expect("ask");
    (output, dir)
}

#[test]
fn profile_state_interval_answers_as_of() {
    let (output, dir) = ask_return("return1", "who is alive?", &["--as-of", "1"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Alice"), "{stdout}");
    assert!(stdout.contains("state: alive p1–p1"), "{stdout}");

    let (output, _) = ask_return("return2", "who is dead?", &["--as-of", "2"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Alice"), "{stdout}");
    assert!(stdout.contains("state: dead p2–p2"), "{stdout}");

    let (output, _) = ask_return("return3", "who is alive?", &["--as-of", "2"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("(no attestations)"), "{stdout}");

    let (output, _) = ask_return("return4", "who is alive?", &["--as-of", "3"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("state: alive p3–open"), "{stdout}");

    let (output, _) = ask_return("return5", "who is dead?", &["--as-of", "3"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("(no attestations)"), "{stdout}");

    let (output, _) = ask_return("return6", "who is dead?", &["--as-of", "2", "--json"]);
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains("\"as_of\":2"), "{json}");
    assert!(json.contains("state: dead p2–p2"), "{json}");

    // The interval is derived from the event table; a rebuild is identical.
    let (first, _) = ask_return("return-stable", "who is alive?", &["--as-of", "1"]);
    let (second, _) = ask_return("return-stable", "who is alive?", &["--as-of", "1"]);
    assert_eq!(first.stdout, second.stdout, "rebuild changed the answer");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn profile_page_scope_is_an_interval() {
    let (output, dir) = ask("pagescope", "how many people died on page 2?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count: 2"), "{stdout}");
    assert!(stdout.contains("p2–p2"), "{stdout}");

    let (output, dir2) = ask("pagescope2", "how many people died on pages 1-2?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count: 3"), "{stdout}");

    let (output, dir3) = ask("pagescope3", "how many people died before page 2?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count: 1"), "{stdout}");

    let (output, dir4) = ask("pagescope4", "how many people died after page 2?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count: 1"), "{stdout}");

    let (output, dir5) = ask(
        "pagescope5",
        "how many people died between pages 1 and 2?",
        &[],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("count: 3"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(dir2);
    let _ = fs::remove_dir_all(dir3);
    let _ = fs::remove_dir_all(dir4);
    let _ = fs::remove_dir_all(dir5);
}

#[test]
fn profile_arithmetic_and_ranking_fall_back() {
    // The profile has no numeric or ranking shape. It must not silently
    // ignore the operator and print its death table; the general reader
    // answers (or refuses the unattested kind).
    let (output, dir) = ask("ranking", "who did Alia kill most?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("explicit deaths"), "{stdout}");
    assert!(
        stdout.contains("unknown:") || stdout.contains("event(s)"),
        "{stdout}"
    );

    let (output, dir2) = ask("arith", "how many did Alia kill divided by two?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("explicit deaths"), "{stdout}");
    assert!(
        stdout.contains("unknown:") || stdout.contains("value:"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(dir2);
}

#[test]
fn an_active_kill_is_not_read_as_a_death() {
    // The death relation has no agent role. A subject that is not a death
    // patient must not be reported as one: `Ghanima kill` is not `Ghanima
    // died`.
    let (output, dir) = ask("misread", "how many did Paul kill?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("patient=Paul"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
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
    assert!(stdout.contains("Alia — 3 mentions"), "{stdout}");
    assert!(
        stdout.contains("`main characters` uses a `mentions` proxy"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn profile_entity_phrases_are_not_hardcoded() {
    let (output, dir) = ask("leads", "who is the protagonist?", &[]);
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
        stdout.contains("explicit deaths (source-attested"),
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
        stdout.contains("explicit deaths (source-attested"),
        "{stdout}"
    );
    assert!(stdout.contains("in both:"), "{stdout}");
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
    assert!(stdout.contains("\"relations\""), "{stdout}");
    assert!(stdout.contains("\"intersection\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"admitted\""), "{stdout}");
    assert!(stdout.contains("\"scope\""), "{stdout}");
    assert!(stdout.contains("\"gate\""), "{stdout}");
    // The agent contract: status, reason, and structural rows.
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"reason\":null"), "{stdout}");
    assert!(stdout.contains("\"rows\":["), "{stdout}");
    assert!(stdout.contains("\"quote\""), "{stdout}");
    assert!(stdout.contains("\"snapshot\":\""), "{stdout}");
    assert!(stdout.contains("\"policy_digest\":\""), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_refusal_is_json_too() {
    // Negation is outside the fragment; the refusal keeps its shape.
    let (output, dir) = ask("json-refusal", "who was not possessed?", &["--json"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("\"status\":\"refused\""), "{stdout}");
    assert!(stdout.contains("\"rows\":[]"), "{stdout}");
    assert!(stdout.contains("\"reason\""), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn unsupported_questions_fall_back_to_discovery() {
    // The profile has no definition shape; discovery says why it is unknown.
    let (output, dir) = ask("unsupported", "what is the weather?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("no definition"), "{stdout}");
    assert!(!stdout.contains("can answer"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn missing_profile_falls_back_to_discovery() {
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
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("no profile matched; using discovery"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with("refused:"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn bad_event_attestation_refuses() {
    let (text, profile) = setup("bad-event");
    fs::write(
        profile.join("events.tsv"),
        "e_paul\tdeath\t1\tThis quote is not on the page\n",
    )
    .expect("events");
    fs::write(profile.join("roles.tsv"), "e_paul\tpatient\tpaul\n").expect("roles");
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
    assert!(stdout.contains("usage: rheo ask"), "{stdout}");
    assert!(stdout.contains("--profile"), "{stdout}");
    assert!(!stdout.contains("--characters"), "{stdout}");
    assert!(!stdout.contains("--deaths"), "{stdout}");
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[cfg(feature = "derived-lexicons")]
#[test]
fn claims_mode_renders_hiley_claims() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("crates/rheo-reason/tests/gold/hiley-claims.rhl"))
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

#[cfg(feature = "derived-lexicons")]
#[test]
fn claims_mode_filters_by_term() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("crates/rheo-reason/tests/gold/hiley-claims.rhl"))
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
        .arg(root().join("crates/rheo-reason/tests/gold/hiley-claims.rhl"))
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

#[cfg(feature = "derived-lexicons")]
#[test]
fn claims_json_has_spans() {
    let output = Command::new(binary())
        .arg("ask")
        .arg(root().join("crates/rheo-reason/tests/gold/hiley-claims.rhl"))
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
        source.replace("mention(alia, \"3\")", "mention(alia, \"99\")"),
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

#[test]
fn possession_patient_and_agent_are_profile_driven() {
    let (output, dir) = ask("possessed", "who was possessed in the story?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("possession events (source-attested; role: patient"),
        "{stdout}"
    );
    assert!(stdout.contains("Alia — p3"), "{stdout}");
    assert!(stdout.contains("agent=Paul"), "{stdout}");
    let _ = fs::remove_dir_all(dir);

    let (output, dir) = ask("possessor", "who possessed Alia?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("possession events (source-attested; role: agent"),
        "{stdout}"
    );
    assert!(stdout.contains("Paul — p3"), "{stdout}");
    assert!(stdout.contains("patient=Alia"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn possession_filter_and_intersection() {
    let (output, dir) = ask("possessed-by", "who was possessed by Paul?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Alia — p3"), "{stdout}");
    let _ = fs::remove_dir_all(dir);

    let (output, dir) = ask("possessed-died", "who was possessed and died?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("possession events (source-attested"),
        "{stdout}"
    );
    assert!(
        stdout.contains("explicit deaths (source-attested"),
        "{stdout}"
    );
    assert!(stdout.contains("in both: Alia"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn death_without_agent_role_refuses() {
    let (output, dir) = ask("killed", "who killed Alia?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    // The profile cannot express an agent for death; it falls back to the
    // general reader, which also refuses this fixture. Either way: no rows.
    assert!(
        stdout.contains("has no agent role") || stdout.contains("no attested event kind"),
        "{stdout}"
    );
    assert!(!stdout.contains("  - "), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn duplicate_event_ids_refuse() {
    let (text, profile) = setup("duplicate-event");
    fs::write(
        profile.join("events.tsv"),
        "e_paul\tdeath\t1\tPaul is dead\ne_paul\tdeath\t1\tPaul is dead\n",
    )
    .expect("events");
    fs::write(profile.join("roles.tsv"), "e_paul\tpatient\tpaul\n").expect("roles");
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
        String::from_utf8_lossy(&output.stderr).contains("duplicate event id `e_paul`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn duplicate_role_bindings_refuse() {
    let (text, profile) = setup("duplicate-role");
    fs::write(
        profile.join("roles.tsv"),
        "e_paul\tpatient\tpaul\ne_paul\tpatient\talia\n",
    )
    .expect("roles");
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
        String::from_utf8_lossy(&output.stderr)
            .contains("duplicate role `patient` for event `e_paul`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn role_mismatch_against_corpus_refuses() {
    let (text, profile) = setup("role-mismatch");
    let narrative = fs::read_to_string(profile.join("narrative.rhl")).expect("narrative");
    fs::write(
        profile.join("narrative.rhl"),
        narrative.replace(
            "event_role(e_alia_possession, agent, paul)",
            "event_role(e_alia_possession, agent, alia)",
        ),
    )
    .expect("narrative");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who was possessed?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("event mismatch against profile"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn cue_lexicon_adds_phrase_cues() {
    let (output, dir) = ask("cue-phrase", "who was taken over by Paul?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("possession events (source-attested; role: patient"),
        "{stdout}"
    );
    assert!(stdout.contains("Alia — p3"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn shared_expanded_cue_refuses() {
    let (text, profile) = setup("cue-shared");
    fs::write(
        profile.join("cues.tsv"),
        "possession\ttaken over\tseed\ndeath\ttaken over\tseed\n",
    )
    .expect("cues");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who was possessed?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("cue `taken over` is shared with relation `possession`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn a_golden_answer_gate_compares_a_subset() {
    let (text, profile) = setup("golden");
    let expected = text.parent().expect("parent").join("expected.json");
    fs::write(
        &expected,
        r#"{"status":"answer","rows":[
            {"page":1,"quote":"Paul is dead."},
            {"page":2,"quote":"Duncan Idaho sagged onto the blade."},
            {"page":2,"quote":"Namri's body hit him."},
            {"page":3,"quote":"Alia struck the steps far below."}
        ]}"#,
    )
    .expect("expected");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--test")
        .arg(&expected)
        .arg("--json")
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"proof\":{\"checked\":"), "{stdout}");
    assert!(stderr.contains("test: ok"), "{stderr}");

    fs::write(
        &expected,
        r#"{"rows":[{"page":4},{"page":2},{"page":2},{"page":3}]}"#,
    )
    .expect("wrong expected");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--test")
        .arg(&expected)
        .output()
        .expect("ask");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("test: failed"), "{stderr}");
    assert!(stderr.contains("rows[0].page"), "{stderr}");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn the_proof_gate_prints_its_row_count() {
    let (output, dir) = ask("proof", "who died?", &["--test", "proof"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("proof: ok ("), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_discovery_support_gate_reports_its_rows() {
    let (output, dir) = ask("discovery-support", "who is Alia?", &["--test", "support"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stderr.contains("support: ok"), "{stderr}");
    assert!(stdout.contains("\"support\""), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_support_gate_prints_its_row_count() {
    let (output, dir) = ask("support-gate", "who died?", &["--test", "support"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("support: ok ("), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

fn support_case(
    name: &str,
    sentence: &str,
    quote: &str,
    event_id: &str,
    entity: &str,
) -> std::process::Output {
    let (text, profile) = setup(name);
    // The support fixture adds a page; drop the narrative count check so the
    // test measures support, not mention counts.
    let profile_path = profile.join("profile.tsv");
    let profile_text = fs::read_to_string(&profile_path).expect("profile");
    fs::write(
        &profile_path,
        profile_text.replace("narrative\tnarrative.rhl\n", ""),
    )
    .expect("profile without narrative");
    let scenes = profile.join("scenes.tsv");
    let mut scene_rows = fs::read_to_string(&scenes).expect("scenes");
    scene_rows.push_str("d\t4\t4\t4\n");
    fs::write(&scenes, scene_rows).expect("support scenes");
    let input = fs::read_to_string(&text).expect("text");
    fs::write(&text, format!("{input}\u{c}=== page 4 ===\n{sentence}\n")).expect("support text");
    let events = profile.join("events.tsv");
    let mut rows = fs::read_to_string(&events).expect("events");
    rows.push_str(&format!("{event_id}\tdeath\t4\t{quote}\n"));
    fs::write(&events, rows).expect("support events");
    let roles = profile.join("roles.tsv");
    let mut role_rows = fs::read_to_string(&roles).expect("roles");
    role_rows.push_str(&format!("{event_id}\tpatient\t{entity}\n"));
    fs::write(&roles, role_rows).expect("support roles");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("ask");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
    output
}

fn support_case_roles(
    name: &str,
    sentence: &str,
    quote: &str,
    event_id: &str,
    roles: &[(&str, &str)],
) -> std::process::Output {
    let (text, profile) = setup(name);
    let profile_path = profile.join("profile.tsv");
    let profile_text = fs::read_to_string(&profile_path).expect("profile");
    fs::write(
        &profile_path,
        profile_text.replace("narrative\tnarrative.rhl\n", ""),
    )
    .expect("profile without narrative");
    let scenes = profile.join("scenes.tsv");
    let mut scene_rows = fs::read_to_string(&scenes).expect("scenes");
    scene_rows.push_str("d\t4\t4\t4\n");
    fs::write(&scenes, scene_rows).expect("support scenes");
    let input = fs::read_to_string(&text).expect("text");
    fs::write(&text, format!("{input}\u{c}=== page 4 ===\n{sentence}\n")).expect("support text");
    let events = profile.join("events.tsv");
    let mut rows = fs::read_to_string(&events).expect("events");
    rows.push_str(&format!("{event_id}\tdeath\t4\t{quote}\n"));
    fs::write(&events, rows).expect("support events");
    let role_path = profile.join("roles.tsv");
    let mut role_rows = fs::read_to_string(&role_path).expect("roles");
    for (role, entity) in roles {
        role_rows.push_str(&format!("{event_id}\t{role}\t{entity}\n"));
    }
    fs::write(&role_path, role_rows).expect("support roles");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("ask");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
    output
}

#[test]
fn support_honors_active_and_passive_direction() {
    let passive = support_case_roles(
        "support-passive",
        "Ghanima was killed by Paul.",
        "Ghanima was killed by Paul.",
        "e_passive",
        &[("patient", "ghanima"), ("agent", "paul")],
    );
    let stdout = String::from_utf8_lossy(&passive.stdout);
    assert_eq!(passive.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");

    let active_swap = support_case_roles(
        "support-active-swap",
        "Ghanima killed Paul.",
        "Ghanima killed Paul.",
        "e_active_swap",
        &[("patient", "ghanima"), ("agent", "paul")],
    );
    let stdout = String::from_utf8_lossy(&active_swap.stdout);
    assert_eq!(active_swap.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("\"obligation\":\"direction\""), "{stdout}");

    let passive_swap = support_case_roles(
        "support-passive-swap",
        "Paul was killed by Ghanima.",
        "Paul was killed by Ghanima.",
        "e_passive_swap",
        &[("patient", "ghanima"), ("agent", "paul")],
    );
    let stdout = String::from_utf8_lossy(&passive_swap.stdout);
    assert_eq!(passive_swap.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("\"obligation\":\"direction\""), "{stdout}");
}

#[test]
fn support_rejects_a_role_swap() {
    let output = support_case(
        "support-swap",
        "Namri died.",
        "Namri died.",
        "e_swap",
        "ghanima",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(
        stdout.contains("\"status\":\"refused\""),
        "{stdout}{stderr}"
    );
    assert!(
        stdout.contains("\"obligation\":\"role\""),
        "{stdout}{stderr}"
    );
    assert!(
        stdout.contains("`Ghanima` is outside the event clause"),
        "{stdout}{stderr}"
    );
}

#[test]
fn support_rejects_a_role_swap_in_a_subordinate_clause() {
    let output = support_case(
        "support-swap-clause",
        "Ghanima watched as Namri died.",
        "Namri died",
        "e_swap_clause",
        "ghanima",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(
        stdout.contains("\"status\":\"refused\""),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("it names Namri"), "{stdout}{stderr}");
}

#[test]
fn support_rejects_a_role_named_in_another_clause() {
    let output = support_case(
        "support-swap-clause-whole",
        "Ghanima watched as Namri died.",
        "Ghanima watched as Namri died.",
        "e_swap_clause_whole",
        "ghanima",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(
        stdout.contains("outside the event clause"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("it names Ghanima"), "{stdout}{stderr}");
}

#[test]
fn support_keeps_an_appositive_role() {
    let output = support_case(
        "support-appositive",
        "Paul, the brother of Alia, died.",
        "Paul, the brother of Alia, died.",
        "e_appositive",
        "paul",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"supported\""), "{stdout}");
}

#[test]
fn support_rejects_negation_reporting_and_modality() {
    for (name, sentence, obligation) in [
        ("support-negation", "Namri was not dead.", "polarity"),
        (
            "support-reported",
            "Halleck said Namri died.",
            "attribution",
        ),
        (
            "support-modal",
            "If Namri died, the story ends.",
            "modality",
        ),
    ] {
        let output = support_case(name, sentence, sentence, "e_support", "ghanima");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{sentence}: {stdout}{stderr}"
        );
        assert!(
            stdout.contains("\"status\":\"refused\""),
            "{stdout}{stderr}"
        );
        assert!(
            stdout.contains(&format!("\"obligation\":\"{obligation}\"")),
            "{sentence}: {stdout}{stderr}"
        );
    }
}

#[test]
fn unknown_support_is_fatal_to_a_count_but_not_a_list() {
    let (text, profile) = setup("support-unknown");
    let profile_path = profile.join("profile.tsv");
    let profile_text = fs::read_to_string(&profile_path).expect("profile");
    fs::write(
        &profile_path,
        profile_text.replace("narrative\tnarrative.rhl\n", ""),
    )
    .expect("profile without narrative");
    let scenes = profile.join("scenes.tsv");
    let mut scene_rows = fs::read_to_string(&scenes).expect("scenes");
    scene_rows.push_str("d\t4\t4\t4\n");
    fs::write(&scenes, scene_rows).expect("support scenes");
    let input = fs::read_to_string(&text).expect("text");
    fs::write(&text, format!("{input}\u{c}=== page 4 ===\nHe died.\n")).expect("support text");
    let events = profile.join("events.tsv");
    let mut rows = fs::read_to_string(&events).expect("events");
    rows.push_str("e_unknown\tdeath\t4\tHe died.\n");
    fs::write(&events, rows).expect("support events");
    let roles = profile.join("roles.tsv");
    let mut role_rows = fs::read_to_string(&roles).expect("roles");
    role_rows.push_str("e_unknown\tpatient\tghanima\n");
    fs::write(&roles, role_rows).expect("support roles");

    let count = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("how many died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("count");
    let stdout = String::from_utf8_lossy(&count.stdout);
    let stderr = String::from_utf8_lossy(&count.stderr);
    assert_eq!(count.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("\"status\":\"unknown\""), "{stdout}");
    assert!(stdout.contains("\"support\":{\"checked\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"unknown\""), "{stdout}");

    let list = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("list");
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert_eq!(list.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"support\":{\"checked\""), "{stdout}");
    assert!(stdout.contains("unresolved pronoun"), "{stdout}");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn absence_is_a_checked_negative() {
    let (text, profile) = setup("absence");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who was possessed?")
        .arg("--profile")
        .arg(&profile)
        .arg("--through-page")
        .arg("1")
        .arg("--json")
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"absence\":["), "{stdout}");
    assert!(stdout.contains("\"relation\":\"possession\""), "{stdout}");
    assert!(stdout.contains("\"status\":\"checked\""), "{stdout}");
    assert!(stdout.contains("\"rows\":0"), "{stdout}");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn a_supported_candidate_replaces_an_unsupported_one() {
    let (text, profile) = setup("support-retry");
    let profile_path = profile.join("profile.tsv");
    let profile_text = fs::read_to_string(&profile_path).expect("profile");
    fs::write(
        &profile_path,
        profile_text.replace("narrative\tnarrative.rhl\n", ""),
    )
    .expect("profile without narrative");
    let scenes = profile.join("scenes.tsv");
    let mut scene_rows = fs::read_to_string(&scenes).expect("scenes");
    scene_rows.push_str("d\t4\t4\t4\n");
    fs::write(&scenes, scene_rows).expect("scenes");
    let input = fs::read_to_string(&text).expect("text");
    fs::write(
        &text,
        format!("{input}\u{c}=== page 4 ===\nNamri did not die.\nNamri died.\n"),
    )
    .expect("text");
    let events = profile.join("events.tsv");
    let mut rows = fs::read_to_string(&events).expect("events");
    rows.push_str("e_neg\tdeath\t4\tNamri did not die.\ne_pos\tdeath\t4\tNamri died.\n");
    fs::write(&events, rows).expect("events");
    let roles = profile.join("roles.tsv");
    let mut role_rows = fs::read_to_string(&roles).expect("roles");
    role_rows.push_str("e_neg\tpatient\tnamri\ne_pos\tpatient\tnamri\n");
    fs::write(&roles, role_rows).expect("roles");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&text)
        .arg("who died?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"status\":\"ok\""), "{stdout}");
    assert!(stdout.contains("\"retries\":[{"), "{stdout}");
    assert!(stdout.contains("\"from\":\"e_neg\""), "{stdout}");
    assert!(stdout.contains("\"to\":\"e_pos\""), "{stdout}");
    assert!(!stdout.contains("\"id\":\"e_neg\""), "{stdout}");
    let _ = fs::remove_dir_all(text.parent().expect("parent"));
}

#[test]
fn a_lowercase_typo_is_corrected_with_a_warning() {
    let (output, dir) = ask("autocorrect", "who was possesse?", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stderr.contains("autocorrect: `possesse` -> `possessed`"),
        "{stderr}"
    );
    assert!(stdout.contains("Alia"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_soft_fact_rewrites_a_later_question() {
    let (output, dir) = ask("soft-fact", "Who is Pablo? Pablo is short for Paul.", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stderr.contains("soft fact: Pablo -> Paul"), "{stderr}");
    assert!(stdout.contains("Paul"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_novel_soft_assertion_answers_a_yes_no_question() {
    let (output, dir) = ask(
        "soft-assertion",
        "Germany is a fun place. Is Germany a fun place?",
        &[],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stderr.contains("soft fact: Germany is a fun place"),
        "{stderr}"
    );
    assert!(stdout.contains("declared by you"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn profile_why_explains_outcome_and_support() {
    let (output, dir) = ask("why-profile", "who is Alia?", &["--why"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stderr.contains("why: outcome=answered"), "{stderr}");
    assert!(stderr.contains("support="), "{stderr}");
    assert!(stderr.contains("scope="), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn asks_reuse_one_ask_ledger_across_questions() {
    // Every reader shape answers from the ask ledger: the first question
    // builds it, later questions (same or separate invocation) load it.
    let dir = temp("ledger");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("ledger temp");
    let doc = dir.join("tools.txt");
    fs::write(
        &doc,
        "=== page 1 ===\nA zorblax is a small hand tool. The zorblax is used for winding rope. Every zorblax has a wooden handle. A flumby is a flat paddle. The flumby is used for smoothing clay. A flumby has a wide blade.\n",
    )
    .expect("doc");
    let cache = dir.join("cache");
    let ask = |args: &[&str]| {
        let mut command = Command::new(binary());
        command.arg("ask").arg(&doc);
        command.args(args);
        command.arg("--cache-dir").arg(&cache);
        command.output().expect("ask")
    };
    let ledger_dirs = |cache: &Path| -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = fs::read_dir(cache)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.is_dir()
                            && path
                                .file_name()
                                .is_some_and(|name| name.to_string_lossy().starts_with("ledger-"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        dirs.sort();
        dirs
    };

    // Two questions in one invocation: one ledger dir, both answered.
    let both = ask(&[
        "-p",
        "what is a zorblax?",
        "-p",
        "what is a flumby?",
        "--explain",
    ]);
    let stdout = String::from_utf8_lossy(&both.stdout);
    let stderr = String::from_utf8_lossy(&both.stderr);
    assert_eq!(both.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(stdout.contains("small hand tool"), "{stdout}");
    assert!(stdout.contains("flat paddle"), "{stdout}");
    assert_eq!(ledger_dirs(&cache).len(), 1, "{stderr}");
    assert!(stderr.contains("ledger: rebuild"), "{stderr}");

    // A second invocation loads the same ledger instead of rebuilding.
    let again = ask(&["-p", "what is a zorblax?", "--explain"]);
    let stdout = String::from_utf8_lossy(&again.stdout);
    let stderr = String::from_utf8_lossy(&again.stderr);
    assert_eq!(again.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(stdout.contains("small hand tool"), "{stdout}");
    assert!(stderr.contains("ledger: cached"), "{stderr}");
    assert_eq!(ledger_dirs(&cache).len(), 1, "{stderr}");
}

#[test]
fn a_self_contradicting_answer_is_exit_2() {
    // The README's contract: 2 is a contradiction. A script must not see
    // success on a document that asserts and denies the asked claim.
    let dir = temp("contradiction-exit");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("contradiction dir");
    let file = dir.join("door.md");
    fs::write(&file, "The door is open.\n\nThe door is not open.\n").expect("door");
    let text = Command::new(binary())
        .args([file.to_str().expect("path"), "is the door open?"])
        .output()
        .expect("text ask");
    assert_eq!(
        text.status.code(),
        Some(2),
        "{}{}",
        String::from_utf8_lossy(&text.stdout),
        String::from_utf8_lossy(&text.stderr)
    );
    let json = Command::new(binary())
        .args([file.to_str().expect("path"), "is the door open?", "--json"])
        .output()
        .expect("json ask");
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert_eq!(json.status.code(), Some(2), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(value["reason_code"], "contradiction", "{stdout}");
    assert!(!value["rows"][0]["contradictions"].is_null(), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn truth_query_first_order_entails_models_and_refuses_with_spans() {
    let dir = temp("first-order-truth");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("first-order dir");
    let model_dir = dir.join("no-model");
    fs::create_dir_all(&model_dir).expect("empty model dir");

    let theorem = dir.join("syllogism.md");
    fs::write(
        &theorem,
        "All squares have four sides.\nAll four-sided things are shapes.\n",
    )
    .expect("theorem");
    let json = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            theorem.to_str().expect("path"),
            "true, false, or uncertain: All squares are shapes.",
            "--json",
        ])
        .output()
        .expect("first-order entailment");
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert_eq!(json.status.code(), Some(0), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(value["rows"][0]["answer"], "TRUE", "{stdout}");
    assert_eq!(value["rows"][0]["basis"], "first_order_tableau", "{stdout}");
    assert_eq!(value["rows"][0]["proof_kind"], "tableau", "{stdout}");
    assert_eq!(
        value["rows"][0]["spans"],
        serde_json::json!(["p1", "p2"]),
        "{stdout}"
    );
    let frames = value["rows"][0]["frames"]
        .as_array()
        .expect("frame provenance");
    assert!(!frames.is_empty(), "{stdout}");
    for frame in frames {
        assert!(frame["arity"].as_u64().is_some_and(|arity| arity >= 1));
        assert!(
            frame["rules"]
                .as_array()
                .is_some_and(|rules| !rules.is_empty())
        );
        assert!(
            frame["spans"]
                .as_array()
                .is_some_and(|spans| !spans.is_empty())
        );
    }
    let provenance = value["rows"][0]["reading_provenance"]
        .as_array()
        .expect("reading provenance");
    assert!(provenance.len() >= 3, "{stdout}");
    assert!(provenance.iter().all(|trace| {
        trace["rules"]
            .as_array()
            .is_some_and(|rules| !rules.is_empty())
            && trace["atoms"]
                .as_array()
                .is_some_and(|atoms| !atoms.is_empty())
    }));

    let open = dir.join("open.md");
    fs::write(
        &open,
        "All rabbits are cute.\nSome turtles exist.\nRock is still.\n",
    )
    .expect("open");
    let text = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            open.to_str().expect("path"),
            "true, false, or uncertain: Rock is a turtle.",
        ])
        .output()
        .expect("first-order open");
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert_eq!(text.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("answer: UNCERTAIN"), "{stdout}");
    assert!(stdout.contains("model-pair"), "{stdout}");
    assert!(
        stdout.contains("models: both sides satisfiable"),
        "{stdout}"
    );
    assert!(stdout.contains("spans: p1, p2, p3"), "{stdout}");
    assert!(stdout.contains("missing:"), "{stdout}");

    let outside = dir.join("outside.md");
    fs::write(
        &outside,
        "All people whose dogs bark are tired.\nRina is tired.\n",
    )
    .expect("outside");
    let refused = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            outside.to_str().expect("path"),
            "true, false, or uncertain: Rina is tired.",
            "--json",
        ])
        .output()
        .expect("first-order refusal");
    let stdout = String::from_utf8_lossy(&refused.stdout);
    assert_eq!(refused.status.code(), Some(1), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(
        value["reason_code"], "first_order_out_of_fragment",
        "{stdout}"
    );
    assert_eq!(value["status"], "refused", "{stdout}");
    assert!(
        value["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("relative pronoun")),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn truth_query_unknown_gaps_expose_hypothetical_abductive_probes() {
    let dir = temp("abductive-probes");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("probe dir");
    let model_dir = dir.join("no-model");
    fs::create_dir_all(&model_dir).expect("empty model dir");

    let open = dir.join("open.md");
    fs::write(
        &open,
        "All rabbits are cute.\nSome turtles exist.\nRock is still.\n",
    )
    .expect("open");
    let output = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            open.to_str().expect("path"),
            "true, false, or uncertain: Rock is a turtle.",
            "--json",
        ])
        .output()
        .expect("first-order open");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    let probes = value["rows"][0]["abductive_probes"]
        .as_array()
        .expect("probes");
    assert!(!probes.is_empty(), "{stdout}");
    assert!(
        probes.iter().all(|probe| {
            probe["tier"] == "hypothetical"
                && probe["id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("probe_"))
                && matches!(
                    probe["kind"].as_str(),
                    Some("lookup" | "question" | "probe")
                )
                && !probe["gap"].as_str().unwrap_or("").is_empty()
        }),
        "{stdout}"
    );

    let text = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            open.to_str().expect("path"),
            "true, false, or uncertain: Rock is a turtle.",
        ])
        .output()
        .expect("first-order open text");
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("probe: "), "{stdout}");
    assert!(stdout.contains("hypothetical"), "{stdout}");

    let simple = dir.join("simple.md");
    fs::write(&simple, "It is a fact that the lamp is on.\n").expect("simple");
    let output = Command::new(binary())
        .env("RHEO_MODEL_DIR", &model_dir)
        .args([
            simple.to_str().expect("path"),
            "true, false, or uncertain: The door is open.",
            "--json",
        ])
        .output()
        .expect("propositional open");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    let probes = value["rows"][0]["abductive_probes"]
        .as_array()
        .expect("probes");
    assert_eq!(probes.len(), 1, "{stdout}");
    assert_eq!(probes[0]["kind"], "question", "{stdout}");
    assert_eq!(probes[0]["tier"], "hypothetical", "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}
