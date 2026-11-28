//! The guarded TypeScript apply: splice, run `node --test`, revert on failure.
//! Ignored by default (it needs `node`):
//! `cargo test -p rheo-host --test update_ts -- --ignored --nocapture`.

use rheo_host::update::apply_update_ts;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LIB: &str = r#"export function sumOf(values: number[]): number {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function productOf(values: number[]): number {
  let total = 1;
  for (const value of values) {
    total *= value;
  }
  return total;
}
"#;

const TEST: &str = r#"import test from "node:test";
import assert from "node:assert/strict";
import { sumOf, productOf } from "./math.ts";

test("sum", () => assert.equal(sumOf([2, 3, 4]), 9));
test("product", () => assert.equal(productOf([2, 3, 4]), 24));
"#;

fn case(tag: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("rheo-ts-apply-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("package.json"),
        "{\"name\":\"case\",\"private\":true,\"type\":\"module\"}\n",
    )
    .unwrap();
    let file = root.join("src/math.ts");
    fs::write(&file, LIB).unwrap();
    fs::write(root.join("src/math.test.ts"), TEST).unwrap();
    (root, file)
}

#[test]
#[ignore = "runs node; execute explicitly"]
fn a_typescript_update_splices_and_a_failure_reverts() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skip: node not found");
        return;
    }
    let (root, file) = case("ok");
    let applied = apply_update_ts(
        &root,
        "src/math.ts",
        "update function sumOf in src/math.ts to return the sum of values",
    )
    .expect("apply");
    assert_eq!(applied.name, "sumOf");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("values.reduce((a, b) => a + b, 0)"),
        "{after}"
    );
    assert!(applied.backup.exists());
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("untested");
    fs::remove_file(root.join("src/math.test.ts")).unwrap();
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update_ts(
        &root,
        "src/math.ts",
        "update function sumOf in src/math.ts to return the sum of values",
    )
    .expect_err("no test names sumOf");
    assert!(error.contains("no test names"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("revert");
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update_ts(
        &root,
        "src/math.ts",
        "update function productOf in src/math.ts to return the sum of values",
    )
    .expect_err("the product test fails on a sum");
    assert!(error.contains("node --test failed"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);
}
