//! Read-only review of a document's features against a project.
//!
//! The review answers one question per `FeatureSpec`: does the project already
//! implement it at a citable code site, with a contract and a test? It does not
//! generate code and does not run a suite; a missing test is `broken`, a missing
//! code site is `missing`, and a feature that cannot be tied to a code
//! identifier is `ambiguous` rather than guessed.

use crate::crawl;
use rheo_code::feature_spec::{FeatureSpec, FeatureStatus, parse_document};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewStatus {
    Implemented,
    Missing,
    Broken,
    Ambiguous,
}

impl ReviewStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Implemented => "implemented",
            Self::Missing => "missing",
            Self::Broken => "broken",
            Self::Ambiguous => "ambiguous",
        }
    }
}

/// A cited fact in the review. A feature span is the `FeatureSpec`; these cite
/// the code, test, or contract side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewCitation {
    pub source: PathBuf,
    pub line: usize,
    pub detail: String,
}

impl ReviewCitation {
    fn new(source: impl Into<PathBuf>, line: usize, detail: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            line,
            detail: detail.into(),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "source": self.source.display().to_string(),
            "line": self.line,
            "detail": self.detail,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureReview {
    pub feature: FeatureSpec,
    pub status: ReviewStatus,
    pub code: Vec<ReviewCitation>,
    pub tests: Vec<ReviewCitation>,
    pub contracts: Vec<ReviewCitation>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewCounts {
    pub features: usize,
    pub defined: usize,
    pub implemented: usize,
    pub missing: usize,
    pub broken: usize,
    pub ambiguous: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureReviewReport {
    pub rows: Vec<FeatureReview>,
    pub counts: ReviewCounts,
    /// Snapshot identity and cache counters from the one workspace view.
    pub view: Option<Value>,
}

impl FeatureReviewReport {
    pub fn to_json(&self) -> Value {
        let mut value = json!({
            "counts": {
                "features": self.counts.features,
                "defined": self.counts.defined,
                "implemented": self.counts.implemented,
                "missing": self.counts.missing,
                "broken": self.counts.broken,
                "ambiguous": self.counts.ambiguous,
            },
            "rows": self.rows.iter().map(|row| json!({
                "id": row.feature.id,
                "claim": row.feature.claim,
                "span": {
                    "source": row.feature.span.file.display().to_string(),
                    "line": row.feature.span.line,
                    "sentence": row.feature.span.sentence,
                },
                "status": row.status.label(),
                "reason": row.reason,
                "code": row.code.iter().map(ReviewCitation::to_json).collect::<Vec<_>>(),
                "tests": row.tests.iter().map(ReviewCitation::to_json).collect::<Vec<_>>(),
                "contracts": row.contracts.iter().map(ReviewCitation::to_json).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        if let Some(view) = &self.view {
            value["snapshot"] = view.get("snapshot").cloned().unwrap_or(Value::Null);
            value["policy_digest"] = view.get("policy_digest").cloned().unwrap_or(Value::Null);
            value["view"] = view.clone();
        }
        value
    }
}

/// Review explicit `Feature:` blocks in one document.
pub fn review_document(root: &Path, source: &str, text: &str) -> FeatureReviewReport {
    let features = parse_document(source, text);
    review_rows(root, features)
}

fn review_rows(root: &Path, features: Vec<FeatureSpec>) -> FeatureReviewReport {
    if let Ok(view) = rheo_host::view::WorkspaceView::open(root) {
        let root = view.root();
        let bodies = view.census().unwrap_or_else(|_| crawl::census(root));
        let tested = view.tested_report().ok();
        let contracts = view
            .contract_report(None, None)
            .unwrap_or_else(|_| rheo_read::contracts::report(root));
        let mut report = collect_review_rows(root, features, &bodies, tested.as_ref(), &contracts);
        report.view = Some(view.cache_stats());
        return report;
    }
    let bodies = crawl::census(root);
    let tested = plugin_lsp::scan_workspace(root).ok();
    let contracts = rheo_read::contracts::report(root);
    collect_review_rows(root, features, &bodies, tested.as_ref(), &contracts)
}

fn collect_review_rows(
    root: &Path,
    features: Vec<FeatureSpec>,
    bodies: &[rheo_census::BodyFact],
    tested: Option<&plugin_lsp::TestedReport>,
    contracts: &rheo_read::contracts::ContractReport,
) -> FeatureReviewReport {
    let rows: Vec<FeatureReview> = features
        .into_iter()
        .map(|feature| review_one(root, &feature, bodies, tested, contracts))
        .collect();
    let mut counts = ReviewCounts {
        features: rows.len(),
        ..ReviewCounts::default()
    };
    for row in &rows {
        if row.feature.status == FeatureStatus::Defined {
            counts.defined += 1;
        }
        match row.status {
            ReviewStatus::Implemented => counts.implemented += 1,
            ReviewStatus::Missing => counts.missing += 1,
            ReviewStatus::Broken => counts.broken += 1,
            ReviewStatus::Ambiguous => counts.ambiguous += 1,
        }
    }
    FeatureReviewReport {
        rows,
        counts,
        view: None,
    }
}

fn review_one(
    root: &Path,
    feature: &FeatureSpec,
    bodies: &[rheo_census::BodyFact],
    tested: Option<&plugin_lsp::TestedReport>,
    contracts: &rheo_read::contracts::ContractReport,
) -> FeatureReview {
    let mut row = FeatureReview {
        feature: feature.clone(),
        status: ReviewStatus::Ambiguous,
        code: Vec::new(),
        tests: Vec::new(),
        contracts: Vec::new(),
        reason: None,
    };
    if feature.status != FeatureStatus::Defined {
        row.reason = Some(
            feature
                .reason
                .clone()
                .unwrap_or_else(|| format!("feature is {}", feature.status.label())),
        );
        return row;
    }
    let anchors = anchors(feature);
    if anchors.is_empty() {
        row.reason = Some(
            "no code identifier in the feature; name the target with backticks or a bare identifier"
                .to_string(),
        );
        return row;
    }
    let mut matches: Vec<&rheo_census::BodyFact> = bodies
        .iter()
        .filter(|body| anchors.iter().any(|anchor| matches_anchor(body, anchor)))
        .collect();
    matches.sort_by(|left, right| {
        (&left.file, &left.name, &left.owner).cmp(&(&right.file, &right.name, &right.owner))
    });
    matches.dedup_by(|left, right| {
        left.file == right.file && left.name == right.name && left.owner == right.owner
    });
    match matches.as_slice() {
        [] => {
            if let Some(symbol) = source_symbol(root, &anchors[0]) {
                row.status = ReviewStatus::Ambiguous;
                row.code.push(symbol);
                row.reason = Some(format!(
                    "`{}` is a code symbol, not a function body; its test mapping is not decided",
                    anchors[0]
                ));
            } else {
                row.status = ReviewStatus::Missing;
                row.reason = Some(format!("no code body matches `{}`", anchors.join("`, `")));
            }
        }
        [body] => {
            let line = body_line(body);
            row.code
                .push(ReviewCitation::new(&body.file, line, body.name.clone()));
            let contract = contract_verdict(contracts, body);
            if let Some((ok, citation)) = &contract {
                row.contracts.push(citation.clone());
                if !ok {
                    row.status = ReviewStatus::Broken;
                    row.reason = Some("the doc/body contract is violated".to_string());
                    return row;
                }
            }
            match tested.and_then(|report| test_verdict(report, body)) {
                Some(true) => {
                    row.tests.push(ReviewCitation::new(
                        &body.file,
                        line,
                        format!("{} is reachable from a test", body.name),
                    ));
                    row.status = ReviewStatus::Implemented;
                }
                Some(false) => {
                    row.status = ReviewStatus::Broken;
                    row.reason = Some("no test names the code body".to_string());
                }
                None => {
                    row.reason = Some(
                        "the public-function test report does not decide this body".to_string(),
                    );
                }
            }
        }
        _ => {
            // Several backticked names are one multi-site feature only when
            // each name resolves to exactly one code body. Cite every named
            // body and check each one, rather than calling the feature
            // ambiguous after all its symbols resolved.
            let each_anchor_unique = anchors.iter().all(|anchor| {
                bodies
                    .iter()
                    .filter(|body| matches_anchor(body, anchor))
                    .count()
                    == 1
            });
            if each_anchor_unique {
                let mut broken: Option<String> = None;
                for body in matches {
                    let line = body_line(body);
                    row.code
                        .push(ReviewCitation::new(&body.file, line, body.name.clone()));
                    if let Some((ok, citation)) = contract_verdict(contracts, body) {
                        row.contracts.push(citation);
                        if !ok {
                            broken = Some(format!(
                                "the doc/body contract is violated at `{}`",
                                body.name
                            ));
                            break;
                        }
                    }
                    match tested.and_then(|report| test_verdict(report, body)) {
                        Some(true) => row.tests.push(ReviewCitation::new(
                            &body.file,
                            line,
                            format!("{} is reachable from a test", body.name),
                        )),
                        Some(false) => {
                            broken = Some(format!("no test names the code body `{}`", body.name));
                            break;
                        }
                        None => {
                            broken = Some(format!(
                                "the public-function test report does not decide `{}`",
                                body.name
                            ));
                            break;
                        }
                    }
                }
                if let Some(reason) = broken {
                    row.status = ReviewStatus::Broken;
                    row.reason = Some(reason);
                } else {
                    row.status = ReviewStatus::Implemented;
                    row.reason = Some(format!(
                        "{} named code sites implement the feature",
                        row.code.len()
                    ));
                }
                return row;
            }
            row.status = ReviewStatus::Ambiguous;
            row.reason = Some(format!(
                "`{}` matches {} code sites; the feature must name one",
                anchors.join("`, `"),
                matches.len()
            ));
            for body in matches {
                row.code.push(ReviewCitation::new(
                    &body.file,
                    body_line(body),
                    body.name.clone(),
                ));
            }
        }
    }
    row
}

fn anchors(feature: &FeatureSpec) -> Vec<String> {
    let mut out = Vec::new();
    let texts = std::iter::once(feature.claim.as_str())
        .chain(feature.inputs.iter().map(String::as_str))
        .chain(feature.outputs.iter().map(String::as_str))
        .chain(feature.acceptance.iter().map(String::as_str));
    for text in texts {
        let mut open = false;
        for part in text.split('`') {
            if open && is_symbol(part) && !out.iter().any(|known| known == part) {
                out.push(part.to_string());
            }
            open = !open;
        }
    }
    if out.is_empty() && is_symbol(feature.claim.trim()) {
        out.push(feature.claim.trim().to_string());
    }
    out
}

fn is_symbol(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':'))
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
}

fn matches_anchor(body: &rheo_census::BodyFact, anchor: &str) -> bool {
    if let Some((owner, name)) = anchor.rsplit_once("::") {
        body.name == name && body.owner.as_deref() == Some(owner)
    } else {
        body.name == anchor
    }
}

fn citation_parts(citation: &str) -> (PathBuf, usize) {
    let (path, line) = citation
        .rsplit_once(':')
        .filter(|(_, line)| line.chars().all(|ch| ch.is_ascii_digit()))
        .map_or((citation, 0), |(path, line)| {
            (path, line.parse().unwrap_or(0))
        });
    (PathBuf::from(path), line)
}

fn same_citation_file(citation: &str, file: &Path) -> bool {
    let (cited, _) = citation_parts(citation);
    cited == file || cited.ends_with(file) || file.ends_with(&cited)
}

fn source_symbol(root: &Path, anchor: &str) -> Option<ReviewCitation> {
    let name = anchor.rsplit_once("::").map_or(anchor, |(_, name)| name);
    for file in crawl::crawl(root) {
        if rheo_code::code_reader::adapter_for(&file).is_none() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            let is_word = line
                .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .any(|word| word == name);
            let is_symbol = line.contains(':')
                || line.contains('=')
                || line.contains("struct ")
                || line.contains("enum ");
            if is_word && is_symbol {
                return Some(ReviewCitation::new(
                    &file,
                    index + 1,
                    format!("{name} is a code symbol, not a function body"),
                ));
            }
        }
    }
    None
}

fn body_line(body: &rheo_census::BodyFact) -> usize {
    std::fs::read_to_string(&body.file)
        .ok()
        .and_then(|text| {
            text.lines()
                .position(|line| line.contains(&format!("fn {}", body.name)))
                .map(|index| index + 1)
        })
        .unwrap_or(0)
}

fn test_verdict(report: &plugin_lsp::TestedReport, body: &rheo_census::BodyFact) -> Option<bool> {
    let same = |function: &plugin_lsp::TestedFunction| {
        function.name == body.name
            && (function.file == body.file
                || function.file.ends_with(&body.file)
                || body.file.ends_with(&function.file))
    };
    if report.tested.iter().any(same) || report.reachable.iter().any(same) {
        Some(true)
    } else if report.untested.iter().any(same) || report.public.iter().any(same) {
        Some(false)
    } else {
        // The body exists in the census; a body the test graph never reaches
        // (including a private helper) has no test witness.
        Some(false)
    }
}

fn contract_verdict(
    report: &rheo_read::contracts::ContractReport,
    body: &rheo_census::BodyFact,
) -> Option<(bool, ReviewCitation)> {
    if let Some(finding) = report.findings.iter().find(|finding| {
        finding.body.contains(&body.name) || same_citation_file(&finding.body, &body.file)
    }) {
        let (source, line) = citation_parts(&finding.body);
        return Some((
            false,
            ReviewCitation::new(source, line, finding.law.clone()),
        ));
    }
    report
        .proofs
        .iter()
        .find(|proof| proof.name == body.name)
        .map(|proof| {
            let (source, line) = citation_parts(&proof.body);
            (true, ReviewCitation::new(source, line, proof.law.clone()))
        })
}

/// `rheo generate --review <document> --root <project>`: the read-only review
/// surface. The write path is a later task; a request without `--review`
/// refuses rather than pretending to generate.
pub(crate) fn review_command(args: &[String]) -> Result<std::process::ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut document: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--review" => {}
            "--root" => {
                index += 1;
                root = PathBuf::from(
                    args.get(index)
                        .ok_or("generate: `--root` needs a directory")?,
                );
            }
            "--json" => json = true,
            "--help" | "-h" => {
                println!("usage: rheo generate --review <document> [--root DIR] [--json]");
                println!(
                    "  read-only feature review; use `rheo generate <document|prompt> [--write]` for codegen"
                );
                return Ok(std::process::ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                return Err(format!("generate: unexpected `{other}`"));
            }
            other if document.is_none() => document = Some(PathBuf::from(other)),
            other => return Err(format!("generate: unexpected `{other}`")),
        }
        index += 1;
    }
    let Some(document) = document else {
        return Err("generate --review needs a document".to_string());
    };
    if !args.iter().any(|arg| arg == "--review") {
        return Err(
            "generate: the write path is not implemented yet; use `generate --review <document>`"
                .to_string(),
        );
    }
    let text = std::fs::read_to_string(&document)
        .map_err(|error| format!("{}: {error}", document.display()))?;
    let report = review_document(&root, &document.display().to_string(), &text);
    if json {
        crate::json_out::print(report.to_json(), &root)?;
    } else {
        println!(
            "features: {} total, {} defined; implemented {}, missing {}, broken {}, ambiguous {}",
            report.counts.features,
            report.counts.defined,
            report.counts.implemented,
            report.counts.missing,
            report.counts.broken,
            report.counts.ambiguous
        );
        for row in &report.rows {
            println!(
                "  [{}] {} ({}:{})",
                row.status.label(),
                row.feature.claim,
                row.feature.span.file.display(),
                row.feature.span.line
            );
            if let Some(reason) = &row.reason {
                println!("    {reason}");
            }
            for cite in &row.code {
                println!(
                    "    code: {}:{} {}",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                );
            }
            for cite in &row.tests {
                println!(
                    "    coverage: {}:{} {}",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                );
            }
            for cite in &row.contracts {
                println!(
                    "    contract: {}:{} {}",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                );
            }
        }
    }
    Ok(std::process::ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn crate_with(tag: &str, source: &str) -> PathBuf {
        rheo_host::test_support::temp_crate(
            &format!("feature-review-{tag}"),
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"feature_review\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
                ),
                ("src/lib.rs", source),
            ],
        )
    }

    fn document(claim: &str) -> String {
        format!(
            "Feature: {claim}\nInputs: a number\nOutputs: the next number\nAcceptance: `{claim}` returns the next number\n"
        )
    }

    #[test]
    fn a_tested_public_body_is_implemented() {
        let root = crate_with(
            "implemented",
            "pub fn step(x: i32) -> i32 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn steps() {\n        assert_eq!(step(1), 2);\n    }\n}\n",
        );
        let report = review_document(&root, "doc.md", &document("step"));
        assert_eq!(report.counts.implemented, 1);
        assert_eq!(report.counts.broken, 0);
        assert_eq!(report.rows[0].status, ReviewStatus::Implemented);
        assert!(!report.rows[0].code.is_empty());
        assert!(!report.rows[0].tests.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tested_private_body_is_implemented() {
        let root = crate_with(
            "private",
            "fn step(x: i32) -> i32 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn steps() {\n        assert_eq!(step(1), 2);\n    }\n}\n",
        );
        let report = review_document(&root, "doc.md", &document("step"));
        assert_eq!(report.rows[0].status, ReviewStatus::Implemented);
        assert!(!report.rows[0].tests.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_pacman_corpus_generates_and_reviews_all_features_implemented() {
        let text = include_str!("../../rheo-code/tests/fixtures/pacman.md");
        let features = parse_document("crates/rheo-code/tests/fixtures/pacman.md", text);
        let ready = features
            .iter()
            .map(rheo_code::generator::generate_feature)
            .find(|generation| generation.ready())
            .expect("the program feature generates the maze family");
        let root = std::env::temp_dir().join(format!("rheo-pacman-review-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        rheo_code::generator::apply_generation(&root, &ready).expect("apply maze");
        let report = review_document(&root, "crates/rheo-code/tests/fixtures/pacman.md", text);
        assert_eq!(report.counts.features, 8);
        assert_eq!(report.counts.defined, 8);
        assert_eq!(report.counts.implemented, 8, "{report:?}");
        assert_eq!(report.counts.missing, 0);
        assert_eq!(report.counts.broken, 0);
        assert_eq!(report.counts.ambiguous, 0);
        for row in &report.rows {
            assert_eq!(row.status, ReviewStatus::Implemented, "{row:?}");
            assert!(!row.code.is_empty(), "{row:?}");
            assert!(!row.tests.is_empty(), "{row:?}");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_public_body_without_a_test_is_broken() {
        let root = crate_with("broken", "pub fn step(x: i32) -> i32 {\n    x + 1\n}\n");
        let report = review_document(&root, "doc.md", &document("step"));
        assert_eq!(report.rows[0].status, ReviewStatus::Broken);
        assert_eq!(report.counts.broken, 1);
        assert!(
            report.rows[0]
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("test"))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_body_is_missing_not_ambiguous() {
        let root = crate_with("missing", "pub fn other() -> i32 {\n    1\n}\n");
        let report = review_document(&root, "doc.md", &document("step"));
        assert_eq!(report.rows[0].status, ReviewStatus::Missing);
        assert_eq!(report.counts.missing, 1);
        assert!(
            report.rows[0]
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("no code body"))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_doc_body_contract_finding_is_broken() {
        let root = crate_with(
            "contract",
            "fn count(x: i32) -> i32 {\n    x.abs()\n}\n\n/// Returns `true` when count(x) is greater than or equal to 7.\npub fn wrong_threshold(x: i32) -> bool {\n    count(x) >= 5\n}\n",
        );
        let report = review_document(&root, "doc.md", &document("wrong_threshold"));
        assert_eq!(report.rows[0].status, ReviewStatus::Broken);
        assert!(!report.rows[0].contracts.is_empty());
        assert!(
            report.rows[0]
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("contract"))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_non_function_code_symbol_is_ambiguous_not_missing() {
        let root = crate_with("symbol", "pub struct Game {\n    pub score: u32,\n}\n");
        let report = review_document(&root, "doc.md", &document("score"));
        assert_eq!(report.rows[0].status, ReviewStatus::Ambiguous);
        assert!(!report.rows[0].code.is_empty());
        assert!(
            report.rows[0]
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("code symbol"))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_feature_without_a_code_identifier_is_ambiguous() {
        let root = crate_with("ambiguous", "pub fn step(x: i32) -> i32 {\n    x + 1\n}\n");
        let report = review_document(
            &root,
            "doc.md",
            "Feature: player movement\nInputs: a direction\nOutputs: a new position\nAcceptance: the player moves\n",
        );
        assert_eq!(report.rows[0].status, ReviewStatus::Ambiguous);
        assert_eq!(report.counts.ambiguous, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_feature_naming_several_tested_bodies_is_implemented() {
        let root = crate_with(
            "multi",
            "pub fn step(x: i32) -> i32 {\n    x + 1\n}\n\npub fn reset(x: i32) -> i32 {\n    x - 1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn steps_and_resets() {\n        assert_eq!(step(1), 2);\n        assert_eq!(reset(1), 0);\n    }\n}\n",
        );
        let report = review_document(
            &root,
            "doc.md",
            "Feature: step and reset\nInputs: x\nOutputs: next\nAcceptance: `step` and `reset` both run\n",
        );
        assert_eq!(report.rows[0].status, ReviewStatus::Implemented);
        assert_eq!(report.rows[0].code.len(), 2);
        assert_eq!(report.counts.ambiguous, 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_report_publishes_its_denominator() {
        let root = crate_with(
            "denominator",
            "pub fn step(x: i32) -> i32 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn steps() {\n        assert_eq!(step(1), 2);\n    }\n}\n",
        );
        let text = format!(
            "{}\n{}",
            document("step"),
            "Feature: player movement\nInputs: direction\nOutputs: position\nAcceptance: it moves\n"
        );
        let report = review_document(&root, "doc.md", &text);
        assert_eq!(report.counts.features, 2);
        assert_eq!(report.counts.defined, 2);
        assert_eq!(report.counts.implemented, 1);
        assert_eq!(report.counts.ambiguous, 1);
        assert_eq!(report.rows.len(), 2);
        let _ = fs::remove_dir_all(&root);
    }
}
