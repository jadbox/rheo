//! Insightful post-write report shared by MCP and the OpenAI service.
//!
//! A write receipt stays the durable record; this module projects it into the
//! caller's immediate decision surface: receipt summary, oracle evidence,
//! structured warnings, and hash-guarded next actions.

use serde_json::{Value, json};
use std::path::Path;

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

/// The actual added/removed line counts between two full texts. The scoped
/// diff rendered to a caller can omit separators or unchanged context; the
/// summary must not undercount the file change.
pub fn diff_summary_between(files: &[String], before: &str, after: &str) -> Value {
    let (added, removed) = line_change_counts(before, after);
    json!({
        "files": files,
        "added": added,
        "removed": removed,
    })
}

/// The real line delta of a multi-file change, computed from each file's
/// before/after text rather than from a rendered diff. A diff whose hunks are
/// coalesced across unchanged middle lines overstates the change.
pub fn diff_summary_changes(changes: &[(String, Option<&str>, Option<&str>)]) -> Value {
    let mut files = std::collections::BTreeSet::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    for (path, before, after) in changes {
        files.insert(path.clone());
        let (file_added, file_removed) =
            line_change_counts(before.unwrap_or(""), after.unwrap_or(""));
        added += file_added;
        removed += file_removed;
    }
    json!({
        "files": files.into_iter().collect::<Vec<_>>(),
        "added": added,
        "removed": removed,
    })
}

fn line_change_counts(before: &str, after: &str) -> (usize, usize) {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let mut head = 0usize;
    while head < old.len() && head < new.len() && old[head] == new[head] {
        head += 1;
    }
    let mut tail = 0usize;
    while tail < old.len() - head
        && tail < new.len() - head
        && old[old.len() - 1 - tail] == new[new.len() - 1 - tail]
    {
        tail += 1;
    }
    let old_mid = &old[head..old.len() - tail];
    let new_mid = &new[head..new.len() - tail];
    if old_mid.is_empty() {
        return (new_mid.len(), 0);
    }
    if new_mid.is_empty() {
        return (0, old_mid.len());
    }
    if old_mid.len().saturating_mul(new_mid.len()) > 16_000_000 {
        // Large files with a small multi-hunk delta: Myers O(D^2) avoids the
        // quadratic DP table while still counting the real line delta.
        let max = old_mid.len() + new_mid.len();
        let limit = max.min(4096);
        let offset = max as isize + 1;
        let mut frontier = vec![0isize; 2 * max + 3];
        let mut distance = None;
        'search: for d in 0..=limit {
            let d = d as isize;
            let mut k = -d;
            while k <= d {
                let x = if k == -d
                    || (k != d
                        && frontier[(k - 1 + offset) as usize]
                            < frontier[(k + 1 + offset) as usize])
                {
                    frontier[(k + 1 + offset) as usize]
                } else {
                    frontier[(k - 1 + offset) as usize] + 1
                };
                let mut x = x;
                let mut y = x - k;
                while x < old_mid.len() as isize
                    && y < new_mid.len() as isize
                    && old_mid[x as usize] == new_mid[y as usize]
                {
                    x += 1;
                    y += 1;
                }
                frontier[(k + offset) as usize] = x;
                if x >= old_mid.len() as isize && y >= new_mid.len() as isize {
                    distance = Some(d);
                    break 'search;
                }
                k += 2;
            }
        }
        return if let Some(distance) = distance {
            let delta = new_mid.len() as isize - old_mid.len() as isize;
            (
                ((distance + delta) / 2) as usize,
                ((distance - delta) / 2) as usize,
            )
        } else {
            (new_mid.len(), old_mid.len())
        };
    }
    let mut previous = vec![0usize; new_mid.len() + 1];
    let mut current = vec![0usize; new_mid.len() + 1];
    for a in old_mid {
        for (index, b) in new_mid.iter().enumerate() {
            current[index + 1] = if a == b {
                previous[index] + 1
            } else {
                current[index].max(previous[index + 1])
            };
        }
        std::mem::swap(&mut previous, &mut current);
        current.fill(0);
    }
    let common = previous[new_mid.len()];
    (new_mid.len() - common, old_mid.len() - common)
}

/// Restore command for a diff/worktree backup; fresh mtimes avoid stale
/// Cargo artifacts after restored sources land.
pub fn diff_restore_command(backup: &Path, root: &Path) -> String {
    format!(
        "cp -a --no-preserve=timestamps {}/. {}/",
        backup.display(),
        root.display()
    )
}

fn restore_command(receipt: &Value) -> Option<String> {
    let root = receipt.get("root").and_then(Value::as_str)?;
    let backup = receipt.get("backup").and_then(Value::as_str)?;
    if backup.is_empty() {
        return None;
    }
    if receipt.get("semantics").and_then(Value::as_str) == Some("diff/v1") {
        Some(diff_restore_command(Path::new(backup), Path::new(root)))
    } else {
        Some(format!("rheo undo --root {root}"))
    }
}

fn witness_elapsed_ms(value: &Value) -> Option<u64> {
    ["worktree_witness", "witness"]
        .iter()
        .filter_map(|key| value.get(*key))
        .filter(|witness| !witness.is_null())
        .find_map(|witness| witness.get("elapsed_ms").and_then(Value::as_u64))
}

fn format_elapsed(ms: u64) -> String {
    if ms >= 60_000 {
        return format!("{}s", ms / 1000);
    }
    let seconds = ms as f64 / 1000.0;
    if seconds >= 1.0 && (seconds * 10.0).round() % 10.0 == 0.0 {
        format!("{}s", seconds.round() as u64)
    } else {
        format!("{seconds:.1}s")
    }
}

fn attach_suite_time(mut oracle: Value, value: &Value) -> Value {
    let Some(ms) = witness_elapsed_ms(value) else {
        return oracle;
    };
    if let Some(object) = oracle.as_object_mut() {
        object.insert("time_ms".to_string(), json!(ms));
        object.insert("time".to_string(), json!(format_elapsed(ms)));
        if ms > 60_000 {
            object.insert("slow_suite".to_string(), json!(true));
        }
    }
    oracle
}

fn oracle_from(receipt: &Value) -> Value {
    if receipt.get("semantics").and_then(Value::as_str) == Some("diff/v1") {
        return attach_suite_time(
            json!({
                "kind": "diff",
                "test": receipt.get("test"),
                "tests": receipt.get("tests"),
                "test_source": receipt.get("test_source"),
                "red": receipt.get("red"),
                "outcome": receipt.get("worktree_witness").and_then(|w| w.get("outcome")),
                "red_before": receipt.get("worktree_witness").and_then(|w| w.get("red_before")),
                "red_compile": receipt.get("worktree_witness").and_then(|w| w.get("red_compile")),
                "coverage": receipt.get("coverage"),
                "content_witness": receipt.get("content_witness"),
                "partial": receipt.get("partial"),
                "unchecked": receipt.get("unchecked"),
                "production_unchanged": receipt.get("production_unchanged"),
                "suite_cancelled": receipt.get("suite_cancelled"),
            }),
            receipt,
        );
    }
    if let Some(witness) = receipt
        .get("worktree_witness")
        .filter(|witness| !witness.is_null())
    {
        let red_stderr = receipt
            .get("red_stderr")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        return attach_suite_time(
            json!({
                "kind": "code",
                "test": receipt.get("test"),
                "test_source": receipt.get("test_source"),
                "resolution": receipt.get("oracle"),
                "tree": receipt.get("tree"),
                "red": receipt.get("red"),
                "red_before": witness.get("red_before"),
                "red_compile": witness.get("red_compile"),
                "outcome": witness.get("outcome"),
                "after_failures": witness.get("after_failures"),
                "suite_cancelled": receipt.get("suite_cancelled"),
                "red_stderr": red_stderr,
                "coverage": receipt.get("coverage"),
                "content_witness": receipt.get("content_witness"),
                "new_surface": receipt.get("red_new_surface"),
            }),
            receipt,
        );
    }
    attach_suite_time(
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
        }),
        receipt,
    )
}

fn warning_rows(value: &Value) -> Vec<Value> {
    let mut rows = Vec::new();
    if let Some(ms) = witness_elapsed_ms(value)
        && ms > 60_000
    {
        rows.push(json!({
            "code": "slow_suite",
            "time_ms": ms,
            "time": format_elapsed(ms),
            "message": format!("the suite took {} (warning slow)", format_elapsed(ms)),
            "next": "narrow the suite or test scope if the full run is not needed",
        }));
    }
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
        let skipped = claims.get("skipped").and_then(Value::as_u64).unwrap_or(0);
        let parsed = claims.get("parsed").and_then(Value::as_u64).unwrap_or(0);
        let reasons = claims
            .get("skipped_reasons")
            .and_then(Value::as_object)
            .map(|reasons| {
                reasons
                    .iter()
                    .filter_map(|(name, count)| {
                        count.as_u64().map(|count| format!("{name} {count}"))
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let message = if reasons.is_empty() {
            format!("{skipped} skipped, {parsed} parsed")
        } else {
            format!("{skipped} skipped ({reasons}), {parsed} parsed")
        };
        rows.push(json!({
            "code": "claims_unparsed",
            "count": skipped,
            "reasons": claims.get("skipped_reasons"),
            "rows": claims.get("skipped_rows"),
            "message": message,
            "next": "rephrase skipped sentences or treat them as unverified prose",
        }));
    }
    if let Some(comparison) = value.get("library_comparison")
        && comparison.get("checked").and_then(Value::as_bool) == Some(true)
        && comparison
            .get("unknown")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0
    {
        let unknown = comparison
            .get("unknown")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        rows.push(json!({
            "code": "library_unknown",
            "count": unknown,
            "message": format!("{unknown} claim(s) had no attested library match"),
            "next": "verify unmatched claims manually or add library context",
        }));
    }
    let red_before = value
        .get("worktree_witness")
        .and_then(|witness| witness.get("red_before"))
        .and_then(Value::as_str)
        .or_else(|| {
            value
                .get("witness")
                .and_then(|witness| witness.get("red_before"))
                .and_then(Value::as_str)
        });
    if red_before == Some("not-failed") {
        rows.push(json!({
            "code": "weak_oracle",
            "message": "the suite is green, but it also passed with the production reverted; no covering test witnesses this change",
            "next": "add a covering test when this logic becomes critical; the write is recorded with a labelled weak oracle",
        }));
    }
    let red_compile = value.get("red_new_surface").and_then(Value::as_bool) == Some(true)
        || value
            .get("worktree_witness")
            .and_then(|witness| witness.get("red_compile"))
            .and_then(Value::as_bool)
            == Some(true);
    if red_compile {
        rows.push(json!({
            "code": "red_compile",
            "message": "red-before was compile-only on a new symbol; the suite proves compilation and current tests, but the test could not run against the reverted production",
            "next": "verify the test asserts the new symbol's behavior (an assert-red cannot run before the symbol exists)",
        }));
    }
    let library_unknown_emitted = value
        .get("library_comparison")
        .and_then(|comparison| comparison.get("checked"))
        .and_then(Value::as_bool)
        == Some(true)
        && value
            .get("library_comparison")
            .and_then(|comparison| comparison.get("unknown"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0;
    if let Some(checks) = value.get("checks").and_then(Value::as_array) {
        for check in checks {
            let name = check.get("name").and_then(Value::as_str).unwrap_or("check");
            if check.get("tier").and_then(Value::as_str) == Some("self-attested") {
                rows.push(json!({
                    "code": "self_attested_doc",
                    "check": name,
                    "message": check
                        .get("summary")
                        .and_then(Value::as_str)
                        .unwrap_or("the doc and the body arrived together; the contract is self-attested, not prior attestation"),
                    "next": "add an independent behavioral test that fails without the change before treating the doc as attested",
                }));
                continue;
            }
            let status = check.get("status").and_then(Value::as_str).unwrap_or("");
            if matches!(status, "unknown" | "finding" | "refused" | "violated") {
                if name == "goal" {
                    continue;
                }
                let detail = check
                    .get("detail")
                    .or_else(|| check.get("summary"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if name == "library_comparison"
                    && (library_unknown_emitted
                        || detail.starts_with("0 candidate claims")
                        || detail.starts_with("0 changed candidate claims")
                        || detail.contains("not checked (no library books)"))
                {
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
    let mut reviewed = 0usize;
    let mut seen_review = std::collections::BTreeSet::new();
    let proved: std::collections::BTreeSet<&str> = value
        .get("checks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|check| {
            matches!(
                check.get("status").and_then(Value::as_str),
                Some("proved" | "documented")
            )
        })
        .filter_map(|check| check.get("name").and_then(Value::as_str))
        .collect();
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
                if proved.contains(name) {
                    continue;
                }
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
                    "tool": "review",
                    "arguments": {"path": file, "mode": "report", "root": root},
                }));
                reviewed += 1;
            }
        }
    }
    if let Some(plan) = value.get("plan_receipt").and_then(Value::as_str) {
        actions.push(json!({
            "action": "verify",
            "tool": "gate",
            "arguments": {"receipt": plan, "root": root},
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
    let refused = value.get("status").and_then(Value::as_str) == Some("refused");
    if preview && !refused {
        actions.push(json!({
            "action": "apply",
            "note": "re-run the same change with write: true after reviewing the preview",
        }));
    }
    actions
}

fn test_label(test: Option<&str>, default: &str) -> String {
    let text = test.unwrap_or(default).trim();
    let first = text.lines().next().unwrap_or(text).trim();
    let head = first.split(" || ").next().unwrap_or(first).trim();
    let mut out: String = head.chars().take(120).collect();
    if head.chars().count() > 120 {
        out.push('…');
    }
    if text.lines().count() > 1 || first.contains(" || ") {
        out.push_str(" (with fallback)");
    }
    out
}

fn accepted_from(value: &Value, preview: bool) -> Value {
    let refused = value.get("status").and_then(Value::as_str) == Some("refused");
    let semantics = value.get("semantics").and_then(Value::as_str);
    let test = value.get("test").and_then(Value::as_str);
    let test_source = value.get("test_source").and_then(Value::as_str);
    let red = value.get("red").and_then(Value::as_str);
    let content_witness = value
        .get("content_witness")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let witness = value
        .get("worktree_witness")
        .filter(|witness| !witness.is_null())
        .or_else(|| value.get("witness").filter(|witness| !witness.is_null()));
    let outcome = witness
        .and_then(|witness| witness.get("outcome"))
        .and_then(Value::as_str);
    let red_before = witness
        .and_then(|witness| witness.get("red_before"))
        .and_then(Value::as_str)
        .or(red);
    let red_compile = witness
        .and_then(|witness| witness.get("red_compile"))
        .and_then(Value::as_bool)
        .unwrap_or_else(|| {
            value
                .get("red_compile")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        });
    let suite_cancelled = value
        .get("suite_cancelled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let status = if preview {
        if refused { "refused" } else { "preview" }
    } else if refused {
        "refused"
    } else {
        "accepted"
    };
    let reason = if preview {
        if refused {
            "not applied: the preview was refused; see warnings and next".to_string()
        } else {
            format!(
                "not applied yet: preview only; planned oracle `{}` with red-before `{}`; review impact and tips, then re-run with write:true",
                test_label(test, "derived suite"),
                red.unwrap_or("planned")
            )
        }
    } else if refused {
        "not applied: the write was refused; see warnings and next".to_string()
    } else if semantics == Some("diff/v1") {
        if content_witness || red == Some("none (content witness)") {
            format!(
                "patch accepted: content witness; suite `{}` passed (top-level/doc change; no red-before required)",
                test_label(test, "provided suite")
            )
        } else {
            format!(
                "patch accepted: test `{}` outcome {}",
                test_label(test, "provided suite"),
                outcome.unwrap_or(if red == Some("confirmed") {
                    "red-before confirmed"
                } else {
                    "witness recorded"
                })
            )
        }
    } else if let Some(outcome) = outcome {
        if outcome == "passed" && (content_witness || red == Some("none (content witness)")) {
            format!(
                "accepted: content witness; suite `{}` passed (top-level/doc change; no red-before required)",
                test_label(test, "derived suite")
            )
        } else if outcome == "passed" && red_compile {
            "accepted with a compile-only red-before on a new symbol; the suite proves compilation and current tests, but the test could not run against the reverted production"
                .to_string()
        } else if outcome == "passed" && red_before == Some("confirmed") {
            format!(
                "accepted: covering test `{}` failed before the change and passed after; red-before confirmed",
                test_label(test, "derived suite")
            )
        } else if outcome == "passed" && red_before == Some("not-failed") {
            format!(
                "accepted: suite `{}` passed, but the reverted production also passed (weak oracle; no covering test)",
                test_label(test, "derived suite")
            )
        } else {
            format!(
                "accepted: witness outcome `{outcome}` for `{}` with red-before `{}`",
                test_label(test, "derived suite"),
                red_before.unwrap_or("not recorded")
            )
        }
    } else if let Some(goal) = value.get("goal_check") {
        format!(
            "accepted: content gate passed; goal check `{}`",
            goal.get("status")
                .and_then(Value::as_str)
                .unwrap_or("checked")
        )
    } else if value.get("shape").is_some() {
        "accepted: structured write re-parsed and the shape check passed".to_string()
    } else if value.get("claims").is_some() {
        "accepted: prose re-read and the claim ledger oracle passed".to_string()
    } else {
        "accepted: write landed with receipt and oracle evidence".to_string()
    };
    json!({
        "status": status,
        "reason": reason,
        "oracle": {
            "kind": if semantics == Some("diff/v1") { "diff" } else if witness.is_some() { "code" } else { value.get("kind").and_then(Value::as_str).unwrap_or("content") },
            "test": test,
            "test_source": test_source,
            "resolution": value.get("oracle"),
            "tree": value.get("tree"),
            "red": red,
            "red_before": red_before,
            "red_compile": red_compile,
            "outcome": outcome,
            "suite_cancelled": suite_cancelled,
        },
        "snapshot_before": value.get("snapshot_before"),
        "snapshot_after": value.get("snapshot_after"),
        "policy_digest": value.get("policy_digest"),
    })
}

fn insert_impact_file(files: &mut std::collections::BTreeSet<String>, file: &str) {
    if file.is_empty() {
        return;
    }
    let suffix = format!("/{file}");
    if files
        .iter()
        .any(|seen| seen == file || seen.ends_with(&suffix))
    {
        return;
    }
    let replacements: Vec<String> = files
        .iter()
        .filter(|seen| file.ends_with(&format!("/{seen}")))
        .cloned()
        .collect();
    for old in replacements {
        files.remove(&old);
    }
    files.insert(file.to_string());
}

fn impact_from(value: &Value, diff: &Value, preview: bool) -> Value {
    let mut files = std::collections::BTreeSet::new();
    if let Some(items) = diff.get("files").and_then(Value::as_array) {
        for file in items.iter().filter_map(Value::as_str) {
            insert_impact_file(&mut files, file);
        }
    }
    if let Some(file) = value.get("file").and_then(Value::as_str) {
        insert_impact_file(&mut files, file);
    }
    if let Some(items) = value.get("files").and_then(Value::as_array) {
        for file in items.iter().filter_map(Value::as_str) {
            insert_impact_file(&mut files, file);
        }
    }
    let mut units = Vec::new();
    let mut symbols = Vec::new();
    if let Some(items) = value.get("changed_units").and_then(Value::as_array) {
        for unit in items.iter().take(24) {
            let file = unit.get("file").and_then(Value::as_str).unwrap_or("");
            let kind = unit.get("kind").and_then(Value::as_str).unwrap_or("unit");
            let name = unit.get("name").and_then(Value::as_str).unwrap_or("");
            if !file.is_empty() {
                insert_impact_file(&mut files, file);
            }
            if kind == "function" && !name.is_empty() {
                symbols.push(json!({"file": file, "name": name}));
            }
            units.push(json!({
                "kind": kind,
                "file": file,
                "name": name,
                "line_start": unit.get("line_start"),
                "line_end": unit.get("line_end"),
                "key": unit.get("key"),
            }));
        }
    }
    let added = diff.get("added").and_then(Value::as_u64).unwrap_or(0);
    let removed = diff.get("removed").and_then(Value::as_u64).unwrap_or(0);
    let files: Vec<String> = files.into_iter().collect();
    let files_text = if files.is_empty() {
        "the target".to_string()
    } else {
        files.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
    };
    let symbols_text = if symbols.is_empty() {
        String::new()
    } else {
        format!(
            "; symbols: {}",
            symbols
                .iter()
                .filter_map(|symbol| symbol.get("name").and_then(Value::as_str))
                .take(6)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    json!({
        "status": if preview { "planned" } else { "applied" },
        "files": files,
        "units": units,
        "symbols": symbols,
        "lines": {"added": added, "removed": removed},
        "summary": format!(
            "{} {} ({} file(s), +{} / -{} line(s){symbols_text})",
            if preview { "would change" } else { "changed" },
            files_text,
            files.len().max(1),
            added,
            removed
        ),
        "test": value.get("test"),
        "test_source": value.get("test_source"),
        "unchecked": value.get("unchecked"),
        "partial": value.get("partial"),
    })
}

fn tips_from(
    accepted: &Value,
    impact: &Value,
    warnings: &[Value],
    next: &[Value],
    preview: bool,
) -> Vec<Value> {
    let mut tips = vec![
        json!({
            "kind": "accepted",
            "text": accepted.get("reason").and_then(Value::as_str).unwrap_or("write recorded"),
        }),
        json!({
            "kind": "impact",
            "text": impact.get("summary").and_then(Value::as_str).unwrap_or("change recorded in the receipt"),
        }),
    ];
    for warning in warnings.iter().take(4) {
        let code = warning
            .get("code")
            .and_then(Value::as_str)
            .unwrap_or("warning");
        let message = warning.get("message").and_then(Value::as_str).unwrap_or("");
        let next = warning.get("next").and_then(Value::as_str).unwrap_or("");
        tips.push(json!({
            "kind": if matches!(
                code,
                "suite_cancelled"
                    | "red_compile"
                    | "self_attested_doc"
                    | "claims_unparsed"
                    | "library_unknown"
            ) {
                "consideration"
            } else {
                "warning"
            },
            "code": code,
            "text": match (message.is_empty(), next.is_empty()) {
                (true, true) => code.to_string(),
                (true, false) => next.to_string(),
                (false, true) => message.to_string(),
                (false, false) => format!("{message}; {next}"),
            },
        }));
    }
    if preview && accepted.get("status").and_then(Value::as_str) == Some("preview") {
        tips.push(json!({
            "kind": "next",
            "action": "apply",
            "text": "after reviewing the preview, call change with write:true (same content) to apply through the gate",
        }));
    }
    for action in next.iter().take(3) {
        let action_name = action
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("next");
        if action_name == "apply" && preview {
            continue;
        }
        let tool = action.get("tool").and_then(Value::as_str).unwrap_or("");
        let text = if let Some(plan) = action.get("command").and_then(Value::as_str) {
            format!("run `{plan}`")
        } else if let Some(note) = action.get("note").and_then(Value::as_str) {
            note.to_string()
        } else if tool.is_empty() {
            action_name.to_string()
        } else {
            format!(
                "call `{tool}` ({action_name}) {}",
                serde_json::to_string(action.get("arguments").unwrap_or(&Value::Null))
                    .unwrap_or_default()
            )
        };
        tips.push(json!({
            "kind": "next",
            "action": action_name,
            "tool": tool,
            "arguments": action.get("arguments"),
            "text": text,
        }));
    }
    tips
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
    let diff = receipt.get("diff_summary").cloned().unwrap_or(Value::Null);
    let accepted = accepted_from(receipt, false);
    let impact = impact_from(receipt, &diff, false);
    let tips = tips_from(&accepted, &impact, &warnings, &next, false);
    json!({
        "receipt": summary,
        "diff_summary": diff,
        "oracle": oracle_from(receipt),
        "accepted": accepted,
        "impact": impact,
        "warnings": warnings,
        "tips": tips,
        "next": next,
    })
}

fn preview_change_impact(preview: &Value) -> Vec<Value> {
    let Some(root) = preview.get("root").and_then(Value::as_str) else {
        return Vec::new();
    };
    let root = Path::new(root);
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    if let Some(units) = preview.get("changed_units").and_then(Value::as_array) {
        for unit in units {
            if out.len() >= 4 {
                break;
            }
            if unit.get("kind").and_then(Value::as_str) != Some("function") {
                continue;
            }
            let Some(file) = unit.get("file").and_then(Value::as_str) else {
                continue;
            };
            let Some(name) = unit.get("name").and_then(Value::as_str) else {
                continue;
            };
            if !seen.insert((file.to_string(), name.to_string())) {
                continue;
            }
            let start = unit.get("line_start").and_then(Value::as_u64).unwrap_or(0) as usize;
            let end = unit.get("line_end").and_then(Value::as_u64).unwrap_or(0) as usize;
            let definition = (start > 0 && end >= start).then_some((start, end));
            out.push(crate::insight::impact_for_symbol(
                root, file, name, definition,
            ));
        }
    } else if let (Some(file), Some(function)) = (
        preview.get("file").and_then(Value::as_str),
        preview.get("function").and_then(Value::as_str),
    ) && seen.insert((file.to_string(), function.to_string()))
    {
        out.push(crate::insight::impact_for_symbol(
            root, file, function, None,
        ));
    }
    out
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
        "resolution": preview.get("oracle"),
        "tree": preview.get("tree"),
        "red": preview.get("red"),
        "content_witness": preview.get("content_witness"),
        "goal_check": preview.get("goal_check"),
        "checks": preview.get("checks"),
        "shape": preview.get("shape"),
    });
    let diff = preview
        .get("diff_summary")
        .filter(|summary| {
            summary.get("added").and_then(Value::as_u64).is_some()
                || summary.get("removed").and_then(Value::as_u64).is_some()
        })
        .cloned()
        .or_else(|| {
            let mut combined = preview
                .get("diff")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if let Some(test_diff) = preview.get("test_diff").and_then(Value::as_str) {
                combined.push_str(test_diff);
            }
            (!combined.is_empty()).then(|| diff_summary(&combined))
        })
        .unwrap_or(Value::Null);
    let accepted = accepted_from(preview, true);
    let impact = impact_from(preview, &diff, true);
    let change_impact = preview_change_impact(preview);
    let tips = tips_from(&accepted, &impact, &warnings, &next, true);
    json!({
        "oracle": oracle,
        "diff_summary": diff,
        "accepted": accepted,
        "impact": impact,
        "change_impact": change_impact,
        "warnings": warnings,
        "tips": tips,
        "next": next,
    })
}

/// Append the compact canonical report block and actionable tips to human
/// text. Shared by MCP text, CLI human output, and the OpenAI service.
pub fn append_uniform_report(content: String, report: &Value) -> String {
    let content = append_report_text(content, report);
    append_write_tips(content, report)
}

/// Resolve the canonical report from a JSON tool/CLI value: an embedded
/// `report`, a receipt path, or a preview envelope.
pub fn report_from_value(value: &Value) -> Value {
    if let Some(report) = value.get("report").filter(|report| report.is_object()) {
        return report.clone();
    }
    if let Some(path) = value.get("receipt").and_then(Value::as_str)
        && let Ok(text) = std::fs::read_to_string(path)
        && let Ok(receipt) = serde_json::from_str::<Value>(&text)
    {
        return from_receipt(&receipt);
    }
    from_preview(value)
}

/// Append the uniform report/tips blocks for a JSON value.
pub fn append_uniform_value_report(content: String, value: &Value) -> String {
    let report = report_from_value(value);
    append_uniform_report(content, &report)
}

/// A human header plus the uniform report/tips blocks for a write JSON value.
pub fn render_value_text(value: &Value) -> String {
    let mut header = String::new();
    if let Some(status) = value.get("status").and_then(Value::as_str) {
        header.push_str(&format!("status: {status}\n"));
    }
    if let Some(file) = value.get("file").and_then(Value::as_str) {
        header.push_str(&format!("file: {file}\n"));
    }
    if let Some(intent) = value.get("intent").and_then(Value::as_str) {
        header.push_str(&format!("intent: {intent}\n"));
    }
    if let Some(goal) = value
        .get("goal")
        .and_then(Value::as_str)
        .filter(|goal| !goal.is_empty())
    {
        header.push_str(&format!("goal: {goal}\n"));
    }
    if let Some(reason) = value
        .get("reason")
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
    {
        header.push_str(&format!("reason: {reason}\n"));
    }
    if let Some(claims) = value.get("claims") {
        let parsed = claims.get("parsed").and_then(Value::as_u64).unwrap_or(0);
        let skipped = claims.get("skipped").and_then(Value::as_u64).unwrap_or(0);
        header.push_str(&format!("claims: {parsed} parsed, {skipped} skipped\n"));
    }
    if let Some(diff) = value
        .get("diff")
        .and_then(Value::as_str)
        .filter(|diff| !diff.is_empty())
    {
        header.push_str(diff);
        if !diff.ends_with('\n') {
            header.push('\n');
        }
    }
    let text = append_uniform_value_report(header, value);
    text.trim_end().to_string()
}

fn append_write_tips(content: String, report: &Value) -> String {
    let Some(tips) = report.get("tips").and_then(Value::as_array) else {
        return content;
    };
    if tips.is_empty() {
        return content;
    }
    let mut out = content;
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    out.push_str("\n--- rheo write tips ---\n");
    for tip in tips {
        let kind = tip.get("kind").and_then(Value::as_str).unwrap_or("tip");
        let text = tip.get("text").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!("- [{kind}] {text}\n"));
    }
    out
}

fn append_report_text(content: String, report: &Value) -> String {
    let mut lines = Vec::new();
    if let Some(oracle) = report.get("oracle") {
        let kind = oracle
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("oracle");
        let mut parts = vec![format!("kind={kind}")];
        if oracle.get("planned").and_then(Value::as_bool) == Some(true) {
            parts.push("planned=true".to_string());
        } else {
            for key in ["outcome", "red_before"] {
                if let Some(value) = oracle.get(key).and_then(Value::as_str) {
                    parts.push(format!("{key}={value}"));
                }
            }
            if oracle.get("red_compile").and_then(Value::as_bool) == Some(true) {
                parts.push("red_compile=true".to_string());
            }
            if oracle.get("suite_cancelled").and_then(Value::as_bool) == Some(true) {
                parts.push("suite_cancelled=true".to_string());
            }
        }
        if let Some(test) = oracle.get("test").and_then(Value::as_str) {
            parts.push(format!("test={test}"));
        }
        lines.push(format!("oracle: {}", parts.join(" ")));
        if let Some(resolution) = oracle.get("resolution") {
            if let Some(command) = resolution.get("command").and_then(Value::as_str) {
                lines.push(format!("command: {command}"));
            }
            if let Some(cwd) = resolution.get("cwd").and_then(Value::as_str) {
                lines.push(format!("cwd: {cwd}"));
            }
            if let Some(staging) = resolution.get("staging").and_then(Value::as_str) {
                lines.push(format!("staging: {staging}"));
            }
        }
        if let Some(time) = oracle.get("time").and_then(Value::as_str) {
            let suffix = if oracle.get("slow_suite").and_then(Value::as_bool) == Some(true) {
                " (warning slow)"
            } else {
                ""
            };
            lines.push(format!("time: {time}{suffix}"));
        }
    }
    if let Some(rows) = report.get("change_impact").and_then(Value::as_array) {
        for row in rows.iter().take(3) {
            lines.push(format!(
                "change impact: {} — {}",
                row.get("symbol").and_then(Value::as_str).unwrap_or("?"),
                crate::insight::impact_summary(row)
            ));
        }
    }
    if let Some(diff) = report.get("diff_summary")
        && let Some(added) = diff.get("added").and_then(Value::as_u64)
    {
        let removed = diff.get("removed").and_then(Value::as_u64).unwrap_or(0);
        let files = diff
            .get("files")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let suffix = if files.is_empty() {
            String::new()
        } else {
            format!(" ({files})")
        };
        lines.push(format!("diff: +{added}/-{removed}{suffix}"));
    }
    if let Some(warnings) = report.get("warnings").and_then(Value::as_array)
        && !warnings.is_empty()
    {
        let codes: Vec<&str> = warnings
            .iter()
            .filter_map(|row| row.get("code").and_then(Value::as_str))
            .collect();
        lines.push(format!("warnings: {}", codes.join(", ")));
    }
    if let Some(next) = report.get("next").and_then(Value::as_array) {
        let actions: Vec<&str> = next
            .iter()
            .filter_map(|row| row.get("action").and_then(Value::as_str))
            .collect();
        if !actions.is_empty() {
            lines.push(format!("next: {}", actions.join(", ")));
        }
    }
    if lines.is_empty() {
        return content;
    }
    let mut out = content;
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    out.push_str("\n--- rheo report ---\n");
    for line in lines {
        out.push_str(&line);
        out.push('\n');
    }
    out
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
        let restore = restore_command(&json!({
            "semantics": "diff/v1",
            "root": "/tmp/root",
            "backup": "/tmp/root/.rheo/proposal/abc"
        }))
        .expect("diff restore");
        assert_eq!(
            restore,
            "cp -a --no-preserve=timestamps /tmp/root/.rheo/proposal/abc/. /tmp/root/"
        );
    }

    #[test]
    fn diff_summary_between_counts_the_real_file_change() {
        let before =
            "fn total() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n";
        let after = "fn total() -> i64 {\n    1\n}\n\n/// Returns two.\npub fn two() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    fn t() {}\n\n    #[test]\n    fn two_is_two() {\n        assert_eq!(super::two(), 2);\n    }\n}\n";
        let summary = diff_summary_between(&["src/lib.rs".to_string()], before, after);
        assert_eq!(summary["files"], json!(["src/lib.rs"]));
        assert_eq!(summary["added"], 10, "{summary}");
        assert_eq!(summary["removed"], 0, "{summary}");
    }

    #[test]
    fn diff_summary_changes_counts_multi_hunk_deltas_from_file_texts() {
        let before = (1..=40).map(|n| format!("line {n}\n")).collect::<String>();
        let after = before
            .replace("line 5\n", "line five\n")
            .replace("line 35\n", "line thirty-five\n");
        let summary = diff_summary_changes(&[(
            "tasks.md".to_string(),
            Some(before.as_str()),
            Some(after.as_str()),
        )]);
        assert_eq!(summary["files"], json!(["tasks.md"]));
        assert_eq!(summary["added"], 2, "{summary}");
        assert_eq!(summary["removed"], 2, "{summary}");
        let large_before: String = (1..=4500).map(|n| format!("line {n}\n")).collect();
        let large_after = large_before
            .replace("line 100\n", "line hundred\n")
            .replace("line 4400\n", "line forty-four hundred\n");
        let large = diff_summary_changes(&[(
            "docs/whitepaper.md".to_string(),
            Some(large_before.as_str()),
            Some(large_after.as_str()),
        )]);
        assert_eq!(large["files"], json!(["docs/whitepaper.md"]));
        assert_eq!(large["added"], 2, "{large}");
        assert_eq!(large["removed"], 2, "{large}");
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
        assert_eq!(report["accepted"]["status"], "accepted", "{report}");
        assert!(
            report["accepted"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("covering test `cargo test`")),
            "{report}"
        );
        assert_eq!(report["impact"]["lines"]["added"], 0, "{report}");
        let tips = report["tips"].as_array().expect("tips");
        assert!(tips.iter().any(|tip| tip["kind"] == "accepted"), "{tips:?}");
        assert!(tips.iter().any(|tip| tip["kind"] == "warning"), "{tips:?}");
        let warnings = report["warnings"].as_array().expect("warnings");
        assert!(
            warnings.iter().any(|row| row["code"] == "suite_cancelled"),
            "{warnings:?}"
        );
        assert!(
            warnings.iter().any(|row| row["code"] == "check_unknown"),
            "{warnings:?}"
        );
        let next = report["next"].as_array().expect("next");
        let verify = next
            .iter()
            .find(|row| row["action"] == "verify")
            .unwrap_or_else(|| panic!("missing verify action: {next:?}"));
        assert_eq!(verify["tool"], "gate", "{verify}");
        assert!(verify["arguments"].get("receipt").is_some(), "{verify}");
        assert!(next.iter().any(|row| row["action"] == "undo"), "{next:?}");
        assert!(next.iter().any(|row| row["action"] == "review"), "{next:?}");
    }

    #[test]
    fn compile_only_and_self_attested_writes_carry_structured_considerations() {
        let receipt = json!({
            "semantics": "content/v1",
            "root": "/tmp/root",
            "file": "src/lib.rs",
            "kind": "rust",
            "test": "cargo test",
            "test_source": "derived",
            "red": "compile",
            "red_new_surface": true,
            "worktree_witness": {
                "outcome": "passed",
                "red_before": "confirmed",
                "red_compile": true,
                "after_failures": []
            },
            "checks": [
                {"name": "product", "status": "documented", "tier": "self-attested", "summary": "self-attested: the doc and the body arrived together"}
            ],
            "changed_units": [{"kind": "function", "file": "src/lib.rs", "name": "product"}]
        });
        let report = from_receipt(&receipt);
        assert!(
            report["accepted"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("compile-only")),
            "{report}"
        );
        let warnings = report["warnings"].as_array().expect("warnings");
        assert!(
            warnings.iter().any(|row| row["code"] == "red_compile"),
            "{warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|row| row["code"] == "self_attested_doc"),
            "{warnings:?}"
        );
        let tips = report["tips"].as_array().expect("tips");
        assert!(
            tips.iter()
                .any(|tip| tip["code"] == "red_compile" && tip["kind"] == "consideration"),
            "{tips:?}"
        );
        assert!(
            tips.iter()
                .any(|tip| tip["code"] == "self_attested_doc" && tip["kind"] == "consideration"),
            "{tips:?}"
        );
    }

    #[test]
    fn preview_tip_does_not_promise_unreturned_hashes() {
        let preview = json!({
            "status": "preview",
            "file": "src/lib.rs",
            "test": "cargo test",
            "diff": "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-old\n+new\n",
            "changed_units": []
        });
        let report = from_preview(&preview);
        let tips = report["tips"].as_array().expect("tips");
        assert!(
            !tips.iter().any(|tip| tip["text"]
                .as_str()
                .is_some_and(|text| text.contains("expect_hashes"))),
            "{tips:?}"
        );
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
        assert_eq!(report["accepted"]["status"], "preview", "{report}");
        assert!(
            report["impact"]["summary"]
                .as_str()
                .is_some_and(|summary| summary.contains("doc.md")),
            "{report}"
        );
        assert!(
            report["tips"]
                .as_array()
                .is_some_and(|tips| tips.iter().any(|tip| tip["kind"] == "impact")),
            "{report}"
        );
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
        let reviews: Vec<_> = next
            .iter()
            .filter(|row| row["action"] == "review")
            .collect();
        assert_eq!(
            reviews.len(),
            1,
            "doc review must be deduplicated: {next:?}"
        );
        assert_eq!(reviews[0]["arguments"]["root"], "/tmp/proj");
        assert_eq!(
            report["warnings"][0]["message"], "mismatch on total",
            "{report}"
        );
        assert_eq!(report["accepted"]["status"], "refused", "{report}");
        assert!(
            !report["tips"]
                .as_array()
                .expect("tips")
                .iter()
                .any(|tip| tip["kind"] == "next" && tip["action"] == "apply"),
            "{report}"
        );
    }

    #[test]
    fn render_value_text_keeps_preview_claims_and_full_diff() {
        let preview = json!({
            "status": "preview",
            "file": "doc.md",
            "intent": "fix wording",
            "claims": {"parsed": 2, "skipped": 1},
            "diff": "--- a/doc.md\n+++ b/doc.md\n@@ -1 +1 @@\n-old\n+new\n",
            "checks": [],
            "changed_units": [{"kind": "section", "file": "doc.md", "name": "notes"}]
        });
        let text = render_value_text(&preview);
        assert!(text.contains("status: preview"), "{text}");
        assert!(text.contains("intent: fix wording"), "{text}");
        assert!(text.contains("claims: 2 parsed, 1 skipped"), "{text}");
        assert!(text.contains("--- a/doc.md"), "{text}");
        assert!(text.contains("+new"), "{text}");
        assert!(text.contains("--- rheo report ---"), "{text}");
    }

    #[test]
    fn impact_keeps_one_file_when_root_and_git_relative_paths_differ() {
        let preview = json!({
            "status": "preview",
            "root": "/tmp/proj",
            "file": "math_ops.py",
            "changed_units": [{"kind": "function", "file": "math_ops.py", "name": "product"}],
            "diff_summary": {"files": ["py-app/math_ops.py"], "added": 6, "removed": 0},
            "checks": []
        });
        let report = from_preview(&preview);
        assert_eq!(report["impact"]["files"], json!(["py-app/math_ops.py"]));
        assert!(
            report["impact"]["summary"]
                .as_str()
                .is_some_and(|summary| summary.contains("(1 file(s), +6 / -0 line(s)")),
            "{report}"
        );
    }

    #[test]
    fn prose_preview_tips_explain_skips_and_skip_empty_library_checks() {
        let preview = json!({
            "status": "preview",
            "root": "/tmp/proj",
            "file": "doc.md",
            "claims": {
                "parsed": 0,
                "skipped": 2,
                "skipped_reasons": {"heading": 1, "noun phrase": 1}
            },
            "checks": [{
                "name": "library_comparison",
                "status": "unknown",
                "detail": "0 candidate claims, 0 compared, 0 conflicts, 0 unknown"
            }],
            "changed_units": [{"kind": "section", "file": "doc.md", "name": "notes"}]
        });
        let report = from_preview(&preview);
        let warnings = report["warnings"].as_array().expect("warnings");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0]["message"].as_str().is_some_and(
                |message| message.contains("2 skipped") && message.contains("heading 1")
            ),
            "{warnings:?}"
        );
        let next = report["next"].as_array().expect("next");
        let review = next
            .iter()
            .find(|row| row["action"] == "review")
            .unwrap_or_else(|| panic!("missing review action: {next:?}"));
        assert_eq!(review["tool"], "review", "{review}");
        assert_eq!(review["arguments"]["mode"], "report", "{review}");
    }

    #[test]
    fn preview_tip_summarizes_long_shell_oracles() {
        let preview = json!({
            "status": "preview",
            "file": "math_ops.py",
            "test": "python3 -B -m unittest discover -s py-app -p 'test*.py' || { status=$?; if [ \"$status\" -eq 5 ]; then python3 -B -c 'long fallback'; else exit \"$status\"; fi; }",
            "red": "planned",
            "changed_units": [{"kind": "function", "file": "math_ops.py", "name": "product"}],
            "checks": []
        });
        let report = from_preview(&preview);
        let accepted = report["accepted"]["reason"]
            .as_str()
            .expect("accepted reason");
        assert!(
            accepted.contains("unittest discover -s py-app"),
            "{accepted}"
        );
        assert!(accepted.contains("(with fallback)"), "{accepted}");
        assert!(!accepted.contains("long fallback"), "{accepted}");
        assert!(accepted.len() < 260, "{accepted}");
    }

    #[test]
    fn suite_time_is_reported_and_slow_runs_warn() {
        let slow = json!({
            "semantics": "content/v1",
            "root": "/tmp/root",
            "file": "src/lib.rs",
            "kind": "rust",
            "test": "cargo test",
            "test_source": "derived",
            "red": "assert",
            "worktree_witness": {
                "outcome": "passed",
                "red_before": "confirmed",
                "red_compile": false,
                "after_failures": [],
                "elapsed_ms": 62_000
            }
        });
        let report = from_receipt(&slow);
        assert_eq!(report["oracle"]["time_ms"], 62_000, "{report}");
        assert_eq!(report["oracle"]["time"], "62s", "{report}");
        assert_eq!(report["oracle"]["slow_suite"], true, "{report}");
        let text = append_report_text(String::new(), &report);
        assert!(text.contains("time: 62s (warning slow)"), "{text}");
        let warnings = report["warnings"].as_array().expect("warnings");
        assert!(
            warnings.iter().any(|row| row["code"] == "slow_suite"),
            "{warnings:?}"
        );
        let fast = json!({
            "semantics": "content/v1",
            "root": "/tmp/root",
            "file": "src/lib.rs",
            "kind": "rust",
            "test": "cargo test",
            "test_source": "derived",
            "red": "assert",
            "worktree_witness": {
                "outcome": "passed",
                "red_before": "confirmed",
                "red_compile": false,
                "after_failures": [],
                "elapsed_ms": 1_500
            }
        });
        let report = from_receipt(&fast);
        assert_eq!(report["oracle"]["time"], "1.5s", "{report}");
        assert!(report["oracle"].get("slow_suite").is_none(), "{report}");
        let text = append_report_text(String::new(), &report);
        assert!(text.contains("time: 1.5s"), "{text}");
        assert!(!text.contains("warning slow"), "{text}");
    }
}
