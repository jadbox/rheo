//! One shared form IR projected from every built-in and learned vocabulary.
//!
//! Concepts, atomic templates, core forms, spatial/kinetic specs, and learned
//! library forms all project into [`FormSpec`]. Matching consumes typed slots
//! and effects instead of parallel keyword vocabularies; provenance and tier
//! travel with the form.

use crate::form::{CONCEPTS, CORE_FORMS, ConceptForm, ConceptRealization, CoreFormSpec};
use crate::kinetic::{self, KineticFormSpec};
use crate::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
use crate::spatial::{self, SpatialFormSpec};
use crate::template::{EffectKind, LearnedTemplate, TEMPLATES, Template};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormScheme {
    Core,
    Composite,
    Atom,
    Spatial,
    Kinetic,
    Construction,
    Conditional,
    Operation,
    Definition,
    Law,
    Term,
    Other(String),
}

impl FormScheme {
    pub fn from_label(label: &str) -> Self {
        match label {
            "core" => Self::Core,
            "composite" | "concept" => Self::Composite,
            "atom" | "template" => Self::Atom,
            "spatial" => Self::Spatial,
            "kinetic" => Self::Kinetic,
            "construction" => Self::Construction,
            "conditional" => Self::Conditional,
            "operation" => Self::Operation,
            "definition" => Self::Definition,
            "law" => Self::Law,
            "term" => Self::Term,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Core => "core",
            Self::Composite => "composite",
            Self::Atom => "atom",
            Self::Spatial => "spatial",
            Self::Kinetic => "kinetic",
            Self::Construction => "construction",
            Self::Conditional => "conditional",
            Self::Operation => "operation",
            Self::Definition => "definition",
            Self::Law => "law",
            Self::Term => "term",
            Self::Other(other) => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormTier {
    Builtin,
    Observed,
    Inferred,
    Hypothetical,
}

impl FormTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Observed => "observed",
            Self::Inferred => "inferred",
            Self::Hypothetical => "hypothetical",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormProvenance {
    pub model_id: Option<String>,
    pub sources: Vec<String>,
    pub locators: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormMember {
    pub component: String,
    pub obligation: String,
    pub realization: String,
    pub support: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormBody {
    Composite {
        members: Vec<FormMember>,
    },
    Atom {
        effect: String,
        params: Vec<String>,
        fields: Vec<String>,
    },
    Core {
        parent: Option<String>,
        requirements: Vec<(String, String)>,
        observation: Vec<String>,
    },
    Spatial,
    Kinetic,
    Learned {
        constraints: Vec<String>,
        phases: Vec<String>,
        tokens: Vec<String>,
        expression: String,
    },
}

/// A single typed form record shared by built-in and learned vocabularies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormSpec {
    pub id: String,
    pub scheme: FormScheme,
    pub slots: Vec<String>,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub order: Vec<(String, String)>,
    pub guards: Vec<String>,
    pub effects: Vec<String>,
    pub body: FormBody,
    pub obligations: Vec<String>,
    pub provenance: FormProvenance,
    pub tier: FormTier,
}

/// Typed plan demand used to unify a form against a composed plan.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormDemand {
    pub slots: BTreeSet<String>,
    pub effects: BTreeSet<String>,
    pub phases: Vec<String>,
}

impl FormDemand {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        let slot = slot.into();
        self.slots.insert(canonical(&slot).to_string());
        self
    }

    pub fn effect(mut self, effect: impl Into<String>) -> Self {
        self.effects.insert(effect.into());
        self
    }

    pub fn phase(mut self, phase: impl Into<String>) -> Self {
        let phase = phase.into();
        let phase = canonical(&phase).to_string();
        if !self.phases.contains(&phase) {
            self.phases.push(phase);
        }
        self
    }

    pub fn has_slot(&self, slot: &str) -> bool {
        self.slots.contains(canonical(slot))
    }

    pub fn has_effect(&self, effect: &str) -> bool {
        self.effects.contains(effect)
    }
}

/// Canonical slot aliases across concepts, learned forms, and plan phases.
pub fn canonical(slot: &str) -> &str {
    match slot {
        "output" | "render" | "display" => "render",
        "logic" | "rules" | "resolve" => "logic",
        "input" | "controls" | "keys" => "input",
        "running" | "loop" | "while" => "running",
        "state" | "bind" | "store" => "state",
        "guard" | "predicate" | "conditional" => "guard",
        "event" | "when" | "otherwise" => "event",
        "transition" | "step" | "motion" => "transition",
        "role" | "actor" | "adversary" | "collectible" | "wall" => "role",
        "window" | "timer" | "duration" => "window",
        "resource" | "lives" | "pool" => "resource",
        "schedule" | "wave" | "release" => "schedule",
        "power" | "pickup" => "power",
        "goal" | "win" | "lose" => "goal",
        "statement" | "stmt" | "return" | "op" => "statement",
        other => other,
    }
}

impl FormSpec {
    pub fn new(
        id: impl Into<String>,
        scheme: FormScheme,
        body: FormBody,
        tier: FormTier,
    ) -> Self {
        Self {
            id: id.into(),
            scheme,
            slots: Vec::new(),
            requires: Vec::new(),
            conflicts: Vec::new(),
            order: Vec::new(),
            guards: Vec::new(),
            effects: Vec::new(),
            body,
            obligations: Vec::new(),
            provenance: FormProvenance::default(),
            tier,
        }
    }

    pub fn from_concept(concept: &ConceptForm) -> Self {
        let mut slots = Vec::new();
        let mut effects = Vec::new();
        let mut obligations = Vec::new();
        let mut members = Vec::new();
        for provided in concept.provides {
            let component = provided.kind.label().to_string();
            if !slots.contains(&component) {
                slots.push(component.clone());
            }
            let (realization, declaration) = match provided.realization {
                ConceptRealization::Derived(law) => {
                    (format!("derived:{law}"), law.to_string())
                }
                ConceptRealization::Template(name) => {
                    (format!("template:{name}"), name.to_string())
                }
            };
            if !effects.contains(&declaration) {
                effects.push(declaration);
            }
            for support in provided.support {
                if !effects.contains(&support.to_string()) {
                    effects.push((*support).to_string());
                }
            }
            obligations.push(provided.obligation.to_string());
            members.push(FormMember {
                component,
                obligation: provided.obligation.to_string(),
                realization,
                support: provided
                    .support
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
            });
        }
        let mut spec = Self::new(
            concept.name,
            FormScheme::Composite,
            FormBody::Composite { members },
            FormTier::Builtin,
        );
        spec.slots = slots;
        spec.requires = concept.requires.iter().map(|name| (*name).to_string()).collect();
        spec.conflicts = concept.conflicts.iter().map(|name| (*name).to_string()).collect();
        spec.effects = effects;
        spec.obligations = obligations;
        spec
    }

    pub fn from_template(template: &Template) -> Self {
        let mut spec = Self::new(
            template.name,
            FormScheme::Atom,
            FormBody::Atom {
                effect: template.effect.label().to_string(),
                params: template.params.iter().map(|name| (*name).to_string()).collect(),
                fields: template.fields.iter().map(|name| (*name).to_string()).collect(),
            },
            FormTier::Builtin,
        );
        spec.slots = template.params.iter().map(|name| (*name).to_string()).collect();
        spec.effects = vec![template.effect.label().to_string()];
        spec
    }

    pub fn from_core_form(core: &CoreFormSpec) -> Self {
        let mut spec = Self::new(
            core.name,
            FormScheme::Core,
            FormBody::Core {
                parent: core.parent.map(str::to_string),
                requirements: core
                    .requirements
                    .iter()
                    .map(|requirement| {
                        (
                            requirement.slot.to_string(),
                            requirement.obligation_contains.to_string(),
                        )
                    })
                    .collect(),
                observation: core.observation.iter().map(|value| (*value).to_string()).collect(),
            },
            FormTier::Builtin,
        );
        spec.slots = core
            .requirements
            .iter()
            .chain(core.optional.iter())
            .map(|requirement| requirement.slot.to_string())
            .collect();
        spec.requires = core.parent.map(|parent| vec![parent.to_string()]).unwrap_or_default();
        spec.obligations = core
            .requirements
            .iter()
            .filter(|requirement| !requirement.obligation_contains.is_empty())
            .map(|requirement| requirement.obligation_contains.to_string())
            .collect();
        spec
    }

    pub fn from_spatial(spec: &SpatialFormSpec) -> Self {
        let mut form = Self::new(spec.name, FormScheme::Spatial, FormBody::Spatial, FormTier::Builtin);
        form.slots = vec!["layout".to_string()];
        form.obligations = spec.obligations.iter().map(|text| (*text).to_string()).collect();
        form
    }

    pub fn from_kinetic(spec: &KineticFormSpec) -> Self {
        let mut form = Self::new(spec.name, FormScheme::Kinetic, FormBody::Kinetic, FormTier::Builtin);
        form.slots = spec
            .states
            .iter()
            .map(|(role, state)| format!("{role}.{state}"))
            .collect();
        form.obligations = spec.obligations.iter().map(|text| (*text).to_string()).collect();
        form
    }

    pub fn from_learned(form: &LearnedForm, model_id: Option<&str>) -> Self {
        let scheme = FormScheme::from_label(&form.scheme);
        let id = if form.name.is_empty() {
            form.scheme.clone()
        } else {
            form.name.clone()
        };
        let mut spec = Self::new(
            id,
            scheme,
            FormBody::Learned {
                constraints: form.constraints.clone(),
                phases: form.phases.clone(),
                tokens: form.tokens.clone(),
                expression: form.expression.clone(),
            },
            FormTier::Inferred,
        );
        spec.slots = form.slots.iter().map(|slot| canonical(slot).to_string()).collect();
        spec.effects = form.tokens.clone();
        for window in form.phases.windows(2) {
            spec.order.push((window[0].clone(), window[1].clone()));
        }
        spec.guards = form
            .tokens
            .iter()
            .filter(|token| matches!(token.as_str(), "guard" | "predicate" | "conditional" | "when"))
            .cloned()
            .collect();
        if !form.expression.is_empty() {
            spec.obligations.push(form.expression.clone());
        }
        spec.provenance = FormProvenance {
            model_id: model_id.map(str::to_string),
            sources: form.sources.clone(),
            locators: form.provenance.clone(),
        };
        spec
    }

    pub fn from_learned_spatial(form: &LearnedSpatial, model_id: Option<&str>) -> Self {
        let atoms: Vec<String> = form
            .composition
            .atoms
            .iter()
            .map(|atom| atom.name().to_string())
            .collect();
        let mut spec = Self::new(
            form.name.clone(),
            FormScheme::Spatial,
            FormBody::Learned {
                constraints: Vec::new(),
                phases: Vec::new(),
                tokens: atoms.clone(),
                expression: format!("spatial composition {}", form.composition.name),
            },
            FormTier::Inferred,
        );
        spec.slots = vec!["layout".to_string()];
        spec.effects = atoms.clone();
        spec.obligations = form
            .composition
            .atoms
            .iter()
            .map(|atom| atom.obligation().to_string())
            .collect();
        spec.provenance = FormProvenance {
            model_id: model_id.map(str::to_string),
            sources: form.sources.clone(),
            locators: form.provenance.clone(),
        };
        spec
    }

    pub fn from_learned_kinetic(form: &LearnedKinetic, model_id: Option<&str>) -> Self {
        let transitions = crate::kinetic::transitions_from_guarded(&form.kinetic.form);
        let events: Vec<String> = transitions
            .iter()
            .map(|transition| transition.event.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let guards: Vec<String> = transitions
            .iter()
            .flat_map(|transition| transition.guards.iter().map(|(key, _)| key.clone()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut spec = Self::new(
            form.name.clone(),
            FormScheme::Kinetic,
            FormBody::Learned {
                constraints: Vec::new(),
                phases: Vec::new(),
                tokens: events.clone(),
                expression: format!("guarded transitions: {}", transitions.len()),
            },
            FormTier::Inferred,
        );
        spec.slots = vec!["transition".to_string()];
        spec.effects = events;
        spec.guards = guards;
        spec.obligations = form.kinetic.form.obligations.clone();
        spec.provenance = FormProvenance {
            model_id: model_id.map(str::to_string),
            sources: form.sources.clone(),
            locators: form.provenance.clone(),
        };
        spec
    }

    pub fn from_learned_template(form: &LearnedTemplate, model_id: Option<&str>) -> Self {
        let atoms: Vec<String> = form.atom_names().iter().map(|name| (*name).to_string()).collect();
        let mut spec = Self::new(
            form.name.clone(),
            FormScheme::Composite,
            FormBody::Learned {
                constraints: form.replaces.iter().cloned().collect(),
                phases: Vec::new(),
                tokens: atoms.clone(),
                expression: format!("learned template atoms: {}", atoms.join(" + ")),
            },
            FormTier::Inferred,
        );
        spec.slots = form.params.clone();
        spec.effects = atoms;
        if let Some(replaces) = &form.replaces {
            spec.requires = vec![replaces.clone()];
            spec.order = vec![("template".to_string(), replaces.clone())];
        }
        spec.provenance = FormProvenance {
            model_id: model_id.map(str::to_string),
            sources: form.sources.clone(),
            locators: form.provenance.clone(),
        };
        spec
    }

    /// Number of typed slots shared between this form and a plan demand.
    pub fn shared_slots(&self, demand: &FormDemand) -> usize {
        self.slots
            .iter()
            .filter(|slot| demand.has_slot(slot))
            .count()
    }

    /// Number of effects shared between this form and a plan demand.
    pub fn shared_effects(&self, demand: &FormDemand) -> usize {
        self.effects
            .iter()
            .filter(|effect| demand.has_effect(effect))
            .count()
    }

    /// A form is applicable when its required slots are all available, any
    /// phases it names occur in the demand order, and it shares at least one
    /// slot or effect (empty-slot law/form forms match by expression instead).
    pub fn applicable(&self, demand: &FormDemand) -> bool {
        let required_slots: Vec<&str> = self
            .slots
            .iter()
            .map(String::as_str)
            .filter(|slot| !matches!(*slot, "running" | "rules"))
            .collect();
        let slots_ok = self.shared_slots(demand) > 0
            || self
                .slots
                .iter()
                .any(|slot| demand.has_slot(slot))
            || required_slots.is_empty();
        let order_ok = self.order.iter().all(|(left, right)| {
            let position = |value: &str| demand.phases.iter().position(|phase| phase == value);
            match (position(left), position(right)) {
                (Some(left), Some(right)) => left < right,
                _ => false,
            }
        });
        let phases_ok = self
            .body_phases()
            .iter()
            .all(|phase| demand.phases.iter().any(|known| known == phase));
        let effect_ok = self.effects.is_empty()
            || self.shared_effects(demand) > 0
            || self.effects.iter().any(|effect| matches!(effect.as_str(), "bind" | "state" | "stmt" | "return" | "otherwise" | "when"));
        slots_ok && order_ok && phases_ok && effect_ok
    }

    fn body_phases(&self) -> Vec<&str> {
        match &self.body {
            FormBody::Learned { phases, .. } => {
                phases.iter().map(String::as_str).collect::<Vec<_>>()
            }
            _ => Vec::new(),
        }
    }

    pub fn provenance_label(&self) -> String {
        let sources = if self.provenance.sources.is_empty() {
            "builtin".to_string()
        } else {
            self.provenance.sources.join(", ")
        };
        format!("{} [{}]", self.tier.label(), sources)
    }
}

/// One catalog of built-in and learned forms projected into the shared IR.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormCatalog {
    pub builtin: Vec<FormSpec>,
    pub learned: Vec<FormSpec>,
}

impl FormCatalog {
    pub fn from_context(context: &LearnedContext) -> Self {
        Self {
            builtin: builtin_forms(),
            learned: context.all_form_specs(),
        }
    }

    pub fn from_learned_only(context: &LearnedContext) -> Self {
        Self {
            builtin: Vec::new(),
            learned: context.all_form_specs(),
        }
    }

    pub fn find(&self, id: &str) -> Option<&FormSpec> {
        self.learned
            .iter()
            .chain(self.builtin.iter())
            .find(|form| form.id == id)
    }

    pub fn all(&self) -> impl Iterator<Item = &FormSpec> {
        self.builtin.iter().chain(self.learned.iter())
    }

    pub fn learned_applicable(&self, demand: &FormDemand) -> Vec<&FormSpec> {
        self.learned
            .iter()
            .filter(|form| form.applicable(demand))
            .collect()
    }

    pub fn summary(&self) -> (usize, usize) {
        (self.builtin.len(), self.learned.len())
    }
}

/// Project every built-in concept, template, core, spatial, and kinetic form.
pub fn builtin_forms() -> Vec<FormSpec> {
    let mut forms = Vec::new();
    forms.extend(CONCEPTS.iter().map(FormSpec::from_concept));
    forms.extend(TEMPLATES.iter().map(FormSpec::from_template));
    forms.extend(CORE_FORMS.iter().map(|form| FormSpec::from_core_form(form)));
    forms.extend(spatial_forms().iter().map(FormSpec::from_spatial));
    forms.extend(kinetic_forms().iter().map(FormSpec::from_kinetic));
    forms
}

fn spatial_forms() -> [SpatialFormSpec; 3] {
    [
        spatial::PILLAR_MAZE,
        spatial::PORTAL_MAZE,
        spatial::DECLARED_LEVEL,
    ]
}

fn kinetic_forms() -> [KineticFormSpec; 3] {
    [
        kinetic::DIRECTIONAL_ROLE,
        kinetic::SPARSE_PICKUP,
        kinetic::ROLE_MODE_MACHINE,
    ]
}

/// Adapt a template's effect vocabulary into the shared effect label.
pub fn effect_label(effect: EffectKind) -> &'static str {
    effect.label()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_form_projects_into_the_shared_ir() {
        let forms = builtin_forms();
        assert!(forms.len() >= CONCEPTS.len() + TEMPLATES.len() + 5);
        for concept in CONCEPTS {
            let spec = forms
                .iter()
                .find(|form| form.id == concept.name && form.scheme == FormScheme::Composite)
                .unwrap_or_else(|| panic!("missing concept {}", concept.name));
            assert!(spec.slots.len() >= concept.provides.len().min(1));
        }
        for template in TEMPLATES {
            let spec = forms
                .iter()
                .find(|form| form.id == template.name && form.scheme == FormScheme::Atom)
                .unwrap_or_else(|| panic!("missing template {}", template.name));
            match &spec.body {
                FormBody::Atom { effect, params, fields } => {
                    assert_eq!(effect, template.effect.label());
                    assert_eq!(params.len(), template.params.len());
                    assert_eq!(fields.len(), template.fields.len());
                }
                other => panic!("{} body is {other:?}", template.name),
            }
        }
    }

    #[test]
    fn learned_forms_project_with_provenance_and_typed_matching() {
        let learned = LearnedForm {
            scheme: "operation".to_string(),
            name: "loop_when".to_string(),
            constraints: vec![],
            slots: vec!["state".to_string(), "input".to_string(), "rules".to_string()],
            phases: vec![],
            tokens: vec!["bind".to_string(), "when".to_string(), "state".to_string()],
            expression: String::new(),
            sources: vec!["library:books/rust_book.pdf".to_string()],
            provenance: vec!["library:books/rust_book.pdf#line:1".to_string()],
        };
        let spec = FormSpec::from_learned(&learned, Some("model_test"));
        assert_eq!(spec.scheme, FormScheme::Operation);
        assert_eq!(spec.tier, FormTier::Inferred);
        assert!(spec.provenance.sources[0].starts_with("library:"));
        let demand = FormDemand::new()
            .slot("state")
            .slot("input")
            .slot("output")
            .effect("bind")
            .effect("when")
            .phase("input")
            .phase("logic")
            .phase("render");
        assert_eq!(spec.shared_slots(&demand), 2);
        assert_eq!(spec.shared_effects(&demand), 2);
        assert!(spec.applicable(&demand));
        assert!(!FormSpec::from_template(&TEMPLATES[0]).applicable(&FormDemand::new()));
        let context = LearnedContext {
            model_id: Some("model_test".to_string()),
            forms: vec![learned],
            ..Default::default()
        };
        let catalog = FormCatalog::from_context(&context);
        assert_eq!(catalog.summary().1, 1);
        assert!(catalog.find("loop_when").is_some());
        assert!(catalog.find("role_state").is_some());
        assert_eq!(catalog.learned_applicable(&demand).len(), 1);
    }
}
