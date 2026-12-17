//! Holomovement measurement over one verified snapshot: the whole movement
//! across forms, domain insights, projections, feedback and refusals.

use crate::domain::DomainModel;
use crate::form_model::CompiledModelSnapshot;
use crate::ledger::LearningEvent;
use rheo_reason::holomovement::{
    EnfoldedForm, MovementReceipt, ProjectionSurface, UnfoldedProjection, measure_movement,
    unfold_form,
};
use serde::Serialize;
use std::collections::BTreeSet;

const ALL_SURFACES: [ProjectionSurface; 9] = [
    ProjectionSurface::Prose,
    ProjectionSurface::Code,
    ProjectionSurface::Plan,
    ProjectionSurface::Test,
    ProjectionSurface::Answer,
    ProjectionSurface::GameLoop,
    ProjectionSurface::CliPipeline,
    ProjectionSurface::HttpRoute,
    ProjectionSurface::StorageFlow,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovementDenominators {
    pub forms: usize,
    pub builtin_forms: usize,
    pub learned_forms: usize,
    pub guide_forms: usize,
    pub domains: usize,
    pub active_domains: usize,
    pub domain_laws: usize,
    pub ledger_events: usize,
    pub surfaces: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovementReport {
    pub schema: String,
    pub camera: String,
    pub snapshot_digest: String,
    pub holomovement_digest: String,
    pub movement_digest: String,
    pub denominators: MovementDenominators,
    pub sources_enfolded: usize,
    pub distinct_distinctions: usize,
    pub forms_activated: usize,
    pub domain_insights: usize,
    pub projected_surfaces: usize,
    pub re_enfoldments: usize,
    pub causal_digests: usize,
    pub retractions: usize,
    pub refusals: usize,
    pub distinctions: Vec<String>,
    pub domain_mirror: Option<crate::domain::DomainMirrorReport>,
}

/// Measure the whole movement on a snapshot. Every claim carries a key and
/// provenance; a provenance-free form or a projection that loses its key
/// refuses by name. Volatile source paths do not enter the movement digest.
pub fn movement_report(snapshot: &CompiledModelSnapshot) -> Result<MovementReport, String> {
    let catalog = &snapshot.compiled.catalog;
    let enfolded: Vec<EnfoldedForm> = catalog.all().map(EnfoldedForm::from_form).collect();
    if let Some(orphan) = enfolded.iter().find(|form| {
        form.provenance
            .sources
            .iter()
            .all(|source| source.trim().is_empty())
    }) {
        return Err(format!(
            "movement report: form `{}` has no provenance witness",
            orphan.id
        ));
    }
    let mut projections: Vec<UnfoldedProjection> = Vec::new();
    for form in &enfolded {
        for surface in ALL_SURFACES {
            projections.push(unfold_form(form, surface));
        }
    }
    let distinctions: BTreeSet<String> = enfolded.iter().map(|form| form.key.clone()).collect();
    let domain_model = snapshot.domain_model.as_ref();
    let domain_counts = domain_counts(domain_model);
    let forms_activated = enfolded.len();
    let domain_insights = domain_counts.1;
    let ledger = snapshot.learning_ledger.as_ref();
    let causal_digests = ledger
        .map(|ledger| {
            ledger
                .events
                .iter()
                .filter(|record| {
                    matches!(
                        record.event,
                        LearningEvent::Observe { .. } | LearningEvent::Projection { .. }
                    )
                })
                .count()
        })
        .unwrap_or(0);
    let retractions = domain_counts.2
        + ledger
            .map(|ledger| ledger.feedback().len() + ledger.retractions().len())
            .unwrap_or(0);
    let refusals = ledger
        .map(|ledger| {
            ledger
                .queries()
                .iter()
                .filter(|query| query.refusal.is_some())
                .count()
                + ledger.unresolved_questions().len()
        })
        .unwrap_or(0);
    let receipt: MovementReceipt = measure_movement(
        &enfolded,
        &projections,
        forms_activated,
        domain_insights,
        causal_digests,
        retractions,
        refusals,
    )?;
    let ledger_events = ledger.map(|ledger| ledger.events.len()).unwrap_or(0);
    let guide_forms = snapshot.guide.forms;
    Ok(MovementReport {
        schema: "rheo-holomovement-report/v1".to_string(),
        camera: "one_ledger_many_projections".to_string(),
        snapshot_digest: snapshot.snapshot_digest.clone(),
        holomovement_digest: snapshot.holomovement_digest.clone(),
        movement_digest: receipt.digest.clone(),
        denominators: MovementDenominators {
            forms: forms_activated,
            builtin_forms: catalog.builtin.len(),
            learned_forms: catalog.learned.len(),
            guide_forms,
            domains: domain_model.map(|model| model.domains.len()).unwrap_or(0),
            active_domains: domain_counts.0,
            domain_laws: domain_model
                .map(|model| model.domains.iter().map(|domain| domain.laws.len()).sum())
                .unwrap_or(0),
            ledger_events,
            surfaces: ALL_SURFACES.len(),
        },
        sources_enfolded: receipt.sources_enfolded,
        distinct_distinctions: distinctions.len(),
        forms_activated: receipt.forms_activated,
        domain_insights: receipt.domain_insights,
        projected_surfaces: receipt.projected_surfaces,
        re_enfoldments: receipt.re_enfoldments,
        causal_digests: receipt.causal_digests,
        retractions: receipt.retractions,
        refusals: receipt.refusals,
        distinctions: distinctions.into_iter().collect(),
        domain_mirror: domain_model.map(DomainModel::mirror_report),
    })
}

fn domain_counts(model: Option<&DomainModel>) -> (usize, usize, usize) {
    let Some(model) = model else {
        return (0, 0, 0);
    };
    let active_domains = model
        .domains
        .iter()
        .filter(|domain| !model.is_retracted(&domain.id))
        .count();
    let laws = model
        .domains
        .iter()
        .filter(|domain| !model.is_retracted(&domain.id))
        .map(|domain| domain.laws.len())
        .sum();
    let retracted = model.retracted.len();
    (active_domains, laws, retracted)
}
