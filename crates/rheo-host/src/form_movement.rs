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
use std::collections::{BTreeMap, BTreeSet};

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
    pub domains_declared: usize,
    pub domains_active: usize,
    pub laws_declared: usize,
    pub laws_active: usize,
    pub ledger_events: usize,
    pub outcomes: usize,
    pub surfaces: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovementReport {
    pub schema: String,
    pub camera: String,
    pub snapshot_digest: String,
    pub holomovement_digest: String,
    pub movement_digest: String,
    pub order_digest: String,
    pub order_height: usize,
    pub first_order_connectors: usize,
    pub higher_orders: usize,
    pub higher_order_max_level: usize,
    pub higher_order_digest: String,
    pub denominators: MovementDenominators,
    /// Plain-language definitions for each denominator so declared and active
    /// counts cannot be confused.
    pub denominator_notes: BTreeMap<String, String>,
    pub sources_enfolded: usize,
    pub distinct_distinctions: usize,
    pub forms_activated: usize,
    pub domain_insights: usize,
    pub projected_surfaces: usize,
    pub re_enfoldments: usize,
    pub causal_digests: usize,
    pub retractions: usize,
    pub refusals: usize,
    pub outcomes: usize,
    pub outcomes_by_act: BTreeMap<String, usize>,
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
    let domain_insights = domain_counts.3;
    let ledger = snapshot.learning_ledger.as_ref();
    let causal_digests = ledger
        .map(|ledger| {
            ledger
                .events
                .iter()
                .filter(|record| {
                    matches!(
                        record.event,
                        LearningEvent::Observe { .. }
                            | LearningEvent::Projection { .. }
                            | LearningEvent::Field { .. }
                    )
                })
                .count()
        })
        .unwrap_or(0);
    let retractions = domain_counts.4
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
    let order = snapshot.order_lattice();
    let order_digest = order.digest();
    let order_height = order.height();
    let first_order_connectors = order
        .nodes
        .iter()
        .filter(|node| node.connector.is_some())
        .count();
    let higher_orders = snapshot.higher_orders();
    let higher_order_max_level = higher_orders
        .iter()
        .map(|higher| higher.level)
        .max()
        .unwrap_or(0);
    let higher_order_digest = rheo_reason::higher_form::higher_order_digest(&higher_orders);
    let ledger_events = ledger.map(|ledger| ledger.events.len()).unwrap_or(0);
    let outcomes = ledger.map(|ledger| ledger.outcomes()).unwrap_or_default();
    let mut outcomes_by_act = BTreeMap::new();
    for outcome in &outcomes {
        *outcomes_by_act.entry(outcome.act.clone()).or_default() += 1;
    }
    let guide_forms = snapshot.guide.forms;
    let denominator_notes = BTreeMap::from([
        (
            "forms_activated".to_string(),
            "all catalog forms measured in this projection".to_string(),
        ),
        (
            "sources_enfolded".to_string(),
            "catalog forms with non-empty provenance that entered the movement".to_string(),
        ),
        (
            "distinct_distinctions".to_string(),
            "unique structural form keys among the enfolded forms".to_string(),
        ),
        (
            "domain_insights".to_string(),
            "active domain laws after retraction (not declared law count)".to_string(),
        ),
        (
            "laws_declared".to_string(),
            "all laws present in the domain model, including retracted domains".to_string(),
        ),
        (
            "laws_active".to_string(),
            "laws in active, non-retracted domains".to_string(),
        ),
        (
            "projected_surfaces".to_string(),
            "named unfold surfaces: prose, code, plan, test, answer, game_loop, cli_pipeline, http_route, storage_flow".to_string(),
        ),
        (
            "outcomes".to_string(),
            "recorded act outcomes (answer, document, code, fix, generate) in the one ledger".to_string(),
        ),
    ]);
    Ok(MovementReport {
        schema: "rheo-holomovement-report/v1".to_string(),
        camera: "one_ledger_many_projections".to_string(),
        snapshot_digest: snapshot.snapshot_digest.clone(),
        holomovement_digest: snapshot.holomovement_digest.clone(),
        movement_digest: receipt.digest.clone(),
        order_digest,
        order_height,
        first_order_connectors,
        higher_orders: higher_orders.len(),
        higher_order_max_level,
        higher_order_digest,
        denominators: MovementDenominators {
            forms: forms_activated,
            builtin_forms: catalog.builtin.len(),
            learned_forms: catalog.learned.len(),
            guide_forms,
            domains_declared: domain_counts.0,
            domains_active: domain_counts.1,
            laws_declared: domain_counts.2,
            laws_active: domain_counts.3,
            ledger_events,
            outcomes: outcomes.len(),
            surfaces: ALL_SURFACES.len(),
        },
        denominator_notes,
        sources_enfolded: receipt.sources_enfolded,
        distinct_distinctions: distinctions.len(),
        forms_activated: receipt.forms_activated,
        domain_insights: receipt.domain_insights,
        projected_surfaces: receipt.projected_surfaces,
        re_enfoldments: receipt.re_enfoldments,
        causal_digests: receipt.causal_digests,
        retractions: receipt.retractions,
        refusals: receipt.refusals,
        outcomes: outcomes.len(),
        outcomes_by_act,
        distinctions: distinctions.into_iter().collect(),
        domain_mirror: domain_model.map(DomainModel::mirror_report),
    })
}

/// `(domains_declared, domains_active, laws_declared, laws_active, retracted)`
fn domain_counts(model: Option<&DomainModel>) -> (usize, usize, usize, usize, usize) {
    let Some(model) = model else {
        return (0, 0, 0, 0, 0);
    };
    let domains_declared = model.domains.len();
    let active_domains = model
        .domains
        .iter()
        .filter(|domain| !model.is_retracted(&domain.id))
        .count();
    let laws_declared = model.domains.iter().map(|domain| domain.laws.len()).sum();
    let laws_active = model
        .domains
        .iter()
        .filter(|domain| !model.is_retracted(&domain.id))
        .map(|domain| domain.laws.len())
        .sum();
    let retracted = model.retracted.len();
    (
        domains_declared,
        active_domains,
        laws_declared,
        laws_active,
        retracted,
    )
}
