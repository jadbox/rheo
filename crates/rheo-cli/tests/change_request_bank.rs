//! Fixed Rust change-request bank: success, preview/no-op, red oracle,
//! unsupported/ambiguous request, and reverse explain. One `change-plan/v1`
//! transaction and receipt are measured on every row.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn fixture(tag: &str) -> PathBuf {
    let lib = r#"pub struct Note {
    pub title: String,
    pub body: String,
    pub pinned: bool,
}

pub mod filter;

pub fn total(values: &[i64]) -> i64 {
    values.iter().copied().sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums() {
        assert_eq!(total(&[2, 3, 4]), 9);
    }
}
"#;
    let filter = "use crate::Note;\n\npub fn titles(notes: &[Note]) -> Vec<String> {\n    notes.iter().map(|note| note.title.clone()).collect()\n}\n";
    rheo_host::test_support::temp_crate(
        &format!("change-bank-{tag}"),
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("change_bank"),
            ),
            ("src/lib.rs", lib),
            ("src/filter.rs", filter),
        ],
    )
}

fn run(root: &Path, prompt: &str, apply: bool) -> (Option<i32>, Value, String, String) {
    let mut command = Command::new(binary());
    if apply {
        command.arg("-y");
    }
    command.args([
        "--root",
        root.to_str().expect("root"),
        "--json",
        "-p",
        prompt,
    ]);
    let output = command.output().expect("run rheo");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}): {stdout}\n{stderr}"));
    (output.status.code(), value, stdout, stderr)
}

fn receipt_path(value: &Value, stdout: &str) -> Option<PathBuf> {
    value["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|row| row["receipt"].as_str().map(PathBuf::from))
        .or_else(|| {
            value["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .find_map(|row| {
                    let detail = row["detail"].as_str()?;
                    let (_, path) = detail.split_once("; receipt ")?;
                    Some(PathBuf::from(path.trim()))
                })
        })
        .or_else(|| {
            stdout
                .lines()
                .find_map(|line| line.strip_prefix("receipt: ").map(PathBuf::from))
        })
}

fn verify_bank_row(receipt: &Path) -> Value {
    let output = Command::new(binary())
        .args([
            "receipt",
            "--verify",
            receipt.to_str().expect("receipt"),
            "--json",
        ])
        .output()
        .expect("verify receipt");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    serde_json::from_str(stdout.trim()).expect("verify json")
}

fn latest_receipt(root: &Path) -> PathBuf {
    let dir = root.join(".rheo/plans/default");
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("plan receipt dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    paths.pop().expect("a plan receipt")
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_rust_change_request_bank_is_one_transaction_per_row() {
    // 1. Successful patch: fresh oracle receipt, file bytes match, reverse
    // explanation cites the declaration span.
    let root = fixture("success");
    let lib = root.join("src/lib.rs");
    let prompt = "add a function named count_positive(values: &[i64]) -> usize that returns `values.iter().filter(|value| **value > 0).count()` to src/lib.rs";
    let (code, value, stdout, stderr) = run(&root, prompt, true);
    assert_eq!(code, Some(0), "{value}\n{stderr}");
    assert_eq!(value["reason_code"], "applied", "{value}");
    let receipt = receipt_path(&value, &stdout).expect("applied receipt");
    let record: Value = serde_json::from_str(&fs::read_to_string(&receipt).expect("receipt"))
        .expect("receipt json");
    assert_eq!(record["status"], "applied", "{record}");
    assert_eq!(record["fresh_oracle"], true, "{record}");
    assert_eq!(record["oracle_passed"], true, "{record}");
    assert!(
        record["preconditions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
    assert!(
        record["postconditions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
    assert_eq!(record["rows"][0]["spec"]["line"], 1, "{record}");
    assert!(
        record["contract_digest"]
            .as_str()
            .is_some_and(|digest| digest.len() == 16),
        "{record}"
    );
    assert!(
        record["declaration_spans"]
            .as_array()
            .is_some_and(|spans| !spans.is_empty()),
        "{record}"
    );
    assert!(
        record["rows"][0]["contract"]["code_span"]["line"]
            .as_u64()
            .is_some_and(|line| line > 1),
        "{record}"
    );
    let verified = verify_bank_row(&receipt);
    assert_eq!(verified["status"], "verified", "{verified}");
    assert_eq!(verified["witness"]["outcome"], "passed", "{verified}");
    let after = fs::read_to_string(&lib).expect("lib after");
    assert!(
        after.contains("pub fn count_positive(values: &[i64]) -> usize"),
        "{after}"
    );
    let added_line = after
        .lines()
        .position(|line| line.contains("pub fn count_positive"))
        .map(|index| index + 1)
        .expect("added function line");
    let gate = Command::new(binary())
        .args([
            "gate",
            "--plan",
            receipt.to_str().expect("receipt"),
            "--json",
        ])
        .output()
        .expect("gate");
    assert!(
        gate.status.success(),
        "{}",
        String::from_utf8_lossy(&gate.stdout)
    );
    let reverse = Command::new(binary())
        .arg("ask")
        .arg(&lib)
        .arg("explain count_positive")
        .output()
        .expect("reverse explain");
    let reverse_out = String::from_utf8_lossy(&reverse.stdout);
    assert!(reverse.status.success(), "{reverse_out}");
    assert!(
        reverse_out.contains(&format!("count_positive:{added_line}")),
        "{reverse_out}"
    );
    assert!(
        reverse_out.contains("keeps each `value` in `values`")
            || reverse_out.contains("count_positive"),
        "{reverse_out}"
    );
    let _ = fs::remove_dir_all(&root);

    // 2. Preview/no-op: no write, no receipt, and the confirmation names the
    // next step.
    let root = fixture("preview");
    let lib = root.join("src/lib.rs");
    let before = fs::read_to_string(&lib).expect("before");
    let (code, value, stdout, stderr) = run(&root, prompt, false);
    assert_eq!(code, Some(1), "{value}\n{stderr}");
    assert_eq!(value["reason_code"], "confirmation_required", "{value}");
    assert!(!value["next"].as_array().is_none_or(|next| next.is_empty()));
    assert_eq!(fs::read_to_string(&lib).expect("unchanged"), before);
    assert!(
        !root.join(".rheo/plans").exists(),
        "preview wrote a receipt"
    );
    assert!(receipt_path(&value, &stdout).is_none(), "{value}");
    let _ = fs::remove_dir_all(&root);

    // 3. Red oracle: the compiler rejects the body; the file is restored
    // byte-identical and the receipt names the failed fresh oracle.
    let root = fixture("red");
    let filter = root.join("src/filter.rs");
    let before = fs::read(&filter).expect("filter before");
    let red = "add a function named flags(notes: &[Note]) -> Vec<String> that maps each note in notes to note.pinned to src/filter.rs";
    let (code, value, stdout, stderr) = run(&root, red, true);
    assert_eq!(code, Some(1), "{value}\n{stderr}");
    assert_eq!(value["reason_code"], "not_applied", "{value}");
    assert_eq!(fs::read(&filter).expect("filter after"), before);
    let receipt = receipt_path(&value, &stdout).expect("restored receipt");
    let record: Value = serde_json::from_str(&fs::read_to_string(&receipt).expect("receipt"))
        .expect("receipt json");
    assert_eq!(record["status"], "restored", "{record}");
    assert_eq!(record["fresh_oracle"], true, "{record}");
    assert_eq!(record["oracle_passed"], false, "{record}");
    assert!(
        record["oracle_error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "{record}"
    );
    let verified = verify_bank_row(&receipt);
    assert_eq!(verified["witness"]["outcome"], "failed", "{verified}");
    let _ = fs::remove_dir_all(&root);

    // 4. Unsupported/ambiguous request: refused by name, tree unchanged.
    let root = fixture("ambiguous");
    let filter = root.join("src/filter.rs");
    let before = fs::read(&filter).expect("filter before");
    let ambiguous = "add a function named pinned(notes: &[Note]) -> Vec<Note> that keeps each note in notes when note.pinned to src/filter.rs";
    let (code, value, stdout, stderr) = run(&root, ambiguous, true);
    assert_eq!(code, Some(1), "{value}\n{stderr}");
    assert_eq!(value["reason_code"], "unsupported_request", "{value}");
    assert!(
        value["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("cloned")),
        "{value}"
    );
    assert_eq!(fs::read(&filter).expect("filter unchanged"), before);
    assert!(
        !root.join(".rheo/plans").exists(),
        "ambiguous request wrote a receipt"
    );
    assert!(receipt_path(&value, &stdout).is_none(), "{value}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sequential_receipts_keep_a_parent_chain_and_stay_verifiable() {
    let root = fixture("lineage");
    let prompt = |file: &str| {
        format!(
            "add a function named count_positive(values: &[i64]) -> usize that returns `values.iter().filter(|value| **value > 0).count()` to {file}"
        )
    };
    let (code, value, stdout, stderr) = run(&root, &prompt("src/lib.rs"), true);
    assert_eq!(code, Some(0), "{value}\n{stderr}");
    let first_receipt = receipt_path(&value, &stdout).expect("first receipt");
    let first: Value =
        serde_json::from_str(&fs::read_to_string(&first_receipt).expect("first receipt"))
            .expect("first json");
    // Second change touches a different file; the first receipt's file
    // after-image stays valid, and the chain names the first plan hash.
    let (code, value, stdout, stderr) = run(&root, &prompt("src/filter.rs"), true);
    assert_eq!(code, Some(0), "{value}\n{stderr}");
    let second_receipt = receipt_path(&value, &stdout).expect("second receipt");
    let second: Value =
        serde_json::from_str(&fs::read_to_string(&second_receipt).expect("second receipt"))
            .expect("second json");
    assert_eq!(
        second["parent_plan_hash"], first["plan_hash"],
        "second receipt chain: {second}"
    );
    let verified_first = verify_bank_row(&first_receipt);
    let verified_second = verify_bank_row(&second_receipt);
    assert_eq!(verified_first["status"], "verified", "{verified_first}");
    assert_eq!(verified_second["status"], "verified", "{verified_second}");
    assert_eq!(
        first["rows"][0]["contract"]["status"], "projected",
        "{first}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_same_change_bank_runs_on_mcp() {
    let root = std::env::temp_dir().join(format!("rheo-change-bank-mcp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md");
    let mut child = Command::new(binary())
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        serde_json::json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
    ] {
        use std::io::Write;
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .find(|row: &Value| row["id"] == 2)
        .expect("mcp response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("content text");
    let value: Value = serde_json::from_str(text).expect("generate json");
    assert_eq!(value["status"], "preview", "{value}");
    assert_eq!(response["result"]["structuredContent"]["status"], "preview");
    assert_eq!(
        response["result"]["structuredContent"]["plan_hash"],
        value["plan_hash"]
    );
    assert!(value["receipt"].is_null(), "{value}");
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extended_cli_bank_covers_update_generate_delete_optimize_and_doc_code() {
    // Update function: one ChangePlan receipt and the new body.
    let root = fixture("update-row");
    let lib = root.join("src/lib.rs");
    let before = fs::read_to_string(&lib).expect("lib");
    let replaced = before.replace(
        "pub fn total(values: &[i64]) -> i64 {
    values.iter().copied().sum()
}",
        "pub fn total(values: &[i64]) -> i64 {
    values.iter().copied().product()
}",
    );
    fs::write(&lib, replaced).expect("product body");
    let output = Command::new(binary())
        .args(["-y", "--root", root.to_str().expect("root"), "-p"])
        .arg("update function total in src/lib.rs to return the sum of xs")
        .output()
        .expect("update");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    assert!(
        fs::read_to_string(&lib)
            .expect("lib")
            .contains("values.iter().copied().sum()"),
        "{text}"
    );
    let update_receipt = latest_receipt(&root);
    let record: Value =
        serde_json::from_str(&fs::read_to_string(&update_receipt).expect("update receipt"))
            .expect("update json");
    assert_eq!(record["status"], "applied", "{record}");
    assert_eq!(record["fresh_oracle"], true, "{record}");
    assert!(record["contract_digest"].is_string(), "{record}");
    verify_bank_row(&update_receipt);
    let _ = fs::remove_dir_all(&root);

    // Generate: cited code generation writes through the gate and receipt.
    let root = std::env::temp_dir().join(format!("rheo-bank-generate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md");
    let output = Command::new(binary())
        .args(["generate", document.to_str().expect("document"), "--root"])
        .arg(&root)
        .args(["--write", "--json"])
        .output()
        .expect("generate");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("generate json");
    assert_eq!(value["status"], "written", "{value}");
    assert!(root.join("src/main.rs").is_file());
    let generate_receipt = latest_receipt(&root);
    verify_bank_row(&generate_receipt);
    let _ = fs::remove_dir_all(&root);

    // Delete refusal: an unversioned dead function is named, not deleted.
    let root = rheo_host::test_support::temp_crate(
        "change-bank-delete-refusal",
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("delete_refusal"),
            ),
            (
                "src/lib.rs",
                "fn dead_fn() -> i32 {\n    1\n}\n\npub fn live() -> i32 {\n    2\n}\n",
            ),
        ],
    );
    let lib = root.join("src/lib.rs");
    let before = fs::read_to_string(&lib).expect("before delete refusal");
    let output = Command::new(binary())
        .args(["optimize", root.to_str().expect("root"), "--write"])
        .output()
        .expect("delete refusal");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("removable (unversioned; not deleted)"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(&lib).expect("lib unchanged"), before);
    let _ = fs::remove_dir_all(&root);

    // Optimize rewrite: the ChangePlan receipt accompanies the written body.
    let root = rheo_host::test_support::temp_crate(
        "change-bank-optimize",
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("optimize_row"),
            ),
            (
                "src/lib.rs",
                "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n",
            ),
        ],
    );
    let lib = root.join("src/lib.rs");
    let output = Command::new(binary())
        .args(["optimize", lib.to_str().expect("lib"), "--write", "--json"])
        .output()
        .expect("optimize");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("optimize json");
    assert_eq!(value["status"], "written", "{value}");
    assert!(
        fs::read_to_string(&lib)
            .expect("lib")
            .contains("values.iter().copied().sum()")
    );
    let optimize_receipt = latest_receipt(&root);
    verify_bank_row(&optimize_receipt);
    let _ = fs::remove_dir_all(&root);

    // Doc<->code diff: one diff updates the function and its contract doc,
    // with a diff/v1 receipt whose plan receipt verifies.
    let root = std::env::temp_dir().join(format!("rheo-bank-doc-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("src");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"doc_code_bank\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let lib = root.join("src/lib.rs");
    let doc = root.join("contract.md");
    let lib_before = "pub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn f_one() { assert_eq!(super::f(), 1); }\n}\n";
    let doc_before = "The `f` function returns 1.\n";
    fs::write(&lib, lib_before).expect("lib before");
    fs::write(&doc, doc_before).expect("doc before");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(
        &root,
        &[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "base",
        ],
    );
    let lib_after = "pub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn f_one() { assert_eq!(super::f(), 2); }\n}\n";
    let doc_after = "The `f` function returns 2.\n";
    fs::write(&lib, lib_after).expect("lib after");
    fs::write(&doc, doc_after).expect("doc after");
    let diff = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["diff"])
        .output()
        .expect("git diff");
    let patch = root.join("change.patch");
    fs::write(&patch, &diff.stdout).expect("patch");
    git(&root, &["checkout", "--", "."]);
    let output = Command::new(binary())
        .args([
            "heal",
            "--diff",
            patch.to_str().expect("patch"),
            "--root",
            root.to_str().expect("root"),
            "--write",
            "--json",
        ])
        .output()
        .expect("heal diff");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("heal json");
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(fs::read_to_string(&lib).expect("lib"), lib_after);
    assert_eq!(fs::read_to_string(&doc).expect("doc"), doc_after);
    let heal_receipt: Value = serde_json::from_str(
        &fs::read_to_string(value["receipt"].as_str().expect("receipt path"))
            .expect("heal receipt"),
    )
    .expect("heal receipt json");
    assert_eq!(heal_receipt["semantics"], "diff/v1", "{heal_receipt}");
    let plan_receipt = PathBuf::from(heal_receipt["plan_receipt"].as_str().expect("plan receipt"));
    verify_bank_row(&plan_receipt);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extended_mcp_bank_runs_an_optimize_write() {
    use std::io::Write;
    let root = rheo_host::test_support::temp_crate(
        "change-bank-mcp-optimize",
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("mcp_optimize_row"),
            ),
            (
                "src/lib.rs",
                "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n",
            ),
        ],
    );
    let lib = root.join("src/lib.rs");
    let mut child = Command::new(binary())
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
    )
    .expect("init");
    writeln!(
        stdin,
        "{}",
        serde_json::json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"optimize",
                "arguments":{
                    "target":lib.to_string_lossy(),
                    "write":true,
                    "root":root.to_string_lossy()
                }
            }
        })
    )
    .expect("optimize write");
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .find(|row: &Value| row["id"] == 2)
        .expect("mcp response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        text.contains("written") || text.contains("rewrite"),
        "{response}"
    );
    assert!(
        fs::read_to_string(&lib)
            .expect("lib")
            .contains("values.iter().copied().sum()")
    );
    let receipt = latest_receipt(&root);
    verify_bank_row(&receipt);
    let _ = fs::remove_dir_all(&root);
}
