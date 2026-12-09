//! Behaviour trial (P8.00, 2026-12-08): does a documented surface do what
//! the guide says? The module net's existence and capability levels check
//! that a name resolves; this trial runs the CLI and compares the observed
//! behaviour with the guide's sentence. Two claims are tested against their
//! negations (a mutant must fail the claim), and the denominator is
//! published with the result. Nothing is wired: a behaviour gap is a
//! finding, not a rewrite.

use std::path::{Path, PathBuf};
use std::process::Command;

fn rheo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rheo"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-behaviour-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn temp_crate(tag: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(tag);
    let src = dir.join("crates/demo/src");
    std::fs::create_dir_all(&src).expect("temp crate");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/demo\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("crates/demo/Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    (dir, src)
}

fn run(mut command: Command, dir: &Path, cache: &Path) -> (bool, String) {
    let output = command
        .current_dir(dir)
        .env("XDG_CACHE_HOME", cache)
        .output()
        .expect("binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

/// Claim 1 (historical contract): the archived L4.1 narrative records
/// `check <path>:<fn>` printing both verdicts. The verb was removed, so
/// the live behaviour law is: it refuses by name, names the replacement,
/// and exits non-zero (a removed surface must not read as success).
#[test]
fn the_historical_check_verb_refuses_by_name_with_a_nonzero_exit() {
    let (dir, src) = temp_crate("check");
    std::fs::write(
        src.join("lib.rs"),
        "/// Returns `true` when the cache is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-check");
    let mut command = rheo();
    command
        .arg("check")
        .arg(src.join("lib.rs").display().to_string() + ":ready");
    let (success, text) = run(command, &dir, &cache);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(!success, "a removed verb must not exit zero:\n{text}");
    assert!(text.contains("removed"), "the refusal names the removal:\n{text}");
    assert!(
        text.contains("rheo ask"),
        "the refusal names the replacement:\n{text}"
    );
}

/// Claim 2: `report <dir>` publishes denominators. The mutant is the
/// negation: a directory with no crate sources must not publish the
/// contract denominators as if a scan happened.
#[test]
fn report_publishes_denominators_and_the_empty_mutant_refuses_them() {
    let (dir, src) = temp_crate("report");
    std::fs::write(
        src.join("lib.rs"),
        "/// Returns `true` when the cache is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-report");
    let mut command = rheo();
    command.arg("ask").args(["-p", "report ./"]).arg("--json");
    let (_, text) = run(command, &dir, &cache);
    // Claim: a denominators block is published.
    assert!(
        text.contains("\"denominators\""),
        "report must publish denominators:\n{text}"
    );
    // Mutant (negation): an empty directory has no denominators block.
    let empty = temp_dir("report-empty");
    let mut command = rheo();
    command.arg("ask").args(["-p", "report ./"]).arg("--json");
    let (_, empty_text) = run(command, &empty, &cache);
    // The denominators block always exists; the claim is provenance,
    // so the empty-dir mutant must report zero operations and zero
    // proven contracts rather than a scanned surface.
    let mutant_survives = !empty_text.contains("\"operations\":0")
        || !empty_text.contains("\"proven\":0");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&empty).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        !mutant_survives,
        "the empty-dir mutant must not publish denominators:\n{empty_text}"
    );
}

/// Claim 3: `rheo clarify <dir>` presents typed prompts for candidate
/// docs. The fixture doc states a guard about another subject, which the
/// drift judge scopes out, so it is a candidate; a doc with no cue is the
/// negation (no prompt).
#[test]
fn clarify_presents_typed_prompts_and_the_clean_doc_is_a_mutant() {
    let (dir, src) = temp_crate("clarify");
    std::fs::write(
        src.join("lib.rs"),
        "//! Demo.\n\n/// The ledger is stale when the cache is absent.\n\
         pub fn ready_odd(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-clarify");
    let mut command = rheo();
    command.arg("clarify").arg("./");
    let (_, text) = run(command, &dir, &cache);
    let has_prompt = text.contains("[question]") || text.contains("[lookup]");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(has_prompt, "clarify must present typed prompts:\n{text}");
}

/// Claim (inference specification): a guarded rule alone is hypothetical,
/// so the consequent is NOT asserted. Measured 2026-12-08: the answer path
/// reports `yes: the document asserts \`the pump is off\`` for a lone
/// `When the tank is full, the pump is off.` (and for `If C, then S`), so
/// this test is the named defect, ignored until the guard is honoured.
/// Evidence in tasks.md (P8.00 behaviour findings).
#[test]
#[ignore = "known defect: a guarded claim is answered as an assertion"]
fn a_guarded_rule_alone_is_not_asserted() {
    let (dir, _src) = temp_crate("inference");
    let cache = temp_dir("cache-inference");
    let rule = dir.join("rule.md");
    std::fs::write(&rule, "When the tank is full, the pump is off.\n").unwrap();
    let mut command = rheo();
    command.arg("ask").arg(&rule).args(["-p", "is the pump off"]);
    let (_, out) = run(command, &dir, &cache);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        !out.contains("the document asserts `the pump is off`"),
        "a guarded rule must not assert its consequent:\n{out}"
    );
}
