//! S0.3b: the census is the denominator, and the AST lift is measured.
//!
//! The inline bodies are the real `tmpagent` witnesses. A string `+=` is a
//! render, not a numeric sum; the lens must refuse it, not count it.

use rheo_ts::census::census_text;

const SUM: &str = "export function totalScore(entries: Entry[]): number {\n  let total = 0;\n  for (const entry of entries) {\n    total = total + entry.score;\n  }\n  return total;\n}\n";

const MAP: &str = "export function subjects(entries: Entry[]): string[] {\n  const out: string[] = [];\n  for (const entry of entries) {\n    out.push(entry.subject);\n  }\n  return out;\n}\n";

const TEXT_APPEND: &str = "export function joinWords(words: string[]): string {\n  let out = \"\";\n  for (const word of words) {\n    out += word;\n  }\n  return out;\n}\n";

#[test]
fn the_census_lifts_a_reduce_and_a_map() {
    let sum = census_text(SUM, "sum.ts");
    assert_eq!(sum.accepted, 1);
    assert_eq!(sum.operations.get("reduce"), Some(&1));
    assert_eq!(sum.ast_lifted, vec!["sum.ts:totalScore".to_string()]);

    let map = census_text(MAP, "map.ts");
    assert_eq!(map.accepted, 1);
    assert_eq!(map.operations.get("transform"), Some(&1));
    assert_eq!(map.ast_lifted, vec!["map.ts:subjects".to_string()]);
}

#[test]
fn a_string_append_is_not_a_sum() {
    let append = census_text(TEXT_APPEND, "append.ts");
    assert_eq!(append.accepted, 1);
    assert!(
        append.ast_lifted.is_empty(),
        "the lens must refuse a text append: {:?}",
        append.ast_lifted
    );
    assert!(
        !append.operations.contains_key("reduce"),
        "a string += is not a numeric reduce: {:?}",
        append.operations
    );
}
