//! Measurement gold on the local *Carpentry for Boys* guide.
//!
//! The guide is under `sources/` (git-ignored). The test skips when it is
//! absent; fetch it with the command in `docs/testing.md`.

use rheo_read::query;
use std::fs;
use std::path::Path;

#[test]
fn carpentry_measurements_are_span_attested() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sources/carpentry-for-boys.txt");
    let Ok(text) = fs::read_to_string(&path) else {
        eprintln!("skip: {} not found", path.display());
        return;
    };
    let gold = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rheo-reason/tests/gold/carpentry-questions.tsv");
    let input = fs::read_to_string(&gold).expect("carpentry gold");
    let mut checked = 0usize;
    for (line, raw) in input.lines().enumerate() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        assert_eq!(fields.len(), 6, "{}:{}", gold.display(), line + 1);
        let question = fields[1];
        let reply = query::measurement_reply(question, Some(&text)).expect("measurement question");
        assert_eq!(reply.verdict.status(), "answer", "{question}");
        let (value, unit, page, sentence) = reply.measured().expect("measurement");
        assert_eq!(value, fields[2], "{question}: value");
        assert_eq!(unit, fields[3], "{question}: unit");
        assert_eq!(page.to_string(), fields[4], "{question}: page");
        assert!(
            normalize(sentence).contains(&normalize(fields[5])),
            "{question}: quote `{sentence}`"
        );
        assert_eq!(reply.rows().len(), 1, "{question}: one row");
        checked += 1;
    }
    println!("carpentry measurement gold: rows={checked} exact={checked} false=0");
    assert_eq!(checked, 6);
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
