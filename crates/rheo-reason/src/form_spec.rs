//! One shared form IR projected from every built-in and learned vocabulary.
//!
//! Concepts, atomic templates, core forms, spatial/kinetic specs, and learned
//! library forms all project into [`FormSpec`]. Matching consumes typed slots
//! and effects instead of parallel keyword vocabularies; provenance and tier
//! travel with the form.

use crate::form::{
    CONCEPTS, CORE_FORMS, ConceptForm, ConceptRealization, CoreFormSpec, match_forms,
};
use crate::kinetic::{self, KineticFormSpec};
use crate::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
use crate::program_plan::ProgramPlan;
use crate::spatial::{self, SpatialFormSpec};
use crate::template::{EffectKind, LearnedTemplate, TEMPLATES, Template};
use std::collections::{BTreeMap, BTreeSet};

/// Function words, copulas, and question scaffolding never activate a form on
/// their own; they remain provenance in the prompt, not demand cues.
fn prompt_stopword(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "and"
            | "are"
            | "as"
            | "at"
            | "be"
            | "by"
            | "can"
            | "do"
            | "does"
            | "for"
            | "from"
            | "how"
            | "if"
            | "in"
            | "into"
            | "is"
            | "it"
            | "its"
            | "me"
            | "my"
            | "not"
            | "of"
            | "on"
            | "or"
            | "that"
            | "the"
            | "then"
            | "this"
            | "to"
            | "was"
            | "we"
            | "were"
            | "what"
            | "when"
            | "why"
            | "with"
            | "you"
            | "your"
    )
}

fn cue_has_content(cue: &str) -> bool {
    let cue = cue.trim();
    if cue.is_empty() {
        return false;
    }
    let tokens: Vec<&str> = cue
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty() {
        // Punctuation/operator cues such as `?` are structural only when a
        // caller explicitly typed them; stopword tokens never pass.
        return cue.chars().any(|ch| !ch.is_alphanumeric() && !ch.is_whitespace());
    }
    tokens
        .iter()
        .any(|token| token.len() >= 2 && !prompt_stopword(token))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormScheme {
    Higher,
    Core,
    Composite,
    Atom,
    Spatial,
    Kinetic,
    Construction,
    Conditional,
    Operation,
    Definition,
    Document,
    Law,
    Term,
    Other(String),
}

impl FormScheme {
    pub fn from_label(label: &str) -> Self {
        match label {
            "higher" => Self::Higher,
            "core" => Self::Core,
            "composite" | "concept" => Self::Composite,
            "atom" | "template" => Self::Atom,
            "spatial" => Self::Spatial,
            "kinetic" => Self::Kinetic,
            "construction" => Self::Construction,
            "conditional" => Self::Conditional,
            "operation" => Self::Operation,
            "definition" => Self::Definition,
            "document_form" | "document" => Self::Document,
            "law" => Self::Law,
            "term" => Self::Term,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Higher => "higher",
            Self::Core => "core",
            Self::Composite => "composite",
            Self::Atom => "atom",
            Self::Spatial => "spatial",
            Self::Kinetic => "kinetic",
            Self::Construction => "construction",
            Self::Conditional => "conditional",
            Self::Operation => "operation",
            Self::Definition => "definition",
            Self::Document => "document_form",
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
    pub fn canonical(self) -> plugin_api::Tier {
        match self {
            Self::Builtin => plugin_api::Tier::Builtin,
            Self::Observed => plugin_api::Tier::Observed,
            Self::Inferred => plugin_api::Tier::Inferred,
            Self::Hypothetical => plugin_api::Tier::Hypothetical,
        }
    }

    pub fn from_canonical(tier: plugin_api::Tier) -> Option<Self> {
        match tier {
            plugin_api::Tier::Builtin => Some(Self::Builtin),
            plugin_api::Tier::Observed => Some(Self::Observed),
            plugin_api::Tier::Inferred => Some(Self::Inferred),
            plugin_api::Tier::Hypothetical => Some(Self::Hypothetical),
            _ => None,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::from_canonical(plugin_api::Tier::from_label(label)?)
    }

    pub fn label(self) -> &'static str {
        self.canonical().label()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormProvenance {
    pub model_id: Option<String>,
    pub sources: Vec<String>,
    pub locators: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotKind {
    State,
    Input,
    Logic,
    Render,
    Role,
    Guard,
    Event,
    Transition,
    Window,
    Resource,
    Schedule,
    Power,
    Goal,
    Layout,
    Statement,
    Claim,
    Evidence,
    Explanation,
    Paragraph,
    Section,
    Term,
    DefinitionBlock,
    Procedure,
    Constraint,
    Example,
    Reference,
    Code,
    Table,
    Note,
    List,
    Proof,
    TemplateParam,
    Other(String),
}

impl SlotKind {
    pub fn from_slot_name(name: &str) -> Self {
        match name.trim_end_matches(['*', '?', '+']) {
            "state" | "bind" | "store" => Self::State,
            "input" | "controls" | "keys" => Self::Input,
            "logic" | "rules" | "resolve" => Self::Logic,
            "output" | "render" | "display" => Self::Render,
            "role" | "actor" | "adversary" | "collectible" | "wall" => Self::Role,
            "guard" | "predicate" | "conditional" => Self::Guard,
            "event" | "when" | "otherwise" => Self::Event,
            "transition" | "step" | "motion" => Self::Transition,
            "window" | "timer" | "duration" => Self::Window,
            "resource" | "lives" | "pool" | "life" => Self::Resource,
            "schedule" | "wave" | "release" => Self::Schedule,
            "power" | "pickup" => Self::Power,
            "goal" | "win" | "lose" => Self::Goal,
            "layout" | "board" | "grid" => Self::Layout,
            "statement" | "stmt" | "return" | "op" => Self::Statement,
            "claim" | "thesis" => Self::Claim,
            "evidence" | "span" | "source-span" => Self::Evidence,
            "explanation" => Self::Explanation,
            "paragraph" | "paragraphs" | "body" | "line" | "stanza" => Self::Paragraph,
            "section" | "title" | "conclusion" | "intro" | "outline" => Self::Section,
            "term" | "topic" | "constant" => Self::Term,
            "definition" => Self::DefinitionBlock,
            "procedure" | "steps" => Self::Procedure,
            "constraint" | "requirement" | "warning" => Self::Constraint,
            "example" | "examples" => Self::Example,
            "reference" => Self::Reference,
            "code" | "listing" => Self::Code,
            "table" => Self::Table,
            "note" => Self::Note,
            "list" => Self::List,
            "proof" => Self::Proof,
            other => match canonical(other) {
                "state" => Self::State,
                "input" => Self::Input,
                "logic" => Self::Logic,
                "render" => Self::Render,
                "role" => Self::Role,
                "guard" => Self::Guard,
                "event" => Self::Event,
                "transition" => Self::Transition,
                "window" => Self::Window,
                "resource" => Self::Resource,
                "schedule" => Self::Schedule,
                "power" => Self::Power,
                "goal" => Self::Goal,
                "statement" => Self::Statement,
                "definition" => Self::DefinitionBlock,
                "procedure" => Self::Procedure,
                "constraint" => Self::Constraint,
                "example" => Self::Example,
                "reference" => Self::Reference,
                "code" => Self::Code,
                "table" => Self::Table,
                "note" => Self::Note,
                "list" => Self::List,
                "proof" => Self::Proof,
                _ => Self::Other(other.to_string()),
            },
        }
    }

    pub fn from_label(label: &str) -> Self {
        match label {
            "state" => Self::State,
            "input" => Self::Input,
            "logic" => Self::Logic,
            "render" => Self::Render,
            "role" => Self::Role,
            "guard" => Self::Guard,
            "event" => Self::Event,
            "transition" => Self::Transition,
            "window" => Self::Window,
            "resource" => Self::Resource,
            "schedule" => Self::Schedule,
            "power" => Self::Power,
            "goal" => Self::Goal,
            "layout" => Self::Layout,
            "statement" => Self::Statement,
            "claim" => Self::Claim,
            "evidence" => Self::Evidence,
            "explanation" => Self::Explanation,
            "paragraph" => Self::Paragraph,
            "section" => Self::Section,
            "term" => Self::Term,
            "definition_block" | "definition-block" => Self::DefinitionBlock,
            "procedure" => Self::Procedure,
            "constraint" => Self::Constraint,
            "example" => Self::Example,
            "reference" => Self::Reference,
            "code" => Self::Code,
            "table" => Self::Table,
            "note" => Self::Note,
            "list" => Self::List,
            "proof" => Self::Proof,
            "param" | "template_param" | "template-param" => Self::TemplateParam,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::State => "state",
            Self::Input => "input",
            Self::Logic => "logic",
            Self::Render => "render",
            Self::Role => "role",
            Self::Guard => "guard",
            Self::Event => "event",
            Self::Transition => "transition",
            Self::Window => "window",
            Self::Resource => "resource",
            Self::Schedule => "schedule",
            Self::Power => "power",
            Self::Goal => "goal",
            Self::Layout => "layout",
            Self::Statement => "statement",
            Self::Claim => "claim",
            Self::Evidence => "evidence",
            Self::Explanation => "explanation",
            Self::Paragraph => "paragraph",
            Self::Section => "section",
            Self::Term => "term",
            Self::DefinitionBlock => "definition",
            Self::Procedure => "procedure",
            Self::Constraint => "constraint",
            Self::Example => "example",
            Self::Reference => "reference",
            Self::Code => "code",
            Self::Table => "table",
            Self::Note => "note",
            Self::List => "list",
            Self::Proof => "proof",
            Self::TemplateParam => "param",
            Self::Other(other) => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cardinality {
    One,
    Optional,
    Many { min: usize, max: Option<usize> },
    Exact(usize),
}

impl Cardinality {
    pub fn label(&self) -> String {
        match self {
            Self::One => "one".to_string(),
            Self::Optional => "optional".to_string(),
            Self::Many { min, max: None } => format!("{min}..*"),
            Self::Many {
                min,
                max: Some(max),
            } => format!("{min}..={max}"),
            Self::Exact(count) => format!("={count}"),
        }
    }

    pub fn from_marker(marker: &str) -> Option<Self> {
        match marker {
            "" => Some(Self::One),
            "?" => Some(Self::Optional),
            "*" => Some(Self::Many { min: 0, max: None }),
            "+" => Some(Self::Many { min: 1, max: None }),
            _ => None,
        }
    }

    pub fn allows_count(&self, count: usize) -> bool {
        match self {
            Self::One => count == 1,
            Self::Optional => count <= 1,
            Self::Many { min, max } => count >= *min && max.is_none_or(|max| count <= max),
            Self::Exact(exact) => count == *exact,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grounding {
    #[default]
    None,
    Finding,
    SourceSpan,
    Named(String),
}

impl Grounding {
    pub fn label(&self) -> &str {
        match self {
            Self::None => "none",
            Self::Finding => "finding",
            Self::SourceSpan => "source-span",
            Self::Named(name) => name,
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "none" => Self::None,
            "finding" => Self::Finding,
            "span" | "source-span" | "source_span" => Self::SourceSpan,
            other => Self::Named(other.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FormSlot {
    pub name: String,
    pub kind: SlotKind,
    pub cardinality: Cardinality,
    pub required: bool,
    pub grounding: Grounding,
}

impl FormSlot {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let trimmed = name.trim();
        let (base, marker) = if let Some(base) = trimmed.strip_suffix('*') {
            (base, "*")
        } else if let Some(base) = trimmed.strip_suffix('?') {
            (base, "?")
        } else if let Some(base) = trimmed.strip_suffix('+') {
            (base, "+")
        } else {
            (trimmed, "")
        };
        let cardinality = Cardinality::from_marker(marker).unwrap_or(Cardinality::One);
        let required = !matches!(
            cardinality,
            Cardinality::Optional | Cardinality::Many { min: 0, .. }
        );
        Self {
            name: canonical(base).to_string(),
            kind: SlotKind::from_slot_name(base),
            cardinality,
            required,
            grounding: Grounding::None,
        }
    }

    pub fn typed(name: impl Into<String>, kind: SlotKind) -> Self {
        let mut slot = Self::new(name);
        slot.kind = kind;
        slot
    }

    pub fn typed_kind(mut self, kind: SlotKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self.cardinality = Cardinality::Optional;
        self
    }

    pub fn cardinality(mut self, cardinality: Cardinality) -> Self {
        self.required = !matches!(
            cardinality,
            Cardinality::Optional | Cardinality::Many { min: 0, .. }
        );
        self.cardinality = cardinality;
        self
    }

    pub fn grounding(mut self, grounding: Grounding) -> Self {
        self.grounding = grounding;
        self
    }

    pub fn slot_key(&self) -> String {
        if self.cardinality == Cardinality::One {
            self.name.clone()
        } else {
            format!("{}:{}", self.name, self.cardinality.label())
        }
    }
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
        backend: String,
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

/// Explicit abstraction boundary of a form: what it excludes and the witness
/// that would revise it. A form outside its scope refuses rather than guesses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormScope {
    pub excludes: Vec<String>,
    pub falsifier: String,
}

impl Default for FormScope {
    fn default() -> Self {
        Self {
            excludes: Vec::new(),
            falsifier:
                "a counterexample outside the declared slots, effects or order must refuse or revise the form"
                    .to_string(),
        }
    }
}

/// A single typed form record shared by built-in and learned vocabularies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormSpec {
    pub id: String,
    pub scheme: FormScheme,
    pub slots: Vec<FormSlot>,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub order: Vec<(String, String)>,
    pub guards: Vec<String>,
    pub effects: Vec<String>,
    /// Named slot defaults from a guide (for example `body.paragraphs = 4`).
    pub defaults: BTreeMap<String, String>,
    /// Renderer style constraints (poetry meter/rhyme, code naming/layout).
    pub styles: BTreeMap<String, String>,
    pub body: FormBody,
    pub obligations: Vec<String>,
    /// Declared abstraction scope and revision trigger.
    pub scope: FormScope,
    pub provenance: FormProvenance,
    pub tier: FormTier,
}

/// Typed plan demand used to unify a form against a composed plan.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormDemand {
    pub slots: BTreeSet<String>,
    pub slot_kinds: BTreeMap<String, SlotKind>,
    pub cardinalities: BTreeMap<String, usize>,
    pub bindings: BTreeMap<String, String>,
    pub styles: BTreeMap<String, String>,
    pub effects: BTreeSet<String>,
    pub phases: Vec<String>,
}

impl FormDemand {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        let slot = slot.into();
        let canonical_slot = canonical(&slot).to_string();
        self.slot_kinds
            .entry(canonical_slot.clone())
            .or_insert_with(|| SlotKind::from_slot_name(&slot));
        self.slots.insert(canonical_slot);
        self
    }

    pub fn typed_slot(mut self, slot: FormSlot) -> Self {
        let name = canonical(&slot.name).to_string();
        self.slot_kinds.insert(name.clone(), slot.kind);
        if let Cardinality::Exact(count) = slot.cardinality {
            self.cardinalities.insert(name.clone(), count);
        }
        self.slots.insert(name);
        self
    }

    pub fn cardinality(mut self, slot: impl Into<String>, count: usize) -> Self {
        let name = canonical(&slot.into()).to_string();
        self.cardinalities.insert(name.clone(), count);
        self.slots.insert(name);
        self
    }

    pub fn binding(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.bindings.insert(key.into(), value.into());
        self
    }

    pub fn style(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.styles.insert(key.into(), value.into());
        self
    }

    pub fn has_style(&self, key: &str) -> bool {
        self.styles.contains_key(key)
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

    pub fn slot_kind(&self, slot: &str) -> Option<&SlotKind> {
        self.slot_kinds.get(canonical(slot))
    }

    pub fn cardinality_of(&self, slot: &str) -> Option<usize> {
        self.cardinalities.get(canonical(slot)).copied()
    }

    pub fn has_effect(&self, effect: &str) -> bool {
        self.effects.contains(effect)
    }
}

/// A goal before form selection: action, shape, topic, count, and bindings.
/// Code and document requests compile to this one intermediate and project to
/// `FormDemand` through `FormCatalog`; both planners consume the same demand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanGoal {
    pub action: String,
    pub shape: Option<String>,
    pub topic: Option<String>,
    pub count: Option<usize>,
    pub bindings: BTreeMap<String, String>,
}

impl PlanGoal {
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            shape: None,
            topic: None,
            count: None,
            bindings: BTreeMap::new(),
        }
    }

    pub fn shape(mut self, shape: impl Into<String>) -> Self {
        self.shape = Some(shape.into());
        self
    }

    pub fn topic(mut self, topic: impl Into<String>) -> Self {
        self.topic = Some(topic.into());
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn binding(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.bindings.insert(key.into(), value.into());
        self
    }

    pub fn demand(&self, catalog: &FormCatalog) -> FormDemand {
        let mut demand = FormDemand::new();
        if let Some(action) = self.action.strip_prefix("generate") {
            let action = action.trim();
            if !action.is_empty() {
                demand = demand.binding("action", action);
            }
        } else if !self.action.is_empty() {
            demand = demand.binding("action", self.action.clone());
        }
        if let Some(topic) = &self.topic {
            demand = demand.binding("topic", topic.clone());
        }
        if let Some(count) = self.count {
            demand = demand.cardinality("count", count);
        }
        for (key, value) in &self.bindings {
            demand = demand.binding(key.clone(), value.clone());
        }
        if let Some(shape) = &self.shape {
            demand = demand.slot(canonical(shape).to_string());
            if let Some(spec) = catalog.find(shape) {
                for slot in &spec.slots {
                    demand = demand.typed_slot(slot.clone());
                }
                for effect in &spec.effects {
                    demand = demand.effect(effect.clone());
                }
                for (key, value) in &spec.styles {
                    demand = demand.style(key.clone(), value.clone());
                }
                for (before, after) in &spec.order {
                    demand = demand.phase(before.clone()).phase(after.clone());
                }
                if let FormBody::Learned { phases, .. } = &spec.body {
                    for phase in phases {
                        demand = demand.phase(phase.clone());
                    }
                }
                for (key, value) in &spec.defaults {
                    let slot = key.split('.').next().unwrap_or(key.as_str());
                    let count = if let Some(count) = self.count {
                        Some(count)
                    } else {
                        value.parse::<usize>().ok()
                    };
                    if let Some(count) = count {
                        demand = demand.cardinality(slot.to_string(), count);
                    }
                }
            }
        }
        demand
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
    pub fn new(id: impl Into<String>, scheme: FormScheme, body: FormBody, tier: FormTier) -> Self {
        Self {
            id: id.into(),
            scheme,
            slots: Vec::new(),
            requires: Vec::new(),
            conflicts: Vec::new(),
            order: Vec::new(),
            guards: Vec::new(),
            effects: Vec::new(),
            defaults: BTreeMap::new(),
            styles: BTreeMap::new(),
            body,
            obligations: Vec::new(),
            scope: FormScope::default(),
            provenance: FormProvenance {
                model_id: None,
                sources: vec!["builtin:rheo-reason".to_string()],
                locators: Vec::new(),
            },
            tier,
        }
    }

    pub fn with_scope(mut self, excludes: &[&str], falsifier: impl Into<String>) -> Self {
        self.scope = FormScope {
            excludes: excludes.iter().map(|item| (*item).to_string()).collect(),
            falsifier: falsifier.into(),
        };
        self
    }

    pub fn in_scope(&self, demand: &FormDemand) -> Result<(), String> {
        for value in demand.bindings.values() {
            let lower = value.to_ascii_lowercase();
            for exclude in &self.scope.excludes {
                if !exclude.trim().is_empty() && lower.contains(&exclude.to_ascii_lowercase()) {
                    return Err(format!(
                        "form `{}` excludes `{exclude}` (out of scope: `{value}`)",
                        self.id
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn from_concept(concept: &ConceptForm) -> Self {
        let mut slots: Vec<FormSlot> = Vec::new();
        let mut effects = Vec::new();
        let mut obligations = Vec::new();
        let mut members = Vec::new();
        for provided in concept.provides {
            let component = provided.kind.label().to_string();
            if !slots.iter().any(|slot| slot.name == component) {
                slots.push(FormSlot::new(component.clone()));
            }
            let (realization, declaration) = match provided.realization {
                ConceptRealization::Derived(law) => (format!("derived:{law}"), law.to_string()),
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
        spec.requires = concept
            .requires
            .iter()
            .map(|name| (*name).to_string())
            .collect();
        spec.conflicts = concept
            .conflicts
            .iter()
            .map(|name| (*name).to_string())
            .collect();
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
                backend: template.backend.label().to_string(),
                params: template
                    .params
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
                fields: template
                    .fields
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
            },
            FormTier::Builtin,
        );
        spec.slots = template
            .params
            .iter()
            .map(|name| FormSlot::typed((*name).to_string(), SlotKind::TemplateParam))
            .collect();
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
                observation: core
                    .observation
                    .iter()
                    .map(|value| (*value).to_string())
                    .collect(),
            },
            FormTier::Builtin,
        );
        spec.slots = core
            .requirements
            .iter()
            .map(|requirement| FormSlot::new(requirement.slot.to_string()))
            .chain(
                core.optional
                    .iter()
                    .map(|requirement| FormSlot::new(requirement.slot.to_string()).optional()),
            )
            .collect();
        spec.requires = core
            .parent
            .map(|parent| vec![parent.to_string()])
            .unwrap_or_default();
        spec.obligations = core
            .requirements
            .iter()
            .filter(|requirement| !requirement.obligation_contains.is_empty())
            .map(|requirement| requirement.obligation_contains.to_string())
            .collect();
        spec
    }

    pub fn from_spatial(spec: &SpatialFormSpec) -> Self {
        let mut form = Self::new(
            spec.name,
            FormScheme::Spatial,
            FormBody::Spatial,
            FormTier::Builtin,
        );
        form.slots = vec![FormSlot::typed("layout", SlotKind::Layout)];
        form.obligations = spec
            .obligations
            .iter()
            .map(|text| (*text).to_string())
            .collect();
        form
    }

    pub fn from_kinetic(spec: &KineticFormSpec) -> Self {
        let mut form = Self::new(
            spec.name,
            FormScheme::Kinetic,
            FormBody::Kinetic,
            FormTier::Builtin,
        );
        form.slots = spec
            .states
            .iter()
            .map(|(role, state)| FormSlot::typed(format!("{role}.{state}"), SlotKind::Transition))
            .collect();
        form.obligations = spec
            .obligations
            .iter()
            .map(|text| (*text).to_string())
            .collect();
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
        spec.slots = form
            .slots
            .iter()
            .map(|slot| FormSlot::new(slot.clone()))
            .collect();
        spec.effects = form.tokens.clone();
        for window in form.phases.windows(2) {
            spec.order.push((window[0].clone(), window[1].clone()));
        }
        spec.guards = form
            .tokens
            .iter()
            .filter(|token| {
                matches!(
                    token.as_str(),
                    "guard" | "predicate" | "conditional" | "when"
                )
            })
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
        if !form.expression.trim().is_empty() {
            spec.scope.falsifier = format!(
                "a cited span or counterexample contradicting `{}` revises learned form `{}`",
                form.expression, spec.id
            );
        } else if !form.tokens.is_empty() {
            spec.scope.falsifier = format!(
                "a counterexample to learned tokens [{}] revises form `{}`",
                form.tokens.join(", "),
                spec.id
            );
        }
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
        spec.slots = vec![FormSlot::typed("layout", SlotKind::Layout)];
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
        spec.scope.falsifier = format!(
            "a counterexample to spatial composition `{}` revises form `{}`",
            form.composition.name, spec.id
        );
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
        spec.slots = vec![FormSlot::typed("transition", SlotKind::Transition)];
        spec.effects = events;
        spec.guards = guards;
        spec.obligations = form.kinetic.form.obligations.clone();
        spec.provenance = FormProvenance {
            model_id: model_id.map(str::to_string),
            sources: form.sources.clone(),
            locators: form.provenance.clone(),
        };
        spec.scope.falsifier = format!(
            "a counterexample to guarded transitions `{}` revises form `{}`",
            form.name, spec.id
        );
        spec
    }

    pub fn from_learned_template(form: &LearnedTemplate, model_id: Option<&str>) -> Self {
        let atoms: Vec<String> = form
            .atom_names()
            .iter()
            .map(|name| (*name).to_string())
            .collect();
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
        spec.slots = form
            .params
            .iter()
            .map(|name| FormSlot::typed(name.clone(), SlotKind::TemplateParam))
            .collect();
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
        spec.scope.falsifier = format!(
            "a counterexample to learned template `{}` revises form `{}`",
            form.name, spec.id
        );
        spec
    }

    /// Number of typed slots shared between this form and a plan demand.
    pub fn shared_slots(&self, demand: &FormDemand) -> usize {
        self.slots
            .iter()
            .filter(|slot| demand.has_slot(&slot.name))
            .count()
    }

    pub fn slot(&self, name: &str) -> Option<&FormSlot> {
        let name = canonical(name);
        self.slots.iter().find(|slot| slot.name == name)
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
        if self.in_scope(demand).is_err() {
            return false;
        }
        let required_slots: Vec<&str> = self
            .slots
            .iter()
            .filter(|slot| slot.required)
            .map(|slot| slot.name.as_str())
            .filter(|slot| !matches!(*slot, "running" | "rules" | "logic"))
            .collect();
        let required_missing = required_slots.iter().any(|slot| !demand.has_slot(slot));
        let slots_ok = !required_missing
            && (self.shared_slots(demand) > 0
                || self.slots.iter().any(|slot| demand.has_slot(&slot.name))
                || required_slots.is_empty());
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
            || self.effects.iter().any(|effect| {
                matches!(
                    effect.as_str(),
                    "bind" | "state" | "stmt" | "return" | "otherwise" | "when"
                )
            });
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormContractLine {
    pub form: String,
    pub slot: String,
    pub obligation: String,
    pub realization: String,
}

/// Project a composed plan to form-based contract lines. Backend adapters may
/// attach concrete symbols/spans; the obligation projection is shared.
pub fn contract_lines(plan: &ProgramPlan) -> Vec<FormContractLine> {
    let mut lines = Vec::new();
    let mut seen = BTreeSet::new();
    for matched in match_forms(plan) {
        for (slot, component) in &matched.slots {
            let key = (
                matched.form.name.to_string(),
                (*slot).to_string(),
                component.obligation.clone(),
            );
            if seen.insert(key) {
                lines.push(FormContractLine {
                    form: matched.form.name.to_string(),
                    slot: (*slot).to_string(),
                    obligation: component.obligation.clone(),
                    realization: component.realization_label(),
                });
            }
        }
    }
    for component in &plan.components {
        let key = (
            "component".to_string(),
            component.kind.label().to_string(),
            component.obligation.clone(),
        );
        if seen.insert(key) {
            lines.push(FormContractLine {
                form: "component".to_string(),
                slot: component.kind.label().to_string(),
                obligation: component.obligation.clone(),
                realization: component.realization_label(),
            });
        }
    }
    if let Some(spatial) = &plan.spatial {
        for obligation in &spatial.obligations {
            lines.push(FormContractLine {
                form: spatial.form.to_string(),
                slot: "spatial".to_string(),
                obligation: obligation.clone(),
                realization: format!("atoms: {}", spatial.form_names().join(" + ")),
            });
        }
    }
    if let Some(kinetic) = &plan.kinetic {
        let form_name = kinetic.forms.join(" + ");
        for obligation in &kinetic.obligations {
            lines.push(FormContractLine {
                form: form_name.clone(),
                slot: "kinetic".to_string(),
                obligation: obligation.clone(),
                realization: format!("{} states", kinetic.states.len()),
            });
        }
    }
    for learned in &plan.learned {
        lines.push(FormContractLine {
            form: format!("{}/{}", learned.scheme, learned.form),
            slot: "learned".to_string(),
            obligation: learned.obligation.clone(),
            realization: learned.sources.join(", "),
        });
    }
    lines
}

pub fn render_contract(lines: &[FormContractLine]) -> String {
    lines
        .iter()
        .map(|line| {
            format!(
                "{}::{}: {} [{}]",
                line.form, line.slot, line.obligation, line.realization
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl FormParticipation {
    /// Canonical JSON view used by CLI answers/receipts.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "demand_slots": self.demand_slots,
            "demand_effects": self.demand_effects,
            "demand_phases": self.demand_phases,
            "active": self.active,
            "active_keys": self.active_keys,
            "latent": self.latent.iter().map(|form| serde_json::json!({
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
            "rejected_conflicts": self.rejected_conflicts,
            "falsifiers": self.falsifiers,
        })
    }
}

/// One form that could participate in a query but did not activate, with the
/// exact missing requirement or conflict named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatentForm {
    pub id: String,
    pub scheme: String,
    pub cause: String,
    pub missing_slots: Vec<String>,
    pub missing_effects: Vec<String>,
    pub missing_phases: Vec<String>,
    pub missing_requires: Vec<String>,
    pub blocked_by_conflicts: Vec<String>,
    pub out_of_scope: Option<String>,
}

/// Participatory query receipt: the demand is the observer, active forms are
/// what the movement actualized, and latent forms are the potentials it did
/// not actualize (with the evidence that would activate them).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormParticipation {
    pub demand_slots: Vec<String>,
    pub demand_effects: Vec<String>,
    pub demand_phases: Vec<String>,
    pub active: Vec<String>,
    /// Canonical structural keys for the active forms, so a change to one
    /// insight changes every participating surface's receipt.
    pub active_keys: Vec<(String, String)>,
    pub latent: Vec<LatentForm>,
    pub rejected_conflicts: Vec<String>,
    pub falsifiers: Vec<(String, String)>,
}

impl FormCatalog {
    /// Record the active demand, selected/active forms, and latent eligible
    /// forms for one query. A latent form is any form sharing at least one
    /// slot/effect/phase/requirement with the demand but not applicable; its
    /// cause names every missing slot, effect, phase, requirement or conflict.
    pub fn participation(&self, demand: &FormDemand) -> FormParticipation {
        self.participation_with_decayed(demand, &BTreeSet::new())
    }

    /// Participation with forms decayed by negative counterfactual ablation.
    /// Decayed forms never activate; they stay visible as latent causes.
    pub fn participation_with_decayed(
        &self,
        demand: &FormDemand,
        decayed: &BTreeSet<String>,
    ) -> FormParticipation {
        let mut active = Vec::new();
        for form in self.all() {
            if !decayed.contains(&form.id) && form.applicable(demand) {
                active.push(form.id.clone());
            }
        }
        active.sort();
        active.dedup();
        let active_set: BTreeSet<&str> = active.iter().map(String::as_str).collect();
        let demand_phases: BTreeSet<&str> = demand.phases.iter().map(String::as_str).collect();
        let mut latent = Vec::new();
        let mut rejected_conflicts = BTreeSet::new();
        for form in self.all() {
            if active_set.contains(form.id.as_str()) {
                continue;
            }
            if decayed.contains(&form.id) {
                latent.push(LatentForm {
                    id: form.id.clone(),
                    scheme: form.scheme.label().to_string(),
                    cause: "decayed_by_ablation".to_string(),
                    missing_slots: Vec::new(),
                    missing_effects: Vec::new(),
                    missing_phases: Vec::new(),
                    missing_requires: Vec::new(),
                    blocked_by_conflicts: Vec::new(),
                    out_of_scope: None,
                });
                continue;
            }
            let missing_slots: Vec<String> = form
                .slots
                .iter()
                .filter(|slot| slot.required && !demand.has_slot(&slot.name))
                .map(|slot| canonical(&slot.name).to_string())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let missing_effects: Vec<String> = form
                .effects
                .iter()
                .filter(|effect| !demand.has_effect(effect))
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let form_phases: BTreeSet<String> = form
                .order
                .iter()
                .flat_map(|(left, right)| [left.clone(), right.clone()])
                .collect();
            let missing_phases: Vec<String> = form_phases
                .iter()
                .filter(|phase| !demand_phases.contains(phase.as_str()))
                .cloned()
                .collect();
            let missing_requires: Vec<String> = form
                .requires
                .iter()
                .filter(|required| !active_set.contains(required.as_str()))
                .cloned()
                .collect();
            let blocked_by_conflicts: Vec<String> = form
                .conflicts
                .iter()
                .filter(|conflict| active_set.contains(conflict.as_str()))
                .cloned()
                .collect();
            let out_of_scope = form.in_scope(demand).err();
            let overlap = form.shared_slots(demand) > 0
                || form.shared_effects(demand) > 0
                || form_phases
                    .iter()
                    .any(|phase| demand_phases.contains(phase.as_str()))
                || !missing_requires.is_empty()
                || !blocked_by_conflicts.is_empty()
                || out_of_scope.is_some();
            if !overlap {
                continue;
            }
            let mut causes = Vec::new();
            if let Some(reason) = &out_of_scope {
                causes.push(reason.clone());
            }
            if !missing_slots.is_empty() {
                causes.push(format!("missing slot(s): {}", missing_slots.join(", ")));
            }
            if !missing_effects.is_empty() {
                causes.push(format!("missing effect(s): {}", missing_effects.join(", ")));
            }
            if !missing_phases.is_empty() {
                causes.push(format!("missing phase(s): {}", missing_phases.join(", ")));
            }
            if !missing_requires.is_empty() {
                causes.push(format!(
                    "requires inactive form(s): {}",
                    missing_requires.join(", ")
                ));
            }
            if !blocked_by_conflicts.is_empty() {
                causes.push(format!(
                    "blocked by conflict(s): {}",
                    blocked_by_conflicts.join(", ")
                ));
            }
            if causes.is_empty() {
                causes.push("not applicable".to_string());
            }
            rejected_conflicts.extend(blocked_by_conflicts.iter().cloned());
            latent.push(LatentForm {
                id: form.id.clone(),
                scheme: form.scheme.label().to_string(),
                cause: causes.join("; "),
                missing_slots,
                missing_effects,
                missing_phases,
                missing_requires,
                blocked_by_conflicts,
                out_of_scope,
            });
        }
        latent.sort_by(|left, right| left.id.cmp(&right.id));
        let mut falsifiers: Vec<(String, String)> = self
            .all()
            .filter(|form| active_set.contains(form.id.as_str()))
            .map(|form| (form.id.clone(), form.scope.falsifier.clone()))
            .collect();
        falsifiers.sort();
        let mut active_keys: Vec<(String, String)> = self
            .all()
            .filter(|form| active_set.contains(form.id.as_str()))
            .map(|form| (form.id.clone(), crate::higher_form::form_key(form).0))
            .collect();
        active_keys.sort();
        FormParticipation {
            demand_slots: demand.slots.iter().cloned().collect(),
            demand_effects: demand.effects.iter().cloned().collect(),
            demand_phases: demand.phases.clone(),
            active,
            active_keys,
            latent,
            rejected_conflicts: rejected_conflicts.into_iter().collect(),
            falsifiers,
        }
    }
}

/// One catalog of built-in and learned forms projected into the shared IR.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FormCatalog {
    pub builtin: Vec<FormSpec>,
    pub learned: Vec<FormSpec>,
    /// Guide pack digests participating in this catalog.
    pub guide_digests: BTreeMap<String, String>,
}

impl FormCatalog {
    pub fn from_context(context: &LearnedContext) -> Self {
        Self {
            builtin: builtin_forms(),
            learned: context.all_form_specs(),
            guide_digests: BTreeMap::new(),
        }
    }

    pub fn from_learned_only(context: &LearnedContext) -> Self {
        Self {
            builtin: Vec::new(),
            learned: context.all_form_specs(),
            guide_digests: BTreeMap::new(),
        }
    }

    /// Add compiled guide forms with duplicate-id refusal and digest tracking.
    pub fn add_guide(
        &mut self,
        guide_id: impl Into<String>,
        digest: impl Into<String>,
        forms: Vec<FormSpec>,
    ) -> Result<(), String> {
        let guide_id = guide_id.into();
        let mut known: BTreeSet<String> = self
            .builtin
            .iter()
            .chain(self.learned.iter())
            .map(|form| form.id.clone())
            .collect();
        for form in &forms {
            if !known.insert(form.id.clone()) {
                return Err(format!(
                    "guide `{guide_id}`: duplicate form id `{}`",
                    form.id
                ));
            }
        }
        self.guide_digests.insert(guide_id, digest.into());
        self.builtin.extend(forms);
        Ok(())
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

    /// Build the global order over every form in this catalog: leaves,
    /// verified connectors, cover edges and levels. One projection, no store.
    pub fn order_lattice(&self) -> crate::order::OrderLattice<FormSpec> {
        let forms: Vec<FormSpec> = self.all().cloned().collect();
        crate::order::build_lattice(&forms)
    }

    /// The highest connecting form for named catalog forms. An unknown name
    /// refuses by name; the result carries the frontier or the named gap.
    pub fn connect(&self, ids: &[&str]) -> Result<crate::order::Highest<FormSpec>, String> {
        let mut forms = Vec::with_capacity(ids.len());
        for id in ids {
            let form = self
                .find(id)
                .ok_or_else(|| format!("unknown form `{id}`"))?
                .clone();
            forms.push(form);
        }
        Ok(crate::order::highest(&forms))
    }

    /// Build a participatory demand from an arbitrary query prompt by matching
    /// declared slot names, effects and phases in the catalog vocabulary. No
    /// product names or hardcoded surfaces enter the demand.
    pub fn demand_from_prompt(&self, prompt: &str) -> FormDemand {
        let lower = prompt.to_ascii_lowercase();
        let words: BTreeSet<&str> = lower
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let mut demand = FormDemand::new()
            .binding("prompt", prompt.to_string())
            .binding("topic", prompt.to_string());
        for form in self.all() {
            for slot in &form.slots {
                let name = canonical(&slot.name);
                if cue_has_content(name)
                    && (words.contains(name) || lower.contains(&format!(" {name} ")))
                {
                    demand = demand.typed_slot(slot.clone());
                }
            }
            for effect in &form.effects {
                let effect_lower = effect.to_ascii_lowercase();
                if cue_has_content(&effect_lower)
                    && (words.contains(effect_lower.as_str()) || lower.contains(&effect_lower))
                {
                    demand = demand.effect(effect.clone());
                }
            }
            for (left, right) in &form.order {
                let left_cue = words.contains(canonical(left)) && cue_has_content(left);
                let right_cue = words.contains(canonical(right)) && cue_has_content(right);
                if left_cue && right_cue {
                    demand = demand.phase(left.clone()).phase(right.clone());
                }
            }
        }
        demand
    }

    /// Participation for an arbitrary query prompt: active forms and latent
    /// eligible forms with exact activation conditions.
    pub fn participation_from_prompt(&self, prompt: &str) -> FormParticipation {
        let demand = self.demand_from_prompt(prompt);
        self.participation(&demand)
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

    /// Return a catalog with the named forms removed (and their IDs), used
    /// when a retraction or feedback removes a form and its dependents.
    pub fn without_ids(&self, ids: &BTreeSet<String>) -> Self {
        Self {
            builtin: self
                .builtin
                .iter()
                .filter(|form| !ids.contains(&form.id))
                .cloned()
                .collect(),
            learned: self
                .learned
                .iter()
                .filter(|form| !ids.contains(&form.id))
                .cloned()
                .collect(),
            guide_digests: self.guide_digests.clone(),
        }
    }

    /// Retract one form and every dependent form through the relation graph.
    pub fn retract_form(&self, id: &str) -> (Self, BTreeSet<String>) {
        let mut graph = crate::holomovement::FormGraph::from_catalog(self);
        let removed = graph.retract(id);
        (self.without_ids(&removed), removed)
    }

    /// Relational closure of one form: the form plus requires, conflicts and
    /// used-by nodes, with provenance and tier per node.
    pub fn relation_closure(
        &self,
        id: &str,
    ) -> Option<Vec<crate::holomovement::FormRelationField>> {
        let graph = crate::holomovement::FormGraph::from_catalog(self);
        graph.closure_fields(id)
    }

    /// Stable digest over forms and guide digests; a guide edit changes it.
    pub fn digest(&self) -> String {
        let payload = format!(
            "{:?}|{:?}|{:?}",
            self.builtin, self.learned, self.guide_digests
        );
        format!("{:016x}", crate::canonical::fnv1a64(payload.as_bytes()))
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
                FormBody::Atom {
                    effect,
                    backend,
                    params,
                    fields,
                } => {
                    assert_eq!(effect, template.effect.label());
                    assert_eq!(backend, template.backend.label());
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
            slots: vec![
                "state".to_string(),
                "input".to_string(),
                "rules".to_string(),
            ],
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

    #[test]
    fn typed_slots_and_plan_goal_compile_one_demand_for_code_and_documents() {
        let claim = FormSlot::typed("claim", SlotKind::Claim)
            .cardinality(Cardinality::One)
            .grounding(Grounding::Finding);
        let evidence = FormSlot::typed("evidence", SlotKind::Evidence)
            .cardinality(Cardinality::Many { min: 0, max: None })
            .grounding(Grounding::SourceSpan);
        let explanation = FormSlot::new("explanation?")
            .typed_kind(SlotKind::Explanation)
            .grounding(Grounding::Finding);
        assert!(!explanation.required);
        assert_eq!(explanation.cardinality, Cardinality::Optional);
        assert!(Cardinality::Many { min: 0, max: None }.allows_count(4));
        assert!(!Cardinality::Exact(2).allows_count(3));

        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        let paragraph = FormSpec {
            slots: vec![claim, evidence, explanation],
            ..FormSpec::new(
                "paragraph",
                FormScheme::Composite,
                FormBody::Composite {
                    members: Vec::new(),
                },
                FormTier::Observed,
            )
        };
        let paragraph = FormSpec {
            effects: vec!["paragraph_default".to_string()],
            obligations: vec!["claim => finding".to_string()],
            ..paragraph
        };
        catalog.builtin.push(paragraph);

        let code_demand = PlanGoal::new("generate")
            .shape("maze_surface")
            .topic("maze")
            .demand(&catalog);
        assert!(code_demand.has_slot("state"));
        assert!(code_demand.has_effect("role_state"));
        assert_eq!(code_demand.slot_kind("state"), Some(&SlotKind::State));
        assert_eq!(
            code_demand.bindings.get("topic").map(String::as_str),
            Some("maze")
        );
        let code_form = catalog.find("maze_surface").expect("code form");
        assert!(code_form.applicable(&code_demand));

        let writing_demand = PlanGoal::new("generate")
            .shape("paragraph")
            .topic("clifford_algebra")
            .count(4)
            .demand(&catalog);
        assert_eq!(writing_demand.slot_kind("claim"), Some(&SlotKind::Claim));
        assert_eq!(
            writing_demand.slot_kind("evidence"),
            Some(&SlotKind::Evidence)
        );
        assert_eq!(writing_demand.cardinality_of("count"), Some(4));
        assert_eq!(
            writing_demand.bindings.get("topic").map(String::as_str),
            Some("clifford_algebra")
        );
        assert!(writing_demand.has_effect("paragraph_default"));
        let doc_form = catalog.find("paragraph").expect("doc form");
        assert_eq!(
            doc_form.slot("evidence").expect("evidence").cardinality,
            Cardinality::Many { min: 0, max: None }
        );
        assert_eq!(
            doc_form.slot("explanation").expect("explanation").grounding,
            Grounding::Finding
        );
        assert!(doc_form.applicable(&writing_demand));
    }

    #[test]
    fn guide_defaults_and_digests_enter_the_shared_catalog() {
        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        let paper = FormSpec {
            slots: vec![
                FormSlot::typed("body", SlotKind::Paragraph)
                    .cardinality(Cardinality::Many { min: 1, max: None }),
                FormSlot::typed("thesis", SlotKind::Claim).grounding(Grounding::Finding),
            ],
            effects: vec!["paper_sections".to_string()],
            defaults: BTreeMap::from([("body.paragraphs".to_string(), "4".to_string())]),
            ..FormSpec::new(
                "paper",
                FormScheme::Composite,
                FormBody::Composite {
                    members: Vec::new(),
                },
                FormTier::Observed,
            )
        };
        catalog
            .add_guide("writing", "guide-digest-1", vec![paper])
            .expect("guide");
        let before = catalog.digest();
        let default_demand = PlanGoal::new("generate")
            .shape("paper")
            .topic("clifford_algebra")
            .demand(&catalog);
        assert_eq!(default_demand.cardinality_of("body"), Some(4));
        let override_demand = PlanGoal::new("generate")
            .shape("paper")
            .count(2)
            .demand(&catalog);
        assert_eq!(override_demand.cardinality_of("body"), Some(2));
        let duplicate = catalog.add_guide(
            "writing-2",
            "guide-digest-2",
            vec![catalog.find("paper").unwrap().clone()],
        );
        assert!(duplicate.is_err());
        let mut changed = catalog.clone();
        changed
            .guide_digests
            .insert("writing".to_string(), "guide-digest-2".to_string());
        assert_ne!(before, changed.digest());
    }

    #[test]
    fn participation_records_active_latent_forms_and_activation_reasons() {
        let learned = LearnedForm {
            scheme: "operation".to_string(),
            name: "needs_persist".to_string(),
            constraints: Vec::new(),
            slots: vec!["state".to_string()],
            phases: Vec::new(),
            tokens: vec!["persist".to_string()],
            expression: String::new(),
            sources: vec!["library:books/storage.pdf".to_string()],
            provenance: vec!["library:books/storage.pdf#1".to_string()],
        };
        let context = LearnedContext {
            model_id: Some("participation_test".to_string()),
            forms: vec![learned],
            ..Default::default()
        };
        let mut catalog = FormCatalog::from_context(&context);
        let mut missing_slot = FormSpec::new(
            "needs_store",
            FormScheme::Operation,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        missing_slot.slots = vec![FormSlot::new("state"), FormSlot::new("inventory")];
        missing_slot.effects = vec!["bind".to_string(), "persist".to_string()];
        missing_slot.order = vec![("input".to_string(), "logic".to_string())];
        missing_slot.provenance = FormProvenance {
            model_id: Some("participation_test".to_string()),
            sources: vec!["library:books/store.pdf".to_string()],
            locators: vec!["library:books/store.pdf#1".to_string()],
        };
        catalog.learned.push(missing_slot);

        let demand = FormDemand::new()
            .slot("state")
            .slot("input")
            .slot("render")
            .effect("bind")
            .effect("loop")
            .phase("input")
            .phase("logic")
            .phase("render");
        let report = catalog.participation(&demand);
        assert!(report.active.iter().any(|id| id == "game_loop"));
        assert_eq!(report.demand_slots, vec!["input", "render", "state"]);
        let persist = report
            .latent
            .iter()
            .find(|form| form.id == "needs_persist")
            .expect("persist form latent");
        assert!(
            persist.cause.contains("missing effect(s): persist"),
            "{persist:?}"
        );
        assert!(persist.missing_effects.contains(&"persist".to_string()));
        let store = report
            .latent
            .iter()
            .find(|form| form.id == "needs_store")
            .expect("store form latent");
        assert!(
            store.cause.contains("missing slot(s): inventory"),
            "{store:?}"
        );
        assert!(store.missing_slots.contains(&"inventory".to_string()));

        let plan = crate::program_plan::plan_program_with_learned(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            &context,
        )
        .expect("plan");
        assert!(!plan.participation.active.is_empty());
        assert!(
            plan.participation
                .latent
                .iter()
                .any(|form| form.id == "needs_persist" && form.cause.contains("persist"))
        );
    }

    #[test]
    fn the_catalog_is_one_order_with_a_deterministic_lattice_and_named_connections() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let lattice = catalog.order_lattice();
        assert!(lattice.refusals.is_empty());
        assert!(lattice.height() >= 1, "forms share points of contact");
        assert_eq!(lattice.digest(), catalog.order_lattice().digest());
        let highest = catalog.connect(&["maze", "collect"]).expect("known forms");
        match highest {
            crate::order::Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert!(found.uncovered.is_empty());
            }
            other => panic!("expected the shared maze/collect form, got {other:?}"),
        }
        assert!(catalog.connect(&["unknown_form"]).is_err());
    }
}
