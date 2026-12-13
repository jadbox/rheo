//! The authored contract corpus: the positive control for two-sided judgment.
//!
//! Predictions, hand-labelled: one echo (labelled, not judged), one worded
//! threshold proved, one wrong threshold a finding, one worded conjunction
//! proved, one conjunction with a changed atom refused (no finding invented),
//! one `# Panics` section proved, and one machine-written boolean sentence on
//! a `Vec` return is a two-citation finding (the false-proof class it found).

#[test]
fn the_authored_corpus_judges_each_side_as_labelled() {
    let dir = std::env::temp_dir().join(format!("rheo-authored-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("temp");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"authored\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        include_str!("gold/contract-corpus/lib.rs"),
    )
    .unwrap();
    let report = rheo_read::contracts::report(&dir);
    let eprintln_all = |kind: &str, rows: &[String]| eprintln!("{kind}: {}", rows.join(", "));
    eprintln!(
        "AUTHORED proofs={} findings={} refusals={} disengaged={}",
        report.proofs.len(),
        report.findings.len(),
        report.refusals.len(),
        report.disengaged.len()
    );
    eprintln_all(
        "proof",
        &report
            .proofs
            .iter()
            .map(|proof| format!("{} [{}]", proof.name, proof.law))
            .collect::<Vec<_>>(),
    );
    eprintln_all(
        "finding",
        &report
            .findings
            .iter()
            .map(|finding| finding.body.clone())
            .collect::<Vec<_>>(),
    );
    // The authored corpus records the fragment's boundary, not a wish:
    //   proofs 4   worded threshold, worded conjunction, # Panics guard, echo
    //   findings 3 the wrong threshold (same subject, same operator, a
    //              different number), the flipped conjunction atom
    //              (`tail is empty` vs `!(tail.is_empty())`), and the boolean
    //              sentence on a `Vec` return (the false-proof class found)
    //   refusals 0
    assert_eq!(report.proofs.len(), 4, "{report:?}");
    assert_eq!(report.findings.len(), 3, "{report:?}");
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.law == "return-type"
                && finding
                    .receipt
                    .right
                    .as_ref()
                    .is_some_and(|cite| cite.quote.contains("value_claim"))),
        "{report:?}"
    );
    // The wrong threshold is a two-citation finding: the doc says `>= 7`, the
    // body says `>= 5`. The agreement law once swallowed the difference and
    // the section law reported silence; the pair is exact, so it is a finding.
    assert!(
        report.findings.iter().any(|finding| {
            finding.law == "return-predicate"
                && finding.doc.ends_with(":16")
                && finding
                    .receipt
                    .right
                    .as_ref()
                    .is_some_and(|cite| cite.quote.contains("the doc says `>= 7`"))
        }),
        "{report:?}"
    );
    // The flipped atom is a two-citation finding: the doc says the tail is
    // empty, the body requires it is not.
    assert!(
        report.findings.iter().any(|finding| {
            finding.law == "condition"
                && finding.doc.ends_with(":33")
                && finding
                    .receipt
                    .right
                    .as_ref()
                    .is_some_and(|cite| cite.quote.contains("the doc says `tail.is_empty()`"))
        }),
        "{report:?}"
    );
    assert_eq!(report.refusals.len(), 0, "{report:?}");
    assert!(
        report
            .proofs
            .iter()
            .any(|proof| proof.name == "echoed" && proof.law == "echo"),
        "an echo is labelled, never judged: {report:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
