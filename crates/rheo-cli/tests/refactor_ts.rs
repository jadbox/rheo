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
    assert!(dir.join("src/grid.ts.rheo-backup").is_file());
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

fn fill(file: &Path, clauses: &str) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("fill {} with {clauses}", file.display()))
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
fn a_batch_fill_generates_a_module_from_sentences() {
    let dir = package("fill");
    let file = dir.join("src/grid.ts");
    fs::write(
        &file,
        "export function wrap(value: number, limit: number): number {\n  return value;\n}\n\nexport function advance(body: number[], head: number, grow: boolean): void {\n  body.push(head);\n}\n\nexport function scoreFor(eaten: number): number {\n  return 0;\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/grid.test.ts"),
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { advance, scoreFor, wrap } from \"./grid.ts\";\n\ntest(\"wrap\", () => {\n  assert.equal(wrap(-1, 30), 29);\n  assert.equal(wrap(30, 30), 0);\n  assert.equal(wrap(3, 30), 3);\n});\n\ntest(\"advance\", () => {\n  const body = [1, 2];\n  advance(body, 3, false);\n  assert.deepEqual(body, [3, 1]);\n  advance(body, 4, true);\n  assert.deepEqual(body, [4, 3, 1]);\n});\n\ntest(\"score\", () => {\n  assert.equal(scoreFor(3), 30);\n});\n",
    )
    .unwrap();
    let (ok, output) = fill(
        &file,
        "wrap: returns limit - 1 when value < 0; returns 0 when value >= limit; otherwise value | advance: inserts head at the front of body and drops the last body element when grow is false | scoreFor: returns eaten * 10",
    );
    assert!(ok, "{output}");
    assert!(output.contains("3 rewritten"), "{output}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("body.unshift(head);"), "{after}");
    assert!(
        after.contains("if (!grow) {\n    body.pop();\n  }"),
        "{after}"
    );
    assert!(after.contains("return eaten * 10;"), "{after}");

    // A clause that names no existing function builds and appends one.
    let (ok, output) = fill(&file, "clamp: returns 0 when value < 0; otherwise value");
    assert!(ok, "{output}");
    assert!(output.contains("1 added"), "{output}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("export function clamp(value: number): number {"),
        "{after}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "runs node"]
fn a_fill_without_an_oracle_writes_nothing() {
    let dir = package("fill-untested");
    let file = dir.join("src/grid.ts");
    let original =
        "export function wrap(value: number, limit: number): number {\n  return value;\n}\n";
    fs::write(&file, original).unwrap();
    let (ok, output) = fill(&file, "wrap: returns 0 when value < 0; otherwise value");
    assert!(!ok);
    assert!(output.contains("no test names `wrap`"), "{output}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "runs node"]
fn a_fill_emits_quoted_values_with_their_headers() {
    let dir = package("fill-quoted");
    let file = dir.join("src/metrics.ts");
    fs::write(
        &file,
        "export function percent(part: number, whole: number): number {\n  return 0;\n}\n\nexport function clamp(value: number, low: number, high: number): number {\n  return value;\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/metrics.test.ts"),
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { clamp, percent } from \"./metrics.ts\";\n\ntest(\"percent\", () => {\n  assert.equal(percent(1, 4), 25);\n});\n\ntest(\"clamp\", () => {\n  assert.equal(clamp(-1, 0, 10), 0);\n  assert.equal(clamp(11, 0, 10), 10);\n  assert.equal(clamp(5, 0, 10), 5);\n});\n",
    )
    .unwrap();
    let (ok, output) = fill(
        &file,
        "percent: returns Math.round((part / whole) * 100) | clamp: returns low when value < low; returns high when value > high; otherwise value",
    );
    assert!(ok, "{output}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("return Math.round((part / whole) * 100);"),
        "{after}"
    );
    assert!(after.contains("if (value < low) {"), "{after}");
    let _ = fs::remove_dir_all(dir);
}
