//! The labelled sample of the `extract_scoped_no_law` refusal class.
//!
//! This is a denominator, not an inference: it pins how the class splits, so a
//! later extractor gate can say what it converts instead of claiming a rate
//! over an unlabelled queue. The sampling rule is stated in the gold file.

use std::collections::BTreeMap;

fn rows() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let text = include_str!("gold/doc-scoped-laws.tsv");
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 || fields[0] == "cite" {
            continue;
        }
        out.push((fields[0], fields[1], fields[2], fields[3]));
    }
    out
}

#[test]
fn the_scoped_refusal_sample_has_a_partition() {
    let rows = rows();
    assert_eq!(rows.len(), 20, "the labelled sample is 20 rows");
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    for (cite, class, function, doc) in &rows {
        assert!(!cite.is_empty() && !function.is_empty() && !doc.is_empty());
        assert!(
            matches!(*class, "predicate" | "rule" | "purpose" | "cite"),
            "{class} is not a class"
        );
        *classes.entry(class).or_default() += 1;
    }
    let total: usize = classes.values().sum();
    assert_eq!(total, rows.len(), "the partition sums to the sample");
    eprintln!(
        "DOCLAWGOLD labelled={} predicate={} rule={} purpose={} cite={}",
        rows.len(),
        classes.get("predicate").copied().unwrap_or(0),
        classes.get("rule").copied().unwrap_or(0),
        classes.get("purpose").copied().unwrap_or(0),
        classes.get("cite").copied().unwrap_or(0)
    );
    // The measured split: most of the sampled refusals state a predicate the
    // body computes, so the bound is extraction, not the corpus.
    assert_eq!(classes.get("predicate").copied().unwrap_or(0), 11);
    assert_eq!(classes.get("rule").copied().unwrap_or(0), 3);
    assert_eq!(classes.get("purpose").copied().unwrap_or(0), 5);
    assert_eq!(classes.get("cite").copied().unwrap_or(0), 1);
}
