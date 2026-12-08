//! P5.1 slice 1: a three-clause spec (causal report + threshold guard +
//! period, one subject) composes into one program. Each clause keeps its
//! own generated test; inverting any clause's body must fail its test.
//! Out-of-lexicon, subject-changing, and guard-only clauses refuse by name,
//! and the battery publishes its accepted/refused denominator. (A guard-only
//! clause carries no action, so no method name is statable for it — refused
//! by name, recorded here as the boundary.)

use rheo_reason::adapter::{project_composed, project_composed_with_verbs, project_prose};
use rheo_rust::spec_rust::{synth_composed, synth_with};
use std::path::PathBuf;
use std::process::Command;

const SPEC: &str = "If the compiler finds no declaration, it reports an undeclared error. \
The compiler turns on when the pressure is below 10. \
The compiler runs every 2 seconds.";

const SPEC_GUARD_ONLY: &str = "If the compiler finds no declaration, it reports an undeclared error. \
The compiler turns on when the pressure is below 10. \
The compiler runs every 2 seconds. \
The compiler skips when the cache is absent.";

/// The fixture verbs, as the lexicon's finite forms would answer.
fn fixture_verbs(word: &str) -> bool {
    matches!(
        word,
        "skip" | "turn" | "run" | "find" | "report" | "start" | "is" | "are" | "has" | "have"
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-composed-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Compile `source` as a test binary and run it; true when every test passes.
fn compiled_and_green(tag: &str, source: &str) -> bool {
    let dir = scratch(tag);
    let file = dir.join("lib.rs");
    std::fs::write(&file, source).expect("write source");
    let bin = dir.join("suite");
    let built = Command::new("rustc")
        .args(["--edition", "2021", "--test"])
        .arg(&file)
        .arg("-o")
        .arg(&bin)
        .output()
        .expect("rustc runs");
    if !built.status.success() {
        return false;
    }
    Command::new(&bin)
        .output()
        .map(|run| run.status.success())
        .unwrap_or(false)
}

#[test]
fn three_clauses_compose_and_each_mutant_dies() {
    let composed = project_composed("spec", SPEC).expect("the fixture spec projects");
    assert_eq!(composed.subject, "compiler");
    assert_eq!(composed.clauses.len(), 3);

    let made = synth_composed(&composed).expect("the fixture composes");
    assert!(
        made.source.contains("pub struct Compiler;"),
        "{}",
        made.source
    );
    assert!(made.source.contains("impl Compiler"), "{}", made.source);
    if let Ok(out) = std::env::var("RHEO_COMPOSED_OUT") {
        std::fs::write(&out, &made.source).expect("write composed source");
    }
    assert!(
        compiled_and_green("clean", &made.source),
        "composed program must compile and pass:\n{}",
        made.source
    );

    // Per-clause read-back: each emitted method explains to its clause's law.
    for (name, fragment) in [
        ("compiler__report_undeclared", "undeclared"),
        ("compiler_on", "pressure < 10"),
        ("compiler_running_period", "2"),
    ] {
        let start = made
            .source
            .find(&format!("pub fn {name}"))
            .unwrap_or_else(|| panic!("method {name} missing"));
        let slice = &made.source[start..];
        let end = slice
            .find("\n    }")
            .unwrap_or_else(|| panic!("method {name} unterminated"));
        let explained = rheo_rust::code_prose::explain_function(&slice[..end + 6])
            .unwrap_or_else(|error| panic!("{name} does not read back: {error}"));
        assert!(
            explained.contains(fragment),
            "{name} explains to `{explained}`, missing `{fragment}`"
        );
    }

    // One seeded mutant per clause: invert the clause's own condition.
    for (tag, needle, replacement) in [
        ("mut-report", "if !declaration", "if declaration"),
        ("mut-guard", "pressure < 10", "pressure > 10"),
        ("mut-period", "u32 {\n        2\n", "u32 {\n        3\n"),
    ] {
        assert!(
            made.source.contains(needle),
            "mutation site `{needle}` missing from:\n{}",
            made.source
        );
        let mutant = made.source.replace(needle, replacement);
        assert!(
            !compiled_and_green(tag, &mutant),
            "mutant `{needle}` -> `{replacement}` survived its clause test"
        );
    }
}

#[test]
fn refusals_are_named_and_counted() {
    let mut accepted = 0usize;
    let mut refused = 0usize;

    // The composed fixture and each clause alone: accepted.
    assert!(project_composed("spec", SPEC).is_ok());
    accepted += 1;
    for sentence in SPEC.split(". ") {
        let text = sentence.trim_end_matches('.');
        let spec = project_prose("spec", &format!("{text}.")).expect("clause projects alone");
        assert!(
            synth_with(&spec, None).is_ok(),
            "clause synthesizes: {text}"
        );
        accepted += 1;
    }

    // An out-of-lexicon fourth clause refuses the whole composition, naming it.
    let with_nonsense = format!("{SPEC} The compiler blorps the fluxgate.");
    let error = project_composed("spec", &with_nonsense).expect_err("nonsense clause refuses");
    assert!(
        error.contains("clause 4"),
        "refusal names the clause: {error}"
    );
    refused += 1;

    // A subject change refuses the composition, naming the clause.
    let two_subjects = "The pump turns on when the pressure is below 10. \
The compiler runs every 2 seconds.";
    let error = project_composed("spec", two_subjects).expect_err("subject change refuses");
    assert!(
        error.contains("changes the subject"),
        "refusal names the change: {error}"
    );
    refused += 1;

    // One clause is not a composition.
    let error = project_composed("spec", "The compiler runs every 2 seconds.")
        .expect_err("single clause is not a composition");
    assert!(error.contains("at least two"), "{error}");
    refused += 1;

    // A guard-only clause without a verb selector cannot recover its
    // subject: refused by name (the pre-existing boundary).
    let with_guard_only = format!("{SPEC} The compiler skips when the cache is absent.");
    let error = project_composed("spec", &with_guard_only).expect_err("guard-only clause refuses");
    assert!(
        error.contains("clause 4") && error.contains("not composable"),
        "refusal names the clause: {error}"
    );
    refused += 1;

    // With the verb selector the same clause composes (boolean-state naming).
    let composed = project_composed_with_verbs("spec", &with_guard_only, &fixture_verbs)
        .expect("guard-only clause composes with verbs");
    assert_eq!(composed.clauses.len(), 4);
    accepted += 1;

    // The denominator, published with the result: 5 accepted, 4 refused.
    assert_eq!((accepted, refused), (5, 4));
}

#[test]
fn a_guard_only_clause_composes_as_a_named_predicate() {
    let composed = project_composed_with_verbs("spec", SPEC_GUARD_ONLY, &fixture_verbs)
        .expect("four clauses project");
    let made = rheo_rust::synth_composed(&composed).expect("four clauses compose");
    assert!(
        made.source.contains("compiler_cache_absent"),
        "boolean-state naming law names the predicate:\n{}",
        made.source
    );
    assert!(
        compiled_and_green("guard-only", &made.source),
        "four-clause program must compile and pass:\n{}",
        made.source
    );
    let mutant = made.source.replacen("!cache", "cache", 1);
    assert!(
        !compiled_and_green("guard-only-mut", &mutant),
        "the inverted guard mutant must die"
    );
}
