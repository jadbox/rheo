//! `rheo generate <document|prompt>` — preview additive codegen rows or apply
//! them through the one `ChangeSet` gate.
//!
//! The surface is deliberately thin: parse a document or feature prompt into
//! `FeatureSpec` rows, review them against the project, map defined rows
//! through the deterministic `rheo-code` generator, and either preview the
//! cited `Generate` rows or apply them through `apply_changes`. Codegen never
//! deletes and never overwrites an existing file; an ambiguous input returns a
//! clarify response, not a guessed write.

use crate::feature_review::{
    FeatureReview, FeatureReviewReport, ReviewCitation, ReviewCounts, ReviewStatus, review_document,
};
use crate::library::{LibraryPassage as LibraryHint, passages_for};
use rheo_code::feature_spec::{FeatureSpec, FeatureStatus, parse_prompt};
use rheo_code::generator::{generate_feature_with_learned, run_oracle};
use rheo_code::proposal::{Change, Citation, FileChange, Kind, Oracle, ProposalBasis};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Debug)]
pub(crate) enum Input {
    Document { path: PathBuf, label: String },
    Prompt(String),
}

#[derive(Clone, Debug)]
pub(crate) struct FeaturePlan {
    pub ready: bool,
    pub gap: Option<String>,
    pub derived: Vec<String>,
    pub templated: Vec<String>,
    /// Whether the global library was searched for a missing concept.
    pub library_checked: bool,
    /// Cited library passages for a missing concept; advisory only, never
    /// admitted as code or as a generator template.
    pub library: Vec<LibraryHint>,
    /// Existing project utilities reused instead of custom emitted code.
    pub reused_apis: Vec<String>,
    pub imports_added: Vec<String>,
    pub custom_lines: usize,
    pub custom_lines_saved: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WriteReceipt {
    pub applied: Vec<String>,
    pub files: Vec<PathBuf>,
    pub oracle: Vec<String>,
    pub plan_id: String,
    pub plan_hash: String,
    pub receipt: Option<PathBuf>,
    pub test_plan_digest: Option<String>,
    pub test_report_digest: Option<String>,
    pub test_report_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub(crate) struct GenerationReport {
    pub status: &'static str,
    pub source_kind: &'static str,
    pub source: String,
    pub root: PathBuf,
    pub review: FeatureReviewReport,
    pub plans: Vec<FeaturePlan>,
    pub changes: Vec<Change>,
    pub plan_id: Option<String>,
    pub plan_hash: Option<String>,
    pub plan: Option<Value>,
    pub clarifications: Vec<String>,
    pub refusals: Vec<String>,
    pub receipt: Option<WriteReceipt>,
    /// Shape model version used for proposal projection, when present.
    pub model_id: Option<String>,
    /// Shape proposals for generated/changed code (known/unknown under model).
    pub model_shapes: Vec<Value>,
    /// Matched construction-shape plan, when a learned skeleton drove codegen.
    pub construction: Option<Value>,
    /// Deterministic behavior plan preview.
    pub test_plan: Option<Value>,
    /// Observed run of the behavior plan after write.
    pub test_report: Option<Value>,
    pub test_report_text: Option<String>,
    pub test_report_path: Option<PathBuf>,
    /// V21.4: contract-preserving preview synthesized from an observed
    /// signature + learned `code_form` (read-only, no placeholders).
    pub synthesized: Option<Value>,
}

impl GenerationReport {
    pub(crate) fn ok(&self) -> bool {
        matches!(self.status, "preview" | "written" | "no_changes")
    }

    pub(crate) fn to_json(&self) -> Value {
        let features: Vec<Value> = self
            .review
            .rows
            .iter()
            .zip(&self.plans)
            .map(|(row, plan)| {
                json!({
                    "id": row.feature.id,
                    "claim": row.feature.claim,
                    "span": citation_json(&row.feature.span),
                    "spec_status": row.feature.status.label(),
                    "status": row.status.label(),
                    "reason": row.reason,
                    "code": citations_json(&row.code),
                    "tests": citations_json(&row.tests),
                    "contracts": citations_json(&row.contracts),
                    "generation": {
                        "ready": plan.ready,
                        "gap": plan.gap,
                        "derived": plan.derived,
                        "templated": plan.templated,
                        "library_checked": plan.library_checked,
                        "reused_apis": plan.reused_apis,
                        "imports_added": plan.imports_added,
                        "custom_lines": plan.custom_lines,
                        "custom_lines_saved": plan.custom_lines_saved,
                        "library": plan.library.iter().map(|hint| json!({
                            "document": hint.document,
                            "page": hint.page,
                            "quote": hint.quote,
                            "score": hint.score,
                            "matched": hint.matched,
                        })).collect::<Vec<_>>(),
                    },
                })
            })
            .collect();
        let changes: Vec<Value> = self.changes.iter().map(change_json).collect();
        let receipt = self.receipt.as_ref().map(|receipt| {
            json!({
                "applied": receipt.applied,
                "files": receipt.files.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
                "oracle": receipt.oracle,
                "plan_id": receipt.plan_id,
                "plan_hash": receipt.plan_hash,
                "receipt": receipt.receipt.as_ref().map(|path| path.display().to_string()),
                "test_plan_digest": receipt.test_plan_digest,
                "test_report_digest": receipt.test_report_digest,
                "test_report_path": receipt.test_report_path.as_ref().map(|path| path.display().to_string()),
            })
        });
        json!({
            "status": self.status,
            "source": {"kind": self.source_kind, "path": self.source},
            "root": self.root.display().to_string(),
            "features": features,
            "counts": {
                "features": self.review.counts.features,
                "defined": self.review.counts.defined,
                "implemented": self.review.counts.implemented,
                "missing": self.review.counts.missing,
                "broken": self.review.counts.broken,
                "ambiguous": self.review.counts.ambiguous,
            },
            "changes": changes,
            "plan_id": self.plan_id,
            "plan_hash": self.plan_hash,
            "plan": self.plan,
            "oracle": self.changes.iter().map(|change| change.oracle.label()).collect::<Vec<_>>(),
            "receipt": receipt,
            "model_id": self.model_id,
            "shape_proposals": self.model_shapes,
            "construction": self.construction,
            "test_plan": self.test_plan,
            "test_report": self.test_report,
            "test_report_path": self.test_report_path.as_ref().map(|path| path.display().to_string()),
            "synthesized": self.synthesized,
            "clarify": self.clarifications.first(),
            "clarifications": self.clarifications,
            "refusals": self.refusals,
        })
    }

    pub(crate) fn render_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("status: {}\n", self.status));
        out.push_str(&format!("source: {} {}\n", self.source_kind, self.source));
        out.push_str(&format!("root: {}\n", self.root.display()));
        if let Some(preview) = &self.synthesized {
            let target = preview["target"].as_str().unwrap_or("?");
            let form = preview["form"].as_str().unwrap_or("?");
            out.push_str(&format!("synthesized preview ({target} via {form}):\n"));
            if let Some(code) = preview["preview_code"].as_str() {
                out.push_str(code);
                out.push('\n');
            }
            if let Some(tests) = preview["tests_code"].as_str() {
                out.push_str(tests);
                out.push('\n');
            }
            for note in preview["notes"].as_array().into_iter().flatten() {
                if let Some(text) = note.as_str() {
                    out.push_str(&format!("  note: {text}\n"));
                }
            }
        }
        out.push_str(&format!(
            "features: {} total, {} defined; implemented {}, missing {}, broken {}, ambiguous {}\n",
            self.review.counts.features,
            self.review.counts.defined,
            self.review.counts.implemented,
            self.review.counts.missing,
            self.review.counts.broken,
            self.review.counts.ambiguous
        ));
        for (row, plan) in self.review.rows.iter().zip(&self.plans) {
            out.push_str(&format!(
                "  [{}] {} ({}:{})\n",
                row.status.label(),
                row.feature.claim,
                row.feature.span.file.display(),
                row.feature.span.line
            ));
            if let Some(reason) = &row.reason {
                out.push_str(&format!("    reason: {reason}\n"));
            }
            if plan.ready {
                out.push_str(&format!(
                    "    generation: ready (derived: {}; templated: {})\n",
                    plan.derived.join(", "),
                    plan.templated.join(", ")
                ));
                if !plan.reused_apis.is_empty() {
                    out.push_str(&format!(
                        "    reuse: {} (imports: {}; custom lines: {})\n",
                        plan.reused_apis.join(", "),
                        plan.imports_added.join(", "),
                        plan.custom_lines
                    ));
                }
            } else if row.status != ReviewStatus::Implemented {
                if let Some(gap) = &plan.gap {
                    out.push_str(&format!("    generation: gap: {gap}\n"));
                }
                if plan.library_checked {
                    if plan.library.is_empty() {
                        out.push_str("    library: no matching passage\n");
                    }
                    for hint in &plan.library {
                        out.push_str(&format!(
                            "    library: {} p{} \"{}\" (matched: {})\n",
                            hint.document,
                            hint.page,
                            hint.quote,
                            hint.matched.join(", ")
                        ));
                    }
                }
            }
            for cite in &row.code {
                out.push_str(&format!(
                    "    code: {}:{} {}\n",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                ));
            }
            for cite in &row.tests {
                out.push_str(&format!(
                    "    coverage: {}:{} {}\n",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                ));
            }
            for cite in &row.contracts {
                out.push_str(&format!(
                    "    contract: {}:{} {}\n",
                    cite.source.display(),
                    cite.line,
                    cite.detail
                ));
            }
        }
        if !self.changes.is_empty() {
            out.push_str(&rheo_code::proposal::ChangeSet::new(self.changes.clone()).render());
        }
        if !self.oracle_labels().is_empty() {
            out.push_str(&format!("oracle: {}\n", self.oracle_labels().join("; ")));
        }
        if let Some(plan) = &self.test_plan {
            let cases = plan
                .get("cases")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(1);
            out.push_str(&format!("test plan: {cases} case(s)\n"));
        }
        if let Some(report) = &self.test_report_text {
            out.push_str(report);
            if !report.ends_with('\n') {
                out.push('\n');
            }
        }
        if let Some(path) = &self.test_report_path {
            out.push_str(&format!("test report: {}\n", path.display()));
        }
        match &self.receipt {
            Some(receipt) => {
                out.push_str(&format!(
                    "receipt: applied {}; files {}; oracle {}\n",
                    receipt.applied.join(", "),
                    receipt
                        .files
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    receipt.oracle.join("; ")
                ));
            }
            None => out.push_str(&format!("receipt: none ({})\n", self.status)),
        }
        for message in &self.clarifications {
            out.push_str(&format!("clarify: {message}\n"));
        }
        for message in &self.refusals {
            out.push_str(&format!("refusal: {message}\n"));
        }
        if let Some(construction) = &self.construction {
            out.push_str(&format!(
                "construction: {} shape={} surface={} roles={}\n",
                construction["name"].as_str().unwrap_or(""),
                construction["shape_id"].as_str().unwrap_or(""),
                construction["surface"].as_str().unwrap_or(""),
                construction["roles"]
                    .as_array()
                    .map(|roles| roles
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(","))
                    .unwrap_or_default()
            ));
        }
        if let Some(model_id) = &self.model_id {
            out.push_str(&format!("model: {model_id}\n"));
            for shape in &self.model_shapes {
                out.push_str(&format!(
                    "  shape {} {} {} ({})\n",
                    shape["file"].as_str().unwrap_or(""),
                    shape["scheme"].as_str().unwrap_or(""),
                    shape["shape_id"].as_str().unwrap_or(""),
                    if shape["known"].as_bool().unwrap_or(false) {
                        "known"
                    } else {
                        "unknown"
                    }
                ));
            }
        }
        out
    }

    fn oracle_labels(&self) -> Vec<String> {
        self.changes
            .iter()
            .map(|change| change.oracle.label())
            .collect()
    }
}

fn citation_json(citation: &Citation) -> Value {
    json!({
        "file": citation.file.display().to_string(),
        "line": citation.line,
        "sentence": citation.sentence,
    })
}

fn citations_json(citations: &[ReviewCitation]) -> Vec<Value> {
    citations
        .iter()
        .map(|citation| {
            json!({
                "source": citation.source.display().to_string(),
                "line": citation.line,
                "detail": citation.detail,
            })
        })
        .collect()
}

fn oracle_command(oracle: &Oracle) -> Option<&str> {
    match oracle {
        Oracle::Command(command) => Some(command),
        Oracle::Postcondition { .. } | Oracle::Refused(_) => None,
    }
}

fn change_json(change: &Change) -> Value {
    json!({
        "id": change.id,
        "kind": change.kind.label(),
        "spec": citation_json(&change.spec),
        "code": citation_json(&change.code),
        "basis": change.basis.label(),
        "oracle": change.oracle.label(),
        "oracle_command": oracle_command(&change.oracle),
        "before_hashes": change.before_hashes.iter().map(|(path, hash)| {
            (path.display().to_string(), json!(hash))
        }).collect::<serde_json::Map<String, Value>>(),
        "files": change.files.iter().map(|file| file.path.display().to_string()).collect::<Vec<_>>(),
        "diff": change.diff,
    })
}

fn prompt_review(feature: FeatureSpec) -> FeatureReviewReport {
    let (status, count) = match feature.status {
        FeatureStatus::Missing => (ReviewStatus::Missing, "missing"),
        FeatureStatus::Ambiguous | FeatureStatus::Defined => (ReviewStatus::Ambiguous, "ambiguous"),
    };
    let reason = feature
        .reason
        .clone()
        .or_else(|| Some("the feature prompt is not defined".to_string()));
    let mut counts = ReviewCounts {
        features: 1,
        ..ReviewCounts::default()
    };
    if count == "missing" {
        counts.missing = 1;
    } else {
        counts.ambiguous = 1;
    }
    FeatureReviewReport {
        rows: vec![FeatureReview {
            feature,
            status,
            code: Vec::new(),
            tests: Vec::new(),
            contracts: Vec::new(),
            reason,
        }],
        counts,
        view: None,
    }
}

fn review_prompt(root: &Path, text: &str) -> (FeatureSpec, FeatureReviewReport) {
    let feature = parse_prompt(text);
    if feature.status == FeatureStatus::Defined {
        let report = review_document(root, "<prompt>", text);
        if report.rows.len() == 1 {
            return (feature, report);
        }
        let review = FeatureReview {
            feature: feature.clone(),
            status: ReviewStatus::Ambiguous,
            code: Vec::new(),
            tests: Vec::new(),
            contracts: Vec::new(),
            reason: Some("the prompt did not parse as one feature row".to_string()),
        };
        return (
            feature,
            FeatureReviewReport {
                rows: vec![review],
                counts: ReviewCounts {
                    features: 1,
                    ambiguous: 1,
                    ..ReviewCounts::default()
                },
                view: None,
            },
        );
    }
    let report = prompt_review(feature.clone());
    (feature, report)
}

fn reuse_broken_change(
    root: &Path,
    row: &FeatureReview,
    feature: &FeatureSpec,
) -> Option<(Change, crate::api_reuse::ReuseProposal)> {
    let cite = row.code.first()?;
    let file = if cite.source.is_file() {
        cite.source.clone()
    } else {
        root.join(&cite.source)
    };
    if !file.is_file() {
        return None;
    }
    let name = cite.detail.trim();
    if name.is_empty() {
        return None;
    }
    let goal = format!(
        "{} {} {} {}",
        feature.claim,
        feature.inputs.join(" "),
        feature.outputs.join(" "),
        feature.acceptance.join(" ")
    );
    let proposal = crate::api_reuse::propose(root, &file, name, &goal)
        .ok()
        .flatten()?;
    let root_canon = std::fs::canonicalize(root).ok()?;
    let file_canon = std::fs::canonicalize(&file).ok()?;
    let relative = file_canon.strip_prefix(&root_canon).ok()?.to_path_buf();
    let change = Change::new(
        Kind::Update,
        feature.span.clone(),
        Citation::new(
            relative.clone(),
            cite.line,
            format!("calls existing {}", proposal.reused_apis.join(", ")),
        ),
        format!(
            "reuse existing utility: {}",
            proposal.reused_apis.join(", ")
        ),
        ProposalBasis::Inferred,
        Default::default(),
        Oracle::Command("cargo test --quiet".to_string()),
    )
    .with_files(vec![FileChange {
        path: relative,
        before: Some(proposal.before.clone()),
        after: Some(proposal.after.clone()),
    }]);
    Some((change, proposal))
}

fn should_lookup_gap(gap: &str) -> bool {
    let lower = gap.to_ascii_lowercase();
    lower.contains("missing")
        || lower.contains("not buildable")
        || lower.contains("not declared")
        || lower.contains("no deterministic backend")
}

fn record_generate_outcome(
    source: &str,
    status: &str,
    witness: &str,
    active_forms: &BTreeSet<String>,
    connectors: &BTreeSet<String>,
    causal_targets: &BTreeSet<String>,
    artifacts: Vec<String>,
) {
    let mut draft = rheo_host::outcome::OutcomeDraft::new(
        "generate",
        format!("generate:{source}"),
        status,
        witness,
    )
    .with_forms(active_forms.iter().cloned().collect())
    .with_connectors(connectors.iter().cloned().collect())
    .with_artifacts(artifacts);
    if status != "verified" && !causal_targets.is_empty() {
        draft = draft.with_revision_targets(causal_targets.iter().cloned().collect());
    }
    let model_dir = rheo_host::model::model_dir(None).ok();
    let _ = rheo_host::outcome::record_outcome(model_dir.as_deref(), draft);
}

pub(crate) fn run_generate(
    root: &Path,
    input: Input,
    write: bool,
) -> Result<GenerationReport, String> {
    let (mut text, label, source_kind, mut review) = match &input {
        Input::Document { path, label } => {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let review = review_document(root, label, &text);
            (text, label.clone(), "document", review)
        }
        Input::Prompt(prompt) => {
            let (_, review) = review_prompt(root, prompt);
            (prompt.clone(), "<prompt>".to_string(), "prompt", review)
        }
    };

    // V21.4: if a prose prompt names an existing function/file and matches a
    // learned `code_form`, synthesize a contract-preserving preview or inject
    // the grounded `Feature:` spec instead of asking for boilerplate.
    if source_kind == "prompt" {
        let model_dir = rheo_host::privacy::model_dir_for(Some(root));
        if let Some(outcome) =
            rheo_host::holon_kernel::evaluate(&rheo_host::holon_kernel::TurnInput {
                prompt: &text,
                source: None,
                root,
                model_dir: model_dir.as_deref(),
                party: "generate",
                allow_write: write,
            })
        {
            if let Some(preview) = outcome
                .payload
                .get("synthesized_preview")
                .filter(|value| !value.is_null())
                .cloned()
            {
                return Ok(GenerationReport {
                    status: "preview",
                    source_kind: "prompt",
                    source: text,
                    root: root.to_path_buf(),
                    review,
                    plans: Vec::new(),
                    changes: Vec::new(),
                    plan_id: None,
                    plan_hash: None,
                    plan: None,
                    clarifications: Vec::new(),
                    refusals: Vec::new(),
                    receipt: None,
                    model_id: None,
                    model_shapes: Vec::new(),
                    construction: None,
                    test_plan: None,
                    test_report: None,
                    test_report_text: None,
                    test_report_path: None,
                    synthesized: Some(preview),
                });
            } else if let Some(spec_prompt) = outcome
                .payload
                .pointer("/inferred_spec/generate_code_prompt")
                .and_then(Value::as_str)
                .filter(|spec| !spec.trim().is_empty())
            {
                text = spec_prompt.to_string();
                review = review_prompt(root, &text).1;
            }
        }
    }

    let mut plans = Vec::new();
    let mut changes = Vec::new();
    let mut clarifications = Vec::new();
    let mut refusals = Vec::new();
    let mut planned_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut library_cache: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut construction_plan: Option<Value> = None;
    let mut construction_mode = false;
    let mut planned_tests: Vec<rheo_code::test_plan::TestPlan> = Vec::new();
    let mut active_forms: BTreeSet<String> = BTreeSet::new();
    let mut connectors: BTreeSet<String> = BTreeSet::new();
    let mut causal_targets: BTreeSet<String> = BTreeSet::new();

    let construction = if rheo_code::fidelity::request_gap(&text).is_some() {
        Ok(None)
    } else {
        construction_attempt(root, &text, &label)
    };
    match construction {
        Ok(Some(attempt)) => {
            construction_mode = true;
            construction_plan = Some(attempt.plan);
            review = attempt.review;
            active_forms.extend(attempt.generation.active_forms.iter().cloned());
            connectors.extend(attempt.generation.connectors.iter().cloned());
            causal_targets.extend(attempt.generation.revision_targets());
            plans.push(FeaturePlan {
                ready: true,
                gap: None,
                derived: attempt.generation.derived,
                templated: attempt.generation.templated,
                library_checked: false,
                library: Vec::new(),
                reused_apis: Vec::new(),
                imports_added: Vec::new(),
                custom_lines: 0,
                custom_lines_saved: 0,
            });
            if let Some(plan) = attempt.generation.test_plan.clone() {
                planned_tests.push(plan);
            }
            changes.extend(attempt.generation.changes);
        }
        Ok(None) => {
            if source_kind == "prompt" && !text.contains("Feature:") && !text.contains("feature:") {
                match build_attempt(&text, &label) {
                    Ok(Some(attempt)) => {
                        construction_mode = true;
                        construction_plan = Some(attempt.plan);
                        review = attempt.review;
                        active_forms.extend(attempt.generation.active_forms.iter().cloned());
                        connectors.extend(attempt.generation.connectors.iter().cloned());
                        causal_targets.extend(attempt.generation.revision_targets());
                        plans.push(FeaturePlan {
                            ready: true,
                            gap: None,
                            derived: attempt.generation.derived,
                            templated: attempt.generation.templated,
                            library_checked: false,
                            library: Vec::new(),
                            reused_apis: Vec::new(),
                            imports_added: Vec::new(),
                            custom_lines: 0,
                            custom_lines_saved: 0,
                        });
                        if let Some(plan) = attempt.generation.test_plan.clone() {
                            planned_tests.push(plan);
                        }
                        changes.extend(attempt.generation.changes);
                    }
                    Ok(None) => {}
                    Err(reason) => {
                        let gap = reason.clone();
                        refusals.push(reason);
                        if review.rows.is_empty() {
                            review = review_prompt(root, &text).1;
                        }
                        plans.push(FeaturePlan {
                            ready: false,
                            gap: Some(gap),
                            derived: Vec::new(),
                            templated: Vec::new(),
                            library_checked: false,
                            library: Vec::new(),
                            reused_apis: Vec::new(),
                            imports_added: Vec::new(),
                            custom_lines: 0,
                            custom_lines_saved: 0,
                        });
                        construction_mode = true;
                    }
                }
            }
        }
        Err(reason) => {
            let gap = reason.clone();
            refusals.push(reason);
            let plan = FeaturePlan {
                ready: false,
                gap: Some(gap),
                derived: Vec::new(),
                templated: Vec::new(),
                library_checked: false,
                library: Vec::new(),
                reused_apis: Vec::new(),
                imports_added: Vec::new(),
                custom_lines: 0,
                custom_lines_saved: 0,
            };
            if review.rows.is_empty() {
                review = review_prompt(root, &text).1;
            }
            plans.push(plan);
            construction_mode = true;
        }
    }
    let _ = construction_mode;

    if construction_mode {
        // The construction-shape path owns the request; no generic feature
        // generation runs beside it.
    } else if review
        .rows
        .iter()
        .any(|row| row.feature.status != FeatureStatus::Defined)
    {
        for row in &review.rows {
            let reason = row
                .reason
                .clone()
                .or_else(|| row.feature.reason.clone())
                .unwrap_or_else(|| format!("feature is {}", row.feature.status.label()));
            if row.feature.status != FeatureStatus::Defined {
                clarifications.push(format!(
                    "clarify the feature {}: `{}`: {reason}",
                    if source_kind == "document" {
                        "document"
                    } else {
                        "prompt"
                    },
                    if row.feature.claim.is_empty() {
                        "(missing claim)"
                    } else {
                        &row.feature.claim
                    }
                ));
            }
            plans.push(FeaturePlan {
                ready: false,
                gap: Some(reason),
                derived: Vec::new(),
                templated: Vec::new(),
                library_checked: false,
                library: Vec::new(),
                reused_apis: Vec::new(),
                imports_added: Vec::new(),
                custom_lines: 0,
                custom_lines_saved: 0,
            });
        }
        return Ok(GenerationReport {
            status: "clarify",
            source_kind,
            source: label,
            root: root.to_path_buf(),
            review,
            plans,
            plan_id: None,
            plan_hash: None,
            plan: None,
            changes,
            clarifications,
            refusals,
            receipt: None,
            model_id: None,
            model_shapes: Vec::new(),
            construction: None,
            test_plan: None,
            test_report: None,
            test_report_text: None,
            test_report_path: None,
            synthesized: None,
        });
    } else {
        for row in &review.rows {
            if row.status == ReviewStatus::Implemented {
                plans.push(FeaturePlan {
                    ready: false,
                    gap: None,
                    derived: Vec::new(),
                    templated: Vec::new(),
                    library_checked: false,
                    library: Vec::new(),
                    reused_apis: Vec::new(),
                    imports_added: Vec::new(),
                    custom_lines: 0,
                    custom_lines_saved: 0,
                });
                continue;
            }
            if row.status == ReviewStatus::Broken
                && let Some((change, proposal)) = reuse_broken_change(root, row, &row.feature)
            {
                let mut conflict = false;
                for file in &change.files {
                    if planned_paths.contains(&file.path) {
                        conflict = true;
                    }
                }
                if !conflict {
                    for file in &change.files {
                        planned_paths.insert(file.path.clone());
                    }
                    changes.push(change);
                    plans.push(FeaturePlan {
                        ready: true,
                        gap: None,
                        derived: Vec::new(),
                        templated: Vec::new(),
                        library_checked: false,
                        library: Vec::new(),
                        reused_apis: proposal.reused_apis,
                        imports_added: proposal.imports_added,
                        custom_lines: proposal.custom_lines,
                        custom_lines_saved: proposal.custom_lines_saved,
                    });
                    continue;
                }
            }
            if row.status == ReviewStatus::Ambiguous
                && let Some(reason) = &row.reason
            {
                plans.push(FeaturePlan {
                    ready: false,
                    gap: Some(reason.clone()),
                    derived: Vec::new(),
                    templated: Vec::new(),
                    library_checked: false,
                    library: Vec::new(),
                    reused_apis: Vec::new(),
                    imports_added: Vec::new(),
                    custom_lines: 0,
                    custom_lines_saved: 0,
                });
                continue;
            }
            let generation =
                generate_feature_with_learned(&row.feature, &crate::library::learned_context());
            if !generation.ready() {
                let gap = generation
                    .gap
                    .clone()
                    .unwrap_or_else(|| "the feature has no deterministic backend".to_string());
                let (library_checked, library) = if should_lookup_gap(&gap) {
                    passages_for(&row.feature.claim, Some(&gap), 3, &mut library_cache)
                } else {
                    (false, Vec::new())
                };
                plans.push(FeaturePlan {
                    ready: false,
                    gap: Some(gap),
                    derived: generation.derived,
                    templated: generation.templated,
                    library_checked,
                    library,
                    reused_apis: Vec::new(),
                    imports_added: Vec::new(),
                    custom_lines: 0,
                    custom_lines_saved: 0,
                });
                continue;
            }
            let mut conflict = None;
            for change in &generation.changes {
                for file in &change.files {
                    if root.join(&file.path).exists() {
                        conflict = Some(format!(
                            "generated target `{}` already exists; codegen never overwrites it",
                            file.path.display()
                        ));
                    } else if planned_paths.contains(&file.path) {
                        conflict = Some(format!(
                            "generated target `{}` is already planned by another feature",
                            file.path.display()
                        ));
                    }
                }
            }
            if let Some(gap) = conflict {
                refusals.push(format!(
                    "{}:{} `{}`: {gap}",
                    row.feature.span.file.display(),
                    row.feature.span.line,
                    row.feature.claim
                ));
                plans.push(FeaturePlan {
                    ready: false,
                    gap: Some(gap),
                    derived: generation.derived,
                    templated: generation.templated,
                    library_checked: false,
                    library: Vec::new(),
                    reused_apis: Vec::new(),
                    imports_added: Vec::new(),
                    custom_lines: 0,
                    custom_lines_saved: 0,
                });
                continue;
            }
            if let Some(plan) = generation.test_plan.clone() {
                planned_tests.push(plan);
            }
            active_forms.extend(generation.active_forms.iter().cloned());
            connectors.extend(generation.connectors.iter().cloned());
            causal_targets.extend(generation.revision_targets());
            for change in &generation.changes {
                for file in &change.files {
                    planned_paths.insert(file.path.clone());
                }
            }
            changes.extend(generation.changes);
            plans.push(FeaturePlan {
                ready: true,
                gap: None,
                derived: generation.derived,
                templated: generation.templated,
                library_checked: false,
                library: Vec::new(),
                reused_apis: Vec::new(),
                imports_added: Vec::new(),
                custom_lines: 0,
                custom_lines_saved: 0,
            });
        }
    }

    let test_plan_json = match planned_tests.len() {
        0 => None,
        1 => Some(planned_tests[0].to_json()),
        _ => Some(Value::Array(
            planned_tests.iter().map(|plan| plan.to_json()).collect(),
        )),
    };
    let status;
    let mut receipt = None;
    let mut plan_id = None;
    let mut plan_hash = None;
    let mut plan_json = None;
    let mut test_report_json: Option<Value> = None;
    let mut test_report_text: Option<String> = None;
    let mut test_report_path: Option<PathBuf> = None;
    if !changes.is_empty() {
        if changes.iter().any(|change| change.kind == Kind::Delete) {
            status = "refused";
            refusals
                .push("delete: codegen never deletes; optimize is the deletion path".to_string());
        } else {
            let plan = crate::plan::ChangePlan::new(changes.clone());
            plan_id = Some(plan.plan_id.clone());
            plan_hash = Some(plan.plan_hash.clone());
            plan_json = Some(plan.preview_json(root));
            if write {
                if root.exists() && !root.is_dir() {
                    return Err(format!("--root is not a directory: {}", root.display()));
                }
                std::fs::create_dir_all(root)
                    .map_err(|error| format!("--root {}: {error}", root.display()))?;
                let expected = plan.plan_hash.clone();
                let paths: Vec<String> = changes
                    .iter()
                    .flat_map(|change| change.files.iter())
                    .map(|file| file.path.display().to_string())
                    .collect();
                let command = changes
                    .iter()
                    .map(|change| match &change.oracle {
                        Oracle::Command(command) => Some(command.clone()),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>();
                let single = match command {
                    Some(mut commands) if !commands.is_empty() => {
                        commands.sort();
                        commands.dedup();
                        (commands.len() == 1).then(|| commands.remove(0))
                    }
                    _ => None,
                };
                if !planned_tests.is_empty() && single.is_none() {
                    return Err(
                        "test plan needs one covering oracle command (got mixed oracles)"
                            .to_string(),
                    );
                }
                let reports = std::cell::RefCell::new(Vec::new());
                let report_paths = std::cell::RefCell::new(Vec::new());
                let check_plans = |after_root: &Path| -> Result<(), String> {
                    let runner = rheo_host::test_runner::TestRunner::new(after_root);
                    let mut collected = Vec::new();
                    let mut paths_written = Vec::new();
                    for test_plan in &planned_tests {
                        let report = runner.run(test_plan)?;
                        let path = runner.write_report(&report)?;
                        paths_written.push(path);
                        if report.status() != rheo_code::test_plan::CaseStatus::Matched {
                            return Err(format!("test plan failed\n{}", report.render_text()));
                        }
                        collected.push(report);
                    }
                    *reports.borrow_mut() = collected;
                    *report_paths.borrow_mut() = paths_written;
                    Ok(())
                };
                let result = match single {
                    Some(command) => {
                        let spec = rheo_host::witness::OracleSpec::shell(
                            "generate",
                            "project",
                            command,
                            paths,
                            rheo_host::witness::BaselinePolicy::Strict,
                            rheo_host::witness::RedRequirement::NotRequired,
                        );
                        if planned_tests.is_empty() {
                            crate::plan::apply_with_witness(
                                &plan,
                                root,
                                None,
                                Some(&expected),
                                &BTreeSet::new(),
                                &spec,
                                Some(&[]),
                            )
                        } else {
                            crate::plan::apply_with_witness_and_check(
                                &plan,
                                root,
                                None,
                                Some(&expected),
                                &BTreeSet::new(),
                                &spec,
                                Some(&[]),
                                &check_plans,
                            )
                        }
                    }
                    _ => crate::plan::apply(
                        &plan,
                        root,
                        None,
                        Some(&expected),
                        &BTreeSet::new(),
                        |change| run_oracle(root, change),
                    ),
                };
                match result {
                    Ok(applied) => {
                        status = "written";
                        let collected = reports.borrow().clone();
                        let first_plan = planned_tests.first().cloned();
                        let first_report_path = report_paths.borrow().first().cloned();
                        let plan_digest = first_plan.as_ref().map(|plan| plan.id());
                        let report_digest = collected.first().map(|report| report.stable_digest());
                        if !collected.is_empty() {
                            test_report_json = Some(if collected.len() == 1 {
                                collected[0].to_json()
                            } else {
                                Value::Array(
                                    collected.iter().map(|report| report.to_json()).collect(),
                                )
                            });
                            test_report_text = Some(
                                collected
                                    .iter()
                                    .map(|report| report.render_text())
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                            test_report_path = first_report_path.clone();
                        }
                        {
                            let receipt_path = &applied.receipt;
                            if let Ok(text) = std::fs::read_to_string(receipt_path)
                                && let Ok(mut record) = serde_json::from_str::<Value>(&text)
                            {
                                if let Some(plan) = &first_plan {
                                    record["test_plan_digest"] = json!(plan.id());
                                    record["test_plan"] = plan.to_json();
                                }
                                if let Some(digest) = &report_digest {
                                    record["test_report_digest"] = json!(digest);
                                }
                                if let Some(path) = &first_report_path {
                                    record["test_report_path"] = json!(path.display().to_string());
                                }
                                if let Ok(patched) = serde_json::to_string_pretty(&record) {
                                    let _ = std::fs::write(receipt_path, patched);
                                }
                            }
                        }
                        let receipt_path = applied.receipt.clone();
                        let applied_files = applied.files.clone();
                        let applied_rows = applied.rows.clone();
                        receipt = Some(WriteReceipt {
                            applied: applied.rows,
                            files: applied.files,
                            oracle: changes
                                .iter()
                                .map(|change| format!("passed {}", change.oracle.label()))
                                .collect(),
                            plan_id: applied.plan_id,
                            plan_hash: applied.plan_hash,
                            receipt: Some(applied.receipt.clone()),
                            test_plan_digest: plan_digest.clone(),
                            test_report_digest: report_digest.clone(),
                            test_report_path: first_report_path,
                        });
                        let witness = report_digest
                            .as_deref()
                            .map(|digest| format!("test_report:{digest}"))
                            .unwrap_or_else(|| {
                                format!(
                                    "receipt:{:016x}",
                                    std::fs::read_to_string(&receipt_path)
                                        .map(|text| rheo_effect::document_hash(&text))
                                        .unwrap_or_default()
                                )
                            });
                        let artifacts: Vec<String> = applied_rows
                            .iter()
                            .map(|row| format!("row:{row}"))
                            .chain(
                                applied_files
                                    .iter()
                                    .map(|path| format!("file:{}", path.display())),
                            )
                            .collect();
                        record_generate_outcome(
                            &label,
                            "verified",
                            &witness,
                            &active_forms,
                            &connectors,
                            &causal_targets,
                            artifacts,
                        );
                        // The receipt describes the tree after the gate wrote it.
                        review = review_document(root, &label, &text);
                        for (row, plan) in review.rows.iter().zip(&mut plans) {
                            if row.status == ReviewStatus::Implemented && !plan.ready {
                                plan.gap = None;
                            }
                        }
                    }
                    Err(refusal) => {
                        status = "refused";
                        let witness = format!(
                            "generate_refusal:{}:{}",
                            refusal.code,
                            rheo_host::learn::short_digest(&refusal.detail)
                        );
                        let artifacts: Vec<String> = changes
                            .iter()
                            .flat_map(|change| change.files.iter())
                            .map(|file| format!("file:{}", file.path.display()))
                            .collect();
                        record_generate_outcome(
                            &label,
                            if refusal.code == "oracle" {
                                "restored"
                            } else {
                                "refused"
                            },
                            &witness,
                            &active_forms,
                            &connectors,
                            &causal_targets,
                            artifacts,
                        );
                        refusals.push(format!("{}: {}", refusal.code, refusal.detail));
                    }
                }
            } else {
                status = "preview";
            }
        }
    } else if review
        .rows
        .iter()
        .all(|row| row.status == ReviewStatus::Implemented)
    {
        status = "no_changes";
    } else {
        status = "refused";
        if refusals.is_empty() {
            for (row, plan) in review.rows.iter().zip(&plans) {
                if row.status == ReviewStatus::Implemented {
                    continue;
                }
                if let Some(gap) = &plan.gap {
                    refusals.push(format!(
                        "{}:{} `{}`: {gap}",
                        row.feature.span.file.display(),
                        row.feature.span.line,
                        row.feature.claim
                    ));
                }
            }
        }
        if refusals.is_empty() {
            refusals.push("no feature produced a deterministic change".to_string());
        }
    }

    let (model_id, model_shapes) = project_generated_shapes(root, &changes);
    Ok(GenerationReport {
        status,
        source_kind,
        source: label,
        root: root.to_path_buf(),
        review,
        plans,
        plan_id,
        plan_hash,
        plan: plan_json,
        changes,
        clarifications,
        refusals,
        receipt,
        model_id,
        model_shapes,
        construction: construction_plan,
        test_plan: test_plan_json,
        test_report: test_report_json,
        test_report_text,
        test_report_path,
        synthesized: None,
    })
}

/// Project generated/changed code shapes against the local model. Proposal
/// only: the codegen rows, oracle, and ChangePlan gate are unchanged.
fn project_generated_shapes(root: &Path, changes: &[Change]) -> (Option<String>, Vec<Value>) {
    let Ok(dir) = rheo_host::model::model_dir(None) else {
        return (None, Vec::new());
    };
    let Ok(Some(model)) = rheo_host::model::load(&dir) else {
        return (None, Vec::new());
    };
    let mut shapes = Vec::new();
    for change in changes {
        for file in &change.files {
            let Some(after) = &file.after else {
                continue;
            };
            let path = root.join(&file.path);
            let Ok(matches) = rheo_host::model::match_source_shapes(&path, after, &model) else {
                continue;
            };
            for item in matches {
                shapes.push(json!({
                    "file": file.path.display().to_string(),
                    "locator": item.locator,
                    "scheme": item.scheme,
                    "shape_id": item.shape_id,
                    "known": item.known,
                    "witnesses": item.witnesses,
                    "relations": item.relations,
                    "slots": item.slots,
                }));
            }
        }
    }
    if shapes.is_empty() {
        (None, Vec::new())
    } else {
        (Some(model.model_id), shapes)
    }
}

struct ConstructionAttempt {
    review: FeatureReviewReport,
    generation: rheo_code::generator::Generation,
    plan: Value,
}

fn build_attempt(text: &str, source: &str) -> Result<Option<ConstructionAttempt>, String> {
    let Some(request) = crate::code_prompts::strip_build_request(text) else {
        return Ok(None);
    };
    let (program, typescript) = match crate::code_prompts::assemble_request_program(request) {
        Ok(assembled) => assembled,
        Err(reason) if reason.contains("a plan needs a grid") => return Ok(None),
        Err(reason) => return Err(reason),
    };
    let files: Vec<FileChange> = program
        .files
        .iter()
        .map(|(path, source)| FileChange {
            path: PathBuf::from(path),
            before: None,
            after: Some(source.clone()),
        })
        .collect();
    let first = files
        .first()
        .map(|file| file.path.clone())
        .unwrap_or_else(|| PathBuf::from("src/lib.rs"));
    let diff = files
        .iter()
        .map(|file| format!("new file {}", file.path.display()))
        .collect::<Vec<_>>()
        .join("\n");
    let oracle_cmd = if typescript {
        "node --test"
    } else {
        "cargo test --quiet"
    };
    let oracle = rheo_code::proposal::Oracle::Command(oracle_cmd.to_string());
    let claim = text.lines().next().unwrap_or(text).trim().to_string();
    let feature = FeatureSpec::defined(
        source,
        1,
        &claim,
        vec!["prompt request".to_string()],
        vec!["generated program".to_string()],
        vec!["generated suite passes".to_string()],
    );
    let change = Change::new(
        Kind::Generate,
        feature.span.clone(),
        Citation::new(first, 0, "generated program from build prompt".to_string()),
        diff,
        ProposalBasis::Inferred,
        Default::default(),
        oracle,
    )
    .with_files(files);
    let review = FeatureReviewReport {
        rows: vec![FeatureReview {
            feature: feature.clone(),
            status: ReviewStatus::Missing,
            code: vec![ReviewCitation {
                source: change.code.file.clone(),
                line: change.code.line,
                detail: change.code.sentence.clone(),
            }],
            tests: Vec::new(),
            contracts: Vec::new(),
            reason: None,
        }],
        counts: ReviewCounts {
            features: 1,
            defined: 1,
            missing: 1,
            ..ReviewCounts::default()
        },
        view: None,
    };
    let active_forms = program.participation.active.clone();
    let connectors: Vec<String> = program
        .derived
        .iter()
        .filter_map(|item| item.strip_prefix("order_contract:").map(str::to_string))
        .collect();
    let causal_targets = program.causal_targets();
    let generation = rheo_code::generator::Generation {
        feature_id: feature.id.clone(),
        changes: vec![change],
        derived: program.derived,
        templated: program.templated,
        gap: None,
        test_plan: None,
        active_forms,
        connectors,
        causal_targets,
        realization: None,
    };
    let plan_json = json!({
        "kind": "build_request",
        "request": request,
        "typescript": typescript,
        "derived": generation.derived,
        "templated": generation.templated,
    });
    Ok(Some(ConstructionAttempt {
        review,
        generation,
        plan: plan_json,
    }))
}

fn construction_attempt(
    root: &Path,
    text: &str,
    source: &str,
) -> Result<Option<ConstructionAttempt>, String> {
    let Ok(dir) = rheo_host::model::model_dir(None) else {
        return Ok(None);
    };
    let Ok(Some(model)) = rheo_host::model::load(&dir) else {
        return Ok(None);
    };
    let Some(shape) = model.shapes.iter().find(|shape| {
        shape.scheme == "construction"
            && shape.pattern.get("name").and_then(Value::as_str) == Some("game_loop")
    }) else {
        return Ok(None);
    };
    let bindings: Vec<String> = model
        .surface_bindings
        .iter()
        .filter(|binding| binding.get("shape").and_then(Value::as_str) == Some(shape.id.as_str()))
        .filter_map(|binding| {
            binding
                .get("surface")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .collect();
    let plan = match rheo_code::construction::match_game_loop_request(
        text,
        &shape.id,
        shape
            .pattern
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(""),
        &shape.slots,
        &shape.constraints,
        &bindings,
    )? {
        Some(plan) => plan,
        None => return Ok(None),
    };
    let program = rheo_code::construction::generate_game_loop(&plan, text)?;
    let files: Vec<FileChange> = program
        .files
        .iter()
        .map(|(path, source)| FileChange {
            path: PathBuf::from(path),
            before: None,
            after: Some(source.clone()),
        })
        .collect();
    let first = files
        .first()
        .map(|file| file.path.clone())
        .unwrap_or_else(|| PathBuf::from("src/lib.rs"));
    let diff = files
        .iter()
        .map(|file| format!("new file {}", file.path.display()))
        .collect::<Vec<_>>()
        .join("\n");
    let oracle = rheo_code::proposal::Oracle::Command("cargo test --quiet".to_string());
    let claim = text.lines().next().unwrap_or(text).trim().to_string();
    let feature = FeatureSpec::defined(
        source,
        1,
        &claim,
        vec!["controller input".to_string()],
        vec!["game state".to_string()],
        vec![
            "input changes state".to_string(),
            "resolution runs once per tick".to_string(),
            "render observes post-resolution state".to_string(),
        ],
    );
    let change = Change::new(
        Kind::Generate,
        feature.span.clone(),
        Citation::new(
            first,
            0,
            format!("generated `{}` construction shape", plan.name),
        ),
        diff,
        ProposalBasis::Inferred,
        Default::default(),
        oracle,
    )
    .with_files(files);
    let review = FeatureReviewReport {
        rows: vec![FeatureReview {
            feature: feature.clone(),
            status: ReviewStatus::Missing,
            code: vec![ReviewCitation {
                source: change.code.file.clone(),
                line: change.code.line,
                detail: change.code.sentence.clone(),
            }],
            tests: vec![ReviewCitation {
                source: PathBuf::from("src/lib.rs"),
                line: 1,
                detail: "headless tick tests".to_string(),
            }],
            contracts: Vec::new(),
            reason: None,
        }],
        counts: ReviewCounts {
            features: 1,
            defined: 1,
            missing: 1,
            ..ReviewCounts::default()
        },
        view: None,
    };
    let active_forms = program.participation.active.clone();
    let connectors: Vec<String> = program
        .derived
        .iter()
        .filter_map(|item| item.strip_prefix("order_contract:").map(str::to_string))
        .collect();
    let causal_targets = program.causal_targets();
    let generation = rheo_code::generator::Generation {
        feature_id: feature.id.clone(),
        changes: vec![change],
        derived: program.derived,
        templated: program.templated,
        gap: None,
        test_plan: None,
        active_forms,
        connectors,
        causal_targets,
        realization: None,
    };
    let plan_json = json!({
        "shape_id": plan.shape_id,
        "name": plan.name,
        "slots": plan.slots,
        "constraints": plan.constraints,
        "roles": plan.roles,
        "surface": plan.surface,
        "model_id": model.model_id,
    });
    let _ = root;
    Ok(Some(ConstructionAttempt {
        review,
        generation,
        plan: plan_json,
    }))
}

fn resolve_document(root: &Path, candidate: &str) -> Result<Input, String> {
    let direct = PathBuf::from(candidate);
    if direct.is_file() {
        return Ok(Input::Document {
            path: direct,
            label: candidate.to_string(),
        });
    }
    let under_root = root.join(candidate);
    if under_root.is_file() {
        return Ok(Input::Document {
            path: under_root,
            label: candidate.to_string(),
        });
    }
    Err(format!("generate: document not found: {candidate}"))
}

fn looks_like_path(arg: &str) -> bool {
    if arg.contains('\n') || arg.contains("Feature:") || arg.contains("feature:") {
        return false;
    }
    if arg.contains('/') || arg.contains('\\') {
        return true;
    }
    Path::new(arg)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "md" | "txt" | "rst" | "adoc" | "markdown"
            )
        })
}

fn classify_positional(root: &Path, arg: &str) -> Result<Input, String> {
    let direct = PathBuf::from(arg);
    if direct.is_file() {
        return Ok(Input::Document {
            path: direct,
            label: arg.to_string(),
        });
    }
    let under_root = root.join(arg);
    if under_root.is_file() {
        return Ok(Input::Document {
            path: under_root,
            label: arg.to_string(),
        });
    }
    if looks_like_path(arg) {
        return Err(format!("generate: document not found: {arg}"));
    }
    Ok(Input::Prompt(arg.to_string()))
}

fn print_usage() {
    println!("usage: rheo generate <document|prompt> [--root DIR] [--write] [--json]");
    println!("       rheo generate --document FILE [--root DIR] [--write] [--json]");
    println!("       rheo generate --prompt TEXT [--root DIR] [--write] [--json]");
    println!("       rheo generate --review <document> [--root DIR] [--json]");
    println!("  preview is the default; --write applies the cited Generate rows through the gate");
}

/// One typed generate operation, shared by the CLI and the resident MCP
/// dispatcher.
pub(crate) fn run_operation(
    root: &Path,
    document: Option<&str>,
    prompt: Option<&str>,
    write: bool,
) -> Result<GenerationReport, String> {
    let input = match (document, prompt) {
        (Some(_), Some(_)) => {
            return Err("generate: give one document or prompt, not both".to_string());
        }
        (None, None) => {
            return Err("generate: needs a document or a `Feature:` prompt".to_string());
        }
        (Some(document), None) => resolve_document(root, document)?,
        (None, Some(prompt)) => Input::Prompt(prompt.to_string()),
    };
    run_generate(root, input, write)
}

/// `rheo generate ...` command entry.
pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "--review") {
        return crate::feature_review::review_command(args);
    }
    let mut root = PathBuf::from(".");
    let mut write = false;
    let mut json = false;
    let mut positional: Option<String> = None;
    let mut document: Option<String> = None;
    let mut prompt: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                index += 1;
                root = PathBuf::from(
                    args.get(index)
                        .ok_or("generate: `--root` needs a directory")?,
                );
            }
            "--write" => write = true,
            "--json" => json = true,
            "--document" => {
                index += 1;
                document = Some(
                    args.get(index)
                        .ok_or("generate: `--document` needs a path")?
                        .clone(),
                );
            }
            "--prompt" => {
                index += 1;
                prompt = Some(
                    args.get(index)
                        .ok_or("generate: `--prompt` needs text")?
                        .clone(),
                );
            }
            "--help" | "-h" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                return Err(format!("generate: unexpected `{other}`"));
            }
            other => {
                if positional.is_some() || document.is_some() || prompt.is_some() {
                    return Err(format!("generate: unexpected `{other}`"));
                }
                positional = Some(other.to_string());
            }
        }
        index += 1;
    }
    let inputs = usize::from(document.is_some())
        + usize::from(prompt.is_some())
        + usize::from(positional.is_some());
    if inputs == 0 {
        return Err("generate: needs a document or a `Feature:` prompt".to_string());
    }
    if inputs > 1 {
        return Err("generate: give one document or prompt, not both".to_string());
    }
    let input = if let Some(candidate) = document {
        resolve_document(&root, &candidate)?
    } else if let Some(prompt) = prompt {
        Input::Prompt(prompt)
    } else {
        classify_positional(&root, &positional.expect("positional input"))?
    };
    let report = run_generate(&root, input, write)?;
    if json {
        crate::json_out::print(report.to_json(), &root)?;
    } else {
        print!("{}", report.render_text());
    }
    Ok(if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rheo-generate-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn a_defined_prompt_previews_without_writing_and_writes_through_the_gate() {
        let root = scratch("prompt");
        let prompt = "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: `walls` runs and the suite passes";
        let preview =
            run_generate(&root, Input::Prompt(prompt.to_string()), false).expect("preview");
        assert_eq!(preview.status, "preview");
        assert_eq!(preview.changes.len(), 1);
        assert!(!preview.changes[0].files.is_empty());
        assert!(preview.receipt.is_none());
        assert!(!root.join("Cargo.toml").exists(), "preview must not write");
        let written = run_generate(&root, Input::Prompt(prompt.to_string()), true).expect("write");
        assert_eq!(written.status, "written", "{written:?}");
        assert!(root.join("Cargo.toml").is_file());
        assert!(root.join("src/main.rs").is_file());
        let receipt = written.receipt.expect("receipt");
        assert!(!receipt.applied.is_empty());
        assert!(
            receipt
                .oracle
                .iter()
                .any(|oracle| oracle.contains("cargo test --quiet"))
        );
        assert!(
            written
                .review
                .rows
                .iter()
                .all(|row| row.status == ReviewStatus::Implemented)
        );
        let again = run_generate(&root, Input::Prompt(prompt.to_string()), true).expect("again");
        assert_eq!(again.status, "no_changes", "{again:?}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_ambiguous_prompt_returns_a_clarify_response_and_writes_nothing() {
        let root = scratch("clarify");
        let report = run_generate(
            &root,
            Input::Prompt("build me a game please".to_string()),
            true,
        )
        .expect("clarify");
        assert_eq!(report.status, "clarify");
        assert!(!report.clarifications.is_empty());
        assert!(report.changes.is_empty());
        assert!(!report.ok());
        assert_eq!(fs::read_dir(&root).expect("root").count(), 0);
        let json = report.to_json();
        assert_eq!(json["status"], "clarify");
        assert!(
            json["clarify"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_existing_target_refuses_instead_of_overwriting() {
        let root = scratch("conflict");
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"existing\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(root.join("src/lib.rs"), "pub fn kept() -> i32 { 1 }\n").expect("lib");
        let prompt = "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: `maze` runs and the suite passes";
        let report = run_generate(&root, Input::Prompt(prompt.to_string()), true).expect("refuse");
        assert_eq!(report.status, "refused");
        assert!(report.receipt.is_none());
        assert!(!report.refusals.is_empty());
        assert_eq!(
            fs::read_to_string(root.join("Cargo.toml")).expect("manifest"),
            "[package]\nname = \"existing\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n"
        );
        assert!(!root.join("src/main.rs").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_document_is_an_error() {
        let root = scratch("missing");
        let error = classify_positional(&root, "missing.md").expect_err("missing");
        assert!(error.contains("document not found"), "{error}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn v21_4_generate_grounds_observed_signature_and_synthesizes_preview() {
        let root = scratch("v21-4");
        let models = root.join("models");
        fs::create_dir_all(&models).expect("models");
        rheo_host::holon_router::enfold_source(
            &models,
            "library",
            "library:cache.md",
            "prose",
            "Use a cache keyed by stamp.",
        )
        .expect("prose");
        rheo_host::holon_router::enfold_source(
            &models,
            "alice",
            "session:alice",
            "code",
            "fn helper() { let _ = mtime; let _ = cache; }",
        )
        .expect("code");
        fs::write(
            root.join("SQL.rs"),
            r#"
pub struct Db;
impl Db {
    pub async fn query(&self, sql: &str, params: &str) -> Result<Vec<String>, DbError> {
        Ok(vec![])
    }
}
"#,
        )
        .expect("sql");
        let report = run_generate(
            &root,
            Input::Prompt("add data caching to query method in SQL.rs".to_string()),
            false,
        )
        .expect("preview");
        assert_eq!(report.status, "preview", "{report:?}");
        let preview = report.synthesized.as_ref().expect("synthesized preview");
        let code = preview["preview_code"].as_str().unwrap_or("");
        assert!(code.contains("pub async fn query_cached"), "{code}");
        assert!(code.contains("Result<Vec<String>, DbError>"), "{code}");
        let rendered = report.render_text();
        assert!(
            rendered.contains("synthesized preview (SQL.rs via lookup_or_compute_cache)"),
            "{rendered}"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
