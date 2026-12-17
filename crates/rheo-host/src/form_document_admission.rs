//! Document and style candidate admission through the shared form gate.
//! It implements the same `AdmissionBackend` / receipt / manifest path as
//! code candidates, with parse-back, grounding, style, non-copy, held-out,
//! and planted-mutant stages.

use crate::form_admission::{
    AdmissionBackend, AdmissionReceipt, ArtifactMeta, CandidateForm, MutantReport, StageFailure,
    VerifyReport, record_in_manifest, run_admission,
};
use crate::ledger::{LearningEvent, LearningLedger};
use rheo_reason::canonical::fnv1a64;
use rheo_reason::form_document::{
    DocumentFinding, DocumentPlan, parse_document, plan_document, render_document,
};
use rheo_reason::form_spec::{FormCatalog, FormSpec, PlanGoal};
use rheo_reason::form_style::{HeldOutEvidence, evaluate_style_admission};
use rheo_reason::learned::LearnedContext;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct DocumentAdmissionBackend {
    pub catalog: FormCatalog,
    pub findings: Vec<DocumentFinding>,
    pub topic: Option<String>,
    pub count: Option<usize>,
    pub training_sources: Vec<String>,
    pub similarity_window: usize,
    pub held_out: HeldOutEvidence,
}

#[derive(Clone, Debug)]
pub struct DocumentPlanStage {
    pub form: FormSpec,
    pub plan: DocumentPlan,
}

#[derive(Clone, Debug)]
pub struct DocumentArtifact {
    pub form: FormSpec,
    pub plan: DocumentPlan,
    pub text: String,
}

fn digest_text(text: &str) -> String {
    format!("{:016x}", fnv1a64(text.as_bytes()))
}

fn mutate_first_citation(text: &str) -> Option<String> {
    let open = text.find(" [")?;
    let close = text[open + 2..].find(']')? + open + 2;
    let mut mutated = text.to_string();
    mutated.replace_range(open + 2..close, "unattested");
    Some(mutated)
}

fn mutate_missing_block(text: &str) -> Option<String> {
    let blocks: Vec<&str> = text.split("\n\n").collect();
    let index = blocks.iter().position(|block| {
        let block = block.trim();
        !block.is_empty()
            && !block.starts_with("## Sources")
            && !(block.starts_with("# ") && !block.starts_with("## "))
    })?;
    let mut kept = blocks;
    kept.remove(index);
    Some(format!("{}\n", kept.join("\n\n")))
}

impl AdmissionBackend for DocumentAdmissionBackend {
    type Plan = DocumentPlanStage;
    type Artifact = DocumentArtifact;

    fn plan(
        &self,
        _request: &str,
        _baseline: &LearnedContext,
        candidate: &CandidateForm,
    ) -> Result<Self::Plan, StageFailure> {
        let CandidateForm::Guide(form) = candidate else {
            return Err(StageFailure::new(
                "plan",
                "document admission expects a guide form candidate",
            ));
        };
        let form = form.as_ref();
        let mut catalog = self.catalog.clone();
        catalog
            .add_guide(
                format!("candidate:{}", form.id),
                candidate.source_digest(),
                vec![form.clone()],
            )
            .map_err(|reason| StageFailure::new("plan", reason))?;
        let mut goal = PlanGoal::new("generate").shape(form.id.clone());
        if let Some(topic) = &self.topic {
            goal = goal.topic(topic.clone());
        }
        if let Some(count) = self.count {
            goal = goal.count(count);
        }
        let plan = plan_document(&goal, &catalog, &self.findings)
            .map_err(|reason| StageFailure::new("plan", reason))?;
        Ok(DocumentPlanStage {
            form: form.clone(),
            plan,
        })
    }

    fn applied(&self, plan: &Self::Plan, candidate: &CandidateForm) -> bool {
        matches!(candidate, CandidateForm::Guide(form) if plan.form.id == form.id && !plan.plan.hypothetical)
    }

    fn assemble(
        &self,
        _root: &Path,
        plan: &Self::Plan,
        _request: &str,
        _baseline: &LearnedContext,
    ) -> Result<Self::Artifact, StageFailure> {
        if plan.plan.hypothetical || !plan.plan.missing.is_empty() {
            return Err(StageFailure::new(
                "assemble",
                format!(
                    "document has missing slots: {}",
                    plan.plan.missing.join(", ")
                ),
            ));
        }
        let text =
            render_document(&plan.plan).map_err(|reason| StageFailure::new("assemble", reason))?;
        Ok(DocumentArtifact {
            form: plan.form.clone(),
            plan: plan.plan.clone(),
            text,
        })
    }

    fn artifact_meta(&self, artifact: &Self::Artifact) -> ArtifactMeta {
        let digest = digest_text(&artifact.text);
        ArtifactMeta {
            changed_output: !artifact.text.trim().is_empty(),
            generated_digest: Some(digest.clone()),
            diff: vec![format!("new document {} ({digest})", artifact.form.id)],
            test_plan_id: Some(format!("document:{}:{digest}", artifact.form.id)),
        }
    }

    fn verify(
        &self,
        _root: &Path,
        _plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<VerifyReport, StageFailure> {
        let parse = parse_document(
            &artifact.text,
            &artifact.form,
            &artifact.plan.demand,
            artifact.plan.instances.len(),
        );
        if !parse.ok {
            let verify = VerifyReport {
                report_digest: Some(digest_text(&format!("{parse:?}"))),
                law_replay_matched: Some(false),
            };
            return Err(StageFailure::new(
                "parse_back",
                format!(
                    "parse-back failed: missing {:?} extra {} ungrounded {} order_ok {}",
                    parse.missing, parse.extra, parse.ungrounded, parse.order_ok
                ),
            )
            .with_verify(verify));
        }
        let style = evaluate_style_admission(
            &artifact.text,
            &artifact.form,
            &self.training_sources,
            self.similarity_window,
            &self.held_out,
        );
        let report_digest = digest_text(&format!(
            "{}\n{}\n{}",
            artifact.text,
            parse.to_json(),
            style.to_json()
        ));
        if !style.ok {
            let verify = VerifyReport {
                report_digest: Some(report_digest),
                law_replay_matched: Some(false),
            };
            return Err(StageFailure::new("style", style.violations.join("; ")).with_verify(verify));
        }
        Ok(VerifyReport {
            report_digest: Some(report_digest),
            law_replay_matched: Some(true),
        })
    }

    fn mutants(
        &self,
        _root: &Path,
        _plan: &Self::Plan,
        artifact: &Self::Artifact,
    ) -> Result<MutantReport, StageFailure> {
        let mut mutations = Vec::new();
        if let Some(mutated) = mutate_first_citation(&artifact.text) {
            mutations.push(("ungrounded-citation", mutated));
        }
        if let Some(mutated) = mutate_missing_block(&artifact.text) {
            mutations.push(("missing-block", mutated));
        }
        let mut survived = Vec::new();
        let mut killed = 0usize;
        for (label, mutated) in &mutations {
            let parse = parse_document(
                mutated,
                &artifact.form,
                &artifact.plan.demand,
                artifact.plan.instances.len(),
            );
            let style = evaluate_style_admission(
                mutated,
                &artifact.form,
                &self.training_sources,
                self.similarity_window,
                &self.held_out,
            );
            if !parse.ok || !style.ok {
                killed += 1;
            } else {
                survived.push((*label).to_string());
            }
        }
        if mutations.is_empty() {
            return Err(StageFailure::new(
                "mutant",
                "no seeded mutation site in rendered document",
            ));
        }
        Ok(MutantReport {
            total: mutations.len(),
            killed,
            survived,
        })
    }
}

/// Run the shared admission gate on one guide form with a document oracle.
pub fn admit_document_candidate(
    root: &Path,
    form: &FormSpec,
    backend: &DocumentAdmissionBackend,
) -> AdmissionReceipt {
    let candidate = CandidateForm::Guide(Box::new(form.clone()));
    run_admission(
        root,
        "document",
        &LearnedContext::default(),
        &candidate,
        backend,
    )
}

/// One guide-edit proposal derived from an admitted receipt and held-out gate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuideEditProposal {
    pub form_id: String,
    pub receipt_digest: String,
    pub held_out_passed: usize,
    pub held_out_total: usize,
    pub editorial_ok: bool,
    pub grounding_ok: bool,
    pub copied_windows: usize,
    pub mutants_killed: usize,
    pub mutants_total: usize,
}

/// Append a guide-edit proposal to the model learning ledger only when the
/// admission receipt and held-out evidence both pass.
pub fn propose_guide_edit(
    model_dir: &Path,
    form_id: &str,
    receipt: &AdmissionReceipt,
    evidence: &HeldOutEvidence,
) -> Result<GuideEditProposal, String> {
    receipt.verify()?;
    if !receipt.admitted() {
        return Err(format!(
            "guide-edit proposal requires an admitted receipt (status {})",
            receipt.status
        ));
    }
    if !evidence.accepted() {
        return Err(format!(
            "guide-edit proposal refused by held-out/style gate: {}/{} passed grounding={} editorial={} copied={}",
            evidence.passed,
            evidence.held_out_cases,
            evidence.grounding_ok,
            evidence.editorial_ok,
            evidence.copied_windows
        ));
    }
    let proposal = GuideEditProposal {
        form_id: form_id.to_string(),
        receipt_digest: receipt.report_digest.clone().unwrap_or_default(),
        held_out_passed: evidence.passed,
        held_out_total: evidence.held_out_cases,
        editorial_ok: evidence.editorial_ok,
        grounding_ok: evidence.grounding_ok,
        copied_windows: evidence.copied_windows,
        mutants_killed: receipt.mutants_killed,
        mutants_total: receipt.mutants_total,
    };
    let locator = format!(
        "form={} receipt={} generated={} held_out={}/{} editorial={} grounding={} copied={} mutants={}/{}",
        proposal.form_id,
        proposal.receipt_digest,
        receipt.generated_digest.as_deref().unwrap_or(""),
        proposal.held_out_passed,
        proposal.held_out_total,
        proposal.editorial_ok,
        proposal.grounding_ok,
        proposal.copied_windows,
        proposal.mutants_killed,
        proposal.mutants_total
    );
    let id = format!(
        "hypothesis_{}",
        crate::learn::short_digest(&format!("guide_edit:{form_id}:{locator}"))
    );
    let hypothesis = crate::explore::Hypothesis {
        id,
        source: "form_admission".to_string(),
        source_hash: receipt.source_digest.clone(),
        kind: "guide_edit".to_string(),
        name: form_id.to_string(),
        role: "document_form".to_string(),
        section: "guide".to_string(),
        locator,
    };
    let mut ledger = crate::ledger::load(model_dir)?.unwrap_or_else(LearningLedger::default);
    ledger.append_once(LearningEvent::Propose { hypothesis });
    crate::ledger::save(model_dir, &ledger)?;
    Ok(proposal)
}

/// Record an admitted document receipt and propose a guide edit in one step.
pub fn admit_and_propose_guide_edit(
    model_dir: &Path,
    root: &Path,
    form: &FormSpec,
    backend: &DocumentAdmissionBackend,
) -> Result<(AdmissionReceipt, GuideEditProposal), String> {
    let receipt = admit_document_candidate(root, form, backend);
    record_in_manifest(model_dir, receipt.clone())?;
    let proposal = propose_guide_edit(model_dir, &form.id, &receipt, &backend.held_out)?;
    Ok((receipt, proposal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::form_guide::parse_guide;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required
requires: claim.required
order: claim -> evidence
grounding: claim => finding; span => source-span
renderer: paragraph_default
```
"#;

    fn root(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "rheo-doc-admit-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ))
    }

    fn backend(findings: Vec<DocumentFinding>) -> DocumentAdmissionBackend {
        DocumentAdmissionBackend {
            catalog: FormCatalog::from_context(&LearnedContext::default()),
            findings,
            topic: Some("clifford".to_string()),
            count: None,
            training_sources: vec![
                "unrelated training source about geometry and light".to_string(),
            ],
            similarity_window: 6,
            held_out: HeldOutEvidence {
                held_out_cases: 2,
                passed: 2,
                grounding_ok: true,
                editorial_ok: true,
                copied_windows: 0,
                max_copied_windows: 0,
            },
        }
    }

    #[test]
    fn document_candidate_passes_shared_admission_and_yields_guide_proposal() {
        let pack = parse_guide(GUIDE, Some("guide.md")).expect("guide");
        let form = pack.forms.into_iter().next().expect("paragraph");
        let findings = vec![
            DocumentFinding::claim("c", "clifford", "Reflections compose cleanly.", "src:1"),
            DocumentFinding::evidence(
                "e",
                "clifford",
                "The product witnesses the rotation.",
                "src:2",
            ),
        ];
        let dir = root("ok");
        fs::create_dir_all(&dir).unwrap();
        let backend = backend(findings);
        let receipt = admit_document_candidate(&dir, &form, &backend);
        assert!(receipt.admitted(), "{receipt:?}");
        assert!(receipt.verify().is_ok());
        assert_eq!(receipt.law_replay_matched, Some(true));
        assert_eq!(receipt.mutants_total, 2);
        assert_eq!(receipt.mutants_killed, 2);
        let (_, proposal) = admit_and_propose_guide_edit(&dir, &dir.join("work"), &form, &backend)
            .expect("proposal");
        assert_eq!(proposal.form_id, "paragraph");
        assert_eq!(proposal.held_out_passed, 2);
        assert_eq!(proposal.mutants_killed, 2);
        let manifest = crate::model::load_manifest(&dir)
            .unwrap()
            .expect("manifest");
        assert_eq!(manifest.form_admissions.len(), 1);
        let ledger = crate::ledger::load(&dir).unwrap().expect("ledger");
        assert!(ledger.events.iter().any(|record| matches!(
            &record.event,
            LearningEvent::Propose { hypothesis }
                if hypothesis.kind == "guide_edit" && hypothesis.name == "paragraph"
        )));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ungrounded_or_unheld_candidates_refuse_admission_and_proposal() {
        let pack = parse_guide(GUIDE, Some("guide.md")).expect("guide");
        let form = pack.forms.into_iter().next().expect("paragraph");
        let dir = root("bad");
        fs::create_dir_all(&dir).unwrap();
        let missing = backend(vec![DocumentFinding::claim(
            "c",
            "clifford",
            "An ungrounded claim.",
            "src:1",
        )]);
        let receipt = admit_document_candidate(&dir, &form, &missing);
        assert!(!receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.stage, "plan");
        assert!(
            receipt
                .refused_cause
                .as_deref()
                .is_some_and(|cause| cause.contains("missing required slot"))
        );

        let findings = vec![
            DocumentFinding::claim("c", "clifford", "A grounded claim.", "src:1"),
            DocumentFinding::evidence("e", "clifford", "A grounded span.", "src:2"),
        ];
        let mut failed = backend(findings);
        failed.held_out.editorial_ok = false;
        let receipt = admit_document_candidate(&dir, &form, &failed);
        assert!(!receipt.admitted(), "{receipt:?}");
        assert_eq!(receipt.stage, "style");
        let error = propose_guide_edit(&dir, "paragraph", &receipt, &failed.held_out)
            .expect_err("failed receipt");
        assert!(error.contains("admitted receipt"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }
}
