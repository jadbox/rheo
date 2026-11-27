//! Pattern gold: definitions, relations, and explicit negation.

use rheo_read::patterns::parse_sentence;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

struct Row {
    sentence: String,
    page: usize,
    expected: Vec<String>,
}

#[test]
fn pattern_gold_is_exact() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-reason/tests/gold/pattern-gold.tsv");
    let rows = load_gold(&path).expect("pattern gold");
    let verbs: BTreeSet<String> = [
        "possess",
        "possessed",
        "kill",
        "killed",
        "strike",
        "struck",
        "hit",
        "imply",
        "implies",
        "require",
        "requires",
        "depend",
        "depends",
        "mean",
        "means",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let mut expected = 0usize;
    let mut matched = 0usize;
    let mut actual = 0usize;
    let mut failures = Vec::new();
    let mut by_pattern: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for row in &rows {
        expected += row.expected.len();
        let parses = parse_sentence(&row.sentence, row.page, &verbs);
        let actual_rows: Vec<String> = parses.iter().map(format_parse).collect();
        actual += actual_rows.len();
        let row_matched = row
            .expected
            .iter()
            .filter(|expected| actual_rows.contains(expected))
            .count();
        matched += row_matched;
        for expected in &row.expected {
            let pattern = expected.split(';').next().unwrap_or("unknown");
            let entry = by_pattern.entry(pattern.to_string()).or_insert((0, 0, 0));
            entry.0 += 1;
            if actual_rows.contains(expected) {
                entry.2 += 1;
            }
        }
        for actual_row in &actual_rows {
            let pattern = actual_row.split(';').next().unwrap_or("unknown");
            by_pattern.entry(pattern.to_string()).or_insert((0, 0, 0)).1 += 1;
        }
        if actual_rows != row.expected {
            failures.push(format!(
                "{}: expected {:?}, got {:?}",
                row.sentence, row.expected, actual_rows
            ));
        }
    }
    let precision = if actual == 0 {
        1.0
    } else {
        matched as f64 / actual as f64
    };
    let recall = if expected == 0 {
        1.0
    } else {
        matched as f64 / expected as f64
    };
    println!(
        "pattern gold: rows={} expected={expected} actual={actual} matched={matched} precision={precision:.4} recall={recall:.4}",
        rows.len()
    );
    for (pattern, (expected, actual, matched)) in &by_pattern {
        println!("  {pattern}: expected={expected} actual={actual} matched={matched}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(precision, 1.0);
    assert_eq!(recall, 1.0);
}

fn format_parse(parse: &rheo_read::patterns::PatternParse) -> String {
    format!(
        "{};{};{};{};{}",
        parse.pattern, parse.subject, parse.verb, parse.object, parse.negative
    )
}

fn load_gold(path: &Path) -> Result<Vec<Row>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected sentence, page, parses",
                path.display(),
                index + 1
            ));
        }
        rows.push(Row {
            sentence: fields[0].to_string(),
            page: fields[1]
                .parse()
                .map_err(|_| format!("{}:{}: invalid page", path.display(), index + 1))?,
            expected: if fields[2].is_empty() {
                Vec::new()
            } else {
                fields[2].split("||").map(str::to_string).collect()
            },
        });
    }
    Ok(rows)
}
