//! A recorded cut certificate: the removed and retained spans, the oracle or
//! suite that authorised the cut, and a digest over the record.
//!
//! Replay verifies the record from the certificate and the post-cut sources.
//! It never re-runs the cut's detector, the language server, or the suite: the
//! removed span must be absent, the retained span must be present, and the
//! digest must still cover the recorded fields. A changed source is `Stale`, a
//! changed record is `Tampered`, and a missing oracle/suite is `Refused`.

use crate::adapter::fnv_str;
use std::path::{Path, PathBuf};

/// One side of a cut: the source, the recorded line and name, and the exact
/// span text. The text is the witness; the line is the citation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutSpan {
    pub source: String,
    pub line: usize,
    pub name: String,
    pub text: String,
}

impl CutSpan {
    pub fn new(
        source: impl Into<String>,
        line: usize,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            source: source.into(),
            line,
            name: name.into(),
            text: text.into(),
        }
    }

    pub fn cite(&self) -> String {
        format!("{}:{} `{}`", self.source, self.line, self.name)
    }
}

/// The recorded cut. `digest` is computed from the fields by `new` and checked
/// by `replay`; a certificate that edits a field without recomputing the
/// digest is `Tampered`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutCertificate {
    pub kind: String,
    pub removed: CutSpan,
    pub retained: CutSpan,
    pub oracle: String,
    pub suite: String,
    pub reduction: String,
    pub digest: u64,
}

/// The replay verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutReplay {
    Verified { receipt: CutReceipt },
    Tampered { reason: String },
    Stale { reason: String },
    Refused { reason: String },
}

/// The two-citation receipt a verified replay returns: both spans, the
/// oracle/suite, the measured reduction, and the digest. The suite is named,
/// not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutReceipt {
    pub kind: String,
    pub removed: String,
    pub retained: String,
    pub oracle: String,
    pub suite: String,
    pub reduction: String,
    pub digest: String,
}

impl CutReplay {
    pub fn verified(&self) -> bool {
        matches!(self, Self::Verified { .. })
    }

    pub fn render(&self) -> String {
        match self {
            Self::Verified { receipt } => format!(
                "cut certificate: verified {}\n  removed: {}\n  retained: {}\n  oracle: {}\n  suite: {} (named, not run)\n  reduction: {}\n  digest: {}\n",
                receipt.kind,
                receipt.removed,
                receipt.retained,
                receipt.oracle,
                receipt.suite,
                receipt.reduction,
                receipt.digest
            ),
            Self::Tampered { reason } => format!("cut certificate: tampered: {reason}\n"),
            Self::Stale { reason } => format!("cut certificate: stale: {reason}\n"),
            Self::Refused { reason } => format!("cut certificate: refused: {reason}\n"),
        }
    }
}

impl CutCertificate {
    pub fn new(
        kind: impl Into<String>,
        removed: CutSpan,
        retained: CutSpan,
        oracle: impl Into<String>,
        suite: impl Into<String>,
        reduction: impl Into<String>,
    ) -> Self {
        let mut certificate = Self {
            kind: kind.into(),
            removed,
            retained,
            oracle: oracle.into(),
            suite: suite.into(),
            reduction: reduction.into(),
            digest: 0,
        };
        certificate.digest = certificate.compute_digest();
        certificate
    }

    /// The digest over every recorded field except the digest itself. The
    /// measured reduction is included: changing the measurement changes the
    /// record.
    pub fn compute_digest(&self) -> u64 {
        fnv_str(&format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.kind,
            self.removed.source,
            self.removed.line,
            self.removed.name,
            self.removed.text,
            self.retained.source,
            self.retained.line,
            self.retained.name,
            self.retained.text,
            self.oracle,
            self.suite,
            self.reduction,
        ))
    }

    /// Replay the record against the post-cut sources under `root`. The
    /// removed span must be absent and the retained span present; the digest
    /// and the named oracle/suite are checked before either source is read.
    pub fn replay(&self, root: &Path) -> CutReplay {
        let expected = self.compute_digest();
        if expected != self.digest {
            return CutReplay::Tampered {
                reason: format!("digest {} != recorded {}", expected, self.digest),
            };
        }
        if self.oracle.trim().is_empty() {
            return CutReplay::Refused {
                reason: "the certificate names no oracle".to_string(),
            };
        }
        if self.suite.trim().is_empty() {
            return CutReplay::Refused {
                reason: "the certificate names no suite".to_string(),
            };
        }
        if self.removed.text.trim().is_empty() || self.retained.text.trim().is_empty() {
            return CutReplay::Refused {
                reason: "the certificate records an empty span".to_string(),
            };
        }
        let removed_source = match self.read_span(root, &self.removed) {
            Ok(text) => text,
            Err(reason) => return CutReplay::Stale { reason },
        };
        if removed_source.contains(self.removed.text.trim()) {
            return CutReplay::Stale {
                reason: format!("{} still contains the removed span", self.removed.source),
            };
        }
        let retained_source = match self.read_span(root, &self.retained) {
            Ok(text) => text,
            Err(reason) => return CutReplay::Stale { reason },
        };
        if !retained_source.contains(self.retained.text.trim()) {
            return CutReplay::Stale {
                reason: format!(
                    "{} no longer contains the retained span",
                    self.retained.source
                ),
            };
        }
        CutReplay::Verified {
            receipt: CutReceipt {
                kind: self.kind.clone(),
                removed: self.removed.cite(),
                retained: self.retained.cite(),
                oracle: self.oracle.clone(),
                suite: self.suite.clone(),
                reduction: self.reduction.clone(),
                digest: format!("{:016x}", self.digest),
            },
        }
    }

    fn read_span(&self, root: &Path, span: &CutSpan) -> Result<String, String> {
        let candidate = if Path::new(&span.source).is_absolute() {
            PathBuf::from(&span.source)
        } else {
            root.join(&span.source)
        };
        let root_canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let canonical = candidate
            .canonicalize()
            .map_err(|error| format!("{}: {error}", span.source))?;
        if !canonical.starts_with(&root_canonical) {
            return Err(format!("{} escapes the certificate root", span.source));
        }
        std::fs::read_to_string(&canonical).map_err(|error| format!("{}: {error}", span.source))
    }
}

#[cfg(test)]
mod tests {
    use super::{CutCertificate, CutReplay, CutSpan};

    const RETAINED: &str = "pub fn total_a(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}";

    const REMOVED: &str = "pub fn total_b(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}";

    fn fixture(tag: &str, post_cut: bool) -> (std::path::PathBuf, CutCertificate) {
        let dir = std::env::temp_dir().join(format!("rheo-cut-cert-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("dir");
        let source = if post_cut {
            format!("{RETAINED}\n")
        } else {
            format!("{REMOVED}\n\n{RETAINED}\n")
        };
        std::fs::write(dir.join("src/lib.rs"), source).expect("source");
        let certificate = CutCertificate::new(
            "duplicate-body",
            CutSpan::new("src/lib.rs", 1, "total_b", REMOVED),
            CutSpan::new("src/lib.rs", 9, "total_a", RETAINED),
            "a covering test names the retained owner",
            "cargo test -p probe",
            "8 lines",
        );
        (dir, certificate)
    }

    #[test]
    fn a_post_cut_certificate_replays_without_rerunning_the_cut() {
        let (dir, certificate) = fixture("post", true);
        let replay = certificate.replay(&dir);
        assert!(replay.verified(), "{replay:?}");
        let rendered = replay.render();
        assert!(
            rendered.contains("removed: src/lib.rs:1 `total_b`"),
            "{rendered}"
        );
        assert!(
            rendered.contains("retained: src/lib.rs:9 `total_a`"),
            "{rendered}"
        );
        assert!(rendered.contains("oracle: a covering test"), "{rendered}");
        assert!(
            rendered.contains("cargo test -p probe (named, not run)"),
            "{rendered}"
        );
        assert!(rendered.contains("digest: "), "{rendered}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_changed_record_is_tampered_and_a_changed_source_is_stale() {
        let (dir, certificate) = fixture("changed", true);
        let mut tampered = certificate.clone();
        tampered.reduction = "9 lines".to_string();
        assert!(matches!(tampered.replay(&dir), CutReplay::Tampered { .. }));
        let mut missing_oracle = certificate.clone();
        missing_oracle.oracle.clear();
        missing_oracle.digest = missing_oracle.compute_digest();
        assert!(matches!(
            missing_oracle.replay(&dir),
            CutReplay::Refused { .. }
        ));
        // The removed function returns: the cut is not applied.
        let pre = format!("{REMOVED}\n\n{RETAINED}\n");
        std::fs::write(dir.join("src/lib.rs"), pre).expect("source");
        assert!(matches!(certificate.replay(&dir), CutReplay::Stale { .. }));
        // The post-cut source, then the retained function disappears.
        std::fs::write(dir.join("src/lib.rs"), "pub fn other() {}\n").expect("source");
        assert!(matches!(certificate.replay(&dir), CutReplay::Stale { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }
}
