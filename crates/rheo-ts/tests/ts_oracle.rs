//! Node oracle for the TypeScript emitter: write the synthesized function and
//! a `node:test` file, run `node --test`, and require success.
//!
//! Ignored by default (it needs `node`): run
//! `cargo test -p rheo-ts --test ts_oracle -- --ignored --nocapture`.

use rheo_ts::synthesize;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn case(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-ts-oracle-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("package.json"),
        "{\"name\":\"oracle\",\"private\":true,\"type\":\"module\"}\n",
    )
    .unwrap();
    dir
}

#[test]
#[ignore = "runs node; execute explicitly"]
fn typescript_synthesis_passes_a_node_oracle() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skip: node not found");
        return;
    }
    let cases: [(&str, &str); 10] = [
        (
            "add a function named total that returns the sum of values",
            "assert.equal(total([2, 3, 4]), 9);\nassert.equal(total([]), 0);",
        ),
        (
            "add a function named product that returns the product of values",
            "assert.equal(product([2, 3, 4]), 24);\nassert.equal(product([]), 1);",
        ),
        (
            "add a function named positives that keeps the values when x > 0",
            "assert.deepEqual(positives([-1, 2, 3]), [2, 3]);",
        ),
        (
            "add a function named doubled that maps each x in values to x * 2",
            "assert.deepEqual(doubled([-1, 2, 3]), [-2, 4, 6]);",
        ),
        (
            "add a function named twice that returns a + b",
            "assert.equal(twice(2, 3), 5);",
        ),
        (
            "add a function named kept_doubled that keeps the values when x > 0 and maps each x to x * 2 and returns the sum of them",
            "assert.equal(kept_doubled([-1, 2, 3]), 10);",
        ),
        (
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
            "assert.deepEqual(kept([-1, 2, 3]), [4, 6]);",
        ),
        (
            "add a function named wrap that returns 1 when value < 0, otherwise 0",
            "assert.equal(wrap(-1), 1);\nassert.equal(wrap(2), 0);",
        ),
        (
            "add a function named grow that appends head to xs",
            "const xs = [1];\ngrow(xs, 2);\nassert.deepEqual(xs, [1, 2]);",
        ),
        (
            "add a function named advance that inserts head at the front of xs and drops the last xs element when grow is false",
            "const xs = [1, 2];\nadvance(xs, 3, false);\nassert.deepEqual(xs, [3, 1]);\nadvance(xs, 4, true);\nassert.deepEqual(xs, [4, 3, 1]);",
        ),
    ];
    for (tag, (request, checks)) in cases.iter().enumerate() {
        let generated = synthesize(request).unwrap_or_else(|error| panic!("{request}: {error}"));
        let dir = case(&format!("{tag}"));
        fs::write(dir.join("math.ts"), &generated.source).unwrap();
        let test = format!(
            "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport {{ {} }} from \"./math.ts\";\n\ntest(\"oracle\", () => {{\n{}\n}});\n",
            generated.name, checks
        );
        fs::write(dir.join("math.test.ts"), test).unwrap();
        let output = Command::new("node")
            .arg("--test")
            .current_dir(&dir)
            .output()
            .expect("run node");
        assert!(
            output.status.success(),
            "{request}\n--- source ---\n{}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            generated.source,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
    println!("ts-oracle: 10/10 passed");
}

#[test]
#[ignore = "runs node; execute explicitly"]
fn reader_sentences_run_under_node() {
    if Command::new("node").arg("--version").output().is_err() {
        eprintln!("skip: node not found");
        return;
    }
    let dir = case("reader");
    // A returned chain: the reader's sentence, then the writer's body.
    let source = r#"export function elseIfChain(n: number): string { if (n === 1) { return "one"; } else if (n === 2) { return "two"; } return "many"; }"#;
    let sentence = rheo_ts::explain_function(source, "elseIfChain").expect("explain");
    let spec = rheo_reason::adapter::project_prose("fixture", &sentence).expect("project");
    let made = rheo_ts::synthesize_spec(&spec, "export function elseIfChain(n: number): string")
        .expect("emit");
    fs::write(dir.join("chain.ts"), &made.source).unwrap();
    // The adapter has no class emitter, so the method is wrapped by hand; its
    // body is the call the reader named.
    fs::write(
        dir.join("cart.ts"),
        "interface Item { sku: string }\n\nexport class Cart {\n  items: Item[] = [];\n\n  add(item: Item): void {\n    this.items.push(item);\n  }\n}\n",
    )
    .unwrap();
    let test = "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { elseIfChain } from \"./chain.ts\";\nimport { Cart } from \"./cart.ts\";\n\ntest(\"reader\", () => {\n  assert.equal(elseIfChain(1), \"one\");\n  assert.equal(elseIfChain(2), \"two\");\n  assert.equal(elseIfChain(3), \"many\");\n  const cart = new Cart();\n  cart.add({ sku: \"a\" });\n  assert.deepEqual(cart.items, [{ sku: \"a\" }]);\n});\n";
    fs::write(dir.join("reader.test.ts"), test).unwrap();
    let output = Command::new("node")
        .arg("--test")
        .current_dir(&dir)
        .output()
        .expect("run node");
    assert!(
        output.status.success(),
        "--- source ---\n{}\n--- stdout ---\n{}\n--- stderr ---\n{}",
        made.source,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
    println!("ts-oracle: reader 1/1 passed");
}
