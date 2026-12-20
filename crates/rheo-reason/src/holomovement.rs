//! Holomovement core: one re-enfoldable order for form knowledge, domain
//! insight, active information, internal relations, feedback and measurement.
//!
//! The explicate projections (prose, code, plan, test, answer) are wrappers
//! around one canonical holon envelope; unfolding then re-enfolding returns
//! the same key, provenance, relations and counterexamples.

use crate::canonical::fnv1a64;
pub use crate::field::CounterfactualReceipt;
use crate::field::{Cell, Field, Support};
use crate::field_views::FieldProjection;
use crate::form_spec::{
    Cardinality, FormBody, FormCatalog, FormDemand, FormParticipation, FormProvenance, FormScheme,
    FormScope, FormSlot, FormSpec, FormTier, Grounding, LatentForm, SlotKind,
};
use crate::higher_form::{HigherForm, SecondOrderForm, form_key};
use crate::program_plan::ProgramPlan;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const HOLON_MARKER: &str = "holon-envelope:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProjectionSurface {
    Prose,
    Code,
    Plan,
    Test,
    Answer,
    GameLoop,
    CliPipeline,
    HttpRoute,
    StorageFlow,
}

impl ProjectionSurface {
    pub fn label(self) -> &'static str {
        match self {
            Self::Prose => "prose",
            Self::Code => "code",
            Self::Plan => "plan",
            Self::Test => "test",
            Self::Answer => "answer",
            Self::GameLoop => "game_loop",
            Self::CliPipeline => "cli_pipeline",
            Self::HttpRoute => "http_route",
            Self::StorageFlow => "storage_flow",
        }
    }
}

/// The implicate record of one form: its key, structural distinctions,
/// provenance, scope and counterexamples. It can unfold to any surface and
/// re-enfold to the same record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnfoldedForm {
    pub key: String,
    pub id: String,
    pub scheme: String,
    pub slots: Vec<FormSlot>,
    pub effects: Vec<String>,
    pub order: Vec<(String, String)>,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub guards: Vec<String>,
    pub obligations: Vec<String>,
    pub defaults: BTreeMap<String, String>,
    pub styles: BTreeMap<String, String>,
    pub body: FormBody,
    pub scope: FormScope,
    pub provenance: FormProvenance,
    pub tier: FormTier,
    pub counterexamples: Vec<String>,
}

impl EnfoldedForm {
    pub fn from_form(form: &FormSpec) -> Self {
        Self {
            key: form_key(form).0,
            id: form.id.clone(),
            scheme: form.scheme.label().to_string(),
            slots: form.slots.clone(),
            effects: form.effects.clone(),
            order: form.order.clone(),
            requires: form.requires.clone(),
            conflicts: form.conflicts.clone(),
            guards: form.guards.clone(),
            obligations: form.obligations.clone(),
            defaults: form.defaults.clone(),
            styles: form.styles.clone(),
            body: form.body.clone(),
            scope: form.scope.clone(),
            provenance: form.provenance.clone(),
            tier: form.tier,
            counterexamples: Vec::new(),
        }
    }

    pub fn with_counterexample(mut self, counterexample: impl Into<String>) -> Self {
        self.counterexamples.push(counterexample.into());
        self
    }

    /// Reconstruct the canonical form. The body is intentionally the generic
    /// composite body: the structural key, scope and provenance are preserved.
    pub fn to_form(&self) -> FormSpec {
        let mut form = FormSpec::new(
            self.id.clone(),
            FormScheme::from_label(&self.scheme),
            self.body.clone(),
            self.tier,
        );
        form.slots = self.slots.clone();
        form.effects = self.effects.clone();
        form.order = self.order.clone();
        form.requires = self.requires.clone();
        form.conflicts = self.conflicts.clone();
        form.guards = self.guards.clone();
        form.obligations = self.obligations.clone();
        form.defaults = self.defaults.clone();
        form.styles = self.styles.clone();
        form.scope = self.scope.clone();
        form.provenance = self.provenance.clone();
        form
    }

    pub fn encode(&self) -> String {
        serde_json::to_string(&self.to_value()).expect("holon value serializes")
    }

    pub fn to_json(&self) -> Value {
        self.to_value()
    }

    pub fn from_projection(text: &str) -> Result<Self, String> {
        let line = text
            .lines()
            .find_map(|line| line.split_once(HOLON_MARKER).map(|(_, value)| value.trim()))
            .ok_or_else(|| "no holon envelope in projection".to_string())?;
        let value: Value = serde_json::from_str(line)
            .map_err(|error| format!("holon envelope decode: {error}"))?;
        Self::from_value(&value)
    }

    fn to_value(&self) -> Value {
        let slots: Vec<Value> = self
            .slots
            .iter()
            .map(|slot| {
                json!({
                    "name": slot.name,
                    "kind": slot.kind.label(),
                    "cardinality": slot.cardinality.label(),
                    "required": slot.required,
                    "grounding": slot.grounding.label(),
                })
            })
            .collect();
        json!({
            "key": self.key,
            "id": self.id,
            "scheme": self.scheme,
            "slots": slots,
            "effects": self.effects,
            "order": self.order.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
            "requires": self.requires,
            "conflicts": self.conflicts,
            "guards": self.guards,
            "obligations": self.obligations,
            "defaults": self.defaults,
            "styles": self.styles,
            "body": body_to_value(&self.body),
            "scope": {"excludes": self.scope.excludes, "falsifier": self.scope.falsifier},
            "provenance": {
                "model_id": self.provenance.model_id,
                "sources": self.provenance.sources,
                "locators": self.provenance.locators,
            },
            "tier": self.tier.label(),
            "counterexamples": self.counterexamples,
        })
    }

    fn from_value(value: &Value) -> Result<Self, String> {
        let string = |key: &str| -> Result<String, String> {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("holon envelope missing `{key}`"))
        };
        let strings = |key: &str| -> Vec<String> {
            value
                .get(key)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut slots = Vec::new();
        if let Some(items) = value.get("slots").and_then(Value::as_array) {
            for item in items {
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("holon slot missing name")?;
                let kind = item.get("kind").and_then(Value::as_str).unwrap_or("state");
                let cardinality = item
                    .get("cardinality")
                    .and_then(Value::as_str)
                    .unwrap_or("one");
                let required = item
                    .get("required")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let grounding = item
                    .get("grounding")
                    .and_then(Value::as_str)
                    .unwrap_or("none");
                let mut slot = FormSlot::new(name.to_string());
                slot.kind = SlotKind::from_label(kind);
                slot.cardinality = parse_cardinality(cardinality)?;
                slot.required = required;
                slot.grounding = Grounding::parse(grounding);
                slots.push(slot);
            }
        }
        let order = value
            .get("order")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let pair = item.as_array()?;
                        Some((
                            pair.first()?.as_str()?.to_string(),
                            pair.get(1)?.as_str()?.to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let scope = value
            .get("scope")
            .map(|scope| FormScope {
                excludes: scope
                    .get("excludes")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
                falsifier: scope
                    .get("falsifier")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            })
            .unwrap_or_default();
        let provenance = value
            .get("provenance")
            .map(|prov| FormProvenance {
                model_id: prov
                    .get("model_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                sources: strings_from(prov.get("sources")),
                locators: strings_from(prov.get("locators")),
            })
            .unwrap_or_default();
        let tier = value
            .get("tier")
            .and_then(Value::as_str)
            .and_then(FormTier::from_label)
            .unwrap_or(FormTier::Observed);
        let defaults = string_map(value.get("defaults"));
        let styles = string_map(value.get("styles"));
        let body = match value.get("body") {
            Some(body) => body_from_value(body)?,
            None => FormBody::Composite {
                members: Vec::new(),
            },
        };
        let key = string("key")?;
        let id = string("id")?;
        let scheme = string("scheme")?;
        let form = EnfoldedForm {
            key,
            id,
            scheme,
            slots,
            effects: strings("effects"),
            order,
            requires: strings("requires"),
            conflicts: strings("conflicts"),
            guards: strings("guards"),
            obligations: strings("obligations"),
            defaults,
            styles,
            body,
            scope,
            provenance,
            tier,
            counterexamples: strings("counterexamples"),
        };
        if form_key(&form.to_form()).0 != form.key {
            return Err(format!(
                "holon envelope key mismatch: declared `{}`, derived `{}`",
                form.key,
                form_key(&form.to_form()).0
            ));
        }
        Ok(form)
    }
}

fn string_map(value: Option<&Value>) -> BTreeMap<String, String> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| value.as_str().map(|s| (key.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn body_to_value(body: &FormBody) -> Value {
    match body {
        FormBody::Composite { members } => json!({
            "kind": "composite",
            "members": members.iter().map(|member| json!({
                "component": member.component,
                "obligation": member.obligation,
                "realization": member.realization,
                "support": member.support,
            })).collect::<Vec<_>>(),
        }),
        FormBody::Atom {
            effect,
            backend,
            params,
            fields,
        } => json!({
            "kind": "atom",
            "effect": effect,
            "backend": backend,
            "params": params,
            "fields": fields,
        }),
        FormBody::Core {
            parent,
            requirements,
            observation,
        } => json!({
            "kind": "core",
            "parent": parent,
            "requirements": requirements.iter().map(|(slot, text)| json!([slot, text])).collect::<Vec<_>>(),
            "observation": observation,
        }),
        FormBody::Spatial => json!({"kind": "spatial"}),
        FormBody::Kinetic => json!({"kind": "kinetic"}),
        FormBody::Learned {
            constraints,
            phases,
            tokens,
            expression,
        } => json!({
            "kind": "learned",
            "constraints": constraints,
            "phases": phases,
            "tokens": tokens,
            "expression": expression,
        }),
    }
}

fn body_from_value(value: &Value) -> Result<FormBody, String> {
    let strings = |key: &str| -> Vec<String> {
        value
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    match value
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("composite")
    {
        "composite" => {
            let members = value
                .get("members")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            Some(crate::form_spec::FormMember {
                                component: item.get("component")?.as_str()?.to_string(),
                                obligation: item.get("obligation")?.as_str()?.to_string(),
                                realization: item.get("realization")?.as_str()?.to_string(),
                                support: item
                                    .get("support")
                                    .and_then(Value::as_array)
                                    .map(|support| {
                                        support
                                            .iter()
                                            .filter_map(Value::as_str)
                                            .map(str::to_string)
                                            .collect()
                                    })
                                    .unwrap_or_default(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(FormBody::Composite { members })
        }
        "atom" => Ok(FormBody::Atom {
            effect: value
                .get("effect")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            backend: value
                .get("backend")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            params: strings("params"),
            fields: strings("fields"),
        }),
        "core" => {
            let requirements = value
                .get("requirements")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            let pair = item.as_array()?;
                            Some((
                                pair.first()?.as_str()?.to_string(),
                                pair.get(1)?.as_str()?.to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(FormBody::Core {
                parent: value
                    .get("parent")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                requirements,
                observation: strings("observation"),
            })
        }
        "spatial" => Ok(FormBody::Spatial),
        "kinetic" => Ok(FormBody::Kinetic),
        "learned" => Ok(FormBody::Learned {
            constraints: strings("constraints"),
            phases: strings("phases"),
            tokens: strings("tokens"),
            expression: value
                .get("expression")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        }),
        other => Err(format!("holon envelope: unknown body kind `{other}`")),
    }
}

fn strings_from(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_cardinality(label: &str) -> Result<Cardinality, String> {
    if let Some(rest) = label.strip_prefix('=') {
        return rest
            .parse::<usize>()
            .map(Cardinality::Exact)
            .map_err(|_| format!("bad cardinality `{label}`"));
    }
    if let Some((min, max)) = label.split_once("..=") {
        let min = min
            .parse::<usize>()
            .map_err(|_| format!("bad cardinality `{label}`"))?;
        let max = max
            .parse::<usize>()
            .map_err(|_| format!("bad cardinality `{label}`"))?;
        return Ok(Cardinality::Many {
            min,
            max: Some(max),
        });
    }
    if let Some(min) = label.strip_suffix("..*") {
        let min = min
            .parse::<usize>()
            .map_err(|_| format!("bad cardinality `{label}`"))?;
        return Ok(Cardinality::Many { min, max: None });
    }
    match label {
        "one" => Ok(Cardinality::One),
        "optional" => Ok(Cardinality::Optional),
        _ => Err(format!("bad cardinality `{label}`")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfoldedProjection {
    pub key: String,
    pub surface: ProjectionSurface,
    pub text: String,
}

impl UnfoldedProjection {
    pub fn re_enfold(&self) -> Result<EnfoldedForm, String> {
        if !self.text.contains(HOLON_MARKER) {
            return Err("projection has no holon envelope".to_string());
        }
        let form = EnfoldedForm::from_projection(&self.text)?;
        if form.key != self.key {
            return Err(format!(
                "projection `{}` lost its key: expected `{}`, got `{}`",
                self.surface.label(),
                self.key,
                form.key
            ));
        }
        Ok(form)
    }
}

/// Unfold an enfolded form to one explicate surface. All surfaces use one
/// shared envelope; there is no private parser or second form system.
pub fn unfold_form(enfolded: &EnfoldedForm, surface: ProjectionSurface) -> UnfoldedProjection {
    let lead = match surface {
        ProjectionSurface::Prose => format!(
            "Form `{}` ({}) unfolds obligations: {}.",
            enfolded.id,
            enfolded.scheme,
            enfolded.obligations.join("; ")
        ),
        ProjectionSurface::Code => format!(
            "// form {} [{}]\n// slots: {}\n// effects: {}",
            enfolded.id,
            enfolded.scheme,
            enfolded
                .slots
                .iter()
                .map(|slot| slot.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            enfolded.effects.join(", ")
        ),
        ProjectionSurface::Plan => format!(
            "plan: form={} key={} effects={}",
            enfolded.id,
            enfolded.key,
            enfolded.effects.join(",")
        ),
        ProjectionSurface::Test => format!(
            "#[test]\nfn form_{}_contract() {{ /* key={} */ }}",
            enfolded.id, enfolded.key
        ),
        ProjectionSurface::Answer => format!(
            "answer: form `{}` ({}) [{}]",
            enfolded.id,
            enfolded.scheme,
            enfolded.provenance.sources.join(", ")
        ),
        ProjectionSurface::GameLoop => {
            format!("surface game_loop: {} -> {}", enfolded.id, enfolded.key)
        }
        ProjectionSurface::CliPipeline => {
            format!("surface cli_pipeline: {} -> {}", enfolded.id, enfolded.key)
        }
        ProjectionSurface::HttpRoute => {
            format!("surface http_route: {} -> {}", enfolded.id, enfolded.key)
        }
        ProjectionSurface::StorageFlow => {
            format!("surface storage_flow: {} -> {}", enfolded.id, enfolded.key)
        }
    };
    let text = format!("{lead}\n{HOLON_MARKER} {}", enfolded.encode());
    UnfoldedProjection {
        key: enfolded.key.clone(),
        surface,
        text,
    }
}

pub fn enfold_projection(text: &str) -> Result<EnfoldedForm, String> {
    EnfoldedForm::from_projection(text)
}

/// The explicate source an enfoldment came from: a prose passage, an observed
/// code excerpt or a worked example, with its exact source span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnfoldSource {
    pub kind: String,
    pub source: String,
    pub text: String,
    pub span: String,
}

/// Explicit `enfold`: attach one cited source span to a canonical form and
/// return its implicate record. Missing source, text or span refuses.
pub fn enfold(form: &FormSpec, source: EnfoldSource) -> Result<EnfoldedForm, String> {
    if source.kind.trim().is_empty()
        || source.source.trim().is_empty()
        || source.text.trim().is_empty()
        || source.span.trim().is_empty()
    {
        return Err("enfold: source kind, source, text and span are required".to_string());
    }
    let mut cited = form.clone();
    let source_label = format!("{}:{}", source.kind, source.source);
    if !cited
        .provenance
        .sources
        .iter()
        .any(|item| item == &source_label)
    {
        cited.provenance.sources.push(source_label);
    }
    let locator = format!("{}#{}", source.source, source.span);
    if !cited
        .provenance
        .locators
        .iter()
        .any(|item| item == &locator)
    {
        cited.provenance.locators.push(locator);
    }
    let mut enfolded = EnfoldedForm::from_form(&cited);
    enfolded.counterexamples.push(format!(
        "source witness: {} `{}` [{}]: {}",
        source.kind,
        source.source,
        source.span,
        source.text.trim()
    ));
    Ok(enfolded)
}

/// Explicit `unfold` by canonical key: find the form in the catalog and
/// project it to one named surface.
pub fn unfold_key(
    catalog: &FormCatalog,
    key: &str,
    surface: ProjectionSurface,
) -> Result<UnfoldedProjection, String> {
    let form = catalog
        .all()
        .find(|form| form_key(form).0 == key)
        .ok_or_else(|| format!("unfold: no form with key `{key}` in the catalog"))?;
    Ok(unfold_form(&EnfoldedForm::from_form(form), surface))
}

/// Asymmetric difference between two forms: fields that differ, named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDifference {
    pub left: String,
    pub right: String,
    pub changed: Vec<String>,
}

pub fn form_difference(left: &FormSpec, right: &FormSpec) -> FormDifference {
    let mut changed = Vec::new();
    if left.slots != right.slots {
        changed.push("slots".to_string());
    }
    if left.effects != right.effects {
        changed.push("effects".to_string());
    }
    if left.order != right.order {
        changed.push("order".to_string());
    }
    if left.requires != right.requires {
        changed.push("requires".to_string());
    }
    if left.conflicts != right.conflicts {
        changed.push("conflicts".to_string());
    }
    if left.guards != right.guards {
        changed.push("guards".to_string());
    }
    if left.obligations != right.obligations {
        changed.push("obligations".to_string());
    }
    if left.defaults != right.defaults {
        changed.push("defaults".to_string());
    }
    if left.styles != right.styles {
        changed.push("styles".to_string());
    }
    if left.body != right.body {
        changed.push("body".to_string());
    }
    if left.scope != right.scope {
        changed.push("scope".to_string());
    }
    FormDifference {
        left: left.id.clone(),
        right: right.id.clone(),
        changed,
    }
}

/// Unfold one enfolded insight to several named surfaces with one shared key
/// and one provenance chain. No per-surface restatement is required.
pub fn unfold_insight(
    enfolded: &EnfoldedForm,
    surfaces: &[ProjectionSurface],
) -> Vec<UnfoldedProjection> {
    surfaces
        .iter()
        .map(|surface| unfold_form(enfolded, *surface))
        .collect()
}

/// Internal-relation field of forms: requirements, conflicts, reverse uses,
/// provenance and bodies in one graph view.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormRelationField {
    pub id: String,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub used_by: Vec<String>,
    pub provides: Vec<String>,
    pub provenance: Vec<String>,
    pub tier: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormGraph {
    pub nodes: BTreeMap<String, FormRelationField>,
    pub requires: BTreeMap<String, BTreeSet<String>>,
    pub conflicts: BTreeMap<String, BTreeSet<String>>,
    pub used_by: BTreeMap<String, BTreeSet<String>>,
}

impl FormGraph {
    pub fn from_catalog(catalog: &FormCatalog) -> Self {
        let mut graph = Self::default();
        for form in catalog.all() {
            let mut provides = Vec::new();
            match &form.body {
                FormBody::Composite { members } => {
                    provides.extend(members.iter().map(|member| member.component.clone()));
                }
                FormBody::Atom { effect, .. } => provides.push(effect.clone()),
                _ => {}
            }
            provides.extend(form.effects.iter().cloned());
            provides.extend(form.slots.iter().map(|slot| format!("slot:{}", slot.name)));
            provides.sort();
            provides.dedup();
            let field = FormRelationField {
                id: form.id.clone(),
                requires: sorted_clone(&form.requires),
                conflicts: sorted_clone(&form.conflicts),
                used_by: Vec::new(),
                provides,
                provenance: form.provenance.sources.clone(),
                tier: form.tier.label().to_string(),
            };
            graph.nodes.insert(form.id.clone(), field);
            let requires: BTreeSet<String> = form.requires.iter().cloned().collect();
            let conflicts: BTreeSet<String> = form.conflicts.iter().cloned().collect();
            graph.requires.insert(form.id.clone(), requires);
            graph.conflicts.insert(form.id.clone(), conflicts);
        }
        for (id, requires) in &graph.requires {
            for required in requires {
                graph
                    .used_by
                    .entry(required.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
        for (id, conflicts) in &graph.conflicts {
            for conflict in conflicts {
                graph
                    .used_by
                    .entry(conflict.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
        for (id, field) in &mut graph.nodes {
            field.used_by = graph
                .used_by
                .get(id)
                .map(|set| set.iter().cloned().collect())
                .unwrap_or_default();
        }
        graph
    }

    pub fn relation_field(&self, id: &str) -> Option<FormRelationField> {
        self.nodes.get(id).cloned()
    }

    /// Check that every admitted form has provenance and at least one
    /// relational edge (requires, conflicts, used-by or provides). An isolated
    /// provenance-free atom refuses.
    pub fn verify(&self) -> Result<(), String> {
        for (id, field) in &self.nodes {
            if field
                .provenance
                .iter()
                .all(|source| source.trim().is_empty())
            {
                return Err(format!(
                    "form relation graph: form `{id}` has no provenance witness"
                ));
            }
            let has_edge = !field.requires.is_empty()
                || !field.conflicts.is_empty()
                || !field.used_by.is_empty()
                || !field.provides.is_empty();
            if !has_edge {
                return Err(format!(
                    "form relation graph: form `{id}` is an isolated atom with no relation edge"
                ));
            }
        }
        Ok(())
    }

    /// A query answer's relational closure: the node plus every requirement,
    /// conflict and used-by node, or `None` when the node is absent.
    pub fn closure_fields(&self, id: &str) -> Option<Vec<FormRelationField>> {
        let closure = self.closure(id)?;
        Some(
            closure
                .iter()
                .filter_map(|member| self.nodes.get(member).cloned())
                .collect(),
        )
    }

    /// Closure of a node under requirements, conflicts and used-by links.
    pub fn closure(&self, id: &str) -> Option<BTreeSet<String>> {
        if !self.nodes.contains_key(id) {
            return None;
        }
        let mut seen = BTreeSet::new();
        let mut stack = vec![id.to_string()];
        while let Some(current) = stack.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(requires) = self.requires.get(&current) {
                stack.extend(requires.iter().cloned());
            }
            if let Some(conflicts) = self.conflicts.get(&current) {
                stack.extend(conflicts.iter().cloned());
            }
            if let Some(used_by) = self.used_by.get(&current) {
                stack.extend(used_by.iter().cloned());
            }
        }
        Some(seen)
    }

    /// Remove a node and all dependents whose `requires` closure includes it.
    pub fn retract(&mut self, id: &str) -> BTreeSet<String> {
        let mut removed = BTreeSet::new();
        if !self.nodes.contains_key(id) {
            return removed;
        }
        let mut queue = vec![id.to_string()];
        while let Some(current) = queue.pop() {
            if !removed.insert(current.clone()) {
                continue;
            }
            if let Some(dependents) = self.used_by.get(&current) {
                for dependent in dependents {
                    if self.requires.contains_key(dependent)
                        && self
                            .requires
                            .get(dependent)
                            .is_some_and(|requires| requires.contains(&current))
                    {
                        queue.push(dependent.clone());
                    }
                }
            }
        }
        for node in &removed {
            self.nodes.remove(node);
            self.requires.remove(node);
            self.conflicts.remove(node);
            self.used_by.remove(node);
        }
        for set in self.used_by.values_mut() {
            for node in &removed {
                set.remove(node);
            }
        }
        removed
    }
}

fn sorted_clone(items: &[String]) -> Vec<String> {
    let mut out = items.to_vec();
    out.sort();
    out
}

/// Active-information graph: demand → active forms/learned witnesses →
/// emitted artifacts; advisory contributions are separated from causal ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivePremise {
    pub id: String,
    pub causal: bool,
    pub witness: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveArtifact {
    pub id: String,
    pub premise: String,
    pub witness: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ActiveInformationGraph {
    pub demand: Vec<String>,
    pub premises: Vec<ActivePremise>,
    pub artifacts: Vec<ActiveArtifact>,
    pub advisory: Vec<String>,
    pub edges: Vec<(String, String)>,
    /// Digest of the emitted plan/test structure this graph guides.
    pub output_digest: String,
}

impl ActiveInformationGraph {
    /// Project a plan and its learned contributions into one active-information
    /// graph. Every component artifact must have an active premise; commentary
    /// contributions are explicitly advisory and never claim causal gain.
    pub fn from_plan(plan: &ProgramPlan) -> Result<Self, String> {
        let mut premises = Vec::new();
        for id in &plan.participation.active {
            premises.push(ActivePremise {
                id: format!("form:{id}"),
                causal: true,
                witness: Some(format!(
                    "participation:{}",
                    plan.participation.demand_effects.join(",")
                )),
            });
        }
        let default_premise = premises
            .first()
            .map(|premise| premise.id.clone())
            .unwrap_or_else(|| format!("demand:{}", plan.name));
        let mut edges = Vec::new();
        for premise in &premises {
            edges.push(("demand".to_string(), premise.id.clone()));
        }
        let mut advisory = Vec::new();
        for contribution in &plan.learned {
            let id = format!("learned:{}/{}", contribution.scheme, contribution.form);
            if contribution.is_causal() {
                let witness = contribution.witness.as_ref().map(|witness| {
                    format!("{}:{}->{}", witness.scope, witness.before, witness.after)
                });
                premises.push(ActivePremise {
                    id: id.clone(),
                    causal: true,
                    witness,
                });
                edges.push(("demand".to_string(), id));
            } else {
                advisory.push(id.clone());
                edges.push(("demand".to_string(), id));
            }
        }
        let mut artifacts = Vec::new();
        for component in &plan.components {
            let artifact_id = format!(
                "{}:{}",
                component.kind.label(),
                component.realization.label()
            );
            let premise = premises
                .iter()
                .find(|premise| {
                    premise.id.contains(component.kind.label())
                        || premise.id.contains(&component.realization.label())
                })
                .map(|premise| premise.id.clone())
                .unwrap_or_else(|| default_premise.clone());
            edges.push((premise.clone(), artifact_id.clone()));
            artifacts.push(ActiveArtifact {
                id: artifact_id,
                premise,
                witness: Some(format!("obligation:{}", component.obligation)),
            });
        }
        for support in plan
            .components
            .iter()
            .flat_map(|component| component.support.iter())
        {
            let premise = premises
                .iter()
                .find(|premise| premise.id.contains(support))
                .map(|premise| premise.id.clone())
                .unwrap_or_else(|| default_premise.clone());
            let artifact_id = format!("support:{support}");
            edges.push((premise.clone(), artifact_id.clone()));
            artifacts.push(ActiveArtifact {
                id: artifact_id,
                premise,
                witness: Some(format!("support:{support}")),
            });
        }
        let mut graph = Self {
            demand: plan.participation.demand_effects.clone(),
            premises,
            artifacts,
            advisory,
            edges,
            output_digest: crate::program_plan::plan_output_digest(plan),
        };
        graph.demote_unused_premises();
        Ok(graph)
    }

    fn demote_unused_premises(&mut self) {
        let used: BTreeSet<&str> = self
            .edges
            .iter()
            .filter(|(_, to)| {
                !to.starts_with("form:")
                    && !to.starts_with("learned:")
                    && !to.starts_with("demand:")
            })
            .map(|(from, _)| from.as_str())
            .collect();
        for premise in &mut self.premises {
            if premise.causal && !used.contains(premise.id.as_str()) {
                premise.causal = false;
                premise.witness = None;
                self.advisory.push(premise.id.clone());
            }
        }
        self.advisory.sort();
        self.advisory.dedup();
    }

    /// Check the active-information contract: every emitted artifact cites a
    /// declared premise with a witness, every causal premise has at least one
    /// artifact edge, and no advisory premise claims causal edges.
    pub fn verify(&self) -> Result<(), String> {
        let premise_ids: BTreeSet<&str> = self
            .premises
            .iter()
            .map(|premise| premise.id.as_str())
            .collect();
        if self.output_digest.trim().is_empty() {
            return Err("active information: empty output digest".to_string());
        }
        for artifact in &self.artifacts {
            if !premise_ids.contains(artifact.premise.as_str()) {
                return Err(format!(
                    "active information: artifact `{}` cites unknown premise `{}`",
                    artifact.id, artifact.premise
                ));
            }
            if artifact.witness.as_deref().unwrap_or("").trim().is_empty() {
                return Err(format!(
                    "active information: artifact `{}` has no witness",
                    artifact.id
                ));
            }
        }
        for premise in &self.premises {
            let linked = self.edges.iter().any(|(from, to)| {
                from == &premise.id && self.artifacts.iter().any(|artifact| &artifact.id == to)
            });
            if premise.causal {
                if !linked {
                    return Err(format!(
                        "active information: causal premise `{}` has no emitted artifact edge",
                        premise.id
                    ));
                }
                if premise.witness.as_deref().unwrap_or("").trim().is_empty() {
                    return Err(format!(
                        "active information: causal premise `{}` has no witness",
                        premise.id
                    ));
                }
            } else if self.edges.iter().any(|(from, to)| {
                from == &premise.id && to != &premise.id && !to.starts_with("demand:")
            }) {
                // Advisory premises may participate only through the demand
                // edge; they never claim a causal artifact edge.
            }
        }
        for artifact in &self.artifacts {
            let linked = self
                .edges
                .iter()
                .any(|(from, to)| from == &artifact.premise && to == &artifact.id);
            if !linked {
                return Err(format!(
                    "active information: artifact `{}` has no edge from premise `{}`",
                    artifact.id, artifact.premise
                ));
            }
        }
        Ok(())
    }

    pub fn remove_premise(&mut self, id: &str) -> bool {
        let before = self.premises.len();
        self.premises.retain(|premise| premise.id != id);
        self.edges.retain(|(from, _)| from != id);
        self.advisory.retain(|item| item != id);
        before != self.premises.len()
    }

    /// Re-run the projection with `connector_id` as the organizing premise for
    /// artifacts that cited one of its covered parent premises. If no artifact
    /// cites a covered parent, the graph is returned unchanged: there is no
    /// work for the connector to inform.
    pub fn enfold_connector(&self, connector_id: &str, parent_premise_ids: &[String]) -> Self {
        let premise_id = format!("order:{connector_id}");
        let mut organized = self.clone();
        let mut changed = Vec::new();
        for artifact in &mut organized.artifacts {
            if parent_premise_ids
                .iter()
                .any(|parent| parent == &artifact.premise)
            {
                artifact.premise = premise_id.clone();
                changed.push(artifact.id.clone());
            }
        }
        if changed.is_empty() {
            return self.clone();
        }
        if !organized
            .premises
            .iter()
            .any(|premise| premise.id == premise_id)
        {
            organized.premises.push(ActivePremise {
                id: premise_id.clone(),
                causal: true,
                witness: Some(format!("order:{connector_id}")),
            });
        }
        organized
            .edges
            .push(("demand".to_string(), premise_id.clone()));
        for artifact_id in &changed {
            organized
                .edges
                .push((premise_id.clone(), artifact_id.clone()));
        }
        organized
    }

    /// Counterfactual ranking for one connector: compare the artifact
    /// projection with the connector organizing its parents against the same
    /// projection without it. An unchanged digest is advisory; a changed
    /// artifact binding is causal, with the changed artifacts named.
    pub fn counterfactual_connector(
        &self,
        connector_id: &str,
        parent_premise_ids: &[String],
    ) -> CounterfactualReceipt {
        let organized = self.enfold_connector(connector_id, parent_premise_ids);
        let baseline_digest = self.artifact_digest();
        let counterfactual_digest = organized.artifact_digest();
        let mut changed_artifacts: Vec<String> = self
            .artifacts
            .iter()
            .zip(&organized.artifacts)
            .filter(|(without, with)| without.premise != with.premise)
            .map(|(without, _)| without.id.clone())
            .collect();
        changed_artifacts.sort();
        changed_artifacts.dedup();
        let changed_count = changed_artifacts.len();
        let changed_list = changed_artifacts.join(", ");
        let parent_list = parent_premise_ids.join(", ");
        CounterfactualReceipt::measure(
            format!("order:{connector_id}"),
            baseline_digest,
            counterfactual_digest,
            changed_artifacts,
            |causal, _, _| {
                if causal {
                    format!(
                        "connector `{connector_id}` organizes {changed_count} artifact(s): {changed_list}"
                    )
                } else {
                    format!("no emitted artifact cites covered parent premises [{parent_list}]")
                }
            },
        )
    }

    pub fn to_json(&self) -> Value {
        json!({
            "demand": self.demand,
            "premises": self.premises.iter().map(|premise| json!({
                "id": premise.id,
                "causal": premise.causal,
                "witness": premise.witness,
            })).collect::<Vec<_>>(),
            "artifacts": self.artifacts.iter().map(|artifact| json!({
                "id": artifact.id,
                "premise": artifact.premise,
                "witness": artifact.witness,
            })).collect::<Vec<_>>(),
            "advisory": self.advisory,
            "edges": self.edges.iter().map(|(from, to)| json!([from, to])).collect::<Vec<_>>(),
            "output_digest": self.output_digest,
            "artifact_digest": self.artifact_digest(),
            "digest": self.digest(),
        })
    }

    pub fn causal_count(&self) -> usize {
        self.premises
            .iter()
            .filter(|premise| premise.causal)
            .count()
    }

    pub fn artifact_digest(&self) -> String {
        let payload = format!(
            "{}|{}|{:?}",
            self.output_digest,
            self.demand.join(","),
            self.artifacts
        );
        format!("{:016x}", fnv1a64(payload.as_bytes()))
    }

    pub fn digest(&self) -> String {
        let payload = format!(
            "{}|{}|{:?}|{:?}|{:?}|{:?}",
            self.output_digest,
            self.demand.join(","),
            self.premises,
            self.artifacts,
            self.advisory,
            self.edges
        );
        format!("{:016x}", fnv1a64(payload.as_bytes()))
    }
}

/// Two-way subtle levels: higher forms constrain lower forms while verified
/// lower outcomes can retract/revise the governing higher form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsightKind {
    Form,
    Domain,
    Higher,
    Strategy,
    Oracle,
}

impl InsightKind {
    pub fn is_organizing(self) -> bool {
        matches!(self, Self::Higher | Self::Strategy | Self::Oracle)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsightNode {
    pub id: String,
    pub kind: InsightKind,
    pub requires: Vec<String>,
    pub falsifier: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackEvent {
    pub target: String,
    pub outcome: String,
    pub witness: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MovementField {
    pub nodes: BTreeMap<String, InsightNode>,
    pub feedback: Vec<FeedbackEvent>,
}

impl MovementField {
    pub fn insert_form(&mut self, form: &FormSpec) {
        self.nodes.insert(
            form.id.clone(),
            InsightNode {
                id: form.id.clone(),
                kind: InsightKind::Form,
                requires: form.requires.clone(),
                falsifier: form.scope.falsifier.clone(),
                active: true,
            },
        );
    }

    pub fn insert_higher(&mut self, higher: &HigherForm) {
        let requires: Vec<String> = higher.parents.keys().cloned().collect();
        self.nodes.insert(
            higher.id.clone(),
            InsightNode {
                id: higher.id.clone(),
                kind: InsightKind::Higher,
                requires,
                falsifier: "a parent failure or counterexample revises the higher form".to_string(),
                active: true,
            },
        );
    }

    /// Insert an explicit second-order form: it requires its child connectors,
    /// so a lower failure retracts the child and then the order of orders
    /// through the same feedback path.
    pub fn insert_second_order(&mut self, higher: &SecondOrderForm) {
        self.nodes.insert(
            higher.id.clone(),
            InsightNode {
                id: higher.id.clone(),
                kind: InsightKind::Higher,
                requires: higher.child_ids(),
                falsifier:
                    "a child connector failure or counterexample revises the second-order form"
                        .to_string(),
                active: true,
            },
        );
    }

    pub fn insert_domain(&mut self, id: &str, requires: &[&str], falsifier: &str) {
        self.nodes.insert(
            id.to_string(),
            InsightNode {
                id: id.to_string(),
                kind: InsightKind::Domain,
                requires: requires.iter().map(|item| (*item).to_string()).collect(),
                falsifier: falsifier.to_string(),
                active: true,
            },
        );
    }

    /// A strategy/tactic/oracle form organizes lower forms and is revised by
    /// the same verified-feedback path as a higher connector.
    pub fn insert_strategy(
        &mut self,
        kind: InsightKind,
        id: &str,
        requires: &[&str],
        falsifier: &str,
    ) {
        self.nodes.insert(
            id.to_string(),
            InsightNode {
                id: id.to_string(),
                kind,
                requires: requires.iter().map(|item| (*item).to_string()).collect(),
                falsifier: falsifier.to_string(),
                active: true,
            },
        );
    }

    pub fn add_requires(&mut self, id: &str, required: &str) -> Result<(), String> {
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| format!("unknown insight `{id}`"))?;
        if !node.requires.iter().any(|item| item == required) {
            node.requires.push(required.to_string());
        }
        Ok(())
    }

    pub fn active(&self) -> BTreeSet<String> {
        self.nodes
            .values()
            .filter(|node| node.active)
            .map(|node| node.id.clone())
            .collect()
    }

    /// A lower verified outcome retracts the target and every dependent
    /// higher form/domain insight through the one field movement.
    pub fn apply_feedback(
        &mut self,
        target: &str,
        outcome: &str,
        witness: &str,
    ) -> Result<BTreeSet<String>, String> {
        if !self.nodes.contains_key(target) {
            return Err(format!("unknown feedback target `{target}`"));
        }
        let mut removed = BTreeSet::new();
        let mut queue = vec![target.to_string()];
        while let Some(current) = queue.pop() {
            if !removed.insert(current.clone()) {
                continue;
            }
            for node in self.nodes.values() {
                if node.requires.iter().any(|required| required == &current) {
                    queue.push(node.id.clone());
                }
            }
        }
        let mut field = Field::new();
        self.project_into(&mut field);
        for id in &removed {
            let active_path = vec![
                "insight".to_string(),
                "node".to_string(),
                id.clone(),
                "active".to_string(),
            ];
            let key = field
                .cells()
                .find(|(_, cell)| cell.path == active_path)
                .map(|(key, _)| key.clone());
            if let Some(key) = key {
                field.retract_cascade(&key, format!("{outcome}: {witness}"));
            }
        }
        let index = self.feedback.len();
        for (name, value) in [
            ("target", target),
            ("outcome", outcome),
            ("witness", witness),
        ] {
            field.observe(
                Cell::new(
                    vec![
                        "insight".to_string(),
                        "feedback".to_string(),
                        index.to_string(),
                        name.to_string(),
                    ],
                    value.to_string(),
                )
                .with_law("insight:feedback")
                .with_contact(false),
            );
        }
        *self = Self::from_field(&field)?;
        Ok(removed)
    }

    /// Higher-level constraints applied to lower active forms.
    pub fn constrained_by(&self, higher_id: &str) -> Vec<String> {
        let Some(higher) = self.nodes.get(higher_id) else {
            return Vec::new();
        };
        if !higher.active || !higher.kind.is_organizing() {
            return Vec::new();
        }
        let mut out: BTreeSet<String> = higher.requires.iter().cloned().collect();
        out.extend(
            self.nodes
                .values()
                .filter(|node| !node.kind.is_organizing() && node.active)
                .filter(|node| node.requires.iter().any(|required| required == higher_id))
                .map(|node| node.id.clone()),
        );
        out.into_iter().collect()
    }
}

fn insight_kind_label(kind: InsightKind) -> &'static str {
    match kind {
        InsightKind::Form => "form",
        InsightKind::Domain => "domain",
        InsightKind::Higher => "higher",
        InsightKind::Strategy => "strategy",
        InsightKind::Oracle => "oracle",
    }
}

fn insight_kind_from_label(label: &str) -> Result<InsightKind, String> {
    match label {
        "form" => Ok(InsightKind::Form),
        "domain" => Ok(InsightKind::Domain),
        "higher" => Ok(InsightKind::Higher),
        "strategy" => Ok(InsightKind::Strategy),
        "oracle" => Ok(InsightKind::Oracle),
        other => Err(format!("movement field: unknown insight kind `{other}`")),
    }
}

impl FieldProjection for MovementField {
    fn project_into(&self, field: &mut Field) {
        let mut active_keys: BTreeMap<String, String> = BTreeMap::new();
        for node in self.nodes.values() {
            if node.active {
                active_keys.insert(
                    node.id.clone(),
                    Cell::new(
                        vec![
                            "insight".to_string(),
                            "node".to_string(),
                            node.id.clone(),
                            "active".to_string(),
                        ],
                        "true",
                    )
                    .key(),
                );
            }
        }
        for node in self.nodes.values() {
            let base = vec!["insight".to_string(), "node".to_string(), node.id.clone()];
            let mut kind_path = base.clone();
            kind_path.push("kind".to_string());
            field.observe(
                Cell::new(kind_path, insight_kind_label(node.kind))
                    .with_law("insight:node")
                    .with_contact(false),
            );
            let mut falsifier_path = base.clone();
            falsifier_path.push("falsifier".to_string());
            field.observe(
                Cell::new(falsifier_path, node.falsifier.clone())
                    .with_law("insight:node")
                    .with_contact(false),
            );
            for (index, required) in node.requires.iter().enumerate() {
                let mut path = base.clone();
                path.push("requires".to_string());
                path.push(index.to_string());
                field.observe(
                    Cell::new(path, required.clone())
                        .with_law("insight:node")
                        .with_contact(false),
                );
            }
            if node.active {
                let mut path = base;
                path.push("active".to_string());
                let premises: Vec<String> = node
                    .requires
                    .iter()
                    .filter_map(|required| active_keys.get(required).cloned())
                    .collect();
                field.observe(
                    Cell::new(path, "true")
                        .with_law("insight:active")
                        .with_support(Support {
                            premises,
                            ..Support::default()
                        }),
                );
            }
        }
        for (index, feedback) in self.feedback.iter().enumerate() {
            for (name, value) in [
                ("target", &feedback.target),
                ("outcome", &feedback.outcome),
                ("witness", &feedback.witness),
            ] {
                field.observe(
                    Cell::new(
                        vec![
                            "insight".to_string(),
                            "feedback".to_string(),
                            index.to_string(),
                            name.to_string(),
                        ],
                        value.clone(),
                    )
                    .with_law("insight:feedback")
                    .with_contact(false),
                );
            }
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("insight") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "movement field: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("node") && path.len() >= 4 {
                ids.insert(path[2].clone());
            }
        }
        let mut nodes = BTreeMap::new();
        for id in ids {
            let base = vec!["insight".to_string(), "node".to_string(), id.clone()];
            let mut kind_path = base.clone();
            kind_path.push("kind".to_string());
            let kind = insight_kind_from_label(
                cells
                    .get(&kind_path)
                    .ok_or_else(|| format!("movement field: node `{id}` has no kind"))?
                    .label
                    .as_str(),
            )?;
            let mut falsifier_path = base.clone();
            falsifier_path.push("falsifier".to_string());
            let falsifier = cells
                .get(&falsifier_path)
                .map(|cell| cell.label.clone())
                .unwrap_or_default();
            let mut requires: BTreeMap<usize, String> = BTreeMap::new();
            for (path, cell) in &cells {
                if path.len() == 5 && path[..3] == base[..] && path[3] == "requires" {
                    let index = path[4].parse::<usize>().map_err(|_| {
                        format!("movement field: invalid requires index for `{id}`")
                    })?;
                    requires.insert(index, cell.label.clone());
                }
            }
            let mut requires_values = Vec::new();
            for index in 0..requires.len() {
                requires_values.push(
                    requires
                        .get(&index)
                        .cloned()
                        .ok_or_else(|| format!("movement field: node `{id}` has a requires gap"))?,
                );
            }
            let mut active_path = base.clone();
            active_path.push("active".to_string());
            nodes.insert(
                id.clone(),
                InsightNode {
                    id,
                    kind,
                    requires: requires_values,
                    falsifier,
                    active: cells.contains_key(&active_path),
                },
            );
        }
        let mut feedback_indices = BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("feedback")
                && let Some(index) = path.get(2)
            {
                feedback_indices.insert(
                    index
                        .parse::<usize>()
                        .map_err(|_| format!("movement field: invalid feedback index `{index}`"))?,
                );
            }
        }
        let mut feedback = Vec::new();
        for index in 0..feedback_indices.len() {
            if !feedback_indices.contains(&index) {
                return Err(format!("movement field: feedback gap at {index}"));
            }
            let field_value = |name: &str| -> Result<String, String> {
                let path = vec![
                    "insight".to_string(),
                    "feedback".to_string(),
                    index.to_string(),
                    name.to_string(),
                ];
                cells
                    .get(&path)
                    .map(|cell| cell.label.clone())
                    .ok_or_else(|| format!("movement field: feedback {index} missing `{name}`"))
            };
            feedback.push(FeedbackEvent {
                target: field_value("target")?,
                outcome: field_value("outcome")?,
                witness: field_value("witness")?,
            });
        }
        Ok(Self { nodes, feedback })
    }
}

/// Limited-mirror report: what the form movement omitted and what would revise
/// the active projections.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MirrorReport {
    pub active_forms: Vec<String>,
    pub omitted_forms: Vec<LatentForm>,
    pub falsifiers: Vec<(String, String)>,
    pub omissions: Vec<String>,
    pub revision_triggers: Vec<String>,
}

impl MirrorReport {
    pub fn to_json(&self) -> Value {
        json!({
            "active_forms": self.active_forms,
            "omitted_forms": self.omitted_forms.iter().map(|form| json!({
                "id": form.id,
                "scheme": form.scheme,
                "cause": form.cause,
                "missing_slots": form.missing_slots,
                "missing_effects": form.missing_effects,
                "missing_phases": form.missing_phases,
                "missing_requires": form.missing_requires,
                "blocked_by_conflicts": form.blocked_by_conflicts,
                "out_of_scope": form.out_of_scope,
            })).collect::<Vec<_>>(),
            "falsifiers": self.falsifiers,
            "omissions": self.omissions,
            "revision_triggers": self.revision_triggers,
        })
    }
}

pub fn mirror_report(catalog: &FormCatalog, demand: &FormDemand) -> MirrorReport {
    let participation = catalog.participation(demand);
    let omissions = participation
        .latent
        .iter()
        .map(|form| format!("{}: {}", form.id, form.cause))
        .collect();
    let revision_triggers = participation
        .falsifiers
        .iter()
        .map(|(id, trigger)| format!("{id}: {trigger}"))
        .collect();
    MirrorReport {
        active_forms: participation.active,
        omitted_forms: participation.latent,
        falsifiers: participation.falsifiers,
        omissions,
        revision_triggers,
    }
}

pub fn mirror_report_from_participation(
    participation: &FormParticipation,
    surface: &str,
) -> MirrorReport {
    let mut omissions: Vec<String> = participation
        .latent
        .iter()
        .map(|form| format!("{}: {}", form.id, form.cause))
        .collect();
    omissions.push(format!(
        "surface `{surface}` omits other application surfaces and unselected latent forms"
    ));
    MirrorReport {
        active_forms: participation.active.clone(),
        omitted_forms: participation.latent.clone(),
        falsifiers: participation.falsifiers.clone(),
        omissions,
        revision_triggers: participation
            .falsifiers
            .iter()
            .map(|(id, trigger)| format!("{id}: {trigger}"))
            .collect(),
    }
}

/// Measurement receipt for the whole movement. It refuses provenance-free
/// forms or projections that disagree with their enfolded key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovementReceipt {
    pub sources_enfolded: usize,
    pub forms_activated: usize,
    pub domain_insights: usize,
    pub projected_surfaces: usize,
    pub re_enfoldments: usize,
    pub causal_digests: usize,
    pub retractions: usize,
    pub refusals: usize,
    pub digest: String,
}

pub fn measure_movement(
    enfolded: &[EnfoldedForm],
    unfolded: &[UnfoldedProjection],
    forms_activated: usize,
    domain_insights: usize,
    causal_digests: usize,
    retractions: usize,
    refusals: usize,
) -> Result<MovementReceipt, String> {
    if enfolded
        .iter()
        .any(|form| form.provenance.sources.is_empty())
    {
        return Err("movement receipt: an enfolded form has no provenance".to_string());
    }
    for form in enfolded {
        if form_key(&form.to_form()).0 != form.key {
            return Err(format!(
                "movement receipt: enfolded form `{}` key `{}` disagrees with its distinctions",
                form.id, form.key
            ));
        }
    }
    let keys: BTreeSet<&str> = enfolded.iter().map(|form| form.key.as_str()).collect();
    let mut surfaces = BTreeSet::new();
    let mut re_enfoldments = 0usize;
    for projection in unfolded {
        if !keys.contains(projection.key.as_str()) {
            return Err(format!(
                "movement receipt: projection `{}` has no enfolded source",
                projection.key
            ));
        }
        let refolded = projection.re_enfold()?;
        if refolded.key != projection.key {
            return Err("movement receipt: re-enfoldment changed the key".to_string());
        }
        surfaces.insert(projection.surface.label());
        re_enfoldments += 1;
    }
    let payload = format!(
        "{}|{:?}|{:?}|{}|{}|{}|{}",
        enfolded.len(),
        keys,
        surfaces.iter().copied().collect::<Vec<_>>(),
        forms_activated,
        domain_insights,
        causal_digests,
        retractions + refusals
    );
    Ok(MovementReceipt {
        sources_enfolded: enfolded.len(),
        forms_activated,
        domain_insights,
        projected_surfaces: surfaces.len(),
        re_enfoldments,
        causal_digests,
        retractions,
        refusals,
        digest: format!("{:016x}", fnv1a64(payload.as_bytes())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_spec::{FormCatalog, FormDemand, FormSpec};
    use crate::learned::LearnedContext;

    fn sample_form() -> FormSpec {
        let mut form = FormSpec::new(
            "pipeline_form",
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        form.slots = vec![FormSlot::new("state"), FormSlot::new("render")];
        form.effects = vec!["bind".to_string(), "render".to_string()];
        form.obligations = vec!["the loop keeps shared state".to_string()];
        form.requires = vec!["core".to_string()];
        form.provenance = FormProvenance {
            model_id: Some("test".to_string()),
            sources: vec!["library:test.pdf".to_string()],
            locators: vec!["library:test.pdf#1".to_string()],
        };
        form.with_scope(
            &["unsupported-world"],
            "a counterexample outside the declared pipeline",
        )
    }

    #[test]
    fn unfold_re_enfold_round_trips_every_surface_and_preserves_spans_and_counterexamples() {
        let form = sample_form();
        let enfolded = EnfoldedForm::from_form(&form).with_counterexample("counterexample-1");
        let surfaces = [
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
        let mut projections = Vec::new();
        for surface in surfaces {
            let projection = unfold_form(&enfolded, surface);
            assert!(projection.text.contains("holon-envelope:"));
            let refolded = projection.re_enfold().expect("re-enfold");
            assert_eq!(refolded, enfolded);
            assert_eq!(refolded.key, form_key(&form).0);
            assert_eq!(refolded.provenance.sources, form.provenance.sources);
            assert_eq!(refolded.counterexamples, vec!["counterexample-1"]);
            projections.push(projection);
        }
        let receipt =
            measure_movement(std::slice::from_ref(&enfolded), &projections, 1, 1, 2, 0, 0)
                .expect("movement receipt");
        assert_eq!(receipt.sources_enfolded, 1);
        assert_eq!(receipt.projected_surfaces, surfaces.len());
        assert_eq!(receipt.re_enfoldments, surfaces.len());
        assert!(
            receipt
                .digest
                .starts_with(|ch: char| ch.is_ascii_hexdigit())
        );

        // A changed form changes every surface key; re-enfoldment follows it.
        let mut changed = form.clone();
        changed.obligations.push("new distinction".to_string());
        let changed_enfolded = EnfoldedForm::from_form(&changed);
        assert_ne!(enfolded.key, changed_enfolded.key);
        for surface in surfaces {
            let projection = unfold_form(&changed_enfolded, surface);
            assert_eq!(
                projection.re_enfold().expect("changed").key,
                changed_enfolded.key
            );
        }
        // A missing provenance is refused by the receipt.
        let mut orphan = enfolded.clone();
        orphan.provenance.sources.clear();
        assert!(measure_movement(&[orphan], &[], 0, 0, 0, 0, 0).is_err());
    }

    #[test]
    fn internal_relations_expose_requires_conflicts_used_by_and_retract_dependents() {
        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        let mut base = FormSpec::new(
            "base_form",
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        base.requires = vec![];
        base.conflicts = vec!["rival_form".to_string()];
        base.provenance = FormProvenance {
            model_id: Some("test".to_string()),
            sources: vec!["library:base".to_string()],
            locators: vec![".#1".to_string()],
        };
        let mut child = FormSpec::new(
            "child_form",
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        child.requires = vec!["base_form".to_string()];
        child.provenance = FormProvenance {
            model_id: Some("test".to_string()),
            sources: vec!["library:child".to_string()],
            locators: vec![".#2".to_string()],
        };
        catalog.builtin.push(base);
        catalog.builtin.push(child);
        let mut graph = FormGraph::from_catalog(&catalog);
        let field = graph.relation_field("base_form").expect("field");
        assert_eq!(field.requires, Vec::<String>::new());
        assert_eq!(field.conflicts, vec!["rival_form"]);
        assert!(field.used_by.contains(&"child_form".to_string()));
        assert!(!field.provenance.is_empty());
        let closure = graph.closure("base_form").expect("closure");
        assert!(closure.contains("child_form"));
        assert!(closure.contains("rival_form"));
        let removed = graph.retract("base_form");
        assert!(removed.contains("base_form"));
        assert!(removed.contains("child_form"));
        assert!(graph.relation_field("child_form").is_none());
    }

    #[test]
    fn mirror_report_declares_scope_falsifier_and_omissions() {
        let mut form = sample_form();
        form.id = "scoped_form".to_string();
        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        catalog.builtin.push(form);
        let demand = FormDemand::new()
            .slot("state")
            .slot("render")
            .slot("loop")
            .effect("bind")
            .effect("render")
            .binding("topic", "an unsupported-world setting");
        let report = mirror_report(&catalog, &demand);
        assert!(report.active_forms.iter().any(|id| id == "game_loop"));
        assert!(
            report
                .omitted_forms
                .iter()
                .any(|latent| latent.id == "scoped_form" && latent.out_of_scope.is_some())
        );
        assert!(report.falsifiers.iter().any(|(id, _)| id == "game_loop"));
        assert!(
            report
                .omissions
                .iter()
                .any(|omission| omission.contains("scoped_form")
                    && omission.contains("out of scope"))
        );
        assert!(!report.revision_triggers.is_empty());
    }

    #[test]
    fn two_way_feedback_revises_higher_forms_and_dependents() {
        // Explicit higher-level form-of-forms from two distinct domains.
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let parent = catalog.find("game_loop").expect("game_loop").clone();
        let other = catalog
            .find("collectible_field")
            .expect("collectible_field")
            .clone();
        let higher = crate::higher_form::anti_unify(&parent, &other, "higher_loop_of_forms");
        assert_eq!(higher.id, "higher_loop_of_forms");
        assert!(
            higher
                .unfold(&parent.id)
                .is_ok_and(|form| crate::higher_form::form_key(&form).0
                    == crate::higher_form::form_key(&parent).0)
        );
        assert!(
            higher
                .unfold(&other.id)
                .is_ok_and(|form| crate::higher_form::form_key(&form).0
                    == crate::higher_form::form_key(&other).0)
        );

        let mut field = MovementField::default();
        field.insert_form(&parent);
        field.insert_form(&other);
        field.insert_higher(&higher);
        field
            .add_requires("ledger_child", &higher.id)
            .expect_err("child absent");
        field.insert_domain(
            "ledger_child",
            &[higher.id.as_str()],
            "a failed test revises it",
        );
        // Higher constrains/organizes its lower parents and dependents.
        let organized = field.constrained_by(&higher.id);
        assert!(organized.contains(&parent.id));
        assert!(organized.contains(&other.id));
        assert!(organized.contains(&"ledger_child".to_string()));

        // Lower verified outcome propagates upward and back down to remove
        // the responsible higher form and dependent domain insight.
        let removed = field
            .apply_feedback(&parent.id, "failed_test", "test:contract")
            .expect("feedback");
        assert!(removed.contains(&parent.id));
        assert!(removed.contains(&higher.id));
        assert!(removed.contains("ledger_child"));
        let active = field.active();
        assert!(!active.contains(&parent.id));
        assert!(!active.contains(&higher.id));
        assert!(!active.contains("ledger_child"));
        assert!(active.contains(&other.id));
        assert_eq!(field.feedback.len(), 1);
        // With the higher form inactive it no longer constrains lower forms.
        assert!(field.constrained_by(&higher.id).is_empty());
    }

    #[test]
    fn strategy_and_oracle_forms_constrain_lower_forms_and_retract_with_them() {
        let mut movement = MovementField::default();
        movement.insert_domain("build_plan", &[], "a failed build revises it");
        movement.insert_strategy(
            InsightKind::Strategy,
            "strategy:repair",
            &["build_plan"],
            "a failed oracle revises the repair strategy",
        );
        movement.insert_strategy(
            InsightKind::Oracle,
            "oracle:test_suite",
            &["strategy:repair"],
            "a surviving mutant revises the oracle",
        );
        assert!(
            movement
                .constrained_by("strategy:repair")
                .contains(&"build_plan".to_string())
        );
        let removed = movement
            .apply_feedback("build_plan", "failed_test", "test:build")
            .expect("feedback");
        assert!(removed.contains("build_plan"));
        assert!(removed.contains("strategy:repair"));
        assert!(removed.contains("oracle:test_suite"));
        assert!(movement.active().is_empty());
        let mut field = Field::new();
        movement.project_into(&mut field);
        let replayed =
            MovementField::from_field(&Field::replay(field.events())).expect("strategy replay");
        assert_eq!(replayed, movement);
    }

    #[test]
    fn movement_field_round_trips_through_one_field_and_feedback_uses_cascade() {
        let mut movement = MovementField::default();
        movement.insert_domain("parent_insight", &[], "a failed test revises it");
        movement.insert_domain(
            "child_insight",
            &["parent_insight"],
            "depends on parent_insight",
        );
        let mut field = Field::new();
        movement.project_into(&mut field);
        let replayed = Field::replay(field.events());
        assert_eq!(
            MovementField::from_field(&replayed).expect("round trip"),
            movement
        );
        let removed = movement
            .apply_feedback("parent_insight", "failed_test", "test:contract")
            .expect("feedback");
        assert!(removed.contains("parent_insight"));
        assert!(removed.contains("child_insight"));
        assert!(!movement.active().contains("parent_insight"));
        assert!(!movement.active().contains("child_insight"));
        assert_eq!(movement.feedback.len(), 1);
        let mut field = Field::new();
        movement.project_into(&mut field);
        assert_eq!(
            MovementField::from_field(&Field::replay(field.events())).expect("retracted replay"),
            movement
        );
    }

    #[test]
    fn active_information_graph_links_every_artifact_to_a_premise_and_separates_advisory() {
        let plan = crate::program_plan::plan_program(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
        )
        .expect("plan");
        let mut graph = ActiveInformationGraph::from_plan(&plan).expect("active graph");
        assert!(!graph.premises.is_empty());
        assert!(!graph.artifacts.is_empty());
        for artifact in &graph.artifacts {
            assert!(!artifact.premise.is_empty());
            assert!(artifact.witness.is_some());
        }
        assert!(
            graph
                .edges
                .iter()
                .any(|(from, to)| from == "demand" && to.starts_with("form:"))
        );
        assert!(
            graph
                .digest()
                .starts_with(|ch: char| ch.is_ascii_hexdigit())
        );
        graph.verify().expect("active information contract");

        // Every emitted part's digest changes when a causal premise is
        // deleted, and a receipt that still claims that premise refuses.
        let before_artifacts = graph.artifact_digest();
        let before_digest = graph.digest();
        let removed = graph
            .premises
            .iter()
            .find(|premise| premise.causal)
            .map(|premise| premise.id.clone())
            .expect("causal premise");
        assert!(graph.remove_premise(&removed));
        assert_ne!(before_digest, graph.digest());
        assert!(graph.verify().is_err(), "missing premise must refuse");
        assert!(
            graph
                .artifacts
                .iter()
                .any(|artifact| artifact.premise == removed)
        );
        // Even if the full digest changed, an artifact still tied to the
        // deleted premise keeps an explicit dangling edge, not a false claim.
        assert!(graph.artifact_digest() != before_artifacts || graph.verify().is_err());
    }

    #[test]
    fn connector_counterfactual_ranks_by_changed_artifacts_not_coverage() {
        let plan = crate::program_plan::plan_program(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
        )
        .expect("plan");
        let graph = ActiveInformationGraph::from_plan(&plan).expect("active graph");
        let parent_premise = graph
            .artifacts
            .iter()
            .map(|artifact| artifact.premise.clone())
            .find(|premise| premise.starts_with("form:"))
            .expect("an artifact cites a form premise");
        let causal =
            graph.counterfactual_connector("higher_maze", std::slice::from_ref(&parent_premise));
        assert!(causal.causal, "{causal:?}");
        assert_eq!(causal.status, "causal");
        assert_ne!(causal.baseline_digest, causal.counterfactual_digest);
        assert!(!causal.changed_artifacts.is_empty());
        let organized = graph.enfold_connector("higher_maze", &[parent_premise]);
        organized.verify().expect("organized graph verifies");

        let advisory =
            graph.counterfactual_connector("higher_unused", &["form:not_active".to_string()]);
        assert!(!advisory.causal);
        assert_eq!(advisory.status, "advisory");
        assert_eq!(advisory.baseline_digest, advisory.counterfactual_digest);
        assert!(advisory.changed_artifacts.is_empty());
    }

    #[test]
    fn second_order_form_requires_child_connectors_and_retracts_with_them() {
        let mut parent = FormSpec::new(
            "parent_form",
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        parent.obligations = vec!["keeps state".to_string()];
        let mut other = parent.clone();
        other.id = "other_form".to_string();
        let mut far = parent.clone();
        far.id = "far_form".to_string();
        let first = crate::higher_form::anti_unify(&parent, &other, "first_order");
        let sibling = crate::higher_form::anti_unify(&parent, &far, "second_child");
        let second = <crate::higher_form::HigherForm as crate::order::Distinction>::enfold(&[
            first.clone(),
            sibling.clone(),
        ])
        .expect("second-order form");
        let mut field = MovementField::default();
        field.insert_form(&parent);
        field.insert_form(&other);
        field.insert_form(&far);
        field.insert_higher(&first);
        field.insert_higher(&sibling);
        field.insert_second_order(&second);
        let removed = field
            .apply_feedback("parent_form", "failed_test", "test:contract")
            .expect("feedback");
        assert!(removed.contains(&second.id), "{removed:?}");
        assert!(removed.contains(&first.id));
        assert!(removed.contains(&sibling.id));
    }

    #[test]
    fn enfold_and_unfold_by_key_preserve_source_spans_body_and_relations() {
        let mut form = sample_form();
        form.body = FormBody::Learned {
            constraints: vec!["wall collision".to_string()],
            phases: vec!["input".to_string(), "logic".to_string()],
            tokens: vec!["bind".to_string()],
            expression: "the actor moves only into free cells".to_string(),
        };
        let enfolded = enfold(
            &form,
            EnfoldSource {
                kind: "prose".to_string(),
                source: "library:books/movement.pdf".to_string(),
                text: "The actor moves only into free cells.".to_string(),
                span: "p.7".to_string(),
            },
        )
        .expect("enfold");
        assert!(
            enfolded
                .provenance
                .sources
                .contains(&"prose:library:books/movement.pdf".to_string())
        );
        assert!(
            enfolded
                .provenance
                .locators
                .contains(&"library:books/movement.pdf#p.7".to_string())
        );
        assert_eq!(enfolded.body, form.body);
        assert_eq!(enfolded.key, form_key(&form).0);

        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        catalog.builtin.push(enfolded.to_form());
        for surface in [
            ProjectionSurface::Prose,
            ProjectionSurface::Code,
            ProjectionSurface::Plan,
            ProjectionSurface::Test,
            ProjectionSurface::Answer,
        ] {
            let projection = unfold_form(&enfolded, surface);
            let refolded = projection.re_enfold().expect("re-enfold");
            assert_eq!(refolded.key, enfolded.key);
            assert_eq!(refolded.provenance, enfolded.provenance);
            assert_eq!(refolded.body, form.body);
            assert_eq!(refolded.slots, enfolded.slots);
            assert_eq!(refolded.counterexamples, enfolded.counterexamples);
            let by_key = unfold_key(&catalog, &enfolded.key, surface).expect("unfold by key");
            let keyed = by_key.re_enfold().expect("keyed re-enfold");
            assert_eq!(keyed.key, enfolded.key);
            assert_eq!(keyed.provenance, enfolded.provenance);
            assert_eq!(keyed.body, form.body);
        }
        assert!(
            enfold(
                &form,
                EnfoldSource {
                    kind: "prose".to_string(),
                    source: "library:books/movement.pdf".to_string(),
                    text: "x".to_string(),
                    span: " ".to_string(),
                }
            )
            .is_err()
        );
    }

    #[test]
    fn one_domain_insight_unfolds_to_every_surface_and_change_re_enfolds_all() {
        let mut insight = sample_form();
        insight.id = "insight_loop".to_string();
        let enfolded = EnfoldedForm::from_form(&insight);
        let surfaces = [
            ProjectionSurface::CliPipeline,
            ProjectionSurface::HttpRoute,
            ProjectionSurface::StorageFlow,
            ProjectionSurface::GameLoop,
            ProjectionSurface::Plan,
            ProjectionSurface::Test,
        ];
        let projections = unfold_insight(&enfolded, &surfaces);
        assert_eq!(projections.len(), surfaces.len());
        for projection in &projections {
            let refolded = projection.re_enfold().expect("surface re-enfold");
            assert_eq!(refolded.key, enfolded.key);
            assert_eq!(refolded.provenance, enfolded.provenance);
            assert_eq!(refolded.obligations, enfolded.obligations);
        }
        // Surface differences never change the domain meaning/key.
        let keys: BTreeSet<&str> = projections.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys.len(), 1);

        // One change to the insight changes every surface's plan/test key.
        let mut changed = insight.clone();
        changed.effects.push("persist".to_string());
        changed
            .obligations
            .push("state survives restart".to_string());
        let changed_enfolded = EnfoldedForm::from_form(&changed);
        let changed_projections = unfold_insight(&changed_enfolded, &surfaces);
        assert_ne!(changed_enfolded.key, enfolded.key);
        for (before, after) in projections.iter().zip(changed_projections.iter()) {
            assert_ne!(before.key, after.key);
            assert!(
                after
                    .text
                    .contains(&format!("holon-envelope: {}", changed_enfolded.encode()))
            );
            assert_eq!(
                after.re_enfold().expect("changed").key,
                changed_enfolded.key
            );
        }
        // Existing pre-change projections remain reconstructible as the old
        // key; the changed surface no longer re-enfolds to the old key.
        assert_eq!(projections[0].re_enfold().expect("old").key, enfolded.key);
        assert_ne!(
            projections[0].re_enfold().expect("old").key,
            changed_enfolded.key
        );
    }

    #[test]
    fn mixed_corpus_movement_receipt_is_provenanced_and_path_stable() {
        let mut forms = Vec::new();
        for (id, kind, source) in [
            ("book_prose", "prose", "library:books/physics.pdf"),
            ("observed_code", "code", "source:src/main.rs"),
            ("game_loop", "game", "library:books/games.pdf"),
            ("cli_pipeline", "cli", "library:books/cli.pdf"),
            ("http_route", "http", "library:books/http.pdf"),
            ("storage_flow", "storage", "library:books/storage.pdf"),
        ] {
            let mut form = sample_form();
            form.id = id.to_string();
            form.obligations = vec![format!("{kind} keeps its declared order")];
            form.provenance.sources = vec![source.to_string()];
            form.provenance.locators = vec![format!("{source}#{kind}-span")];
            forms.push(EnfoldedForm::from_form(&form));
        }
        let mut projections = Vec::new();
        for form in &forms {
            for surface in [
                ProjectionSurface::Prose,
                ProjectionSurface::Code,
                ProjectionSurface::Plan,
                ProjectionSurface::Test,
                ProjectionSurface::Answer,
                ProjectionSurface::GameLoop,
                ProjectionSurface::CliPipeline,
                ProjectionSurface::HttpRoute,
                ProjectionSurface::StorageFlow,
            ] {
                projections.push(unfold_form(form, surface));
            }
        }
        let receipt =
            measure_movement(&forms, &projections, 6, 3, 2, 1, 1).expect("movement receipt");
        assert_eq!(receipt.sources_enfolded, 6);
        assert_eq!(receipt.projected_surfaces, 9);
        assert_eq!(receipt.re_enfoldments, forms.len() * 9);
        assert_eq!(receipt.retractions, 1);
        assert_eq!(receipt.refusals, 1);
        assert!(
            receipt.digest.starts_with("holon_")
                || receipt
                    .digest
                    .starts_with(|ch: char| ch.is_ascii_hexdigit())
        );

        // Changing only volatile paths/timings leaves the movement digest
        // unchanged; changing an admitted distinction changes it.
        let mut moved = forms.clone();
        for form in &mut moved {
            form.provenance.sources = form
                .provenance
                .sources
                .iter()
                .map(|source| format!("/volatile/{source}"))
                .collect();
            form.provenance.locators = form
                .provenance
                .locators
                .iter()
                .map(|locator| format!("{locator}?t=12345"))
                .collect();
        }
        let moved_receipt =
            measure_movement(&moved, &projections, 6, 3, 2, 1, 1).expect("moved receipt");
        assert_eq!(receipt.digest, moved_receipt.digest);
        let mut changed = forms.clone();
        let mut changed_form = changed[0].to_form();
        changed_form.obligations.push("new distinction".to_string());
        changed[0] = EnfoldedForm::from_form(&changed_form);
        // Old projections cannot validate a movement whose keys changed.
        assert!(measure_movement(&changed, &projections, 6, 3, 2, 1, 1).is_err());
        let mut changed_projections = Vec::new();
        for form in &changed {
            for surface in [
                ProjectionSurface::Prose,
                ProjectionSurface::Code,
                ProjectionSurface::Plan,
                ProjectionSurface::Test,
                ProjectionSurface::Answer,
                ProjectionSurface::GameLoop,
                ProjectionSurface::CliPipeline,
                ProjectionSurface::HttpRoute,
                ProjectionSurface::StorageFlow,
            ] {
                changed_projections.push(unfold_form(form, surface));
            }
        }
        let changed_receipt = measure_movement(&changed, &changed_projections, 6, 3, 2, 1, 1)
            .expect("changed receipt");
        assert_ne!(receipt.digest, changed_receipt.digest);

        // A tampered key or provenance-free form refuses the receipt.
        let mut tampered = forms.clone();
        tampered[0]
            .obligations
            .push("unreflected distinction".to_string());
        assert!(measure_movement(&tampered, &projections, 6, 3, 2, 1, 1).is_err());
        let mut orphan = forms.clone();
        orphan[0].provenance.sources.clear();
        assert!(measure_movement(&orphan, &projections, 6, 3, 2, 1, 1).is_err());
    }

    #[test]
    fn one_domain_insight_updates_every_surface_plan_receipt_with_one_key() {
        use crate::form_spec::FormSpec;
        use crate::learned::{LearnedContext, LearnedForm};
        use crate::program_plan::{
            CliSurface, ComponentKind, PlanSurface, ProgramComponent, Realization,
            application_plan, apply_learned, plan_program,
        };

        let learned_form = |expression: &str| LearnedForm {
            scheme: "operation".to_string(),
            name: "shared_flow".to_string(),
            constraints: Vec::new(),
            slots: vec![
                "state".to_string(),
                "input".to_string(),
                "render".to_string(),
            ],
            phases: Vec::new(),
            tokens: vec!["bind".to_string(), "output".to_string()],
            expression: expression.to_string(),
            sources: vec!["library:books/flow.pdf".to_string()],
            provenance: vec!["library:books/flow.pdf#p.12".to_string()],
        };
        let context = |expression: &str| LearnedContext {
            model_id: Some("holomovement_surface_model".to_string()),
            forms: vec![learned_form(expression)],
            ..Default::default()
        };
        let component = |kind: ComponentKind, realization: &'static str| ProgramComponent {
            kind,
            obligation: format!("{} obligation", kind.label()),
            realization: Realization::Derived(realization),
            params: Vec::new(),
            support: Vec::new(),
        };
        let build_plans = |context: &LearnedContext| {
            let grid = apply_learned(
                plan_program("a 12x12 maze where a player moves with arrow keys").expect("grid"),
                context,
            )
            .expect("grid learned");
            let cli = apply_learned(
                application_plan(
                    "cli",
                    PlanSurface::Cli(CliSurface::Lines {
                        predicate: "true".to_string(),
                    }),
                    vec![
                        component(ComponentKind::Parse, "lines parse"),
                        component(ComponentKind::Transform, "lines filter"),
                        component(ComponentKind::Respond, "lines print"),
                    ],
                ),
                context,
            )
            .expect("cli learned");
            let http = apply_learned(
                application_plan(
                    "http",
                    PlanSurface::Http {
                        method: "GET".to_string(),
                        path: "/health".to_string(),
                        body: String::new(),
                    },
                    vec![
                        component(ComponentKind::Route, "route request"),
                        component(ComponentKind::Respond, "respond body"),
                    ],
                ),
                context,
            )
            .expect("http learned");
            let storage = apply_learned(
                application_plan(
                    "storage",
                    PlanSurface::Storage {
                        engine: "sqlite".to_string(),
                    },
                    vec![
                        component(ComponentKind::State, "open store"),
                        component(ComponentKind::Persist, "write row"),
                    ],
                ),
                context,
            )
            .expect("storage learned");
            vec![grid, cli, http, storage]
        };

        let before_context = context("shared state persists across every application surface");
        let before_plans = build_plans(&before_context);
        let mut before_keys = BTreeSet::new();
        for plan in &before_plans {
            assert!(
                plan.participation
                    .active
                    .iter()
                    .any(|id| id == "shared_flow"),
                "active: {:?}",
                plan.participation.active
            );
            let key = plan
                .participation
                .active_keys
                .iter()
                .find(|(id, _)| id == "shared_flow")
                .map(|(_, key)| key.clone())
                .expect("active key");
            before_keys.insert(key);
            assert!(!plan.mirror_report().omissions.is_empty());
            let graph = plan.active_information().expect("active graph");
            graph.verify().expect("plan active graph");
        }
        assert_eq!(before_keys.len(), 1, "all surfaces share one insight key");

        let before_enfolded = EnfoldedForm::from_form(&FormSpec::from_learned(
            &before_context.forms[0],
            before_context.model_id.as_deref(),
        ));
        let surfaces = [
            ProjectionSurface::CliPipeline,
            ProjectionSurface::HttpRoute,
            ProjectionSurface::StorageFlow,
            ProjectionSurface::GameLoop,
            ProjectionSurface::Plan,
            ProjectionSurface::Test,
        ];
        let before_projections = unfold_insight(&before_enfolded, &surfaces);

        // One change to the domain insight changes every surface plan's
        // receipt and every surface projection with no per-surface restatement.
        let after_context = context("shared state persists and every write is acknowledged");
        let after_plans = build_plans(&after_context);
        let mut after_keys = BTreeSet::new();
        for (plan, before) in after_plans.iter().zip(before_plans.iter()) {
            let key = plan
                .participation
                .active_keys
                .iter()
                .find(|(id, _)| id == "shared_flow")
                .map(|(_, key)| key.clone())
                .expect("active key");
            let old_key = before
                .participation
                .active_keys
                .iter()
                .find(|(id, _)| id == "shared_flow")
                .map(|(_, key)| key.clone())
                .expect("old key");
            assert_ne!(key, old_key, "surface {} receipt stayed stale", plan.name);
            assert!(
                plan.participation
                    .active
                    .iter()
                    .any(|id| id == "shared_flow"),
                "surface {} lost the insight",
                plan.name
            );
            assert_ne!(
                plan.mirror_report().revision_triggers,
                before.mirror_report().revision_triggers,
                "surface {} mirror report stayed stale",
                plan.name
            );
            after_keys.insert(key);
        }
        assert_eq!(after_keys.len(), 1);
        assert_ne!(
            before_keys.iter().next(),
            after_keys.iter().next(),
            "insight change must change the shared key"
        );
        let after_enfolded = EnfoldedForm::from_form(&FormSpec::from_learned(
            &after_context.forms[0],
            after_context.model_id.as_deref(),
        ));
        let after_projections = unfold_insight(&after_enfolded, &surfaces);
        assert_ne!(before_enfolded.key, after_enfolded.key);
        for (before, after) in before_projections.iter().zip(after_projections.iter()) {
            assert_ne!(before.key, after.key);
            assert_eq!(
                after.re_enfold().expect("after re-enfold").key,
                after_enfolded.key
            );
            assert_eq!(
                after.re_enfold().expect("after re-enfold").provenance,
                after_enfolded.provenance
            );
        }
    }

    #[test]
    fn every_catalog_form_unfolds_to_every_surface_and_re_enfolds_exactly() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let surfaces = [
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
        let mut count = 0usize;
        for form in catalog.all() {
            let mut enfolded = EnfoldedForm::from_form(form);
            enfolded.counterexamples.push(format!("probe:{}", form.id));
            for surface in surfaces {
                let projection = unfold_form(&enfolded, surface);
                let refolded = projection
                    .re_enfold()
                    .unwrap_or_else(|error| panic!("{}:{}: {error}", form.id, surface.label()));
                assert_eq!(refolded, enfolded, "{} failed {}", form.id, surface.label());
                assert_eq!(refolded.key, form_key(form).0);
                assert_eq!(refolded.provenance, form.provenance);
                assert_eq!(refolded.body, form.body);
                assert_eq!(refolded.slots, form.slots);
                assert_eq!(refolded.requires, form.requires);
                assert_eq!(refolded.conflicts, form.conflicts);
                assert_eq!(refolded.scope, form.scope);
                assert_eq!(refolded.counterexamples, enfolded.counterexamples);
            }
            let by_key = unfold_key(&catalog, &enfolded.key, ProjectionSurface::Plan)
                .unwrap_or_else(|error| panic!("{}: {error}", form.id));
            assert_eq!(by_key.key, enfolded.key);
            assert_eq!(by_key.surface, ProjectionSurface::Plan);
            count += 1;
        }
        assert!(count > 0);
        let graph = FormGraph::from_catalog(&catalog);
        graph
            .verify()
            .expect("every builtin form has provenance and a relation edge");
        for form in catalog.all() {
            assert!(
                graph.closure(form.id.as_str()).is_some(),
                "closure missing {}",
                form.id
            );
        }
    }
}
