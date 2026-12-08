//! S4.1: the pairwise doc/body contract check over a source tree.
//!
//! The contract law lives in rheo_reason::contract; this module locates a
//! function's doc block and body and projects a violation into the one
//! two-span receipt. It is a locator, not a second checker.

use crate::ops::IllogicalityReceipt;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One pairwise finding: the doc citation, the body citation, and the law.
#[derive(Clone, Debug)]
pub struct ContractFinding {
    pub doc: String,
    pub body: String,
    pub law: String,
    pub receipt: IllogicalityReceipt,
}

/// A refused check: a doc block with no checkable contract section. It is a
/// named refusal, not a two-span finding.
#[derive(Clone, Debug)]
pub struct ContractRefusal {
    pub doc: String,
    pub body: String,
    pub reason: String,
}

/// A satisfied pair: the doc states a checkable contract and the body meets
/// it. This is the positive cross-projection receipt; both sides are cited.
#[derive(Clone, Debug)]
pub struct ContractProof {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub law: String,
}

/// A located doc the checker disengaged: outside its fragment, assessed
/// rather than silent. Every located doc is either engaged (proof,
/// finding, or refusal) or disengaged with a named cause.
#[derive(Clone, Debug)]
pub struct ContractDisengagement {
    pub doc: String,
    pub cause: &'static str,
}

/// The contract outcomes under a directory: violations, refusals, proven
/// pairs, and disengagements. A proof is not a finding; it is the positive
/// side of the same checker.
#[derive(Clone, Debug, Default)]
pub struct ContractReport {
    pub findings: Vec<ContractFinding>,
    pub refusals: Vec<ContractRefusal>,
    pub proofs: Vec<ContractProof>,
    pub disengaged: Vec<ContractDisengagement>,
    pub disengaged_causes: BTreeMap<&'static str, usize>,
}

/// The violating pairs, refused checks, and proven pairs under dir.
pub fn report(dir: &Path) -> ContractReport {
    let mut report = ContractReport::default();
    for file in rust_files(dir) {
        scan(&file, &mut report);
    }
    report
        .findings
        .sort_by(|a, b| (&a.doc, &a.body).cmp(&(&b.doc, &b.body)));
    report
        .findings
        .dedup_by(|a, b| a.doc == b.doc && a.body == b.body);
    report
        .proofs
        .sort_by(|a, b| (&a.doc, &a.body).cmp(&(&b.doc, &b.body)));
    report
        .proofs
        .dedup_by(|a, b| a.doc == b.doc && a.body == b.body);
    report
}

/// Only the two-span violations: a refused check is not a finding.
pub fn findings(dir: &Path) -> Vec<ContractFinding> {
    report(dir).findings
}

/// Only the positive two-span pairs: the doc states the contract and the body
/// meets it.
pub fn proofs(dir: &Path) -> Vec<ContractProof> {
    report(dir).proofs
}

/// Why a doc disengages, or `None` when it engages: a judgeable boolean
/// predicate or a Panics/Safety/Errors section engages; a boolean cue over
/// a prose condition, a non-boolean conditional return, and a plain return
/// description each disengage under their own cause.
fn engagement_cause(doc: &str) -> Option<&'static str> {
    let lower = doc.to_lowercase();
    if lower.contains("# panics")
        || lower.contains("# safety")
        || lower.contains("# errors")
        || lower.contains("panics if")
        || lower.contains("panics when")
        || rheo_reason::contract::has_judgeable_return_predicate(doc)
    {
        return None;
    }
    if rheo_reason::contract::states_return_predicate(doc) {
        return Some("prose_condition");
    }
    if return_guard_shape(&lower) {
        return Some("nonboolean_return");
    }
    Some("plain_description")
}

/// A conditional-return doc shape: `Returns `X` when/if <condition>`. The
/// return-guard law judges these; a plain return description does not match.
fn return_guard_shape(lower: &str) -> bool {
    lower.contains("returns") && (lower.contains(" when ") || lower.contains(" if "))
}

/// The law a satisfied doc states: a numeric guard, panics, safety, or errors.
fn contract_law(doc: &str) -> &'static str {
    let lower = doc.to_lowercase();
    if doc.contains(">=") || doc.contains("<=") || return_guard_shape(&lower) {
        "guard"
    } else if lower.contains("# panics") || lower.contains("panics if") {
        "panics"
    } else if lower.contains("# safety") {
        "safety"
    } else {
        "errors"
    }
}

/// Every `.rs` file under dir, vendored/generated directories skipped.
pub fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(rheo_reason::adapter::skipped_dir)
            {
                continue;
            }
            out.extend(rust_files(&path));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out
}

/// One located public function and its doc block: the locator's output,
/// shared by the contract scan and the doc-drift prose path.
#[derive(Clone, Debug)]
pub struct LocatedFunction {
    pub path: PathBuf,
    pub name: String,
    /// The doc block text, lines joined without the `///` markers.
    pub doc: String,
    pub doc_cite: String,
    pub fn_cite: String,
    /// 0-based first and last line indices of the doc block in the file.
    pub doc_start_line: usize,
    pub doc_end_line: usize,
}

/// Every public function with a doc block under dir, in file order.
pub fn locate(dir: &Path) -> Vec<LocatedFunction> {
    let mut out = Vec::new();
    for file in rust_files(dir) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            out.extend(located_in(&file, &text));
        }
    }
    out
}

pub fn located_in(path: &Path, text: &str) -> Vec<LocatedFunction> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some(at) = trimmed.find("fn ") else {
            continue;
        };
        let rest = &trimmed[at + 3..];
        let Some(paren) = rest.find('(') else {
            continue;
        };
        let name = rest[..paren].trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            // A contract is a public API doc; a private helper's prose is not
            // a checkable obligation.
            || !trimmed.starts_with("pub ")
        {
            continue;
        }
        let mut doc_lines = Vec::new();
        let mut doc_line = index;
        let mut doc_end_line = index;
        let mut cursor = index;
        while cursor > 0 {
            let above = lines[cursor - 1].trim_start();
            if let Some(doc) = above.strip_prefix("///") {
                if doc_lines.is_empty() {
                    // The walk meets the block's last line first.
                    doc_end_line = cursor - 1;
                }
                doc_lines.push(doc.trim());
                doc_line = cursor - 1;
                cursor -= 1;
            } else if above.starts_with("#[") && above.ends_with(']') {
                // An attribute (`#[inline]`, `#[must_use]`) sits between the
                // doc block and the `fn`; it does not detach the contract.
                cursor -= 1;
            } else {
                break;
            }
        }
        if doc_lines.is_empty() {
            continue;
        }
        doc_lines.reverse();
        let doc = doc_lines.join("\n");
        out.push(LocatedFunction {
            path: path.to_path_buf(),
            name: name.to_string(),
            doc,
            doc_cite: format!("{}:{}", path.display(), doc_line + 1),
            fn_cite: format!("{}:{}", path.display(), index + 1),
            doc_start_line: doc_line,
            doc_end_line,
        });
    }
    out
}

fn scan(path: &Path, report: &mut ContractReport) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for located in located_in(path, &text) {
        let LocatedFunction {
            name,
            doc,
            doc_cite: doc_span,
            fn_cite: body,
            ..
        } = located;
        let name = &name;
        // Only a doc in the checker's fragment is engaged: a boolean
        // return predicate, or a Panics/Safety/Errors section. A plain
        // return description (non-boolean values, bare numeric
        // thresholds) is out of scope here — doc-drift's fragment — not
        // a refusal: engaging shapes the checker cannot judge would
        // publish "no section" refusals for docs that state no section
        // obligation at all.
        if let Some(cause) = engagement_cause(&doc) {
            *report.disengaged_causes.entry(cause).or_default() += 1;
            report.disengaged.push(ContractDisengagement {
                doc: doc_span.clone(),
                cause,
            });
            continue;
        }
        let verdict = rheo_reason::contract::check_in_file(&doc, &text, name, &doc_span);
        let law = match &verdict {
            rheo_reason::contract::Verdict::Violated { law, .. } => (*law).to_string(),
            rheo_reason::contract::Verdict::Refused(reason) => {
                report.refusals.push(ContractRefusal {
                    doc: doc_span,
                    body,
                    reason: reason.clone(),
                });
                continue;
            }
            rheo_reason::contract::Verdict::Satisfied => {
                report.proofs.push(ContractProof {
                    name: name.to_string(),
                    doc: doc_span.clone(),
                    body: body.clone(),
                    law: contract_law(&doc).to_string(),
                });
                continue;
            }
        };
        let Some(receipt) = IllogicalityReceipt::from_contract(&verdict, Some(&doc)) else {
            continue;
        };
        report.findings.push(ContractFinding {
            doc: doc_span,
            body,
            law,
            receipt,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doc_body_threshold_mismatch_is_a_two_span_finding() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-fixture",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.75\n}\n")],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].doc.contains("lib.rs:"), "{findings:?}");
        assert!(findings[0].body.contains("lib.rs:"), "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
        let receipt = &findings[0].receipt;
        assert!(receipt.left.is_some() && receipt.right.is_some());
        assert_eq!(receipt.kind, "contract");
    }

    #[test]
    fn a_satisfied_pair_is_silent() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-satisfied",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n")],
        );
        assert!(findings(&dir).is_empty());
    }

    /// The positive cross-projection: the doc states the contract and the body
    /// meets it. Both sides are cited; this is a proof, not a finding.
    #[test]
    fn a_satisfied_pair_cites_both_sides() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-proof",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n")],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].name, "cleave");
        assert!(proofs[0].doc.contains("lib.rs:"), "{proofs:?}");
        assert!(proofs[0].body.contains("lib.rs:"), "{proofs:?}");
        assert_eq!(proofs[0].law, "guard");
        assert!(findings(&dir).is_empty());
    }

    /// A prose return-guard with no numeric threshold and no section heading
    /// still engages the checker: the conditional-return shape is the gate.
    #[test]
    fn a_prose_return_guard_engages_without_a_threshold() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-retguard",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}hit\u{60}.\npub fn cleave(hit: bool, energy: f64) -> bool {\n    let full = hit || energy >= 1.75;\n    full\n}\n")],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
    }

    #[test]
    fn a_prose_return_guard_can_be_satisfied() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-retguard-ok",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 1.0\n}\n")],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].law, "guard", "{proofs:?}");
        assert!(findings(&dir).is_empty());
    }

    /// The `when` cue is the same return-guard law: a doc that states the
    /// condition with `when` engages exactly as `if` does.
    #[test]
    fn a_when_return_guard_is_judged_both_ways() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-when",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} when \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 1.0\n}\n")],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].law, "guard", "{proofs:?}");

        let dir = rheo_host::test_support::temp_crate(
            "contracts-when-bad",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} when \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 2.0\n}\n")],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
    }

    /// `#[inline]` between the doc block and the `fn` does not detach the
    /// contract; Clifford's `# Panics`/`# Safety` docs sit behind it.
    #[test]
    fn a_doc_attribute_does_not_hide_the_contract() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-attr",
            &[("src/lib.rs", "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\n#[inline]\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n")],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].law, "guard");
        assert_eq!(proofs[0].name, "cleave");
    }

    /// A non-boolean return description is outside the checker's
    /// fragment: it is not engaged, so it is not a refusal either.
    /// Doc-drift judges that shape.
    #[test]
    fn a_non_boolean_return_doc_is_out_of_contract_scope() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-scope",
            &[("src/lib.rs", "/// Returns `None` when `cue_count != 1`.\npub fn find(cue_count: i64) -> Option<i64> {\n    if cue_count == 1 { Some(1) } else { None }\n}\n")],
        );
        let report = report(&dir);
        assert!(report.proofs.is_empty(), "{report:?}");
        assert!(report.findings.is_empty(), "{report:?}");
        assert!(report.refusals.is_empty(), "{report:?}");
    }

    /// A boolean cue over a prose condition (internal state the param
    /// fragment cannot express) is disengaged, not refused: no verdict
    /// at all, like the non-boolean shapes.
    #[test]
    fn a_prose_condition_behind_a_cue_is_out_of_contract_scope() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-prose-scope",
            &[("src/lib.rs", "/// Returns true when the complex changed: a new atom or a new interval.\npub fn insert(changed: bool) -> bool {\n    changed\n}\n")],
        );
        let report = report(&dir);
        assert!(report.proofs.is_empty(), "{report:?}");
        assert!(report.findings.is_empty(), "{report:?}");
        assert!(report.refusals.is_empty(), "{report:?}");
    }

    /// Every disengaged doc is classified, not silent: plain descriptions,
    /// non-boolean conditional returns, and prose conditions behind a cue
    /// each carry their own cause.
    #[test]
    fn disengaged_docs_are_classified_not_silent() {
        for (tag, source, cause) in [
            (
                "contracts-disengaged-plain",
                "/// Returns the changed flag.\npub fn f(changed: bool) -> bool {\n    changed\n}\n",
                "plain_description",
            ),
            (
                "contracts-disengaged-nonboolean",
                "/// Returns `None` when `cue_count != 1`.\npub fn find(cue_count: i64) -> Option<i64> {\n    if cue_count == 1 { Some(1) } else { None }\n}\n",
                "nonboolean_return",
            ),
            (
                "contracts-disengaged-prose",
                "/// Returns true when the complex changed: a new atom or a new interval.\npub fn insert(changed: bool) -> bool {\n    changed\n}\n",
                "prose_condition",
            ),
        ] {
            let dir = rheo_host::test_support::temp_crate(tag, &[("src/lib.rs", source)]);
            let report = report(&dir);
            assert!(report.proofs.is_empty(), "{report:?}");
            assert!(report.findings.is_empty(), "{report:?}");
            assert!(report.refusals.is_empty(), "{report:?}");
            assert_eq!(report.disengaged.len(), 1, "{report:?}");
            assert_eq!(report.disengaged[0].cause, cause, "{report:?}");
            assert_eq!(
                report.disengaged_causes.values().sum::<usize>(),
                1,
                "{report:?}"
            );
        }
    }

    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn disengaged_census_on_crates() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let mut rows: Vec<(&str, usize)> = report
            .disengaged_causes
            .iter()
            .map(|(cause, count)| (*cause, *count))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (cause, count) in &rows {
            eprintln!("DISENGAGED {cause} {count}");
        }
        eprintln!(
            "DISENGAGED total={} proofs={} findings={} refusals={}",
            report.disengaged.len(),
            report.proofs.len(),
            report.findings.len(),
            report.refusals.len()
        );
        assert_eq!(
            report.disengaged_causes.values().sum::<usize>(),
            report.disengaged.len()
        );
    }

    /// A section-shaped doc stays engaged after the alignment: the
    /// checker still answers for it.
    #[test]
    fn a_panics_section_doc_stays_engaged() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-panics-scope",
            &[("src/lib.rs", "/// # Panics\n/// Panics if the value is empty.\npub fn need(value: &str) -> bool {\n    !value.is_empty()\n}\n")],
        );
        let report = report(&dir);
        assert_eq!(
            report.findings.len() + report.refusals.len(),
            1,
            "{report:?}"
        );
        assert!(report.proofs.is_empty(), "{report:?}");
    }
}
