//! Candidate learned-form admission gate.
//!
//! A book-trained form is only admitted after it is instantiated into a plan,
//! assembled, compiled, tested, law-replayed, and exposed to a planted fault.
//!
//! Mutation wording: a **mutant** is a deterministic variant of the generated
//! program with one deliberate semantic defect (here, a changed score step or
//! constant). The **gate kills** the mutant when its tests fail on that fault;
//! a mutant that **survives** means the tests still passed and therefore do not
//! witness the behavior. Every stage records a named refusal or digest on the
//! admission receipt, and admitted receipts can be attached to the manifest.

use crate::model::ShapeManifest;
use crate::test_runner::TestRunner;
use rheo_code::assemble::{GeneratedProgram, assemble};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::learned::{
    LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial,
};
use rheo_reason::program_plan::{ProgramPlan, plan_program_with_learned};
use rheo_reason::template::LearnedTemplate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmissionReceipt {
    pub candidate: String,
    pub source_digest: String,
    /// Last stage reached: `admitted`, or the refusing stage.
    pub stage: String,
    /// `admitted` or `refused`.
    pub status: String,
    pub refused_cause: Option<String>,
    pub changed_output: bool,
    pub generated_digest: Option<String>,
    pub diff: Vec<String>,
    pub test_plan_id: Option<String>,
    pub report_digest: Option<String>,
    pub law_replay_matched: Option<bool>,
    /// Planted faults tested against the generated program.
    pub mutants_total: usize,
    /// Planted faults the gate detected (tests failed); surviving faults block
    /// admission.
    pub mutants_killed: usize,
}

impl AdmissionReceipt {
    fn refused(
        candidate: &str,
        source_digest: &str,
        stage: &str,
        cause: String,
    ) -> Self {
        Self {
            candidate: candidate.to_string(),
            source_digest: source_digest.to_string(),
            stage: stage.to_string(),
            status: "refused".to_string(),
            refused_cause: Some(format!("{stage}: {cause}")),
            changed_output: false,
            generated_digest: None,
            diff: Vec::new(),
            test_plan_id: None,
            report_digest: None,
            law_replay_matched: None,
            mutants_total: 0,
            mutants_killed: 0,
        }
    }

    pub fn admitted(&self) -> bool {
        self.status == "admitted" && self.stage == "admitted"
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.candidate.trim().is_empty() || self.source_digest.trim().is_empty() {
            return Err("shape manifest: form admission needs candidate and source digest".to_string());
        }
        match self.status.as_str() {
            "admitted" => {
                if self.stage != "admitted"
                    || self.refused_cause.is_some()
                    || !self.changed_output
                    || self.generated_digest.is_none()
                    || self.test_plan_id.is_none()
                    || self.report_digest.is_none()
                    || self.law_replay_matched != Some(true)
                    || self.mutants_total == 0
                    || self.mutants_killed != self.mutants_total
                {
                    return Err(format!(
                        "shape manifest: admitted form `{}` has incomplete gate witnesses",
                        self.candidate
                    ));
                }
            }
            "refused" => {
                if self.refused_cause.as_deref().is_none_or(str::is_empty) {
                    return Err(format!(
                        "shape manifest: refused form `{}` has no named cause",
                        self.candidate
                    ));
                }
            }
            other => {
                return Err(format!(
                    "shape manifest: form admission `{}` has unknown status `{other}`",
                    self.candidate
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateForm {
    Form(LearnedForm),
    Spatial(LearnedSpatial),
    Kinetic(LearnedKinetic),
    Template(LearnedTemplate),
}

impl CandidateForm {
    pub fn id(&self) -> String {
        match self {
            Self::Form(form) => {
                if form.name.is_empty() {
                    form.scheme.clone()
                } else {
                    form.name.clone()
                }
            }
            Self::Spatial(form) => form.name.clone(),
            Self::Kinetic(form) => form.name.clone(),
            Self::Template(form) => form.name.clone(),
        }
    }

    pub fn source_digest(&self) -> String {
        format!("{:016x}", fnv1a64(format!("{self:?}").as_bytes()))
    }

    fn with_candidate(&self, baseline: &LearnedContext) -> LearnedContext {
        let mut context = baseline.clone();
        match self {
            Self::Form(form) => context.forms.push(form.clone()),
            Self::Spatial(form) => context.spatial.push(form.clone()),
            Self::Kinetic(form) => context.kinetic.push(form.clone()),
            Self::Template(form) => context.templates.push(form.clone()),
        }
        let previous = context.model_id.take().unwrap_or_default();
        let sep = if previous.is_empty() { "" } else { " " };
        context.model_id = Some(format!("{previous}{sep}candidate:{}", self.id()));
        context
    }

    fn applied_in(&self, plan: &ProgramPlan) -> bool {
        let id = self.id();
        match self {
            Self::Form(_) => plan
                .learned
                .iter()
                .any(|item| item.form == id || item.scheme == id),
            Self::Spatial(_) => plan
                .learned
                .iter()
                .any(|item| item.scheme == "spatial" && item.form == id),
            Self::Kinetic(_) => plan
                .kinetic
                .as_ref()
                .is_some_and(|kinetic| kinetic.learned_form.as_deref() == Some(id.as_str())),
            Self::Template(_) => plan
                .learned
                .iter()
                .any(|item| item.scheme == "template" && item.form == id),
        }
    }
}

/// Run the admission gate in a temporary project root.
pub fn admit_candidate(
    request: &str,
    baseline: &LearnedContext,
    candidate: &CandidateForm,
) -> AdmissionReceipt {
    let root = unique_root("admit");
    let receipt = admit_in(&root, request, baseline, candidate);
    if std::env::var_os("RHEO_KEEP_ADMISSION_ROOT").is_none() {
        let _ = fs::remove_dir_all(&root);
    }
    receipt
}

fn admit_in(
    root: &Path,
    request: &str,
    baseline: &LearnedContext,
    candidate: &CandidateForm,
) -> AdmissionReceipt {
    let id = candidate.id();
    let source_digest = candidate.source_digest();
    let baseline_plan = match plan_program_with_learned(request, baseline) {
        Ok(plan) => plan,
        Err(reason) => {
            return AdmissionReceipt::refused(
                &id,
                &source_digest,
                "plan",
                format!("baseline plan failed: {reason}"),
            );
        }
    };
    let context = candidate.with_candidate(baseline);
    let plan = match plan_program_with_learned(request, &context) {
        Ok(plan) => plan,
        Err(reason) => return AdmissionReceipt::refused(&id, &source_digest, "plan", reason),
    };
    if !candidate.applied_in(&plan) {
        return AdmissionReceipt::refused(
            &id,
            &source_digest,
            "plan",
            "candidate form did not match any plan demand".to_string(),
        );
    }
    let baseline_program = match assemble(&baseline_plan, request) {
        Ok(program) => program,
        Err(reason) => {
            return AdmissionReceipt::refused(
                &id,
                &source_digest,
                "assemble",
                format!("baseline assemble failed: {reason}"),
            );
        }
    };
    let program = match assemble(&plan, request) {
        Ok(program) => program,
        Err(reason) => return AdmissionReceipt::refused(&id, &source_digest, "assemble", reason),
    };
    let diff = program_diff(&baseline_program, &program);
    let source = program.file("src/main.rs").unwrap_or_default().to_string();
    let baseline_source = baseline_program.file("src/main.rs").unwrap_or_default();
    let code_changed = strip_comments(&source) != strip_comments(baseline_source);
    let other_files_changed = program.files.iter().any(|(path, body)| {
        path != "src/main.rs" && baseline_program.file(path) != Some(body.as_str())
    });
    let changed_output = code_changed || other_files_changed;
    if !changed_output {
        return AdmissionReceipt::refused(
            &id,
            &source_digest,
            "assemble",
            "candidate only changes provenance comments/citations".to_string(),
        );
    }
    let generated_digest = generated_digest(&program);
    if let Err(reason) = write_program(root, &program) {
        return AdmissionReceipt::refused(&id, &source_digest, "assemble", reason);
    }
    let Some(test_plan) = program.test_plan.clone() else {
        return AdmissionReceipt::refused(
            &id,
            &source_digest,
            "assemble",
            "generated program has no test plan".to_string(),
        );
    };
    let test_plan_id = Some(test_plan.id());
    let compile = run_cargo(root, &["test", "--no-run", "--quiet"]);
    if let Err(output) = compile {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "compile",
            format!("cargo test --no-run failed: {}", tail(&output)),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        return receipt;
    }
    let runner = TestRunner::new(root);
    let report = match runner.run(&test_plan) {
        Ok(report) => report,
        Err(reason) => {
            let stage = if reason.contains("build_failed") {
                "compile"
            } else {
                "test"
            };
            let mut receipt = AdmissionReceipt::refused(&id, &source_digest, stage, reason);
            receipt.changed_output = true;
            receipt.generated_digest = Some(generated_digest);
            receipt.diff = diff;
            receipt.test_plan_id = test_plan_id;
            return receipt;
        }
    };
    let report_digest = Some(report.stable_digest());
    if report.status() != rheo_code::test_plan::CaseStatus::Matched {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "test",
            format!(
                "plan cases failed: matched {} failed {} refused {}",
                report.counts().0,
                report.counts().1,
                report.counts().2
            ),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        receipt.report_digest = report_digest;
        receipt.law_replay_matched = report.law_replay.as_ref().map(|replay| replay.matched);
        return receipt;
    }
    if let Err(output) = run_cargo(root, &["test", "--quiet"]) {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "test",
            format!("generated crate tests failed: {}", tail(&output)),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        receipt.report_digest = report_digest;
        return receipt;
    }
    let law_replay_matched = report.law_replay.as_ref().map(|replay| replay.matched);
    if law_replay_matched != Some(true) {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "law_replay",
            "no matched runtime law replay in test report".to_string(),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        receipt.report_digest = report_digest;
        receipt.law_replay_matched = law_replay_matched;
        return receipt;
    }
    let Some((label, mutant)) = mutate_source(&source) else {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "mutant",
            "no seeded mutation site in generated source".to_string(),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        receipt.report_digest = report_digest;
        receipt.law_replay_matched = law_replay_matched;
        return receipt;
    };
    let mutant_path = root.join("src/main.rs");
    if let Err(error) = fs::write(&mutant_path, &mutant) {
        return AdmissionReceipt::refused(
            &id,
            &source_digest,
            "mutant",
            format!("write mutant: {error}"),
        );
    }
    let mutant_report = runner.run(&test_plan);
    let killed_by_plan = match &mutant_report {
        Ok(report) => report.status() != rheo_code::test_plan::CaseStatus::Matched,
        Err(_) => true,
    };
    let killed = if killed_by_plan {
        true
    } else {
        run_cargo(root, &["test", "--quiet"]).is_err()
    };
    let _ = fs::write(&mutant_path, &source);
    if !killed {
        let mut receipt = AdmissionReceipt::refused(
            &id,
            &source_digest,
            "mutant",
            format!("seeded `{label}` mutant survived tests"),
        );
        receipt.changed_output = true;
        receipt.generated_digest = Some(generated_digest);
        receipt.diff = diff;
        receipt.test_plan_id = test_plan_id;
        receipt.report_digest = report_digest;
        receipt.law_replay_matched = law_replay_matched;
        receipt.mutants_total = 1;
        receipt.mutants_killed = 0;
        return receipt;
    }
    AdmissionReceipt {
        candidate: id,
        source_digest,
        stage: "admitted".to_string(),
        status: "admitted".to_string(),
        refused_cause: None,
        changed_output: true,
        generated_digest: Some(generated_digest),
        diff,
        test_plan_id,
        report_digest,
        law_replay_matched,
        mutants_total: 1,
        mutants_killed: 1,
    }
}

fn unique_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "rheo-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or(0)
    ))
}

fn write_program(root: &Path, program: &GeneratedProgram) -> Result<(), String> {
    let _ = fs::remove_dir_all(root);
    for (path, source) in &program.files {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        fs::write(&target, source).map_err(|error| format!("{}: {error}", target.display()))?;
    }
    Ok(())
}

fn run_cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .map_err(|error| format!("cargo failed: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stdout).into_owned();
    }
    Err(text)
}

fn tail(text: &str) -> String {
    text.lines()
        .rev()
        .take(12)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ")
}

fn strip_comments(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn generated_digest(program: &GeneratedProgram) -> String {
    let mut text = String::new();
    for (path, source) in &program.files {
        text.push_str(path);
        text.push('\n');
        text.push_str(source);
        text.push('\n');
    }
    format!("{:016x}", fnv1a64(text.as_bytes()))
}

fn program_diff(baseline: &GeneratedProgram, candidate: &GeneratedProgram) -> Vec<String> {
    let mut before = BTreeMap::new();
    for (path, source) in &baseline.files {
        before.insert(path.as_str(), source.as_str());
    }
    let mut diff = Vec::new();
    for (path, source) in &candidate.files {
        match before.get(path.as_str()) {
            None => diff.push(format!("new file {path}")),
            Some(old) if old != &source.as_str() => {
                diff.push(format!(
                    "changed {path} {:016x}->{:016x}",
                    fnv1a64(old.as_bytes()),
                    fnv1a64(source.as_bytes())
                ));
            }
            Some(_) => {}
        }
    }
    diff
}

fn mutate_source(source: &str) -> Option<(String, String)> {
    if let Some(start) = source.find("fn score_for") {
        let rest = &source[start..];
        let end = rest.find("\n}").unwrap_or(rest.len());
        let block = &rest[..end];
        for line in block.lines() {
            if let Some(index) = first_number(line) {
                let (number, range) = index;
                let replacement = format!("{}{}", &line[..range.0], number + 1) + &line[range.1..];
                let mut mutated = source.to_string();
                let global_start = start + block.find(line)?;
                mutated.replace_range(global_start..global_start + line.len(), &replacement);
                return Some(("score-step".to_string(), mutated));
            }
        }
    }
    for line in source.lines() {
        if line.trim_start().starts_with("const ")
            && let Some((number, range)) = first_number(line)
        {
            let mut mutated = source.to_string();
            let start = source.find(line)?;
            let replacement = format!("{}{}", &line[..range.0], number + 1) + &line[range.1..];
            mutated.replace_range(start..start + line.len(), &replacement);
            return Some(("constant".to_string(), mutated));
        }
    }
    None
}

fn first_number(line: &str) -> Option<(u32, (usize, usize))> {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_digit()
            && (index == 0 || !(bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_'))
        {
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            if index < bytes.len()
                && (bytes[index].is_ascii_alphabetic() || bytes[index] == b'_')
            {
                continue;
            }
            if let Ok(number) = line[start..index].parse::<u32>() {
                return Some((number, (start, index)));
            }
        } else {
            index += 1;
        }
    }
    None
}

/// Record one admission receipt on the model manifest and re-verify it.
pub fn record_in_manifest(dir: &Path, receipt: AdmissionReceipt) -> Result<(), String> {
    let mut manifest = crate::model::load_manifest(dir)?.unwrap_or_default();
    manifest.form_admissions.push(receipt);
    crate::model::save_manifest(dir, &manifest)
}

/// Record a receipt in a mutable manifest value (for callers already saving).
pub fn record_in(manifest: &mut ShapeManifest, receipt: AdmissionReceipt) -> Result<(), String> {
    manifest.form_admissions.push(receipt);
    manifest.verify()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::kinetic::{GuardedExample, induce_guarded};

    fn baseline_context() -> LearnedContext {
        LearnedContext {
            model_id: Some("baseline".to_string()),
            forms: vec![LearnedForm {
                scheme: "law".to_string(),
                name: "uses_component".to_string(),
                constraints: Vec::new(),
                slots: Vec::new(),
                phases: Vec::new(),
                tokens: vec!["uses".to_string(), "component".to_string()],
                expression: "uses_component(?x, ?y) :- has_component(?x, ?y).".to_string(),
                sources: vec!["library:test".to_string()],
                provenance: vec!["library:test#line:1".to_string()],
            }],
            ..Default::default()
        }
    }

    fn guarded_candidate() -> CandidateForm {
        let kinetic = induce_guarded(
            &[
                GuardedExample::new(
                    "adversary",
                    "pursue",
                    "special",
                    &[("window", "open")],
                    "evade",
                ),
                GuardedExample::new(
                    "adversary",
                    "evade",
                    "contact",
                    &[("window", "open")],
                    "return",
                ),
                GuardedExample::new(
                    "adversary",
                    "evade",
                    "contact",
                    &[("window", "closed")],
                    "pursue",
                ),
                GuardedExample::new(
                    "adversary",
                    "evade",
                    "window_expire",
                    &[("window", "closed")],
                    "pursue",
                ),
                GuardedExample::new(
                    "adversary",
                    "return",
                    "home",
                    &[("window", "closed")],
                    "pursue",
                ),
            ],
            &[GuardedExample::new(
                "adversary",
                "evade",
                "contact",
                &[("window", "unknown")],
                "return",
            )],
        )
        .expect("guarded");
        CandidateForm::Kinetic(LearnedKinetic {
            name: "guarded_candidate".to_string(),
            kinetic,
            sources: vec!["library:test".to_string()],
            provenance: vec!["library:test#line:2".to_string()],
        })
    }

    #[test]
    fn a_guarded_candidate_passes_every_admission_stage() {
        let receipt = admit_candidate(
            "a 20x20 maze with ghosts, pellets, score, arrow keys",
            &baseline_context(),
            &guarded_candidate(),
        );
        assert!(receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.stage, "admitted");
        assert_eq!(receipt.status, "admitted");
        assert!(receipt.changed_output);
        assert!(!receipt.diff.is_empty(), "{receipt:?}");
        assert!(receipt.generated_digest.is_some());
        assert!(receipt.test_plan_id.is_some());
        assert!(receipt.report_digest.is_some());
        assert_eq!(receipt.law_replay_matched, Some(true));
        assert_eq!(receipt.mutants_total, 1);
        assert_eq!(receipt.mutants_killed, 1);
    }

    #[test]
    fn seeded_mutant_targets_a_numeric_behavior_not_a_type_name() {
        let source = "fn score_for(cleared: i64) -> i64 {\n    10 * cleared\n}\n";
        let (label, mutated) = mutate_source(source).expect("mutant");
        assert_eq!(label, "score-step");
        assert!(mutated.contains("11 * cleared"), "{mutated}");
        assert!(mutated.contains("i64"), "{mutated}");
    }

    #[test]
    fn a_learned_template_candidate_passes_all_stages() {
        use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};
        let candidate = CandidateForm::Template(LearnedTemplate {
            name: "compact_power_window".to_string(),
            replaces: Some("timed_window".to_string()),
            params: vec![
                "state".to_string(),
                "state_ty".to_string(),
                "open_window".to_string(),
                "advance_window".to_string(),
                "transition_mode".to_string(),
                "window_ticks".to_string(),
            ],
            atoms: vec![
                LearnedTemplateAtom {
                    template: "timed_window".to_string(),
                    bindings: BTreeMap::from([
                        ("window_ticks".to_string(), TemplateBinding::Const("12".to_string())),
                        ("on_window_open".to_string(), TemplateBinding::Const("learned_open".to_string())),
                        ("on_window_close".to_string(), TemplateBinding::Const("learned_close".to_string())),
                        ("open_window".to_string(), TemplateBinding::Port("open_window".to_string())),
                        ("advance_window".to_string(), TemplateBinding::Port("advance_window".to_string())),
                        ("state".to_string(), TemplateBinding::Port("state".to_string())),
                        ("state_ty".to_string(), TemplateBinding::Port("state_ty".to_string())),
                    ]),
                },
                LearnedTemplateAtom {
                    template: "window_mode_rule".to_string(),
                    bindings: BTreeMap::from([
                        ("on_window_open".to_string(), TemplateBinding::Const("learned_open".to_string())),
                        ("on_window_close".to_string(), TemplateBinding::Const("learned_close".to_string())),
                        ("transition_mode".to_string(), TemplateBinding::Port("transition_mode".to_string())),
                        ("state".to_string(), TemplateBinding::Port("state".to_string())),
                        ("state_ty".to_string(), TemplateBinding::Port("state_ty".to_string())),
                    ]),
                },
            ],
            sources: vec!["digest:test".to_string()],
            provenance: vec!["digest:test#1".to_string()],
        });
        let receipt = admit_candidate(
            "a 20x20 maze with ghosts, pellets, score, arrow keys",
            &baseline_context(),
            &candidate,
        );
        assert!(receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.mutants_killed, 1);
    }

    #[test]
    fn an_incompatible_candidate_is_refused_at_the_plan_stage() {
        let candidate = CandidateForm::Form(LearnedForm {
            scheme: "construction".to_string(),
            name: "output_only".to_string(),
            constraints: vec!["phases_sequential".to_string()],
            slots: vec!["state".to_string()],
            phases: vec!["output".to_string()],
            tokens: Vec::new(),
            expression: String::new(),
            sources: vec!["library:test".to_string()],
            provenance: vec!["library:test#line:4".to_string()],
        });
        let receipt = admit_candidate(
            "a 20x20 maze with ghosts, pellets, score, arrow keys",
            &baseline_context(),
            &candidate,
        );
        assert!(!receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.stage, "plan");
        assert!(receipt
            .refused_cause
            .as_deref()
            .is_some_and(|cause| cause.contains("learned form conflict")));
    }

    #[test]
    fn a_comment_only_candidate_is_refused_by_stage() {
        let candidate = CandidateForm::Form(LearnedForm {
            scheme: "conditional".to_string(),
            name: "conditional".to_string(),
            constraints: Vec::new(),
            slots: vec!["premise".to_string(), "conclusion".to_string()],
            phases: Vec::new(),
            tokens: vec!["conditional".to_string()],
            expression: String::new(),
            sources: vec!["library:test".to_string()],
            provenance: vec!["library:test#line:3".to_string()],
        });
        let receipt = admit_candidate(
            "a 20x20 maze with ghosts, pellets, score, arrow keys",
            &baseline_context(),
            &candidate,
        );
        assert!(!receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.stage, "assemble");
        assert!(receipt
            .refused_cause
            .as_deref()
            .is_some_and(|cause| cause.contains("only changes provenance")));
    }

    #[test]
    fn receipts_record_in_manifest_and_verify_rejects_forged_admission() {
        let dir = unique_root("manifest");
        fs::create_dir_all(&dir).unwrap();
        let receipt = AdmissionReceipt {
            candidate: "guarded_candidate".to_string(),
            source_digest: "abc".to_string(),
            stage: "admitted".to_string(),
            status: "admitted".to_string(),
            refused_cause: None,
            changed_output: true,
            generated_digest: Some("def".to_string()),
            diff: vec!["changed src/main.rs".to_string()],
            test_plan_id: Some("plan".to_string()),
            report_digest: Some("ghi".to_string()),
            law_replay_matched: Some(true),
            mutants_total: 1,
            mutants_killed: 1,
        };
        record_in_manifest(&dir, receipt.clone()).expect("record");
        let manifest = crate::model::load_manifest(&dir).expect("load").expect("present");
        assert_eq!(manifest.form_admissions, vec![receipt]);
        let mut forged = manifest.clone();
        forged.form_admissions[0].report_digest = None;
        assert!(forged.verify().is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
