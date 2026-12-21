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
use rheo_reason::form_spec::FormSpec;
use rheo_reason::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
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
    pub fn admitted(&self) -> bool {
        self.status == "admitted" && self.stage == "admitted"
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.candidate.trim().is_empty() || self.source_digest.trim().is_empty() {
            return Err(
                "shape manifest: form admission needs candidate and source digest".to_string(),
            );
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
    Guide(Box<FormSpec>),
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
            Self::Guide(form) => form.id.clone(),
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
            Self::Guide(_) => {}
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
            Self::Guide(form) => plan.learned.iter().any(|item| item.form == form.id),
        }
    }
}

/// Metadata produced by the assemble/render stage, shared by every backend.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArtifactMeta {
    pub changed_output: bool,
    pub generated_digest: Option<String>,
    pub diff: Vec<String>,
    pub test_plan_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VerifyReport {
    pub report_digest: Option<String>,
    pub law_replay_matched: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutantReport {
    pub total: usize,
    pub killed: usize,
    pub survived: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageFailure {
    pub stage: String,
    pub cause: String,
    meta: Option<Box<ArtifactMeta>>,
    verify: Option<Box<VerifyReport>>,
    mutants: Option<Box<MutantReport>>,
}

impl StageFailure {
    pub fn new(stage: impl Into<String>, cause: impl Into<String>) -> Self {
        Self {
            stage: stage.into(),
            cause: cause.into(),
            meta: None,
            verify: None,
            mutants: None,
        }
    }

    pub fn with_meta(mut self, meta: ArtifactMeta) -> Self {
        self.meta = Some(Box::new(meta));
        self
    }

    pub fn with_verify(mut self, verify: VerifyReport) -> Self {
        self.verify = Some(Box::new(verify));
        self
    }

    pub fn with_mutants(mut self, mutants: MutantReport) -> Self {
        self.mutants = Some(Box::new(mutants));
        self
    }
}

/// The shared admission runner is parameterized by one backend oracle. Code
/// and document adapters implement only their stage operations; stage order,
/// refusal naming, receipt shape, and manifest verification stay shared.
pub trait AdmissionBackend {
    type Plan;
    type Artifact;

    fn plan(
        &self,
        request: &str,
        baseline: &LearnedContext,
        candidate: &CandidateForm,
    ) -> Result<Self::Plan, StageFailure>;
    fn applied(&self, plan: &Self::Plan, candidate: &CandidateForm) -> bool;
    fn assemble(
        &self,
        root: &Path,
        plan: &Self::Plan,
        request: &str,
        baseline: &LearnedContext,
    ) -> Result<Self::Artifact, StageFailure>;
    fn artifact_meta(&self, artifact: &Self::Artifact) -> ArtifactMeta;
    fn verify(
        &self,
        root: &Path,
        plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<VerifyReport, StageFailure>;
    fn mutants(
        &self,
        root: &Path,
        plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<MutantReport, StageFailure>;
}

impl AdmissionReceipt {
    fn pending(candidate: &str, source_digest: &str) -> Self {
        Self {
            candidate: candidate.to_string(),
            source_digest: source_digest.to_string(),
            stage: "plan".to_string(),
            status: "refused".to_string(),
            refused_cause: None,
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

    fn apply_meta(&mut self, meta: &ArtifactMeta) {
        self.changed_output = meta.changed_output;
        self.generated_digest = meta.generated_digest.clone();
        self.diff = meta.diff.clone();
        self.test_plan_id = meta.test_plan_id.clone();
    }

    fn apply_verify(&mut self, verify: &VerifyReport) {
        self.report_digest = verify.report_digest.clone();
        self.law_replay_matched = verify.law_replay_matched;
    }

    fn apply_mutants(&mut self, mutants: &MutantReport) {
        self.mutants_total = mutants.total;
        self.mutants_killed = mutants.killed;
    }

    fn apply_failure(mut self, failure: StageFailure) -> Self {
        if let Some(meta) = &failure.meta {
            self.apply_meta(meta);
        }
        if let Some(verify) = &failure.verify {
            self.apply_verify(verify);
        }
        if let Some(mutants) = &failure.mutants {
            self.apply_mutants(mutants);
        }
        self.stage = failure.stage.clone();
        self.status = "refused".to_string();
        self.refused_cause = Some(format!("{}: {}", failure.stage, failure.cause));
        self
    }
}

/// Run the shared admission stage loop with a backend oracle.
pub fn run_admission<B: AdmissionBackend>(
    root: &Path,
    request: &str,
    baseline: &LearnedContext,
    candidate: &CandidateForm,
    backend: &B,
) -> AdmissionReceipt {
    let id = candidate.id();
    let source_digest = candidate.source_digest();
    let mut receipt = AdmissionReceipt::pending(&id, &source_digest);
    let plan = match backend.plan(request, baseline, candidate) {
        Ok(plan) => plan,
        Err(failure) => return receipt.apply_failure(failure),
    };
    if !backend.applied(&plan, candidate) {
        return receipt.apply_failure(StageFailure::new(
            "plan",
            "candidate form did not match any plan demand",
        ));
    }
    let artifact = match backend.assemble(root, &plan, request, baseline) {
        Ok(artifact) => artifact,
        Err(failure) => return receipt.apply_failure(failure),
    };
    receipt.apply_meta(&backend.artifact_meta(&artifact));
    let verify = match backend.verify(root, &plan, &artifact) {
        Ok(verify) => verify,
        Err(failure) => return receipt.apply_failure(failure),
    };
    receipt.apply_verify(&verify);
    let mutants = match backend.mutants(root, &plan, &artifact) {
        Ok(mutants) => mutants,
        Err(failure) => return receipt.apply_failure(failure),
    };
    receipt.apply_mutants(&mutants);
    if mutants.total == 0 || mutants.killed != mutants.total {
        let cause = if mutants.survived.is_empty() {
            format!("{} of {} mutants killed", mutants.killed, mutants.total)
        } else {
            format!("seeded mutant(s) survived: {}", mutants.survived.join(", "))
        };
        return receipt.apply_failure(StageFailure::new("mutant", cause).with_mutants(mutants));
    }
    receipt.stage = "admitted".to_string();
    receipt.status = "admitted".to_string();
    receipt.refused_cause = None;
    receipt
}

struct CodePlan {
    baseline_plan: ProgramPlan,
    plan: ProgramPlan,
}

struct CodeArtifact {
    program: GeneratedProgram,
    source: String,
    baseline_program: GeneratedProgram,
}

struct CodeAdmissionBackend;

impl AdmissionBackend for CodeAdmissionBackend {
    type Plan = CodePlan;
    type Artifact = CodeArtifact;

    fn plan(
        &self,
        request: &str,
        baseline: &LearnedContext,
        candidate: &CandidateForm,
    ) -> Result<Self::Plan, StageFailure> {
        let baseline_plan = plan_program_with_learned(request, baseline).map_err(|reason| {
            StageFailure::new("plan", format!("baseline plan failed: {reason}"))
        })?;
        let context = candidate.with_candidate(baseline);
        let plan = plan_program_with_learned(request, &context)
            .map_err(|reason| StageFailure::new("plan", reason))?;
        Ok(CodePlan {
            baseline_plan,
            plan,
        })
    }

    fn applied(&self, plan: &Self::Plan, candidate: &CandidateForm) -> bool {
        candidate.applied_in(&plan.plan)
    }

    fn assemble(
        &self,
        root: &Path,
        plan: &Self::Plan,
        request: &str,
        _baseline: &LearnedContext,
    ) -> Result<Self::Artifact, StageFailure> {
        let baseline_program = assemble(&plan.baseline_plan, request).map_err(|reason| {
            StageFailure::new("assemble", format!("baseline assemble failed: {reason}"))
        })?;
        let program = assemble(&plan.plan, request)
            .map_err(|reason| StageFailure::new("assemble", reason))?;
        let source = program.file("src/main.rs").unwrap_or_default().to_string();
        let baseline_source = baseline_program.file("src/main.rs").unwrap_or_default();
        let code_changed = strip_comments(&source) != strip_comments(baseline_source);
        let other_files_changed = program.files.iter().any(|(path, body)| {
            path != "src/main.rs" && baseline_program.file(path) != Some(body.as_str())
        });
        if !code_changed && !other_files_changed {
            return Err(StageFailure::new(
                "assemble",
                "candidate only changes provenance comments/citations",
            ));
        }
        if program.test_plan.is_none() {
            return Err(StageFailure::new(
                "assemble",
                "generated program has no test plan",
            ));
        }
        write_program(root, &program).map_err(|reason| StageFailure::new("assemble", reason))?;
        Ok(CodeArtifact {
            program,
            source,
            baseline_program,
        })
    }

    fn artifact_meta(&self, artifact: &Self::Artifact) -> ArtifactMeta {
        ArtifactMeta {
            changed_output: true,
            generated_digest: Some(generated_digest(&artifact.program)),
            diff: program_diff(&artifact.baseline_program, &artifact.program),
            test_plan_id: artifact.program.test_plan.as_ref().map(|plan| plan.id()),
        }
    }

    fn verify(
        &self,
        root: &Path,
        _plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<VerifyReport, StageFailure> {
        let test_plan =
            artifact.program.test_plan.as_ref().ok_or_else(|| {
                StageFailure::new("assemble", "generated program has no test plan")
            })?;
        let compile = run_cargo(root, &["test", "--no-run", "--quiet"]);
        if let Err(output) = compile {
            return Err(StageFailure::new(
                "compile",
                format!("cargo test --no-run failed: {}", tail(&output)),
            ));
        }
        let runner = TestRunner::new(root);
        let report = match runner.run(test_plan) {
            Ok(report) => report,
            Err(reason) => {
                let stage = if reason.contains("build_failed") {
                    "compile"
                } else {
                    "test"
                };
                return Err(StageFailure::new(stage, reason));
            }
        };
        let report_digest = Some(report.stable_digest());
        if report.status() != rheo_code::test_plan::CaseStatus::Matched {
            let verify = VerifyReport {
                report_digest: report_digest.clone(),
                law_replay_matched: report.law_replay.as_ref().map(|replay| replay.matched),
            };
            return Err(StageFailure::new(
                "test",
                format!(
                    "plan cases failed: matched {} failed {} refused {}",
                    report.counts().0,
                    report.counts().1,
                    report.counts().2
                ),
            )
            .with_verify(verify));
        }
        if let Err(output) = run_cargo(root, &["test", "--quiet"]) {
            let verify = VerifyReport {
                report_digest: report_digest.clone(),
                law_replay_matched: None,
            };
            return Err(StageFailure::new(
                "test",
                format!("generated crate tests failed: {}", tail(&output)),
            )
            .with_verify(verify));
        }
        let law_replay_matched = report.law_replay.as_ref().map(|replay| replay.matched);
        let verify = VerifyReport {
            report_digest,
            law_replay_matched,
        };
        if law_replay_matched != Some(true) {
            return Err(StageFailure::new(
                "law_replay",
                "no matched runtime law replay in test report",
            )
            .with_verify(verify));
        }
        Ok(verify)
    }

    fn mutants(
        &self,
        root: &Path,
        _plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<MutantReport, StageFailure> {
        let test_plan =
            artifact.program.test_plan.as_ref().ok_or_else(|| {
                StageFailure::new("assemble", "generated program has no test plan")
            })?;
        let Some((label, mutant)) = mutate_source(&artifact.source) else {
            return Err(StageFailure::new(
                "mutant",
                "no seeded mutation site in generated source",
            ));
        };
        let mutant_path = root.join("src/main.rs");
        fs::write(&mutant_path, &mutant)
            .map_err(|error| StageFailure::new("mutant", format!("write mutant: {error}")))?;
        let runner = TestRunner::new(root);
        let mutant_report = runner.run(test_plan);
        let killed_by_plan = match &mutant_report {
            Ok(report) => report.status() != rheo_code::test_plan::CaseStatus::Matched,
            Err(_) => true,
        };
        let killed = if killed_by_plan {
            true
        } else {
            run_cargo(root, &["test", "--quiet"]).is_err()
        };
        let _ = fs::write(&mutant_path, &artifact.source);
        let mut survived = Vec::new();
        if !killed {
            survived.push(label);
        }
        Ok(MutantReport {
            total: 1,
            killed: usize::from(killed),
            survived,
        })
    }
}

/// Run the admission gate in a temporary project root.
pub fn admit_candidate(
    request: &str,
    baseline: &LearnedContext,
    candidate: &CandidateForm,
) -> AdmissionReceipt {
    let root = unique_root("admit");
    let backend = CodeAdmissionBackend;
    let receipt = run_admission(&root, request, baseline, candidate, &backend);
    if std::env::var_os("RHEO_KEEP_ADMISSION_ROOT").is_none() {
        let _ = fs::remove_dir_all(&root);
    }
    receipt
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
            && (index == 0
                || !(bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_'))
        {
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            if index < bytes.len() && (bytes[index].is_ascii_alphabetic() || bytes[index] == b'_') {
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

    struct StubBackend;
    impl AdmissionBackend for StubBackend {
        type Plan = ();
        type Artifact = ();
        fn plan(
            &self,
            _request: &str,
            _baseline: &LearnedContext,
            _candidate: &CandidateForm,
        ) -> Result<(), StageFailure> {
            Ok(())
        }
        fn applied(&self, _plan: &(), _candidate: &CandidateForm) -> bool {
            true
        }
        fn assemble(
            &self,
            _root: &Path,
            _plan: &(),
            _request: &str,
            _baseline: &LearnedContext,
        ) -> Result<(), StageFailure> {
            Ok(())
        }
        fn artifact_meta(&self, _artifact: &()) -> ArtifactMeta {
            ArtifactMeta {
                changed_output: true,
                generated_digest: Some("stub-generated".to_string()),
                diff: vec!["changed stub".to_string()],
                test_plan_id: Some("stub-plan".to_string()),
            }
        }
        fn verify(
            &self,
            _root: &Path,
            _plan: &(),
            _artifact: &(),
        ) -> Result<VerifyReport, StageFailure> {
            Ok(VerifyReport {
                report_digest: Some("stub-report".to_string()),
                law_replay_matched: Some(true),
            })
        }
        fn mutants(
            &self,
            _root: &Path,
            _plan: &(),
            _artifact: &(),
        ) -> Result<MutantReport, StageFailure> {
            Ok(MutantReport {
                total: 1,
                killed: 1,
                survived: Vec::new(),
            })
        }
    }

    #[test]
    fn the_shared_runner_drives_any_backend_through_one_receipt_schema() {
        let candidate = CandidateForm::Form(LearnedForm {
            scheme: "law".to_string(),
            name: "uses_component".to_string(),
            constraints: Vec::new(),
            slots: Vec::new(),
            phases: Vec::new(),
            tokens: vec!["uses".to_string(), "component".to_string()],
            expression: "uses_component(?x, ?y) :- has_component(?x, ?y).".to_string(),
            sources: vec!["library:test".to_string()],
            provenance: vec!["library:test#line:1".to_string()],
        });
        let root = unique_root("stub-backend");
        let receipt = run_admission(
            &root,
            "ignored",
            &LearnedContext::default(),
            &candidate,
            &StubBackend,
        );
        assert!(receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.generated_digest.as_deref(), Some("stub-generated"));
        assert_eq!(receipt.test_plan_id.as_deref(), Some("stub-plan"));
        assert_eq!(receipt.report_digest.as_deref(), Some("stub-report"));
        assert_eq!(receipt.mutants_killed, 1);
        assert!(receipt.verify().is_ok());
    }

    #[test]
    fn a_guarded_candidate_passes_every_admission_stage() {
        let receipt = admit_candidate(
            "a 20x20 maze with power pellets, ghosts, lives, release waves, score, arrow keys",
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
                        (
                            "window_ticks".to_string(),
                            TemplateBinding::Const("12".to_string()),
                        ),
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "open_window".to_string(),
                            TemplateBinding::Port("open_window".to_string()),
                        ),
                        (
                            "advance_window".to_string(),
                            TemplateBinding::Port("advance_window".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
                LearnedTemplateAtom {
                    template: "window_mode_rule".to_string(),
                    bindings: BTreeMap::from([
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "transition_mode".to_string(),
                            TemplateBinding::Port("transition_mode".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
            ],
            sources: vec!["digest:test".to_string()],
            provenance: vec!["digest:test#1".to_string()],
        });
        let receipt = admit_candidate(
            "a 20x20 maze with power pellets, ghosts, lives, release waves, score, arrow keys",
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
            phases: vec!["persist".to_string()],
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
        assert!(
            receipt
                .refused_cause
                .as_deref()
                .is_some_and(|cause| cause.contains("learned form conflict"))
        );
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
        assert!(
            receipt
                .refused_cause
                .as_deref()
                .is_some_and(|cause| cause.contains("only changes provenance"))
        );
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
        let manifest = crate::model::load_manifest(&dir)
            .expect("load")
            .expect("present");
        assert_eq!(manifest.form_admissions, vec![receipt]);
        let mut forged = manifest.clone();
        forged.form_admissions[0].report_digest = None;
        assert!(forged.verify().is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
