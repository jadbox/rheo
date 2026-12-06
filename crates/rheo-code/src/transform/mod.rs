//! A language-neutral, span-certified text transform.
//!
//! The reader names the exact spans, the plan carries one edit per span, and
//! applying the plan re-reads the file, checks the content hash, verifies the
//! postcondition (`old == 0`, `new == N`), and emits a unified diff. A stale
//! file, a truncated scan, a binary file, or a failed postcondition refuses by
//! name; nothing is written on a refusal.

pub mod diff;
pub mod intent;
pub mod matcher;

use matcher::{Matcher, count, find_all};
use std::path::{Path, PathBuf};

/// One matched span. Offsets are bytes; `line`/`column` are 1-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub span: TextSpan,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub span: TextSpan,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Postcondition {
    pub old: usize,
    pub new: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformSpec {
    pub claim: String,
    pub file: PathBuf,
    pub matcher: Matcher,
    pub matches: Vec<Match>,
    pub edits: Vec<TextEdit>,
    pub postcondition: Postcondition,
}

/// A planned transform, pinned to the bytes it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub spec: TransformSpec,
    /// The bytes the plan reads and writes.
    pub path: PathBuf,
    pub before_text: String,
    pub before_hash: u64,
    pub replacement: String,
}

/// The applied transform: the spans, the new bytes, and the review diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub spec: TransformSpec,
    pub before_hash: u64,
    pub after_hash: u64,
    pub diff: String,
    pub rendered: String,
}

impl Certificate {
    /// The certificate projection every surface prints: the claim, the match
    /// count, the postcondition, and the content hashes.
    pub fn projection(&self, file: &str, applied: bool) -> serde_json::Value {
        serde_json::json!({
            "claim": self.spec.claim,
            "file": file,
            "applied": applied,
            "matches": self.spec.matches.len(),
            "postcondition": {
                "old": self.spec.postcondition.old,
                "new": self.spec.postcondition.new,
            },
            "before": format!("{:016x}", self.before_hash),
            "after": format!("{:016x}", self.after_hash),
        })
    }

    /// The one artifact envelope for a transform: the spec and the diff.
    pub fn envelope(&self, file: &str, applied: bool) -> String {
        let spec = serde_json::to_string(&self.projection(file, applied)).unwrap_or_default();
        let mut envelope = rheo_effect::Envelope::artifact(
            Some(file.to_string()),
            rheo_effect::Basis::Explicit {
                target: file.to_string(),
            },
            spec,
            self.diff.clone(),
            vec![rheo_effect::Basis::Explicit {
                target: file.to_string(),
            }],
        );
        if !applied {
            envelope.reason_code = "proposed".to_string();
        }
        envelope.render()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub detail: String,
}

impl Refusal {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Refusal {}

/// Read a file as text. A NUL byte or invalid UTF-8 is `binary`.
pub fn read_text(path: &Path) -> Result<String, Refusal> {
    let bytes = std::fs::read(path)
        .map_err(|error| Refusal::new("read", format!("{}: {error}", path.display())))?;
    if bytes.contains(&0) {
        return Err(Refusal::new("binary", format!("{} contains NUL", path.display())));
    }
    String::from_utf8(bytes)
        .map_err(|_| Refusal::new("binary", format!("{} is not UTF-8", path.display())))
}

/// Plan a transform over the file's current bytes.
pub fn plan_path(
    path: &Path,
    matcher: Matcher,
    replacement: &str,
    limit: usize,
) -> Result<Plan, Refusal> {
    let text = read_text(path)?;
    plan_text(path, &text, matcher, replacement, limit)
}

/// Plan over `path`, but cite the path the request named. The CLI and the
/// service root differently; the citation must not.
pub fn plan_cited(
    path: &Path,
    cited: &Path,
    matcher: Matcher,
    replacement: &str,
    limit: usize,
) -> Result<Plan, Refusal> {
    let text = read_text(path)?;
    let mut plan = plan_text(cited, &text, matcher, replacement, limit)?;
    plan.path = path.to_path_buf();
    Ok(plan)
}

/// Plan a transform over text already in memory.
pub fn plan_text(
    path: &Path,
    text: &str,
    matcher: Matcher,
    replacement: &str,
    limit: usize,
) -> Result<Plan, Refusal> {
    if replacement.is_empty() {
        return Err(Refusal::new(
            "postcondition",
            "an empty replacement is not certified",
        ));
    }
    let spans = find_all(text, &matcher, limit)?;
    if spans.is_empty() {
        return Err(Refusal::new(
            "no_match",
            format!("`{}` does not occur in {}", matcher.needle(), path.display()),
        ));
    }
    let matches: Vec<Match> = spans
        .iter()
        .map(|span| Match {
            span: *span,
            quote: normalized(text, *span),
        })
        .collect();
    let edits: Vec<TextEdit> = spans
        .iter()
        .map(|span| TextEdit {
            span: *span,
            before: normalized(text, *span),
            after: replacement.to_string(),
        })
        .collect();
    let spec = TransformSpec {
        claim: format!("replace `{}` with `{replacement}`", matcher.needle()),
        file: path.to_path_buf(),
        matcher,
        postcondition: Postcondition {
            old: 0,
            new: edits.len(),
        },
        matches,
        edits,
    };
    Ok(Plan {
        spec,
        path: path.to_path_buf(),
        before_text: text.to_string(),
        before_hash: fnv(text.as_bytes()),
        replacement: replacement.to_string(),
    })
}

/// Apply a plan to the current text. The hash must match the planned bytes; a
/// changed file is `stale` and nothing is returned.
pub fn apply(plan: &Plan, current: &str) -> Result<Certificate, Refusal> {
    if fnv(current.as_bytes()) != plan.before_hash {
        return Err(Refusal::new(
            "stale",
            format!("{} changed after the plan was made", plan.spec.file.display()),
        ));
    }
    let mut rendered = String::with_capacity(current.len());
    let mut cursor = 0;
    for edit in &plan.spec.edits {
        rendered.push_str(&current[cursor..edit.span.start]);
        rendered.push_str(&edit.after);
        cursor = edit.span.end;
    }
    rendered.push_str(&current[cursor..]);

    if count(&rendered, &plan.spec.matcher) != 0 {
        return Err(Refusal::new(
            "postcondition",
            format!("`{}` still occurs after the edit", plan.spec.matcher.needle()),
        ));
    }
    // The replacement-count guard is an exact-word law. A regex match may
    // replace inside a word, so its postcondition is the no-match check above.
    if let Matcher::ExactWord { .. } = plan.spec.matcher {
        let replacement = Matcher::exact_word(plan.replacement.clone());
        let expected = count(&plan.before_text, &replacement) + plan.spec.edits.len();
        let actual = count(&rendered, &replacement);
        if actual != expected {
            return Err(Refusal::new(
                "postcondition",
                format!(
                    "expected {expected} `{}` after the edit, found {actual}",
                    plan.replacement
                ),
            ));
        }
    }
    Ok(Certificate {
        before_hash: plan.before_hash,
        after_hash: fnv(rendered.as_bytes()),
        diff: diff::unified(&plan.spec.file, &plan.before_text, &rendered),
        rendered,
        spec: plan.spec.clone(),
    })
}

/// Apply a plan to its file and write the result. A refusal writes nothing.
pub fn apply_to_path(plan: &Plan) -> Result<Certificate, Refusal> {
    let current = read_text(&plan.path)?;
    let certificate = apply(plan, &current)?;
    std::fs::write(&plan.path, &certificate.rendered)
        .map_err(|error| Refusal::new("write", format!("{}: {error}", plan.path.display())))?;
    Ok(certificate)
}

fn normalized(text: &str, span: TextSpan) -> String {
    text[span.start..span.end].to_string()
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "dog Dogs hotdogs dogs dogs";

    #[test]
    fn the_exact_word_fixture_transforms_only_two_spans() {
        let plan = plan_text(
            Path::new("notes.md"),
            FIXTURE,
            Matcher::exact_word("dogs"),
            "cats",
            10,
        )
        .expect("plan");
        assert_eq!(plan.spec.matches.len(), 2);
        assert_eq!(plan.spec.edits.len(), 2);
        let certificate = apply(&plan, FIXTURE).expect("apply");
        assert_eq!(
            certificate.spec.postcondition,
            Postcondition { old: 0, new: 2 }
        );
        assert_eq!(certificate.rendered, "dog Dogs hotdogs cats cats");
        assert!(certificate.diff.contains("-dog Dogs hotdogs dogs dogs"));
        assert!(certificate.diff.contains("+dog Dogs hotdogs cats cats"));
        assert_eq!(certificate.before_hash, fnv(FIXTURE.as_bytes()));
        assert_ne!(certificate.after_hash, certificate.before_hash);
    }

    #[test]
    fn a_file_changed_after_planning_is_stale() {
        let plan = plan_text(
            Path::new("notes.md"),
            "dogs dogs",
            Matcher::exact_word("dogs"),
            "cats",
            10,
        )
        .expect("plan");
        let error = apply(&plan, "dogs dogs!").unwrap_err();
        assert_eq!(error.code, "stale");
    }

    #[test]
    fn a_second_match_past_the_limit_is_truncated() {
        let error = plan_text(
            Path::new("notes.md"),
            "dogs dogs",
            Matcher::exact_word("dogs"),
            "cats",
            1,
        )
        .unwrap_err();
        assert_eq!(error.code, "truncated");
    }

    #[test]
    fn no_match_is_a_named_refusal() {
        let error = plan_text(
            Path::new("notes.md"),
            "only cats",
            Matcher::exact_word("dogs"),
            "cats",
            10,
        )
        .unwrap_err();
        assert_eq!(error.code, "no_match");
    }

    #[test]
    fn a_path_apply_writes_only_after_the_check() {
        let path = std::env::temp_dir().join(format!(
            "rheo-transform-path-{}",
            std::process::id()
        ));
        std::fs::write(&path, "dogs and dogs").expect("write");
        let plan = plan_path(&path, Matcher::exact_word("dogs"), "cats", 10).expect("plan");
        let certificate = apply_to_path(&plan).expect("apply");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "cats and cats");
        assert_eq!(certificate.spec.postcondition.new, 2);

        // A mutated file is stale, and the mutation is preserved.
        std::fs::write(&path, "dogs and") .expect("rewrite");
        let error = apply_to_path(&plan).unwrap_err();
        assert_eq!(error.code, "stale");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "dogs and");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_regex_transform_is_span_exact_and_refuses_a_bad_pattern() {
        let text = "dog dig dug";
        let plan = plan_text(
            Path::new("notes.md"),
            text,
            Matcher::regex("d.g"),
            "pet",
            10,
        )
        .expect("plan");
        assert_eq!(plan.spec.matches.len(), 3);
        assert_eq!(plan.spec.edits[0].before, "dog");
        let certificate = apply(&plan, text).expect("apply");
        assert_eq!(certificate.rendered, "pet pet pet");
        assert_eq!(
            certificate.spec.postcondition,
            Postcondition { old: 0, new: 3 }
        );
        assert_eq!(
            plan_text(
                Path::new("notes.md"),
                "cat",
                Matcher::regex("d.g"),
                "pet",
                10
            )
            .unwrap_err()
            .code,
            "no_match"
        );
        assert_eq!(
            plan_text(
                Path::new("notes.md"),
                "dog",
                Matcher::regex("["),
                "pet",
                10
            )
            .unwrap_err()
            .code,
            "bad_pattern"
        );
        assert_eq!(
            plan_text(
                Path::new("notes.md"),
                "dog dig",
                Matcher::regex("d.g"),
                "pet",
                1
            )
            .unwrap_err()
            .code,
            "truncated"
        );
    }

    #[test]
    fn a_regex_stale_or_binary_file_refuses() {
        let plan = plan_text(
            Path::new("notes.md"),
            "dog dig",
            Matcher::regex("d.g"),
            "pet",
            10,
        )
        .expect("plan");
        assert_eq!(apply(&plan, "dog dig!").unwrap_err().code, "stale");

        let path = std::env::temp_dir().join(format!(
            "rheo-transform-regex-binary-{}",
            std::process::id()
        ));
        std::fs::write(&path, [0xff, 0x00, 0x01]).expect("write");
        let error = plan_path(&path, Matcher::regex("d.g"), "pet", 10).unwrap_err();
        assert_eq!(error.code, "binary");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_binary_file_refuses() {
        let path = std::env::temp_dir().join(format!(
            "rheo-transform-binary-{}",
            std::process::id()
        ));
        std::fs::write(&path, [0xff, 0x00, 0x01]).expect("write");
        let error = plan_path(&path, Matcher::exact_word("dogs"), "cats", 10).unwrap_err();
        assert_eq!(error.code, "binary");
        let _ = std::fs::remove_file(&path);
    }
}
