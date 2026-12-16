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
    command
        .args(["--root", root.to_str().expect("root"), "--json", "-p", prompt]);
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
        .args(["receipt", "--verify", receipt.to_str().expect("receipt"), "--json"])
        .output()
        .expect("verify receipt");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    serde_json::from_str(stdout.trim()).expect("verify json")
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
    assert!(record["preconditions"].as_array().is_some_and(|rows| !rows.is_empty()));
    assert!(record["postconditions"].as_array().is_some_and(|rows| !rows.is_empty()));
    assert_eq!(record["rows"][0]["spec"]["line"], 1, "{record}");
    let verified = verify_bank_row(&receipt);
    assert_eq!(verified["status"], "verified", "{verified}");
    assert_eq!(verified["witness"]["outcome"], "passed", "{verified}");
    let after = fs::read_to_string(&lib).expect("lib after");
    assert!(after.contains("pub fn count_positive(values: &[i64]) -> usize"), "{after}");
    let added_line = after
        .lines()
        .position(|line| line.contains("pub fn count_positive"))
        .map(|index| index + 1)
        .expect("added function line");
    let gate = Command::new(binary())
        .args(["gate", "--plan", receipt.to_str().expect("receipt"), "--json"])
        .output()
        .expect("gate");
    assert!(gate.status.success(), "{}", String::from_utf8_lossy(&gate.stdout));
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
    assert!(!root.join(".rheo/plans").exists(), "preview wrote a receipt");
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
    assert!(record["oracle_error"].as_str().is_some_and(|error| !error.is_empty()), "{record}");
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
        value["reason"].as_str().is_some_and(|reason| reason.contains("cloned")),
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
