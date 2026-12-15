//! The pure TypeScript update proposal: splice and oracle gate in memory.

use rheo_host::update::propose_apply_update_ts;
use std::fs;
use std::path::PathBuf;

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
fn a_typescript_update_proposal_splices_and_requires_a_covering_test() {
    let (root, file) = case("ok");
    let proposal = propose_apply_update_ts(
        &file,
        "update function sumOf in src/math.ts to return the sum of values",
    )
    .expect("proposal");
    assert_eq!(proposal.name, "sumOf");
    assert!(
        proposal
            .proposal
            .after
            .contains("values.reduce((a, b) => a + b, 0)"),
        "{}",
        proposal.proposal.after
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), LIB, "proposal is pure");
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("untested");
    fs::remove_file(root.join("src/math.test.ts")).unwrap();
    let original = fs::read_to_string(&file).unwrap();
    let error = propose_apply_update_ts(
        &file,
        "update function sumOf in src/math.ts to return the sum of values",
    )
    .expect_err("no test names sumOf");
    assert!(error.contains("no test names"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("change");
    let proposal = propose_apply_update_ts(
        &file,
        "update function productOf in src/math.ts to return the sum of values",
    )
    .expect("changed proposal");
    assert_eq!(proposal.name, "productOf");
    assert!(
        proposal
            .proposal
            .after
            .contains("values.reduce((a, b) => a + b, 0)"),
        "{}",
        proposal.proposal.after
    );
    let _ = fs::remove_dir_all(&root);
}
