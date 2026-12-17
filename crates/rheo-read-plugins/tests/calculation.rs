//! Exact calculation gold: every row must answer exactly, with no float.

use rheo_read_plugins::plugins;
use std::fs;
use std::path::Path;

#[test]
fn calculation_gold_is_exact() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-reason/tests/gold/calculation.tsv");
    let input = fs::read_to_string(&path).expect("calculation gold");
    let mut checked = 0usize;
    for (line, raw) in input.lines().enumerate() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        assert_eq!(fields.len(), 2, "{}:{}", path.display(), line + 1);
        let question = fields[0];
        let expected = fields[1];
        let reply = plugins::calculation_reply(question).expect("a calculation");
        assert_eq!(reply.verdict.status(), "answer", "{question}");
        let (expression, exact, proof) = reply.calculated().expect("calculated");
        assert_eq!(exact, expected, "{question}");
        assert!(!expression.is_empty(), "{question}: expression");
        assert!(proof.contains(exact), "{question}: proof");
        checked += 1;
    }
    println!("calculation gold: rows={checked} exact={checked} false=0");
    assert_eq!(checked, 20);
}

#[test]
fn document_questions_fall_through() {
    assert!(plugins::calculation_reply("What is the Primordial Basis?").is_none());
    assert!(plugins::calculation_reply("Who saw Alia?").is_none());
    assert!(plugins::calculation_reply("What is 12% of the document?").is_none());
}

#[test]
fn division_by_zero_refuses() {
    let reply = plugins::calculation_reply("What is 1/0?").expect("a calculation");
    assert_eq!(reply.verdict.status(), "refused");
}
