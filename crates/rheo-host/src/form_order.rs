//! The order-of-orders query surface over one verified snapshot.
//!
//! One report covers `Found`, `Frontier` and `Refused`: the common core, the
//! difference table, parent bindings with provenance and tier, uncovered
//! members, the order digest/height, and a truthful active-information
//! receipt (an order query attaches no plan or answer digest, so the
//! connector is advisory until a consumer selects it).

use crate::form_model::CompiledModelSnapshot;
use rheo_reason::form_spec::FormCatalog;
use rheo_reason::higher_form::{FormAtom, HigherForm, form_key};
use rheo_reason::order::{Highest, Refusal};
use serde::Serialize;
use std::collections::BTreeMap;

pub const CONNECT_SCHEMA: &str = "rheo-connect-report/v1";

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
    pub differences: Vec<DifferenceReport>,
    pub parents: Vec<ParentReport>,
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
    build_connect_report(
        &snapshot.compiled.catalog,
        targets,
        &snapshot.snapshot_digest,
        &snapshot.holomovement_digest,
    )
}

fn build_connect_report(
    catalog: &FormCatalog,
    targets: &[String],
    snapshot_digest: &str,
    holomovement_digest: &str,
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
    let active_information = ActiveInformationReceipt {
        status: "not_selected".to_string(),
        causal: false,
        witness: "no plan, answer or test digest is attached to this order query".to_string(),
        next: "attach a consumer plan and rank maximal connectors by counterfactual digest"
            .to_string(),
    };

    let (status, connector, frontier, refusal) = match rheo_reason::order::highest(&forms) {
        Highest::Found(found) => (
            "found".to_string(),
            Some(connector_report(
                &found.form,
                &found.members,
                &found.uncovered,
                &key_to_id,
            )),
            Vec::new(),
            None,
        ),
        Highest::Frontier(items) => (
            "frontier".to_string(),
            None,
            items
                .into_iter()
                .map(|found| {
                    connector_report(&found.form, &found.members, &found.uncovered, &key_to_id)
                })
                .collect(),
            None,
        ),
        Highest::Refused(refusal) => (
            "refused".to_string(),
            None,
            Vec::new(),
            Some(refusal_report(&refusal, &key_to_id)),
        ),
    };

    Ok(ConnectReport {
        schema: CONNECT_SCHEMA.to_string(),
        snapshot_digest: snapshot_digest.to_string(),
        holomovement_digest: holomovement_digest.to_string(),
        order_digest,
        order_height,
        requested,
        status,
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
) -> ConnectorReport {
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
    ConnectorReport {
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
        differences,
        parents,
    }
}

fn atom_label(atom: &FormAtom) -> String {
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
        build_connect_report(&catalog, &targets, "snap_test", "holon_test").expect("report")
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
        let error = build_connect_report(&catalog, &["unknown_form".to_string()], "", "")
            .expect_err("unknown target refuses");
        assert!(error.contains("unknown_form"), "{error}");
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
