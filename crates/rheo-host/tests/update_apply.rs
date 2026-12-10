//! The guarded update: splice, run the test, revert on failure.

use rheo_host::update::{
    Mode, apply_update, check_file, check_file_lines, optimize_file, optimize_ts, undo_file,
};
use std::fs;
use std::path::PathBuf;

fn case(tag: &str, lib: &str) -> (PathBuf, PathBuf) {
    let root = rheo_host::test_support::temp_crate(
        &format!("apply-{tag}"),
        &[
            ("Cargo.toml", &rheo_host::test_support::cargo_toml("case")),
            ("src/lib.rs", lib),
        ],
    );
    let file = root.join("src/lib.rs");
    (root, file)
}

fn total_sum() -> &'static str {
    "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n"
}

fn total_sum_tested() -> String {
    format!(
        "{}{}",
        total_sum(),
        "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n"
    )
}

const OLD_TEST: &str = "\n#[cfg(test)]\nmod old_tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[2, 3, 4]), 9);\n    }\n}\n";

#[test]
fn a_refactor_splices_and_the_old_test_passes() {
    let (root, file) = case("refactor", &total_sum_tested());
    let applied = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the sum of xs",
        Mode::Refactor,
    )
    .expect("apply");
    assert_eq!(applied.name, "total");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(applied.backup.exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_untested_refactor_refuses() {
    let (root, file) = case("untested", total_sum());
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the sum of xs",
        Mode::Refactor,
    )
    .expect_err("no test names total");
    assert!(error.contains("no test names"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_second_update_keeps_the_first_backup() {
    let (root, file) = case("twice", &total_sum_tested());
    let first = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the sum of xs",
        Mode::Refactor,
    )
    .expect("first");
    let after_first = fs::read_to_string(&file).unwrap();
    // The same mechanism twice: the body is stable, so the sum test still
    // passes; the point is the second backup, not a behavior change.
    let second = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the sum of xs",
        Mode::Refactor,
    )
    .expect("second");
    assert_ne!(first.backup, second.backup);
    assert!(first.backup.exists(), "the first backup survives");
    assert_eq!(fs::read_to_string(&second.backup).unwrap(), after_first);
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(!after.contains("\n\n\n"), "the splice adds no blank line");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_rewrites_covered_loops_in_one_pass() {
    let opaque =
        "\npub fn opaque(x: i64) -> i64 { if x > 0 { if x > 1 { 1 } else { 0 } } else { 0 } }\n";
    let (root, file) = case("optimize", &format!("{}{opaque}", total_sum_tested()));
    let report = optimize_file(&file).expect("optimize");
    assert_eq!(report.rewritten, vec!["total".to_string()]);
    // A nested branch is restated, so `opaque` is canonical, not refused.
    assert!(
        report.unchanged.iter().any(|name| name == "opaque"),
        "{report:?}"
    );
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(report.backup.is_some());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_reads_a_state_mutation_as_canonical() {
    let lib = "pub fn push_one(xs: &mut Vec<i32>, x: i32) {\n    xs.push(x);\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn pushes() {\n        let mut xs = Vec::new();\n        push_one(&mut xs, 3);\n        assert_eq!(xs, vec![3]);\n    }\n}\n";
    let (root, file) = case("optimize-state", lib);
    let report = optimize_file(&file).expect("optimize");
    assert!(report.rewritten.is_empty(), "{report:?}");
    assert_eq!(report.unchanged, vec!["push_one".to_string()], "{report:?}");
    assert!(report.refused.is_empty(), "{report:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_elides_a_dense_wrapper_chain() {
    // The code projection of the prose transitive reduction: `total` reaches
    // the identity through a private forwarding chain. The test names the
    // caller, so it is the oracle; the chain's definitions are implied.
    let lib = "fn f5(x: i32) -> i32 {\n    x\n}\n\nfn f4(x: i32) -> i32 {\n    f5(x)\n}\n\nfn f3(x: i32) -> i32 {\n    f4(x)\n}\n\nfn f2(x: i32) -> i32 {\n    f3(x)\n}\n\nfn f1(x: i32) -> i32 {\n    f2(x)\n}\n\nfn f0(x: i32) -> i32 {\n    f1(x)\n}\n\npub fn total(x: i32) -> i32 {\n    f0(x)\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_is_identity() {\n        assert_eq!(super::total(3), 3);\n    }\n}\n";
    let (root, file) = case("forwarders", lib);
    let report = optimize_file(&file).expect("optimize");
    assert_eq!(
        report.rewritten,
        vec!["f0", "f1", "f2", "f3", "f4", "f5"],
        "{report:?}"
    );
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("pub fn total(x: i32) -> i32 {\n    x\n}"),
        "{after}"
    );
    assert_eq!(after.lines().count(), 11, "{after}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_rewrites_an_untested_loop_by_law_witness() {
    // A line law witnesses its own splice; the crate suite (empty here) is the
    // oracle, and the report names the law proof.
    let (root, file) = case("optimize-untested", total_sum());
    let report = optimize_file(&file).expect("optimize");
    assert_eq!(report.rewritten, vec!["total".to_string()], "{report:?}");
    assert_eq!(report.law_proven, vec!["total".to_string()], "{report:?}");
    assert!(report.no_test.is_empty(), "{report:?}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_change_moves_the_test_and_reports_the_old_one() {
    let (root, file) = case("change", &format!("{}{OLD_TEST}", total_sum()));
    let applied = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the product of xs",
        Mode::Change {
            superseded: "old_tests".to_string(),
        },
    )
    .expect("apply");
    assert_eq!(applied.superseded, vec!["old_tests".to_string()]);
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("values.iter().copied().product()"),
        "{after}"
    );
    assert!(after.contains("total_tests"), "{after}");
    assert!(after.contains("old_tests"), "the old test is preserved");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_failed_refactor_restores_the_backup() {
    let (root, file) = case("revert", &format!("{}{OLD_TEST}", total_sum()));
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update(
        &root,
        "src/lib.rs",
        "update function total in src/lib.rs to return the product of xs",
        Mode::Refactor,
    )
    .expect_err("the old test fails");
    assert!(error.contains("cargo test failed"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn check_reports_without_writing() {
    let lib = "pub fn one() -> i64 { 1 }\n\npub fn sign(x: i64) -> i64 {\n    if x < 0 { return -1; } 1\n}\n";
    let (root, file) = case("check", lib);
    let before = fs::read_to_string(&file).unwrap();
    let report = check_file(&file).expect("check");
    // `sign` is a guard with a return: the reader states that form and the
    // writer keeps it, so both bodies round-trip.
    assert_eq!(report.exact, vec!["one".to_string(), "sign".to_string()]);
    assert!(report.not_exact.is_empty(), "{report:?}");
    assert!(report.refused.is_empty(), "{report:?}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before, "read-only");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn check_scopes_to_changed_lines() {
    let lib = "pub fn one() -> i64 { 1 }\n\npub fn sign(x: i64) -> i64 {\n    if x < 0 { return -1; } 1\n}\n";
    let (root, file) = case("check-diff", lib);
    let only_second = check_file_lines(&file, Some(&[(3, 5)])).expect("check");
    assert_eq!(only_second.exact, vec!["sign".to_string()]);
    assert!(only_second.not_exact.is_empty(), "{only_second:?}");
    let only_first = check_file_lines(&file, Some(&[(1, 1)])).expect("check");
    assert_eq!(only_first.exact, vec!["one".to_string()]);
    assert!(only_first.not_exact.is_empty(), "{only_first:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn check_reads_typescript_and_refuses_other_languages() {
    let root = std::env::temp_dir().join(format!("rheo-check-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("sign.ts");
    fs::write(
        &file,
        "export function one(): number {\n  return 1;\n}\n\nexport function unstyled(length: number): number[] {\n  return length > 0 ? [length] : [];\n}\n",
    )
    .unwrap();
    let report = check_file(&file).expect("ts check");
    assert_eq!(
        report.exact.len() + report.not_exact.len() + report.refused.len(),
        2
    );
    // A one-arm conditional tail is a ternary, so both bodies are exact.
    assert_eq!(
        report.exact,
        vec!["one".to_string(), "unstyled".to_string()]
    );
    let python = root.join("x.py");
    fs::write(&python, "def one():\n    return 1\n").unwrap();
    // Python `check` is a pass too: a quoted value re-emits as written.
    let report = check_file(&python).expect("py check");
    assert_eq!(report.exact, vec!["one".to_string()], "{report:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn check_names_callables_and_qualifies_a_repeated_label() {
    let root = std::env::temp_dir().join(format!("rheo-check-callable-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("label.test.ts");
    fs::write(
        &file,
        "import { describe, test } from \"node:test\";\n\ndescribe(\"group\", () => {\n  test(\"first\", () => {\n    assert.equal(one(), 1);\n  });\n});\n\ntest(\"same\", () => {\n  assert.equal(two(), 2);\n});\n\ntest(\"same\", () => {\n  assert.equal(three(), 3);\n});\n\nexport function scaled(xs: number[]): number[] {\n  return xs.map((x) => x * 2);\n}\n",
    )
    .unwrap();
    let report = check_file(&file).expect("ts check");
    // A describe is a body; its tests nest; the repeated label is qualified by
    // its line; the map callback has no label and is not a body.
    assert_eq!(
        report.exact,
        vec![
            "describe(\"group\")".to_string(),
            "test(\"first\")".to_string(),
            "test(\"same\")@9".to_string(),
            "test(\"same\")@13".to_string(),
            "scaled".to_string(),
        ],
        "{report:?}"
    );
    assert!(report.not_exact.is_empty(), "{report:?}");
    assert!(report.refused.is_empty(), "{report:?}");
    assert!(
        !report.exact.iter().any(|name| name.contains("map")),
        "{report:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn undo_restores_the_newest_backup() {
    let (root, file) = case("undo", "fn one() {}\n");
    fs::write(file.with_file_name("lib.rs.rheo-backup"), "fn first() {}\n").unwrap();
    fs::write(
        file.with_file_name("lib.rs.rheo-backup.1"),
        "fn second() {}\n",
    )
    .unwrap();
    fs::write(&file, "fn current() {}\n").unwrap();
    let restored = undo_file(&file).expect("undo");
    assert!(restored.ends_with("lib.rs.rheo-backup.1"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "fn second() {}\n");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_builds_a_sole_field_at_the_impl_indent() {
    let lib = "struct Buf {\n    bytes: [u8; 4],\n}\n\nimpl Buf {\n    pub fn new() -> Buf {\n        let bytes = [0; 4];\n        Buf { bytes }\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn makes() {\n        assert_eq!(Buf::new().bytes, [0; 4]);\n    }\n}\n";
    let (root, file) = case("optimize-field", lib);
    let report = optimize_file(&file).expect("optimize");
    assert_eq!(report.rewritten, vec!["new".to_string()], "{report:?}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("        Buf { bytes: [0; 4] }\n    }"),
        "{after}"
    );
    assert!(!after.contains("let bytes = [0; 4];"), "{after}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_ts_builds_a_sole_object_field() {
    let root = std::env::temp_dir().join(format!("rheo-ts-opt-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
    let file = root.join("src/a.ts");
    fs::write(
        &file,
        "export function count(xs: string[]): number {\n  return xs.length;\n}\n\nexport function build(xs: string[]): { n: number } {\n  const n = count(xs);\n  return { n };\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/a.test.ts"),
        "import test from 'node:test';\nimport assert from 'node:assert/strict';\nimport { build } from './a.ts';\ntest('build', () => { assert.deepEqual(build(['a', 'b']), { n: 2 }); });\n",
    )
    .unwrap();
    let report = optimize_ts(&file).expect("optimize ts");
    assert_eq!(report.rewritten, vec!["build".to_string()], "{report:?}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("return { n: count(xs) };"), "{after}");
    let _ = fs::remove_dir_all(&root);
}

/// A bare `pub` name is API: an identical public body is not a duplicate cut,
/// because deleting or renaming it breaks callers and the documented surface.
#[test]
fn a_public_duplicate_is_not_cut() {
    let (root, file) = case(
        "public-dup",
        "pub fn bundle_camera(x: i32) -> i32 { x + 1 }\n\npub fn parse_camera_public(x: i32) -> i32 { x + 1 }\n",
    );
    let report = rheo_host::update::dedupe_identical_file(&file).expect("scan");
    let _ = fs::remove_dir_all(&root);
    assert!(
        report.is_none(),
        "an external `pub` name is API, not a copy: {report:?}"
    );
}
