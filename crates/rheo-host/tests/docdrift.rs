//! Doc-drift factoring: a descriptor comment the body contradicts is a
//! two-citation finding (or a named refusal when no shared guard exists); a
//! comment the body states is a proof; a comment stating no checkable law
//! is counted as skipped, never silently dropped.

use rheo_host::docdrift;
use std::path::PathBuf;

fn fixture(tag: &str, source: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(&format!("docdrift-{tag}"), &[("src/lib.rs", source)])
}

const BODY: &str = "pub fn check(declaration: bool) -> &'static str {\n    if !declaration { \"undeclared\" } else { \"\" }\n}\n";

#[test]
fn a_descriptor_the_body_states_is_a_proof() {
    let doc = "/// `check` returns `\"undeclared\"` when `!declaration`; otherwise `\"\"`.\n";
    let dir = fixture("proof", &format!("{doc}{BODY}"));
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");
    assert_eq!(report.proofs[0].name, "check");
    assert!(report.findings.is_empty(), "{report:?}");
}

#[test]
fn a_descriptor_the_body_contradicts_is_named() {
    // Doc says the absent case returns "missing"; the body returns
    // "undeclared". Same guard, different value: a finding when the guard
    // is shared, otherwise a named refusal — never silence.
    let doc = "/// `check` returns `\"missing\"` when `!declaration`; otherwise `\"\"`.\n";
    let dir = fixture("drift", &format!("{doc}{BODY}"));
    let report = docdrift::report(&dir);
    assert!(
        report.findings.len() + report.refusals.len() == 1,
        "{report:?}"
    );
    assert!(report.proofs.is_empty(), "{report:?}");
    let row = report
        .findings
        .first()
        .map(|finding| finding.derivation.clone())
        .unwrap_or_else(|| report.refusals[0].reason.clone());
    assert!(
        row.contains("undeclared") || row.contains("missing"),
        "{row}"
    );
}

#[test]
fn file_top_claims_are_factored_against_the_files_bodies() {
    let doc = "//! `check` returns `\"undeclared\"` when `!declaration`; otherwise `\"\"`.\n";
    let dir = fixture("file", &format!("{doc}{BODY}"));
    let report = docdrift::report(&dir);
    assert!(
        report.proofs.iter().any(|proof| proof.name == "(file)"),
        "{report:?}"
    );
}

#[test]
fn a_plain_description_is_skipped_and_counted() {
    let dir = fixture(
        "plain",
        "/// Cleaves the crystal.\npub fn cleave(energy: f64) -> bool {\n    energy > 1.0\n}\n",
    );
    let report = docdrift::report(&dir);
    assert!(report.proofs.is_empty(), "{report:?}");
    assert!(report.findings.is_empty(), "{report:?}");
    assert!(report.refusals.is_empty(), "{report:?}");
    assert_eq!(report.skipped, 1, "{report:?}");
    // The skipped doc carries an assessed disposition, not a bare count.
    assert_eq!(report.skipped_docs.len(), 1, "{report:?}");
    assert_eq!(
        report.skipped_causes.values().sum::<usize>(),
        1,
        "{report:?}"
    );
    assert!(!report.skipped_docs[0].next.is_empty(), "{report:?}");
    assert!(!report.skipped_docs[0].role.is_empty(), "{report:?}");
    assert!(!report.skipped_docs[0].flow.is_empty(), "{report:?}");
    assert!(report.skipped_docs[0].cite.contains("lib.rs"), "{report:?}");
}

#[test]
fn capitalized_returns_prose_is_decomposed_by_extraction() {
    // `Returns` capitalized refuses the mechanism projector outright; the
    // extraction law still decomposes it, and the body states the same law.
    let dir = fixture(
        "extract-proof",
        "/// Returns `true` when `energy > 1.0`; otherwise `false`.\npub fn cleave(energy: f64) -> bool {\n    if energy > 1.0 { true } else { false }\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");

    let dir = fixture(
        "extract-drift",
        "/// Returns `\"missing\"` when `!declaration`; otherwise `\"\"`.\npub fn check(declaration: bool) -> &'static str {\n    if !declaration { \"undeclared\" } else { \"\" }\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.findings.len(), 1, "{report:?}");
    assert!(
        report.findings[0].derivation.contains("missing"),
        "{report:?}"
    );
}

#[test]
fn prose_condition_compares_against_the_body_predicate() {
    // Extraction decomposes the prose condition; the body's returned
    // predicate is compared in predicate space (the contract checker's law).
    let dir = fixture(
        "pred-proof",
        "/// Returns `true` when the pressure is below 10.\npub fn on(pressure: i64) -> bool {\n    pressure < 10\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");

    let dir = fixture(
        "pred-drift",
        "/// Returns `true` when the pressure is below 10.\npub fn on(pressure: i64) -> bool {\n    pressure < 5\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.findings.len(), 1, "{report:?}");
    assert!(
        report.findings[0].derivation.contains("pressure"),
        "{report:?}"
    );
}

#[test]
fn prose_condition_aligns_with_the_code_guard() {
    // Doc: prose comparative. Body: code comparison in an if/else. The
    // shared condition-key cone aligns `is below` (extraction) and the
    // guard triple with the code form, so the laws key identically.
    let dir = fixture(
        "align",
        "/// Returns `true` when the pressure is below 10.\npub fn on(pressure: i64) -> bool {\n    if pressure < 10 { true } else { false }\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");
}

#[test]
fn removal_impact_cites_doc_callers_and_tests() {
    let dir = fixture(
        "impact",
        "/// `check` returns `\"undeclared\"` when `!declaration`; otherwise `\"\"`.\npub fn check(declaration: bool) -> &'static str {\n    if !declaration { \"undeclared\" } else { \"\" }\n}\npub fn recheck(declaration: bool) -> &'static str {\n    check(declaration)\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn absent() {\n        assert_eq!(check(false), \"undeclared\");\n    }\n}\n",
    );
    std::fs::write(
        dir.join("src/other.rs"),
        "use crate::check;\npub fn wrap() -> &'static str {\n    check(true)\n}\n",
    )
    .unwrap();
    let file = dir.join("src/lib.rs");
    let citations = docdrift::removal_impact(&file, "check").expect("impact");
    let kinds: Vec<&str> = citations.iter().map(|c| c.kind).collect();
    assert!(kinds.contains(&"doc"), "{citations:?}");
    assert!(kinds.contains(&"call"), "{citations:?}");
    assert!(kinds.contains(&"test"), "{citations:?}");
    assert!(
        citations.iter().all(|c| !c.detail.contains("fn recheck")),
        "the definition of a same-prefix name is not a citation: {citations:?}"
    );
}

#[test]
fn absent_and_negated_comparatives_align_with_code_forms() {
    // `cache is absent` (prose) keys as `cache.is_none()` like the code form.
    let dir = fixture(
        "align-absent",
        "/// Returns `true` when the cache is absent.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_none()\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");

    // `is not below` is `>=` in the cone's comparative table.
    let dir = fixture(
        "align-notbelow",
        "/// Returns `true` when the pressure is not below 10.\npub fn on(pressure: i64) -> bool {\n    pressure >= 10\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");
}

#[test]
fn copula_conditions_align_structurally_with_code_predicates() {
    // Prose copula (`the value is an identifier`) and code form
    // (`is_identifier(value)`) decompose to the same quad: agreement.
    let dir = fixture(
        "quad-agree",
        "/// Returns `true` when the value is an identifier.\npub fn ok(value: &str) -> bool {\n    is_identifier(value)\n}\nfn is_identifier(value: &str) -> bool {\n    !value.is_empty() && value.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");

    // Polarity flip under the same subject/relation is a stated difference.
    let dir = fixture(
        "quad-differ",
        "/// Returns `true` when the value is an identifier.\npub fn ok(value: &str) -> bool {\n    !is_identifier(value)\n}\nfn is_identifier(value: &str) -> bool {\n    !value.is_empty()\n}\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.findings.len(), 1, "{report:?}");
}

#[test]
fn a_question_mark_bind_states_its_failure_law() {
    // `let x = may_fail()?;` in a Result function returns Err when
    // `may_fail` is Err: the doc's canonical condition proves.
    let dir = fixture(
        "question-proof",
        "/// Returns `Err` only when `may_fail` is `Err`.\npub fn run() -> Result<i64, String> {\n    let value = may_fail()?;\n    Ok(value)\n}\nfn may_fail() -> Result<i64, String> { Ok(1) }\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");
    assert_eq!(report.proofs[0].name, "run");
}

#[test]
fn a_question_mark_bind_with_the_wrong_value_is_a_finding() {
    // Same callee condition, different value: the shared guard with a
    // different return is a two-citation finding, never a proof.
    let dir = fixture(
        "question-drift",
        "/// Returns `Ok(())` only when `may_fail` is `Err`.\npub fn run() -> Result<i64, String> {\n    let value = may_fail()?;\n    Ok(value)\n}\nfn may_fail() -> Result<i64, String> { Ok(1) }\n",
    );
    let report = docdrift::report(&dir);
    assert!(report.proofs.is_empty(), "{report:?}");
    assert_eq!(report.findings.len(), 1, "{report:?}");
    assert!(report.findings[0].derivation.contains("Err"), "{report:?}");
}

#[test]
fn a_question_mark_bind_for_another_callee_is_not_a_proof() {
    let dir = fixture(
        "question-other",
        "/// Returns `Err` only when `other_fail` is `Err`.\npub fn run() -> Result<i64, String> {\n    let value = may_fail()?;\n    Ok(value)\n}\nfn may_fail() -> Result<i64, String> { Ok(1) }\n",
    );
    let report = docdrift::report(&dir);
    assert!(report.proofs.is_empty(), "{report:?}");
    assert!(report.findings.is_empty(), "{report:?}");
}

#[test]
fn a_disjunctive_return_doc_composes_from_question_mark_binds() {
    // Two `?` early exits under one value state the doc's disjunction.
    let dir = fixture(
        "composite-proof",
        "/// Returns `None` when `first_step` is `None` or `second_step` is `None`.\npub fn run() -> Option<i64> {\n    let a = first_step()?;\n    let b = second_step()?;\n    Some(a + b)\n}\nfn first_step() -> Option<i64> { Some(1) }\nfn second_step() -> Option<i64> { Some(2) }\n",
    );
    let report = docdrift::report(&dir);
    assert_eq!(report.proofs.len(), 1, "{report:?}");
    assert_eq!(report.proofs[0].name, "run");
}

#[test]
fn a_disjunctive_doc_with_an_unstated_disjunct_is_not_a_proof() {
    let dir = fixture(
        "composite-missing",
        "/// Returns `None` when `first_step` is `None` or `other_step` is `None`.\npub fn run() -> Option<i64> {\n    let a = first_step()?;\n    let b = second_step()?;\n    Some(a + b)\n}\nfn first_step() -> Option<i64> { Some(1) }\nfn second_step() -> Option<i64> { Some(2) }\n",
    );
    let report = docdrift::report(&dir);
    assert!(report.proofs.is_empty(), "{report:?}");
    assert!(report.findings.is_empty(), "{report:?}");
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn skipped_cause_census_on_crates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let report = docdrift::report(&root);
    let mut rows: Vec<(&str, usize)> = report
        .skipped_causes
        .iter()
        .map(|(cause, count)| (*cause, *count))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    for (cause, count) in &rows {
        let pct = if report.skipped > 0 {
            100.0 * *count as f64 / report.skipped as f64
        } else {
            0.0
        };
        eprintln!("CENSUS {cause} {count} ({pct:.1}%)");
    }
    eprintln!(
        "CENSUS total skipped={} proofs={} findings={} refusals={}",
        report.skipped,
        report.proofs.len(),
        report.findings.len(),
        report.refusals.len()
    );
    assert_eq!(
        report.skipped_causes.values().sum::<usize>(),
        report.skipped,
        "cause partition must sum to skipped"
    );
    assert!(
        report.skipped_docs.iter().all(|doc| !doc.role.is_empty()),
        "every disposition carries a role"
    );
    let mut roles: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for doc in &report.skipped_docs {
        *roles.entry(doc.role).or_default() += 1;
    }
    let mut role_rows: Vec<(&str, usize)> =
        roles.iter().map(|(role, count)| (*role, *count)).collect();
    role_rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    for (role, count) in &role_rows {
        eprintln!("ROLE {role} {count}");
    }
    assert_eq!(
        report.skipped_docs.len(),
        report.skipped,
        "one disposition per skipped doc"
    );
    assert!(
        report.skipped_docs.iter().all(|doc| !doc.next.is_empty()),
        "every disposition names a next step"
    );
    for (cause, _) in &rows {
        if let Some(doc) = report.skipped_docs.iter().find(|doc| doc.cause == *cause) {
            eprintln!("CENSUS-EXAMPLE {cause} {} -> {}", doc.cite, doc.next);
        }
    }
}
