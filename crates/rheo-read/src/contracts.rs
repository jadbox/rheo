//! S4.1: the pairwise doc/body contract check over a source tree.
//!
//! The contract law lives in rheo_reason::contract; this module locates a
//! function's doc block and body and projects a violation into the one
//! two-span receipt. It is a locator, not a second checker.

use crate::ops::IllogicalityReceipt;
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

/// The violating pairs and the refused checks under dir.
pub fn report(dir: &Path) -> (Vec<ContractFinding>, Vec<ContractRefusal>) {
    let mut findings = Vec::new();
    let mut refusals = Vec::new();
    for file in rust_files(dir) {
        scan(&file, &mut findings, &mut refusals);
    }
    findings.sort_by(|a, b| (&a.doc, &a.body).cmp(&(&b.doc, &b.body)));
    findings.dedup_by(|a, b| a.doc == b.doc && a.body == b.body);
    (findings, refusals)
}

/// Only the two-span violations: a refused check is not a finding.
pub fn findings(dir: &Path) -> Vec<ContractFinding> {
    report(dir).0
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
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

fn scan(path: &Path, out: &mut Vec<ContractFinding>, refusals: &mut Vec<ContractRefusal>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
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
        let mut cursor = index;
        while cursor > 0 {
            let above = lines[cursor - 1].trim_start();
            if let Some(doc) = above.strip_prefix("///") {
                doc_lines.push(doc.trim());
                doc_line = cursor - 1;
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
        // Only a doc that states a contract-shaped obligation is checked. A
        // plain return description is not a refusal; it is out of scope.
        let lower = doc.to_lowercase();
        if !(doc.contains(">=")
            || doc.contains("<=")
            || lower.contains("# panics")
            || lower.contains("# safety")
            || lower.contains("# errors")
            || lower.contains("panics if"))
        {
            continue;
        }
        let doc_span = format!("{}:{}", path.display(), doc_line + 1);
        let verdict = rheo_reason::contract::check_in_file(&doc, &text, name, &doc_span);
        let body = format!("{}:{}", path.display(), index + 1);
        let law = match &verdict {
            rheo_reason::contract::Verdict::Violated { law, .. } => (*law).to_string(),
            rheo_reason::contract::Verdict::Refused(reason) => {
                refusals.push(ContractRefusal {
                    doc: doc_span,
                    body,
                    reason: reason.clone(),
                });
                continue;
            }
            rheo_reason::contract::Verdict::Satisfied => continue,
        };
        let Some(receipt) = IllogicalityReceipt::from_contract(&verdict, Some(&doc)) else {
            continue;
        };
        out.push(ContractFinding {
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

    fn write(dir: &Path, source: &str) {
        std::fs::create_dir_all(dir.join("src")).expect("src");
        std::fs::write(dir.join("src/lib.rs"), source).expect("lib");
    }

    #[test]
    fn a_doc_body_threshold_mismatch_is_a_two_span_finding() {
        let dir = std::env::temp_dir().join("rheo-contracts-fixture");
        let _ = std::fs::remove_dir_all(&dir);
        write(
            &dir,
            "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.75\n}\n",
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
        let dir = std::env::temp_dir().join("rheo-contracts-satisfied");
        let _ = std::fs::remove_dir_all(&dir);
        write(
            &dir,
            "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n",
        );
        assert!(findings(&dir).is_empty());
    }
}
