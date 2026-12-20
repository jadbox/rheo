//! The order-of-orders query surface over one verified snapshot.
//!
//! One report covers `Found`, `Frontier` and `Refused`: the common core, body
//! skeleton, scope and conflicts, difference table, parent bindings with
//! provenance and tier, uncovered members, the order digest/height, and a
//! truthful active-information receipt. With a consumer plan each connector is
//! ranked by the artifact-projection counterfactual; without one it is
//! honestly `not_selected`.

use crate::form_model::CompiledModelSnapshot;
use rheo_effect::{Basis, Envelope, Json};
use rheo_reason::form_spec::{FormCatalog, FormParticipation};
use rheo_reason::higher_form::{
    BodySkeleton, FormAtom, HigherForm, SkeletonItem, form_key, member_label,
};
use rheo_reason::holomovement::{EnfoldedForm, ProjectionSurface, unfold_form};
use rheo_reason::order::{Highest, Refusal};
use rheo_reason::program_plan::ProgramPlan;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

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
    let context = match plan {
        Some(plan) => ConsumerContext::Plan { plan },
        None => ConsumerContext::None,
    };
    build_connect_report(
        &snapshot.compiled.catalog,
        targets,
        &snapshot.snapshot_digest,
        &snapshot.holomovement_digest,
        &context,
    )
}

/// The consumer artifacts a connector is counterfactually tested against.
enum ConsumerContext<'a> {
    None,
    Plan {
        plan: &'a ProgramPlan,
    },
    Answer {
        request: &'a str,
        participation: FormParticipation,
        baseline_digest: String,
    },
    Test {
        request: &'a str,
        plan: &'a ProgramPlan,
        baseline_digest: String,
    },
}

impl ConsumerContext<'_> {
    fn label(&self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Plan { .. } => Some("plan"),
            Self::Answer { .. } => Some("answer"),
            Self::Test { .. } => Some("test"),
        }
    }
}

/// The same report with a request projected by a selected consumer: `plan`
/// applies the connector as a generated order contract and compares the real
/// plan output digest; `answer` compares the actual answer envelope digest;
/// `test` runs the generated test plan and compares the real `TestReport`
/// digest.
pub fn connect_report_for_consumer(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
    request: Option<&str>,
    consumer: OrderConsumer,
) -> Result<ConnectReport, String> {
    let Some(request) = request else {
        return connect_report(snapshot, targets);
    };
    let catalog = &snapshot.compiled.catalog;
    match consumer {
        OrderConsumer::Plan => {
            let plan = snapshot.plan_program(request)?;
            let context = ConsumerContext::Plan { plan: &plan };
            build_connect_report(
                catalog,
                targets,
                &snapshot.snapshot_digest,
                &snapshot.holomovement_digest,
                &context,
            )
        }
        OrderConsumer::Answer => {
            let participation = catalog.participation_from_prompt(request);
            let baseline_digest = answer_envelope_digest(catalog, request, &participation, None);
            let context = ConsumerContext::Answer {
                request,
                participation,
                baseline_digest,
            };
            build_connect_report(
                catalog,
                targets,
                &snapshot.snapshot_digest,
                &snapshot.holomovement_digest,
                &context,
            )
        }
        OrderConsumer::Test => {
            let plan = snapshot.plan_program(request)?;
            let baseline_digest = test_report_digest(request, &plan)?;
            let context = ConsumerContext::Test {
                request,
                plan: &plan,
                baseline_digest,
            };
            build_connect_report(
                catalog,
                targets,
                &snapshot.snapshot_digest,
                &snapshot.holomovement_digest,
                &context,
            )
        }
    }
}

/// Plan a request through the snapshot and rank the connectors against it.
pub fn connect_report_for_request(
    snapshot: &CompiledModelSnapshot,
    targets: &[String],
    request: Option<&str>,
) -> Result<ConnectReport, String> {
    connect_report_for_consumer(snapshot, targets, request, OrderConsumer::Plan)
}

fn json_row(label: &str, detail: impl Into<String>) -> Json {
    Json::object(vec![
        ("label", Json::string(label)),
        ("detail", Json::string(detail.into())),
    ])
}

/// The answer envelope for a request: each active form's answer-surface
/// projection, plus the connector row when one organizes an active parent.
/// One envelope, one digest.
fn answer_envelope(
    catalog: &FormCatalog,
    request: &str,
    participation: &FormParticipation,
    higher: Option<&HigherForm>,
) -> Envelope {
    let mut rows = vec![json_row("request", request)];
    for id in &participation.active {
        let Some(form) = catalog.find(id) else {
            continue;
        };
        let projection = unfold_form(&EnfoldedForm::from_form(form), ProjectionSurface::Answer);
        let lead = projection.text.lines().next().unwrap_or("").to_string();
        rows.push(json_row("form", format!("{id}: {lead}")));
    }
    if let Some(higher) = higher {
        rows.push(json_row(
            "order",
            format!(
                "connector {} [{}] common effects: {}; obligations: {}",
                higher.id,
                higher.tier.label(),
                higher.common_effects.join(", "),
                higher.common_obligations.join("; ")
            ),
        ));
        rows.push(json_row(
            "order_contract",
            format!("order_contract(answer,{})", higher.id),
        ));
    }
    Envelope::rows(None, Basis::Declared, rows)
}

fn answer_envelope_digest(
    catalog: &FormCatalog,
    request: &str,
    participation: &FormParticipation,
    higher: Option<&HigherForm>,
) -> String {
    let envelope = answer_envelope(catalog, request, participation, higher);
    format!("{:016x}", rheo_effect::document_hash(&envelope.render()))
}

static ORDER_TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Assemble the plan, run its real test plan in a scratch root, and digest the
/// resulting `TestReport` (including `law_replay`).
fn test_report_digest(request: &str, plan: &ProgramPlan) -> Result<String, String> {
    let program = rheo_code::assemble::assemble(plan, request)
        .map_err(|reason| format!("test consumer: assemble: {reason}"))?;
    let test_plan = program
        .test_plan
        .clone()
        .ok_or_else(|| "test consumer: assembled program has no test plan".to_string())?;
    let root = std::env::temp_dir().join(format!(
        "rheo-order-test-{}-{}",
        std::process::id(),
        ORDER_TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let result = (|| -> Result<String, String> {
        for (path, body) in &program.files {
            let target = root.join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("test consumer: {}: {error}", parent.display()))?;
            }
            std::fs::write(&target, body)
                .map_err(|error| format!("test consumer: {}: {error}", target.display()))?;
        }
        let runner = crate::test_runner::TestRunner::new(&root);
        let report = runner
            .run(&test_plan)
            .map_err(|reason| format!("test consumer: {reason}"))?;
        Ok(report.stable_digest())
    })();
    let _ = std::fs::remove_dir_all(&root);
    result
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

struct ConsumerReceipt<'a> {
    connector: &'a str,
    baseline_digest: String,
    counterfactual_digest: String,
    applied: bool,
    witness: String,
    applied_artifact: String,
    digest_artifact: &'a str,
    next: &'a str,
}

fn consumer_receipt(receipt: ConsumerReceipt<'_>) -> ActiveInformationReceipt {
    let baseline = receipt.baseline_digest;
    let counterfactual = if receipt.applied {
        receipt.counterfactual_digest
    } else {
        baseline.clone()
    };
    let changed = if receipt.applied {
        vec![
            receipt.applied_artifact,
            receipt.digest_artifact.to_string(),
        ]
    } else {
        Vec::new()
    };
    let connector = receipt.connector.to_string();
    let original_witness = receipt.witness;
    let measured = rheo_reason::field::CounterfactualReceipt::measure(
        connector.clone(),
        baseline,
        counterfactual,
        changed,
        |causal, _, _| {
            if receipt.applied && !causal {
                format!(
                    "order connector `{connector}` applied but the consumer digest did not change"
                )
            } else {
                original_witness
            }
        },
    );
    ActiveInformationReceipt {
        status: measured.status,
        causal: measured.causal,
        witness: measured.witness,
        next: receipt.next.to_string(),
        baseline_digest: measured.baseline_digest,
        counterfactual_digest: measured.counterfactual_digest,
        changed_artifacts: measured.changed_artifacts,
    }
}

fn connector_receipt(
    catalog: &FormCatalog,
    higher: &HigherForm,
    context: &ConsumerContext<'_>,
) -> Result<ActiveInformationReceipt, String> {
    match context {
        ConsumerContext::None => Ok(not_selected_receipt()),
        ConsumerContext::Plan { plan } => {
            let application = rheo_reason::order_plan::apply_connector(plan, higher)?;
            Ok(consumer_receipt(ConsumerReceipt {
                connector: &higher.id,
                baseline_digest: application.before_digest,
                counterfactual_digest: application.after_digest,
                applied: application.applied,
                witness: application.witness,
                applied_artifact: format!(
                    "learned_law_replay:order_contract(program,{})",
                    higher.id
                ),
                digest_artifact: "test_plan:learned_laws",
                next: "ranked by the plan output counterfactual",
            }))
        }
        ConsumerContext::Answer {
            request,
            participation,
            baseline_digest,
        } => {
            let active_parents: Vec<String> = higher
                .parents
                .keys()
                .filter(|parent| participation.active.iter().any(|id| id == *parent))
                .cloned()
                .collect();
            let applied = !active_parents.is_empty();
            let counterfactual = if applied {
                answer_envelope_digest(catalog, request, participation, Some(higher))
            } else {
                baseline_digest.clone()
            };
            let witness = if applied {
                format!(
                    "connector `{}` organizes active answer form(s): {}",
                    higher.id,
                    active_parents.join(", ")
                )
            } else {
                format!(
                    "no covered parent form is active in the request answer [{}]",
                    higher
                        .parents
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            Ok(consumer_receipt(ConsumerReceipt {
                connector: &higher.id,
                baseline_digest: baseline_digest.clone(),
                counterfactual_digest: counterfactual,
                applied,
                witness,
                applied_artifact: format!("answer_envelope:order_contract(answer,{})", higher.id),
                digest_artifact: "answer_envelope:digest",
                next: "ranked by the answer envelope counterfactual",
            }))
        }
        ConsumerContext::Test {
            request,
            plan,
            baseline_digest,
        } => {
            let application = rheo_reason::order_plan::apply_connector(plan, higher)?;
            let counterfactual = match &application.plan {
                Some(next) => test_report_digest(request, next)?,
                None => baseline_digest.clone(),
            };
            Ok(consumer_receipt(ConsumerReceipt {
                connector: &higher.id,
                baseline_digest: baseline_digest.clone(),
                counterfactual_digest: counterfactual,
                applied: application.applied,
                witness: application.witness,
                applied_artifact: format!(
                    "test_report:law_replay:order_contract(program,{})",
                    higher.id
                ),
                digest_artifact: "test_report:digest",
                next: "ranked by the TestReport counterfactual",
            }))
        }
    }
}

fn build_connect_report(
    catalog: &FormCatalog,
    targets: &[String],
    snapshot_digest: &str,
    holomovement_digest: &str,
    context: &ConsumerContext<'_>,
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
                catalog,
                &found.form,
                &found.members,
                &found.uncovered,
                &key_to_id,
                context,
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
                        catalog,
                        &found.form,
                        &found.members,
                        &found.uncovered,
                        &key_to_id,
                        context,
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

    let active_information = if context.label().is_none() {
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
                "{causal_count}/{} maximal connector(s) change the consumer artifact projection",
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
        consumer: context.label().map(str::to_string),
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
    catalog: &FormCatalog,
    higher: &HigherForm,
    members: &[String],
    uncovered: &[String],
    key_to_id: &BTreeMap<String, String>,
    context: &ConsumerContext<'_>,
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
        active_information: connector_receipt(catalog, higher, context)?,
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
            &ConsumerContext::None,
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
            &ConsumerContext::None,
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
        let causal = build_connect_report(
            &catalog,
            &["game_loop".to_string(), "maze".to_string()],
            "snap_test",
            "holon_test",
            &ConsumerContext::Plan { plan: &plan },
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
            &ConsumerContext::Plan { plan: &plan },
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
    fn answer_and_test_consumers_rank_connectors_by_real_artifact_digests() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let answer_request = "maze board transition spawn collision role score render running";
        let participation = catalog.participation_from_prompt(answer_request);
        assert!(!participation.active.is_empty(), "{participation:?}");
        let answer_baseline =
            answer_envelope_digest(&catalog, answer_request, &participation, None);
        let answer_report = build_connect_report(
            &catalog,
            &["game_loop".to_string(), "maze".to_string()],
            "snap_test",
            "holon_test",
            &ConsumerContext::Answer {
                request: answer_request,
                participation,
                baseline_digest: answer_baseline,
            },
        )
        .expect("answer report");
        assert_eq!(answer_report.status, "found");
        assert_eq!(answer_report.consumer.as_deref(), Some("answer"));
        assert!(
            answer_report.active_information.causal,
            "{:?}",
            answer_report.active_information
        );
        assert_ne!(
            answer_report.active_information.baseline_digest,
            answer_report.active_information.counterfactual_digest
        );
        assert!(
            answer_report
                .active_information
                .changed_artifacts
                .iter()
                .any(|artifact| artifact.contains("order_contract"))
        );

        let request = "a 12x12 maze where a player moves with arrow keys and avoids walls";
        let plan = rheo_reason::program_plan::plan_program_with_learned(
            request,
            &LearnedContext::default(),
        )
        .expect("plan");
        let baseline_digest = test_report_digest(request, &plan).expect("baseline TestReport");
        let test_report = build_connect_report(
            &catalog,
            &["game_loop".to_string(), "maze".to_string()],
            "snap_test",
            "holon_test",
            &ConsumerContext::Test {
                request,
                plan: &plan,
                baseline_digest,
            },
        )
        .expect("test report");
        assert_eq!(test_report.status, "found");
        assert_eq!(test_report.consumer.as_deref(), Some("test"));
        assert!(
            test_report.active_information.causal,
            "{:?}",
            test_report.active_information
        );
        assert_ne!(
            test_report.active_information.baseline_digest,
            test_report.active_information.counterfactual_digest
        );
        assert!(
            test_report
                .active_information
                .changed_artifacts
                .iter()
                .any(|artifact| artifact.contains("order_contract"))
        );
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
