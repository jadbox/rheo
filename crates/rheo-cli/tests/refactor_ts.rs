//! `rheo update <file.ts> "refactor function <name>"`: the explanation is the
//! spec; the function is re-emitted with its own header, gated by `node --test`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn package(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-refactor-ts-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("package.json"),
        "{\"name\":\"case\",\"private\":true,\"type\":\"module\"}\n",
    )
    .unwrap();
    dir
}

fn refactor(file: &Path, name: &str) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("update")
        .arg(file)
        .arg(format!("refactor function {name}"))
        .output()
        .expect("run");
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

#[test]
#[ignore = "runs node"]
fn a_function_refactors_from_its_own_explanation() {
    let dir = package("happy");
    let file = dir.join("src/grid.ts");
    fs::write(
        &file,
        "export function total(values: number[]): number {\n  let sum = 0;\n  for (const value of values) {\n    sum += value;\n  }\n  return sum;\n}\n\nexport function makeSnapshot(tokens: readonly number[]): { total: number; count: number } {\n  let total = 0;\n  for (const token of tokens) {\n    total += token;\n  }\n  const count = tokens.length;\n  return { total, count };\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/grid.test.ts"),
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { makeSnapshot, total } from \"./grid.ts\";\n\ntest(\"total\", () => {\n  assert.equal(total([1, 2, 3]), 6);\n  assert.equal(total([]), 0);\n});\n\ntest(\"snapshot\", () => {\n  assert.deepEqual(makeSnapshot([1, 2, 3]), { total: 6, count: 3 });\n});\n",
    )
    .unwrap();

    let (ok, output) = refactor(&file, "total");
    assert!(ok, "{output}");
    let after = fs::read_to_string(&file).unwrap();
    // The accumulation is re-emitted as the reducer it denotes.
    assert!(
        after.contains("return values.reduce((a, b) => a + b, 0);"),
        "{after}"
    );

    let (ok, output) = refactor(&file, "makeSnapshot");
    assert!(ok, "{output}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("for (const token of tokens) {"), "{after}");
    assert!(
        after.contains("): { total: number; count: number } {"),
        "{after}"
    );
    assert!(after.contains("return { total, count };"), "{after}");
    assert!(dir.join("src/grid.rheo-backup").is_file());
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "runs node"]
fn a_refactor_without_a_test_refuses() {
    let dir = package("untested");
    let file = dir.join("src/grid.ts");
    fs::write(
        &file,
        "export function doubled(x: number): number {\n  return 2 * x;\n}\n",
    )
    .unwrap();
    let (ok, output) = refactor(&file, "doubled");
    assert!(!ok);
    assert!(output.contains("no test names `doubled`"), "{output}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "runs node"]
fn a_whole_file_optimizes_in_one_node_run() {
    let dir = package("batch");
    let file = dir.join("src/grid.ts");
    fs::write(
        &file,
        "export function total(values: number[]): number {\n  let sum = 0;\n  for (const value of values) {\n    sum += value;\n  }\n  return sum;\n}\n\nexport function doubled(values: number[]): number[] {\n  return values.map((x) => x * 2);\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/grid.test.ts"),
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { doubled, total } from \"./grid.ts\";\n\ntest(\"total\", () => {\n  assert.equal(total([1, 2, 3]), 6);\n});\n\ntest(\"doubled\", () => {\n  assert.deepEqual(doubled([1, 2]), [2, 4]);\n});\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {}", file.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 rewritten"), "{stdout}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("return values.reduce((a, b) => a + b, 0);"),
        "{after}"
    );
    assert!(after.contains("values.map((x) => x * 2)"), "{after}");
    let _ = fs::remove_dir_all(dir);
}
