//! The TypeScript sum-loop law: loop -> reduce, gated by the Node
//! differential and covered by a real node test.

use rheo_reason::adapter::{OracleKind, judge_oracle};
use std::fs;
use std::path::Path;
use std::process::Command;

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn require_node() -> bool {
    if node_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but node is not installed");
    }
    eprintln!("skip: node not installed");
    false
}

fn run_test(dir: &Path) -> bool {
    Command::new("node")
        .args(["--test", "sum.mjs"])
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn write_test(dir: &Path, body: &str) {
    let source = format!(
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\n\nexport function totalScore(entries) {{\n{body}\n}}\n\ntest(\"sums\", () => {{\n  assert.equal(totalScore([{{ score: 1 }}, {{ score: 2.5 }}]), 3.5);\n  assert.equal(totalScore([]), 0);\n}});\n"
    );
    fs::write(dir.join("sum.mjs"), source).expect("test file");
}

#[test]
fn the_ts_sum_loop_is_one_reduce_behind_a_node_test() {
    if !require_node() {
        return;
    }
    let _ = rheo_ts::oracle::install();
    let body = "function totalScore(entries) {\n    let total = 0;\n    for (const entry of entries) {\n        total = total + entry.score;\n    }\n    return total;\n}";
    let (rewritten, count) = rheo_ts::fold::sum_loop_with(body, |target| {
        judge_oracle(OracleKind::Ts, target)
    });
    assert_eq!(count, 1, "{rewritten}");
    assert!(
        rewritten.contains("entries.reduce((total, entry) => total + entry.score, 0)"),
        "{rewritten}"
    );

    let dir = std::env::temp_dir().join(format!("rheo-ts-fold-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    // The test file defines its own function from the emitted body.
    let emitted = rewritten
        .split_once('{')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_else(|| rewritten.clone());
    let emitted = format!("{{\n{}", emitted);
    write_test(&dir, &emitted);
    assert!(run_test(&dir), "the emitted reduce fails its node test");

    // A seeded mutant (double the score) must fail the same test.
    let mutant = emitted.replace("total + entry.score", "total + entry.score * 2");
    write_test(&dir, &mutant);
    assert!(!run_test(&dir), "the doubled mutant survived the node test");

    let _ = fs::remove_dir_all(&dir);
}


fn run_node(dir: &Path, file: &str) -> bool {
    Command::new("node")
        .args(["--test", file])
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn write_filter_test(dir: &Path, body: &str) {
    let source = format!(
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\n\nexport function unreadEntries(entries) {{\n{body}\n}}\n\ntest(\"filters\", () => {{\n  assert.deepEqual(unreadEntries([{{ unread: true, id: 1 }}, {{ unread: false, id: 2 }}]), [{{ unread: true, id: 1 }}]);\n  assert.deepEqual(unreadEntries([]), []);\n}});\n"
    );
    fs::write(dir.join("filter.mjs"), source).expect("filter test");
}

#[test]
fn the_ts_filter_loop_is_one_filter_behind_a_node_test() {
    if !require_node() {
        return;
    }
    let _ = rheo_ts::oracle::install();
    let body = "function unreadEntries(entries) {\n  const kept = [];\n  for (const entry of entries) {\n    if (entry.unread) {\n      kept.push(entry);\n    }\n  }\n  return kept;\n}";
    let (rewritten, count) = rheo_ts::fold::filter_loop_with(body, |target| {
        judge_oracle(OracleKind::Ts, target)
    });
    assert_eq!(count, 1, "{rewritten}");
    assert!(
        rewritten.contains("entries.filter((entry) => entry.unread)"),
        "{rewritten}"
    );

    let dir = std::env::temp_dir().join(format!("rheo-ts-filter-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let emitted = rewritten
        .split_once('{')
        .map(|(_, rest)| format!("{{\n{rest}"))
        .unwrap_or_else(|| rewritten.clone());
    write_filter_test(&dir, &emitted);
    assert!(run_node(&dir, "filter.mjs"), "the emitted filter fails its node test");

    let mutant = emitted.replace("entry.unread)", "!entry.unread)");
    write_filter_test(&dir, &mutant);
    assert!(
        !run_node(&dir, "filter.mjs"),
        "the negated-predicate mutant survived the node test"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_non_filter_loop_is_refused() {
    let body = "function unreadEntries(entries) {\n  const kept = [];\n  for (const entry of entries) {\n    kept.push(entry);\n  }\n  return kept;\n}";
    let (rewritten, count) = rheo_ts::fold::filter_loop_with(body, |_| {
        panic!("a refused shape must not call the oracle")
    });
    assert_eq!(count, 0);
    assert_eq!(rewritten, body);
}

#[test]
fn a_non_sum_loop_is_refused() {
    let body = "    let total = 0;\n    for (const entry of entries) {\n        total = total + entry.score + 1;\n    }\n    return total;";
    let (rewritten, count) = rheo_ts::fold::sum_loop_with(body, |_| {
        panic!("a refused shape must not call the oracle")
    });
    assert_eq!(count, 0);
    assert_eq!(rewritten, body);
}
