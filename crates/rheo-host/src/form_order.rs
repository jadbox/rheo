//! The order-of-orders query surface over one verified snapshot.
//!
//! One report covers `Found`, `Frontier` and `Refused`: the common core, body
//! skeleton, scope and conflicts, difference table, parent bindings with
//! provenance and tier, uncovered members, the order digest/height, and a
//! truthful active-information receipt. With a consumer plan each connector is
//! ranked by the artifact-projection counterfactual; without one it is
//! honestly `not_selected`.

use crate::form_model::CompiledModelSnapshot;
use rheo_reason::canonical::fnv1a64;
use rheo_reason::form_spec::{FormCatalog, FormParticipation};
use rheo_reason::higher_form::{
    BodySkeleton, FormAtom, HigherForm, SkeletonItem, form_key, member_label,
};
use rheo_reason::holomovement::{ActiveArtifact, ActiveInformationGraph, ActivePremise};
use rheo_reason::order::{Highest, Refusal};
use rheo_reason::program_plan::ProgramPlan;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const CONNECT_SCHEMA: &str = "rheo-connect-report/v1";

/// The consumer whose artifact projection ranks connectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderConsumer {
    Plan,
    Answer,
    Test,
}

impl OrderConsumer {
    pub fn label(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Answer => "answer",
            Self::Test => "test",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "plan" => Some(Self::Plan),
            "answer" => Some(Self::Answer),
            "test" => Some(Self::Test),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MemberRef {
    pub id: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SlotReport {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub cardinality: String,
    pub grounding: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CommonCoreReport {
    pub slots: Vec<SlotReport>,
    pub effects: Vec<String>,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub order: Vec<String>,
    pub guards: Vec<String>,
    pub obligations: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DifferenceReport {
    pub placeholder: String,
    pub kind: String,
    pub values: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScopeReport {
    pub excludes: Vec<String>,
    pub falsifier: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProvenanceReport {
    pub model_id: Option<String>,
    pub sources: Vec<String>,
    pub locators: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParentReport {
    pub id: String,
    pub key: String,
    pub scheme: String,
    pub tier: String,
    pub scope: ScopeReport,
    pub provenance: ProvenanceReport,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ActiveInformationReceipt {
    pub status: String,
    pub causal: bool,
    pub witness: String,
    pub next: String,
    pub baseline_digest: String,
    pub counterfactual_digest: String,
    pub changed_artifacts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BodyReport {
    pub variant: String,
    pub common: Vec<String>,
    pub differences: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScopeConflictReport {
    pub parent: String,
    pub excludes: String,
    pub conflicts_with: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConnectorReport {
    pub id: String,
    pub key: String,
    pub scheme: String,
    pub tier: String,
    pub members: Vec<MemberRef>,
    pub uncovered: Vec<MemberRef>,
    pub common: CommonCoreReport,
    pub body: BodyReport,
    pub scope: ScopeReport,
    pub scope_conflicts: Vec<ScopeConflictReport>,
    pub differences: Vec<DifferenceReport>,
    pub parents: Vec<ParentReport>,
    pub active_information: ActiveInformationReceipt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RefusalReport {
    pub kind: String,
    pub members: Vec<MemberRef>,
    pub count: Option<usize>,
    pub cap: Option<usize>,
    pub distinguishing: Vec<String>,
    pub member: Option<MemberRef>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConnectReport {
    pub schema: String,
    pub snapshot_digest: String,
    pub holomovement_digest: String,
    pub order_digest: String,
    pub order_height: usize,
    pub requested: Vec<MemberRef>,
    pub status: String,
    pub consumer: Option<String>,
    pub connector: Option<ConnectorReport>,
    pub frontier: Vec<ConnectorReport>,
    pub refusal: Option<RefusalReport>,
    pub active_information: ActiveInformationReceipt,
}

/// The highest connecting form for catalog forms in one verified snapshot.
pub fn connect_report(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
) -> Result<ConnectReport, String> {
    connect_report_with_plan(snapshot, targets, None)
}

/// The same report with an optional consumer plan: maximal connectors are
/// applied to the plan as generated order contracts and compared by the real
/// plan output digest. Without a plan the receipt is honestly `not_selected`.
pub fn connect_report_with_plan(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
    plan: Option<&ProgramPlan>,
) -> Result<ConnectReport, String> {
    let graph = plan.map(ActiveInformationGraph::from_plan).transpose()?;
    build_connect_report(
        &snapshot.compiled.catalog,
        targets,
        &snapshot.snapshot_digest,
        &snapshot.holomovement_digest,
        graph.as_ref(),
        plan,
        graph.as_ref().map(|_| OrderConsumer::Plan.label()),
    )
}

/// The same report with a request projected by a selected consumer: `plan`
/// applies the connector as a generated order contract and compares the real
/// plan output digest; `answer` and `test` project the request's form
/// participation onto that surface's artifacts.
pub fn connect_report_for_consumer(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
    request: Option<&str>,
    consumer: OrderConsumer,
) -> Result<ConnectReport, String> {
    let Some(request) = request else {
        return connect_report(snapshot, targets);
    };
    let (graph, plan) = match consumer {
        OrderConsumer::Plan => {
            let plan = snapshot.plan_program(request)?;
            let graph = ActiveInformationGraph::from_plan(&plan)?;
            (graph, Some(plan))
        }
        OrderConsumer::Answer => {
            let participation = snapshot.compiled.catalog.participation_from_prompt(request);
            let graph = participation_graph(&participation, "answer");
            graph.verify()?;
            (graph, None)
        }
        OrderConsumer::Test => {
            let participation = snapshot.compiled.catalog.participation_from_prompt(request);
            let graph = participation_graph(&participation, "test");
            graph.verify()?;
            (graph, None)
        }
    };
    build_connect_report(
        &snapshot.compiled.catalog,
        targets,
        &snapshot.snapshot_digest,
        &snapshot.holomovement_digest,
        Some(&graph),
        plan.as_ref(),
        Some(consumer.label()),
    )
}

/// Plan a request through the snapshot and rank the connectors against it.
pub fn connect_report_for_request(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
    request: Option<&str>,
) -> Result<ConnectReport, String> {
    connect_report_for_consumer(snapshot, targets, request, OrderConsumer::Plan)
}

fn participation_graph(participation: &FormParticipation, surface: &str) -> ActiveInformationGraph {
    let latent: Vec<&str> = participation
        .latent
        .iter()
        .map(|form| form.id.as_str())
        .collect();
    let output_digest = format!(
        "{:016x}",
        fnv1a64(
            format!(
                "{surface}|{}|{}|{}",
                participation.active.join(","),
                participation.demand_effects.join(","),
                latent.join(",")
            )
            .as_bytes()
        )
    );
    let mut premises = Vec::new();
    let mut artifacts = Vec::new();
    let mut edges = Vec::new();
    if participation.active.is_empty() {
        let premise_id = "demand:prompt".to_string();
        premises.push(ActivePremise {
            id: premise_id.clone(),
            causal: true,
            witness: Some(format!("participation:{surface}")),
        });
        let artifact_id = format!("{surface}:demand");
        artifacts.push(ActiveArtifact {
            id: artifact_id.clone(),
            premise: premise_id.clone(),
            witness: Some(format!("output:{output_digest}")),
        });
        edges.push(("demand".to_string(), premise_id.clone()));
        edges.push((premise_id, artifact_id));
    } else {
        for (index, form) in participation.active.iter().enumerate() {
            let premise_id = format!("form:{form}");
            premises.push(ActivePremise {
                id: premise_id.clone(),
                causal: true,
                witness: Some(format!(
                    "participation:{surface}:{}",
                    participation.demand_effects.join(",")
                )),
            });
            let artifact_id = format!("{surface}:{form}:{index}");
            artifacts.push(ActiveArtifact {
                id: artifact_id.clone(),
                premise: premise_id.clone(),
                witness: Some(format!("output:{output_digest}")),
            });
            edges.push(("demand".to_string(), premise_id.clone()));
            edges.push((premise_id, artifact_id));
        }
    }
    ActiveInformationGraph {
        demand: participation.demand_effects.clone(),
        premises,
        artifacts,
        advisory: participation
            .latent
            .iter()
            .map(|form| format!("latent:{}", form.id))
            .collect(),
        edges,
        output_digest,
    }
}

fn not_selected_receipt() -> ActiveInformationReceipt {
    ActiveInformationReceipt {
        status: "not_selected".to_string(),
        causal: false,
        witness: "no plan, answer or test digest is attached to this order query".to_string(),
        next:
            "attach a consumer request (`--plan`, `--answer` or `--test`) and rank maximal connectors by counterfactual digest"
                .to_string(),
        baseline_digest: String::new(),
        counterfactual_digest: String::new(),
        changed_artifacts: Vec::new(),
    }
}

fn connector_receipt(
    higher: &HigherForm,
    graph: Option<&ActiveInformationGraph>,
    plan: Option<&ProgramPlan>,
) -> Result<ActiveInformationReceipt, String> {
    if let Some(plan) = plan {
        let application = rheo_reason::order_plan::apply_connector(plan, higher)?;
        let changed = if application.applied {
            vec![
                format!("learned_law_replay:order_contract(program,{})", higher.id),
                "test_plan:learned_laws".to_string(),
            ]
        } else {
            Vec::new()
        };
        return Ok(ActiveInformationReceipt {
            status: if application.applied {
                "causal"
            } else {
                "advisory"
            }
            .to_string(),
            causal: application.applied,
            witness: application.witness,
            next: "ranked by the plan output counterfactual".to_string(),
            baseline_digest: application.before_digest,
            counterfactual_digest: application.after_digest,
            changed_artifacts: changed,
        });
    }
    let Some(graph) = graph else {
        return Ok(not_selected_receipt());
    };
    let parent_premises: Vec<String> = higher
        .parents
        .keys()
        .map(|parent| format!("form:{parent}"))
        .collect();
    let counter = graph.counterfactual_connector(&higher.id, &parent_premises);
    Ok(ActiveInformationReceipt {
        status: counter.status,
        causal: counter.causal,
        witness: counter.witness,
        next: "ranked by the consumer artifact counterfactual".to_string(),
        baseline_digest: counter.baseline_digest,
        counterfactual_digest: counter.counterfactual_digest,
        changed_artifacts: counter.changed_artifacts,
    })
}

fn build_connect_report(
    catalog: &FormCatalog,
    targets: &[String],
    snapshot_digest: &str,
    holomovement_digest: &str,
    graph: Option<&ActiveInformationGraph>,
    plan: Option<&ProgramPlan>,
    consumer: Option<&str>,
) -> Result<ConnectReport, String> {
    let mut forms = Vec::new();
    let mut requested: Vec<MemberRef> = Vec::new();
    let mut key_to_id: BTreeMap<String, String> = BTreeMap::new();
    for target in targets {
        let form = catalog
            .all()
            .find(|form| form.id == *target || form_key(form).0 == *target)
            .ok_or_else(|| format!("connect: form or key `{target}` not found"))?;
        let key = form_key(form).0;
        if requested.iter().any(|member| member.key == key) {
            continue;
        }
        key_to_id
            .entry(key.clone())
            .or_insert_with(|| form.id.clone());
        requested.push(MemberRef {
            id: form.id.clone(),
            key,
        });
        forms.push(form.clone());
    }

    let lattice = rheo_reason::order::build_lattice(&forms);
    let order_digest = lattice.digest();
    let order_height = lattice.height();

    let (status, connector, frontier, refusal) = match rheo_reason::order::highest(&forms) {
        Highest::Found(found) => (
            "found".to_string(),
            Some(connector_report(
                &found.form,
                &found.members,
                &found.uncovered,
                &key_to_id,
                graph,
                plan,
            )?),
            Vec::new(),
            None,
        ),
        Highest::Frontier(items) => (
            "frontier".to_string(),
            None,
            items
                .into_iter()
                .map(|found| {
                    connector_report(
                        &found.form,
                        &found.members,
                        &found.uncovered,
                        &key_to_id,
                        graph,
                        plan,
                    )
                })
                .collect::<Result<Vec<_>, String>>()?,
            None,
        ),
        Highest::Refused(refusal) => (
            "refused".to_string(),
            None,
            Vec::new(),
            Some(refusal_report(&refusal, &key_to_id)),
        ),
    };

    let active_information = if graph.is_none() {
        not_selected_receipt()
    } else if let Some(connector) = &connector {
        connector.active_information.clone()
    } else if !frontier.is_empty() {
        let mut causal_count = 0usize;
        let mut changed = BTreeSet::new();
        for connector in &frontier {
            if connector.active_information.causal {
                causal_count += 1;
            }
            changed.extend(
                connector
                    .active_information
                    .changed_artifacts
                    .iter()
                    .cloned(),
            );
        }
        ActiveInformationReceipt {
            status: if causal_count > 0 {
                "causal"
            } else {
                "advisory"
            }
            .to_string(),
            causal: causal_count > 0,
            witness: format!(
                "{causal_count}/{} maximal connector(s) change the plan artifact projection",
                frontier.len()
            ),
            next: "frontier remains incomparable; ranking does not collapse it".to_string(),
            baseline_digest: String::new(),
            counterfactual_digest: String::new(),
            changed_artifacts: changed.into_iter().collect(),
        }
    } else {
        not_selected_receipt()
    };

    Ok(ConnectReport {
        schema: CONNECT_SCHEMA.to_string(),
        snapshot_digest: snapshot_digest.to_string(),
        holomovement_digest: holomovement_digest.to_string(),
        order_digest,
        order_height,
        requested,
        status,
        consumer: consumer.map(str::to_string),
        connector,
        frontier,
        refusal,
        active_information,
    })
}

fn member_ref(key: &String, key_to_id: &BTreeMap<String, String>) -> MemberRef {
    MemberRef {
        id: key_to_id.get(key).cloned().unwrap_or_else(|| key.clone()),
        key: key.clone(),
    }
}

fn connector_report(
    higher: &HigherForm,
    members: &[String],
    uncovered: &[String],
    key_to_id: &BTreeMap<String, String>,
    graph: Option<&ActiveInformationGraph>,
    plan: Option<&ProgramPlan>,
) -> Result<ConnectorReport, String> {
    let parents = higher
        .parents
        .iter()
        .map(|(id, parent)| ParentReport {
            id: id.clone(),
            key: higher
                .unfold(id)
                .map(|form| form_key(&form).0)
                .unwrap_or_default(),
            scheme: parent.scheme.label().to_string(),
            tier: parent.tier.label().to_string(),
            scope: ScopeReport {
                excludes: parent.scope.excludes.clone(),
                falsifier: parent.scope.falsifier.clone(),
            },
            provenance: ProvenanceReport {
                model_id: parent.provenance.model_id.clone(),
                sources: parent.provenance.sources.clone(),
                locators: parent.provenance.locators.clone(),
            },
        })
        .collect();
    let common = CommonCoreReport {
        slots: higher
            .common_slots
            .iter()
            .map(|slot| SlotReport {
                name: slot.name.clone(),
                kind: slot.kind.label().to_string(),
                required: slot.required,
                cardinality: slot.cardinality.label(),
                grounding: slot.grounding.label().to_string(),
            })
            .collect(),
        effects: higher.common_effects.clone(),
        requires: higher.common_requires.clone(),
        conflicts: higher.common_conflicts.clone(),
        order: higher
            .common_order
            .iter()
            .map(|(left, right)| format!("{left}->{right}"))
            .collect(),
        guards: higher.common_guards.clone(),
        obligations: higher.common_obligations.clone(),
    };
    let differences = higher
        .variables
        .iter()
        .map(|variable| DifferenceReport {
            placeholder: variable.placeholder.clone(),
            kind: variable.kind.to_string(),
            values: variable
                .values
                .iter()
                .map(|(parent, atoms)| {
                    (
                        parent.clone(),
                        atoms.iter().map(atom_label).collect::<Vec<_>>(),
                    )
                })
                .collect(),
        })
        .collect();
    Ok(ConnectorReport {
        id: higher.id.clone(),
        key: higher.difference_key(),
        scheme: higher.scheme.label().to_string(),
        tier: higher.tier.label().to_string(),
        members: members
            .iter()
            .map(|key| member_ref(key, key_to_id))
            .collect(),
        uncovered: uncovered
            .iter()
            .map(|key| member_ref(key, key_to_id))
            .collect(),
        common,
        body: BodyReport {
            variant: body_variant_label(&higher.body).to_string(),
            common: body_common_labels(&higher.body),
            differences: higher.body_variables.len(),
        },
        scope: ScopeReport {
            excludes: higher.scope.excludes.clone(),
            falsifier: higher.scope.falsifier.clone(),
        },
        scope_conflicts: higher
            .scope_conflicts
            .iter()
            .map(|conflict| ScopeConflictReport {
                parent: conflict.parent.clone(),
                excludes: conflict.excludes.clone(),
                conflicts_with: conflict.conflicts_with.clone(),
            })
            .collect(),
        differences,
        parents,
        active_information: connector_receipt(higher, graph, plan)?,
    })
}

pub fn body_variant_label(body: &BodySkeleton) -> &'static str {
    match body {
        BodySkeleton::Composite { .. } => "composite",
        BodySkeleton::Atom { .. } => "atom",
        BodySkeleton::Core { .. } => "core",
        BodySkeleton::Spatial => "spatial",
        BodySkeleton::Kinetic => "kinetic",
        BodySkeleton::Learned { .. } => "learned",
        BodySkeleton::Whole(_) => "mixed",
    }
}

pub fn body_common_labels(body: &BodySkeleton) -> Vec<String> {
    fn common_text(prefix: &str, item: &SkeletonItem<String>, out: &mut Vec<String>) {
        if let SkeletonItem::Common(text) = item
            && !text.is_empty()
        {
            out.push(format!("{prefix}:{text}"));
        }
    }
    let mut out = Vec::new();
    match body {
        BodySkeleton::Composite { members } => {
            for (index, item) in members.iter().enumerate() {
                if let SkeletonItem::Common(member) = item {
                    out.push(format!("member[{index}]:{}", member_label(member)));
                }
            }
        }
        BodySkeleton::Atom {
            effect,
            backend,
            params,
            fields,
        } => {
            common_text("effect", effect, &mut out);
            common_text("backend", backend, &mut out);
            for (index, item) in params.iter().enumerate() {
                common_text(&format!("param[{index}]"), item, &mut out);
            }
            for (index, item) in fields.iter().enumerate() {
                common_text(&format!("field[{index}]"), item, &mut out);
            }
        }
        BodySkeleton::Core {
            parent,
            requirements,
            observation,
        } => {
            if let SkeletonItem::Common(Some(parent)) = parent {
                out.push(format!("parent:{parent}"));
            }
            for (index, item) in requirements.iter().enumerate() {
                if let SkeletonItem::Common((slot, obligation)) = item {
                    out.push(format!("requirement[{index}]:{slot}:{obligation}"));
                }
            }
            for (index, item) in observation.iter().enumerate() {
                common_text(&format!("observation[{index}]"), item, &mut out);
            }
        }
        BodySkeleton::Spatial | BodySkeleton::Kinetic | BodySkeleton::Whole(_) => {}
        BodySkeleton::Learned {
            constraints,
            phases,
            tokens,
            expression,
        } => {
            common_text("expression", expression, &mut out);
            for (field, items) in [
                ("constraint", constraints),
                ("phase", phases),
                ("token", tokens),
            ] {
                for (index, item) in items.iter().enumerate() {
                    common_text(&format!("{field}[{index}]"), item, &mut out);
                }
            }
        }
    }
    out
}

pub fn atom_label(atom: &FormAtom) -> String {
    match atom {
        FormAtom::Slot(slot) => format!(
            "slot:{}:{}:{}:{}:{}",
            slot.name,
            slot.kind.label(),
            slot.required,
            slot.cardinality.label(),
            slot.grounding.label()
        ),
        FormAtom::Effect(effect) => format!("effect:{effect}"),
        FormAtom::Requires(require) => format!("requires:{require}"),
        FormAtom::Conflict(conflict) => format!("conflict:{conflict}"),
        FormAtom::Order(left, right) => format!("order:{left}->{right}"),
        FormAtom::Guard(guard) => format!("guard:{guard}"),
        FormAtom::Obligation(obligation) => format!("obligation:{obligation}"),
    }
}

fn refusal_report(
    refusal: &Refusal<rheo_reason::form_spec::FormSpec>,
    key_to_id: &BTreeMap<String, String>,
) -> RefusalReport {
    let mut report = RefusalReport {
        kind: String::new(),
        members: Vec::new(),
        count: None,
        cap: None,
        distinguishing: Vec::new(),
        member: None,
        reason: None,
    };
    match refusal {
        Refusal::TooFew { members } => {
            report.kind = "too_few".to_string();
            report.count = Some(*members);
        }
        Refusal::TooMany { members, cap } => {
            report.kind = "too_many".to_string();
            report.count = Some(*members);
            report.cap = Some(*cap);
        }
        Refusal::NoCommonForm {
            members,
            distinguishing,
        } => {
            report.kind = "no_common_form".to_string();
            report.members = members
                .iter()
                .map(|key| member_ref(key, key_to_id))
                .collect();
            report.distinguishing = distinguishing.clone();
        }
        Refusal::NotConnected { members } => {
            report.kind = "not_connected".to_string();
            report.members = members
                .iter()
                .map(|key| member_ref(key, key_to_id))
                .collect();
        }
        Refusal::Conflict { members, reason } => {
            report.kind = "conflict".to_string();
            report.members = members
                .iter()
                .map(|key| member_ref(key, key_to_id))
                .collect();
            report.reason = Some(reason.clone());
        }
        Refusal::FuelExhausted { level, cap } => {
            report.kind = "fuel_exhausted".to_string();
            report.count = Some(*level);
            report.cap = Some(*cap);
        }
        Refusal::MalformedGrid { member, reason } => {
            report.kind = "malformed_grid".to_string();
            report.member = Some(member_ref(member, key_to_id));
            report.reason = Some((*reason).to_string());
        }
        Refusal::Lossy { member } => {
            report.kind = "lossy".to_string();
            report.member = Some(member_ref(member, key_to_id));
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::form_spec::{FormBody, FormScheme, FormSpec, FormTier};
    use rheo_reason::learned::LearnedContext;

    fn synth(id: &str, effects: &[&str]) -> FormSpec {
        let mut form = FormSpec::new(
            id,
            FormScheme::Operation,
            FormBody::Kinetic,
            FormTier::Builtin,
        );
        form.effects = effects.iter().map(|effect| (*effect).to_string()).collect();
        form
    }

    fn report(forms: Vec<FormSpec>, targets: &[&str]) -> ConnectReport {
        let catalog = FormCatalog {
            builtin: forms,
            learned: Vec::new(),
            guide_digests: BTreeMap::new(),
        };
        let targets: Vec<String> = targets.iter().map(|target| (*target).to_string()).collect();
        build_connect_report(
            &catalog,
            &targets,
            "snap_test",
            "holon_test",
            None,
            None,
            None,
        )
        .expect("report")
    }

    #[test]
    fn connect_reports_one_highest_connector_with_bindings_and_receipt() {
        let report = report(
            vec![
                synth("a", &["loop", "render"]),
                synth("b", &["loop", "state"]),
                synth("c", &["loop", "input"]),
            ],
            &["a", "b", "c"],
        );
        assert_eq!(report.status, "found");
        assert_eq!(report.schema, CONNECT_SCHEMA);
        assert_eq!(report.requested.len(), 3);
        assert_eq!(report.order_height, 1);
        assert!(!report.active_information.causal);
        assert_eq!(report.active_information.status, "not_selected");
        let connector = report.connector.expect("connector");
        assert_eq!(connector.tier, "inferred");
        assert_eq!(connector.members.len(), 3);
        assert!(connector.uncovered.is_empty());
        assert_eq!(connector.common.effects, vec!["loop".to_string()]);
        assert_eq!(connector.parents.len(), 3);
        assert_eq!(connector.differences.len(), 1);
        assert_eq!(connector.differences[0].values["a"], vec!["effect:render"]);
        assert_eq!(connector.body.variant, "kinetic");
        assert!(connector.scope_conflicts.is_empty());
        assert_eq!(connector.active_information.status, "not_selected");
    }

    #[test]
    fn connect_names_uncovered_members() {
        let mut a = synth("a", &["loop", "x"]);
        a.obligations = vec!["keeps a".to_string()];
        let mut b = synth("b", &["loop", "x"]);
        b.obligations = vec!["keeps b".to_string()];
        let mut c = synth("c", &["loop"]);
        c.obligations = vec!["keeps c".to_string()];
        let mut d = synth("d", &["render"]);
        d.obligations = vec!["keeps d".to_string()];
        let report = report(vec![a, b, c, d], &["a", "b", "c", "d"]);
        assert_eq!(report.status, "found");
        let connector = report.connector.expect("connector");
        let mut members: Vec<&str> = connector
            .members
            .iter()
            .map(|member| member.id.as_str())
            .collect();
        members.sort();
        assert_eq!(members, vec!["a", "b", "c"]);
        assert_eq!(connector.uncovered.len(), 1);
        assert_eq!(connector.uncovered[0].id, "d");
    }

    #[test]
    fn connect_frontier_lists_incomparable_maxima() {
        let report = report(
            vec![
                synth("a", &["x", "y"]),
                synth("b", &["x", "z"]),
                synth("c", &["y", "z"]),
            ],
            &["a", "b", "c"],
        );
        assert_eq!(report.status, "frontier");
        assert_eq!(report.frontier.len(), 3);
        assert!(report.connector.is_none());
        assert!(report.refusal.is_none());
        assert!(report.frontier.iter().all(|item| item.members.len() == 2));
    }

    #[test]
    fn connect_refuses_disjoint_forms_and_unknown_targets() {
        let report = report(
            vec![synth("a", &["only_a"]), synth("b", &["only_b"])],
            &["a", "b"],
        );
        assert_eq!(report.status, "refused");
        let refusal = report.refusal.expect("refusal");
        assert_eq!(refusal.kind, "no_common_form");
        assert_eq!(refusal.members.len(), 2);
        assert!(!refusal.distinguishing.is_empty());

        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let error = build_connect_report(
            &catalog,
            &["unknown_form".to_string()],
            "",
            "",
            None,
            None,
            None,
        )
        .expect_err("unknown target refuses");
        assert!(error.contains("unknown_form"), "{error}");
    }

    #[test]
    fn connect_ranks_connectors_by_plan_counterfactual() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let plan = rheo_reason::program_plan::plan_program_with_learned(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            &LearnedContext::default(),
        )
        .expect("plan");
        let graph = ActiveInformationGraph::from_plan(&plan).expect("active graph");
        let causal = build_connect_report(
            &catalog,
            &["game_loop".to_string(), "maze".to_string()],
            "snap_test",
            "holon_test",
            Some(&graph),
            Some(&plan),
            Some("plan"),
        )
        .expect("causal report");
        assert_eq!(causal.status, "found");
        assert!(
            causal.active_information.causal,
            "{:?}",
            causal.active_information
        );
        assert_ne!(
            causal.active_information.baseline_digest,
            causal.active_information.counterfactual_digest
        );
        assert!(
            causal
                .active_information
                .changed_artifacts
                .iter()
                .any(|artifact| artifact.contains("order_contract"))
        );

        let mut a = synth("a", &["only_shared"]);
        a.obligations = vec!["a_keeps".to_string()];
        let mut b = synth("b", &["only_shared"]);
        b.obligations = vec!["b_keeps".to_string()];
        let advisory = build_connect_report(
            &FormCatalog {
                builtin: vec![a, b],
                learned: Vec::new(),
                guide_digests: BTreeMap::new(),
            },
            &["a".to_string(), "b".to_string()],
            "snap_test",
            "holon_test",
            Some(&graph),
            Some(&plan),
            Some("plan"),
        )
        .expect("advisory report");
        assert_eq!(advisory.status, "found");
        assert!(!advisory.active_information.causal);
        assert_eq!(advisory.active_information.status, "advisory");
        assert_eq!(
            advisory.active_information.baseline_digest,
            advisory.active_information.counterfactual_digest
        );
        assert!(advisory.active_information.changed_artifacts.is_empty());
        assert_eq!(causal.consumer.as_deref(), Some("plan"));
    }

    #[test]
    fn applying_an_active_connector_changes_assembled_program_source() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let game = catalog.find("game_loop").expect("game_loop").clone();
        let maze = catalog.find("maze").expect("maze").clone();
        let connector = match rheo_reason::order::highest(&[game, maze]) {
            Highest::Found(found) => found.form,
            other => panic!("expected a connector, got {other:?}"),
        };
        let request = "a 12x12 maze where a player moves with arrow keys and avoids walls";
        let plan = rheo_reason::program_plan::plan_program_with_learned(
            request,
            &LearnedContext::default(),
        )
        .expect("plan");
        let applied = rheo_reason::order_plan::apply_connector(&plan, &connector).expect("apply");
        assert!(applied.applied);
        let applied_plan = applied.plan.expect("applied plan");
        let before = rheo_code::assemble::assemble(&plan, request).expect("base program");
        let after = rheo_code::assemble::assemble(&applied_plan, request).expect("applied program");
        assert_ne!(
            before.file("src/main.rs"),
            after.file("src/main.rs"),
            "the emitted program must carry the order contract"
        );
        assert!(
            after
                .file("src/main.rs")
                .is_some_and(|source| source.contains("order_contract(program,")),
            "the generated replay must cite the order contract"
        );
    }

    #[test]
    fn answer_and_test_consumers_rank_connectors_by_their_artifact_projection() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let participation = catalog.participation_from_prompt(
            "maze board transition spawn collision role score render running",
        );
        assert!(!participation.active.is_empty(), "{participation:?}");
        for consumer in ["answer", "test"] {
            let graph = participation_graph(&participation, consumer);
            graph.verify().expect("participation graph verifies");
            let report = build_connect_report(
                &catalog,
                &["game_loop".to_string(), "maze".to_string()],
                "snap_test",
                "holon_test",
                Some(&graph),
                None,
                Some(consumer),
            )
            .expect("consumer report");
            assert_eq!(report.status, "found");
            assert_eq!(report.consumer.as_deref(), Some(consumer));
            assert!(
                report.active_information.causal,
                "{consumer}: {:?} / {:?}",
                report.active_information, participation.active
            );
            assert!(!report.active_information.changed_artifacts.is_empty());
        }
    }

    #[test]
    fn connect_accepts_a_form_key_as_well_as_an_id() {
        let forms = vec![
            synth("a", &["loop", "render"]),
            synth("b", &["loop", "state"]),
        ];
        let key = form_key(&forms[0]).0;
        let report = report(forms, &[key.as_str(), "b"]);
        assert_eq!(report.status, "found");
        assert_eq!(report.requested[0].id, "a");
        assert_eq!(report.requested[0].key, key);
    }
}
