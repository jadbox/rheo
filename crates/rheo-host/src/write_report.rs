//! Insightful post-write report shared by MCP and the OpenAI service.
//!
//! A write receipt stays the durable record; this module projects it into the
//! caller's immediate decision surface: receipt summary, oracle evidence,
//! structured warnings, and hash-guarded next actions.

use serde_json::{Value, json};

/// A compact summary of a unified diff: touched files, added/removed lines.
pub fn diff_summary(diff: &str) -> Value {
    let mut files = std::collections::BTreeSet::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            if path != "/dev/null" {
                files.insert(path.to_string());
            }
        } else if let Some(path) = line.strip_prefix("+++ ") {
            if path != "/dev/null" && !path.starts_with("+++") {
                files.insert(path.trim_start_matches("b/").to_string());
            }
        } else if line.starts_with('+') && !line.starts_with("+++") {
            added += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            removed += 1;
        }
    }
    json!({
        "files": files.into_iter().collect::<Vec<_>>(),
        "added": added,
        "removed": removed,
    })
}

fn restore_command(receipt: &Value) -> Option<String> {
    let root = receipt.get("root").and_then(Value::as_str)?;
    let backup = receipt.get("backup").and_then(Value::as_str)?;
    if backup.is_empty() {
        return None;
    }
    if receipt.get("semantics").and_then(Value::as_str) == Some("diff/v1") {
        Some(format!("cp -a {backup}/. {root}/"))
    } else {
        Some(format!("rheo undo --root {root}"))
    }
}

fn oracle_from(receipt: &Value) -> Value {
    if receipt.get("semantics").and_then(Value::as_str) == Some("diff/v1") {
        return json!({
            "kind": "diff",
            "test": receipt.get("test"),
            "tests": receipt.get("tests"),
            "test_source": receipt.get("test_source"),
            "red": receipt.get("red"),
            "outcome": receipt.get("worktree_witness").and_then(|w| w.get("outcome")),
            "red_before": receipt.get("worktree_witness").and_then(|w| w.get("red_before")),
            "red_compile": receipt.get("worktree_witness").and_then(|w| w.get("red_compile")),
            "coverage": receipt.get("coverage"),
            "partial": receipt.get("partial"),
            "unchecked": receipt.get("unchecked"),
            "production_unchanged": receipt.get("production_unchanged"),
            "suite_cancelled": receipt.get("suite_cancelled"),
        });
    }
    if let Some(witness) = receipt.get("worktree_witness").filter(|witness| !witness.is_null()) {
        let red_stderr = receipt
            .get("red_stderr")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        return json!({
            "kind": "code",
            "test": receipt.get("test"),
            "test_source": receipt.get("test_source"),
            "red": receipt.get("red"),
            "red_before": witness.get("red_before"),
            "red_compile": witness.get("red_compile"),
            "outcome": witness.get("outcome"),
            "after_failures": witness.get("after_failures"),
            "suite_cancelled": receipt.get("suite_cancelled"),
            "red_stderr": red_stderr,
            "coverage": receipt.get("coverage"),
            "new_surface": receipt.get("red_new_surface"),
        });
    }
    json!({
        "kind": receipt.get("kind").and_then(Value::as_str).unwrap_or("content"),
        "test": receipt.get("test"),
        "test_source": receipt.get("test_source"),
        "oracle": receipt.get("oracle"),
        "goal_check": receipt.get("goal_check"),
        "claims": receipt.get("claims"),
        "library_comparison": receipt.get("library_comparison"),
        "shape": receipt.get("shape"),
        "suite_cancelled": receipt.get("suite_cancelled"),
        "witness": receipt.get("witness"),
    })
}

fn warning_rows(value: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    if let Some(warning) = value.get("warning").and_then(Value::as_str)
        && !warning.is_empty()
    {
        rows.push(json!({
            "code": "suite_cancelled",
            "message": warning,
            "next": "re-run the suite or raise the timeout before relying on verification",
        }));
    }
    if let Some(goal) = value.get("goal_check")
        && let Some(status) = goal.get("status").and_then(Value::as_str)
        && matches!(status, "finding" | "refused" | "contradicted")
    {
        rows.push(json!({
            "code": format!("goal_{status}"),
            "message": goal.get("reason").and_then(Value::as_str).unwrap_or("the goal did not match the document/body").to_string(),
            "goal_cite": goal.get("goal_cite"),
            "body_cite": goal.get("body_cite"),
            "next": "align the goal, comment, and body before relying on this claim",
        }));
    }
    if let Some(claims) = value.get("claims")
        && claims.get("skipped").and_then(Value::as_u64).unwrap_or(0) > 0
    {
        rows.push(json!({
            "code": "claims_unparsed",
            "count": claims.get("skipped"),
            "reasons": claims.get("skipped_reasons"),
            "rows": claims.get("skipped_rows"),
            "next": "rephrase skipped sentences or treat them as unverified prose",
        }));
    }
    if let Some(comparison) = value.get("library_comparison")
        && comparison.get("checked").and_then(Value::as_bool) == Some(true)
        && comparison.get("unknown").and_then(Value::as_u64).unwrap_or(0) > 0
    {
        rows.push(json!({
            "code": "library_unknown",
            "count": comparison.get("unknown"),
            "next": "verify unmatched claims manually or add library context",
        }));
    }
    if let Some(checks) = value.get("checks").and_then(Value::as_array) {
        for check in checks {
            let status = check.get("status").and_then(Value::as_str).unwrap_or("");
            if matches!(status, "unknown" | "finding" | "refused" | "violated") {
                let name = check.get("name").and_then(Value::as_str).unwrap_or("check");
                if name == "goal" {
                    continue;
                }
                rows.push(json!({
                    "code": format!("check_{status}"),
                    "check": name,
                    "message": check
                        .get("detail")
                        .or_else(|| check.get("summary"))
                        .cloned()
                        .unwrap_or(Value::Null),
                    "next": "review this check before relying on the write",
                }));
            }
        }
    }
    rows
}

fn next_actions(root: Option<&str>, value: &Value, preview: bool) -> Vec<Value> {
    let mut actions = Vec::new();
    if let Some(plan) = value.get("plan_receipt").and_then(Value::as_str) {
        actions.push(json!({
            "action": "verify",
            "tool": "verify",
            "arguments": {"path": plan, "root": root},
        }));
    }
    if let Some(root) = root
        && value.get("backup").and_then(Value::as_str).is_some()
    {
        actions.push(json!({
            "action": "undo",
            "tool": "undo",
            "arguments": {"root": root},
        }));
    }
    let mut reviewed = 0usize;
    let mut seen_review = std::collections::BTreeSet::new();
    if let Some(units) = value.get("changed_units").and_then(Value::as_array) {
        for unit in units {
            if reviewed >= 3 {
                break;
            }
            let file = unit.get("file").and_then(Value::as_str).unwrap_or("");
            let kind = unit.get("kind").and_then(Value::as_str).unwrap_or("");
            let name = unit.get("name").and_then(Value::as_str).unwrap_or("");
            if file.is_empty() {
                continue;
            }
            if kind == "function" && !name.is_empty() {
                let key = format!("fn:{file}:{name}");
                if !seen_review.insert(key) {
                    continue;
                }
                actions.push(json!({
                    "action": "review",
                    "tool": "review",
                    "arguments": {"path": file, "mode": "check", "function": name, "root": root},
                }));
                reviewed += 1;
            } else if matches!(kind, "section" | "claim") {
                let key = format!("doc:{file}");
                if !seen_review.insert(key) {
                    continue;
                }
                actions.push(json!({
                    "action": "review",
                    "tool": "ask",
                    "arguments": {"question": format!("explain {file}"), "root": root},
                }));
                reviewed += 1;
            }
        }
    }
    let refused = value.get("status").and_then(Value::as_str) == Some("refused");
    if preview && !refused {
        actions.push(json!({
            "action": "apply",
            "note": "re-run the same change with write: true after reviewing the preview",
        }));
    } else if !preview && let Some(test) = value.get("test").and_then(Value::as_str) {
        actions.push(json!({
            "action": "suite",
            "command": test,
        }));
    }
    actions
}

fn receipt_summary(receipt: &Value) -> Value {
    let mut summary = json!({
        "semantics": receipt.get("semantics"),
        "plan_id": receipt.get("plan_id"),
        "plan_hash": receipt.get("plan_hash"),
        "snapshot_before": receipt.get("snapshot_before"),
        "snapshot_after": receipt.get("snapshot_after"),
        "policy_digest": receipt.get("policy_digest"),
        "backup": receipt.get("backup"),
        "plan_receipt": receipt.get("plan_receipt"),
        "intent": receipt.get("intent"),
        "goal": receipt.get("goal"),
        "kind": receipt.get("kind"),
        "file": receipt.get("file"),
        "files": receipt.get("files"),
        "red": receipt.get("red"),
        "test_source": receipt.get("test_source"),
        "suite_cancelled": receipt.get("suite_cancelled"),
    });
    if let Some(restore) = restore_command(receipt) {
        summary["restore"] = json!(restore);
    }
    if let Some(witness) = receipt.get("worktree_witness").filter(|w| !w.is_null()) {
        summary["witness"] = json!({
            "outcome": witness.get("outcome"),
            "red_before": witness.get("red_before"),
            "red_compile": witness.get("red_compile"),
            "exit_code": witness.get("exit_code"),
            "before_timed_out": witness.get("before_timed_out"),
            "after_timed_out": witness.get("after_timed_out"),
        });
    } else if let Some(witness) = receipt.get("witness").filter(|w| !w.is_null()) {
        summary["witness"] = json!({
            "outcome": witness.get("outcome"),
            "red_before": witness.get("red_before"),
            "red_compile": witness.get("red_compile"),
            "exit_code": witness.get("exit_code"),
        });
    }
    summary
}

/// Full report for an applied write receipt.
pub fn from_receipt(receipt: &Value) -> Value {
    let root = receipt.get("root").and_then(Value::as_str);
    let warnings = warning_rows(receipt);
    let next = next_actions(root, receipt, false);
    let summary = receipt_summary(receipt);
    json!({
        "receipt": summary,
        "diff_summary": receipt.get("diff_summary").cloned().unwrap_or(Value::Null),
        "oracle": oracle_from(receipt),
        "warnings": warnings,
        "next": next,
    })
}

/// Full report for a preview envelope (no receipt yet).
pub fn from_preview(preview: &Value) -> Value {
    let root = preview.get("root").and_then(Value::as_str);
    let warnings = warning_rows(preview);
    let next = next_actions(root, preview, true);
    let oracle = json!({
        "planned": true,
        "kind": preview.get("kind").and_then(Value::as_str).unwrap_or("content"),
        "test": preview.get("test"),
        "test_source": preview.get("test_source"),
        "red": preview.get("red"),
        "goal_check": preview.get("goal_check"),
        "checks": preview.get("checks"),
        "shape": preview.get("shape"),
    });
    let diff = preview
        .get("diff")
        .and_then(Value::as_str)
        .map(diff_summary)
        .unwrap_or(Value::Null);
    json!({
        "oracle": oracle,
        "diff_summary": diff,
        "warnings": warnings,
        "next": next,
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_summary_counts_files_and_lines() {
        let diff = "--- a/a.md\n+++ b/a.md\n@@ -1 +1,2 @@\n-old\n+new\n+extra\n";
        let summary = diff_summary(diff);
        assert_eq!(summary["files"], json!(["a.md"]));
        assert_eq!(summary["added"], 2);
        assert_eq!(summary["removed"], 1);
    }

    #[test]
    fn receipt_report_carries_receipt_oracle_warnings_and_next() {
        let receipt = json!({
            "semantics": "content/v1",
            "root": "/tmp/root",
            "backup": "/tmp/root/.rheo/undo/default/plan",
            "plan_id": "plan_1",
            "plan_hash": "abc",
            "plan_receipt": "/tmp/root/.rheo/plans/default/plan.json",
            "file": "src/lib.rs",
            "kind": "rust",
            "test": "cargo test",
            "test_source": "override",
            "red": "assert",
            "suite_cancelled": true,
            "warning": "WARNING: suite was cancelled after running for too long (60s timeout); the write was made to the file anyway, without suite verification.",
            "worktree_witness": {
                "outcome": "passed",
                "red_before": "confirmed",
                "red_compile": false,
                "after_failures": []
            },
            "checks": [{"name": "library_comparison", "status": "unknown", "detail": "not checked"}],
            "changed_units": [{"kind": "function", "file": "src/lib.rs", "name": "total"}]
        });
        let report = from_receipt(&receipt);
        assert_eq!(report["receipt"]["plan_id"], "plan_1");
        assert_eq!(report["oracle"]["kind"], "code");
        assert_eq!(report["oracle"]["red_before"], "confirmed");
        assert_eq!(report["oracle"]["test_source"], "override");
        assert_eq!(report["receipt"]["restore"], "rheo undo --root /tmp/root");
        let warnings = report["warnings"].as_array().expect("warnings");
        assert!(warnings.iter().any(|row| row["code"] == "suite_cancelled"), "{warnings:?}");
        assert!(warnings.iter().any(|row| row["code"] == "check_unknown"), "{warnings:?}");
        let next = report["next"].as_array().expect("next");
        assert!(next.iter().any(|row| row["action"] == "verify"), "{next:?}");
        assert!(next.iter().any(|row| row["action"] == "undo"), "{next:?}");
        assert!(next.iter().any(|row| row["action"] == "review"), "{next:?}");
    }

    #[test]
    fn preview_report_includes_planned_oracle_and_diff_summary() {
        let preview = json!({
            "status": "preview",
            "file": "doc.md",
            "test": "cargo test",
            "test_source": "derived",
            "diff": "--- a/doc.md\n+++ b/doc.md\n@@ -1 +1 @@\n-old\n+new\n",
            "changed_units": [{"kind": "section", "file": "doc.md", "name": "notes"}],
            "checks": []
        });
        let report = from_preview(&preview);
        assert_eq!(report["oracle"]["planned"], true);
        assert_eq!(report["diff_summary"]["added"], 1);
        assert_eq!(report["diff_summary"]["removed"], 1);
        assert!(
            report["next"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["action"] == "apply")),
            "{report}"
        );
    }

    #[test]
    fn refused_preview_omits_apply_dedupes_doc_reviews_and_reads_summary() {
        let preview = json!({
            "status": "refused",
            "root": "/tmp/proj",
            "file": "doc.md",
            "changed_units": [
                {"kind": "section", "file": "doc.md", "name": "a"},
                {"kind": "claim", "file": "doc.md", "name": "c"}
            ],
            "checks": [
                {"name": "total", "status": "finding", "summary": "mismatch on total"}
            ]
        });
        let report = from_preview(&preview);
        let next = report["next"].as_array().expect("next");
        assert!(
            !next.iter().any(|row| row["action"] == "apply"),
            "refused preview must not suggest apply: {next:?}"
        );
        let reviews: Vec<_> = next.iter().filter(|row| row["action"] == "review").collect();
        assert_eq!(reviews.len(), 1, "doc review must be deduplicated: {next:?}");
        assert_eq!(reviews[0]["arguments"]["root"], "/tmp/proj");
        assert_eq!(
            report["warnings"][0]["message"], "mismatch on total",
            "{report}"
        );
    }
}
