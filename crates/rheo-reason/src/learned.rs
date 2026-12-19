//! Bridge from learned library forms to program plans.
//!
//! A learned context is a domain-neutral list of forms extracted from the
//! global library model (construction, conditional, operation, ...). Matching
//! asks which learned forms are compatible with the composed plan's phases,
//! slots, and operations. Matches become explicit `LearnedContribution`s on
//! the plan, citations in the test plan, and provenance comments in generated
//! source. Unmatched learned forms never change a build.

use crate::form_spec::{FormDemand, FormScheme, FormSpec};
use crate::kinetic::GuardedKinetic;
use crate::program_plan::{ComponentKind, ProgramPlan, Realization};
use crate::spatial::SpatialComposition;
use crate::template::{LearnedTemplate, validate_learned_template};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedForm {
    pub scheme: String,
    pub name: String,
    pub constraints: Vec<String>,
    pub slots: Vec<String>,
    pub phases: Vec<String>,
    /// Generic operation/effect labels extracted from the learned pattern.
    pub tokens: Vec<String>,
    /// Optional expression for domain rules/laws learned from books.
    pub expression: String,
    /// Distinct library source keys, prefixed `library:`.
    pub sources: Vec<String>,
    pub provenance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedSpatial {
    pub name: String,
    pub composition: SpatialComposition,
    pub sources: Vec<String>,
    pub provenance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedKinetic {
    pub name: String,
    pub kinetic: GuardedKinetic,
    pub sources: Vec<String>,
    pub provenance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LearnedContext {
    pub model_id: Option<String>,
    pub forms: Vec<LearnedForm>,
    /// Spatial compositions induced from learned layout examples.
    pub spatial: Vec<LearnedSpatial>,
    /// Guarded transition machines induced from learned transition examples.
    pub kinetic: Vec<LearnedKinetic>,
    /// Learned template compositions replacing declared templates with bound atoms.
    pub templates: Vec<LearnedTemplate>,
}

impl LearnedContext {
    pub fn is_empty(&self) -> bool {
        self.forms.is_empty()
    }

    /// Project every learned shape/domain form into the shared form IR.
    pub fn forms_as_specs(&self) -> Vec<FormSpec> {
        self.forms
            .iter()
            .map(|form| FormSpec::from_learned(form, self.model_id.as_deref()))
            .collect()
    }

    /// Project every learned shape, domain, spatial, and kinetic form into the
    /// shared form IR with model provenance intact.
    pub fn all_form_specs(&self) -> Vec<FormSpec> {
        let mut forms = self.forms_as_specs();
        forms.extend(
            self.spatial
                .iter()
                .map(|form| FormSpec::from_learned_spatial(form, self.model_id.as_deref())),
        );
        forms.extend(
            self.kinetic
                .iter()
                .map(|form| FormSpec::from_learned_kinetic(form, self.model_id.as_deref())),
        );
        forms.extend(
            self.templates
                .iter()
                .map(|form| FormSpec::from_learned_template(form, self.model_id.as_deref())),
        );
        forms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedReplay {
    pub rule: String,
    pub derived: String,
    /// Derivation needs runtime-observed facts (for example all test cases
    /// passing), not only the plan fact ledger.
    pub runtime: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedWitness {
    /// What changed: `plan`, `template`, `layout`, `kinetic`, or `test`.
    pub scope: &'static str,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedContribution {
    pub scheme: String,
    pub form: String,
    pub obligation: String,
    pub sources: Vec<String>,
    /// Evaluated Horn law witness, replayable as a generated contract test.
    pub replay: Option<LearnedReplay>,
    /// Present only when the contribution changed a plan/template/test digest.
    pub witness: Option<LearnedWitness>,
}

impl LearnedContribution {
    pub fn summary(&self) -> String {
        format!(
            "{}/{}: {} [{}]",
            self.scheme,
            self.form,
            self.obligation,
            self.sources.join(", ")
        )
    }

    pub fn is_causal(&self) -> bool {
        self.witness.is_some()
    }

    pub fn causal_label(&self) -> String {
        self.witness
            .as_ref()
            .map(|witness| format!("{}:{}->{}", witness.scope, witness.before, witness.after))
            .unwrap_or_else(|| "commentary".to_string())
    }
}

struct PlanDemand {
    phases: Vec<&'static str>,
    slots: Vec<&'static str>,
    operation_tokens: Vec<&'static str>,
    has_kinetic: bool,
    typed: FormDemand,
}

/// Typed form demand for any application plan (used by participation receipts).
pub fn plan_form_demand(plan: &ProgramPlan) -> crate::form_spec::FormDemand {
    demand_for(plan).typed
}

fn demand_for(plan: &ProgramPlan) -> PlanDemand {
    let kinds: BTreeSet<ComponentKind> = plan
        .components
        .iter()
        .map(|component| component.kind)
        .collect();
    const STAGE_ORDER: &[&str] = &[
        "ingest", "route", "validate", "resolve", "persist", "respond",
    ];
    let stage_of_kind = |kind: ComponentKind| -> Option<&'static str> {
        match kind {
            ComponentKind::Input | ComponentKind::Parse => Some("ingest"),
            ComponentKind::Route => Some("route"),
            ComponentKind::Validate => Some("validate"),
            ComponentKind::Motion
            | ComponentKind::Spawn
            | ComponentKind::Growth
            | ComponentKind::Collision
            | ComponentKind::Clear
            | ComponentKind::Adversary
            | ComponentKind::Resource
            | ComponentKind::Schedule
            | ComponentKind::Power
            | ComponentKind::Goal
            | ComponentKind::Score
            | ComponentKind::Transform
            | ComponentKind::Place
            | ComponentKind::Win
            | ComponentKind::Turn
            | ComponentKind::Retry
            | ComponentKind::Path
            | ComponentKind::Projectile
            | ComponentKind::Placement => Some("resolve"),
            ComponentKind::Persist => Some("persist"),
            ComponentKind::Render | ComponentKind::Respond => Some("respond"),
            ComponentKind::State
            | ComponentKind::Board
            | ComponentKind::Entry
            | ComponentKind::Loop => None,
        }
    };
    let present: BTreeSet<&'static str> = kinds
        .iter()
        .filter_map(|kind| stage_of_kind(*kind))
        .collect();
    let phases: Vec<&'static str> = STAGE_ORDER
        .iter()
        .copied()
        .filter(|phase| present.contains(phase))
        .collect();
    let mut operation_tokens = Vec::new();
    if kinds.contains(&ComponentKind::Input) || kinds.contains(&ComponentKind::Parse) {
        operation_tokens.push("input");
    }
    if kinds.contains(&ComponentKind::Loop) {
        operation_tokens.push("loop");
    }
    if kinds.iter().any(|kind| {
        matches!(
            kind,
            ComponentKind::State
                | ComponentKind::Board
                | ComponentKind::Spawn
                | ComponentKind::Growth
                | ComponentKind::Score
                | ComponentKind::Parse
                | ComponentKind::Transform
                | ComponentKind::Persist
                | ComponentKind::Route
                | ComponentKind::Respond
                | ComponentKind::Entry
        )
    }) {
        operation_tokens.push("bind");
    }
    if kinds.contains(&ComponentKind::State) || kinds.contains(&ComponentKind::Entry) {
        operation_tokens.push("state");
    }
    if kinds.contains(&ComponentKind::Render) || kinds.contains(&ComponentKind::Respond) {
        operation_tokens.push("output");
    }
    if kinds.contains(&ComponentKind::Loop) || kinds.contains(&ComponentKind::Entry) {
        operation_tokens.push("while");
    }
    if kinds.iter().any(|kind| {
        matches!(
            kind,
            ComponentKind::Score
                | ComponentKind::Growth
                | ComponentKind::State
                | ComponentKind::Transform
                | ComponentKind::Parse
                | ComponentKind::Respond
        )
    }) {
        operation_tokens.push("return");
    }
    if kinds.iter().any(|kind| {
        matches!(
            kind,
            ComponentKind::Collision
                | ComponentKind::Adversary
                | ComponentKind::Clear
                | ComponentKind::Resource
                | ComponentKind::Schedule
                | ComponentKind::Power
                | ComponentKind::Goal
                | ComponentKind::Validate
                | ComponentKind::Place
                | ComponentKind::Win
                | ComponentKind::Turn
                | ComponentKind::Retry
                | ComponentKind::Route
        )
    }) {
        operation_tokens.push("when");
        operation_tokens.push("otherwise");
    }
    if kinds.contains(&ComponentKind::Motion) || kinds.contains(&ComponentKind::Render) {
        operation_tokens.push("stmt");
    }
    let mut typed = FormDemand::new();
    for slot in [
        "state",
        "input",
        "rules",
        "render",
        "running",
        "stream",
        "request",
        "response",
        "store",
        "route",
        "parse",
        "validate",
        "transform",
        "persist",
        "respond",
        "place",
        "win",
        "turn",
        "retry",
        "entry",
    ] {
        typed = typed.slot(slot);
    }
    for kind in &kinds {
        typed = typed.slot(kind.label());
        typed = typed.effect(kind.label());
    }
    for phase in &phases {
        typed = typed.phase(*phase);
    }
    for token in &operation_tokens {
        typed = typed.effect(*token);
    }
    PlanDemand {
        phases,
        slots: vec![
            "state",
            "input",
            "rules",
            "render",
            "running",
            "stream",
            "request",
            "response",
            "store",
            "route",
            "parse",
            "validate",
            "transform",
            "persist",
            "respond",
            "place",
            "win",
            "turn",
            "retry",
            "entry",
        ],
        operation_tokens,
        has_kinetic: plan.kinetic.is_some(),
        typed,
    }
}

fn stage_name(token: &str) -> Option<&'static str> {
    match token.trim().to_ascii_lowercase().as_str() {
        "input" | "ingest" | "read" | "parse" => Some("ingest"),
        "route" | "dispatch" => Some("route"),
        "validate" | "validation" | "check" => Some("validate"),
        "logic" | "rules" | "resolve" | "transform" | "filter" | "aggregate" | "count"
        | "place" | "win" | "turn" | "retry" => Some("resolve"),
        "persist" | "store" | "save" | "storage" => Some("persist"),
        "render" | "output" | "respond" | "response" | "print" => Some("respond"),
        _ => None,
    }
}

fn construction_compatible(form: &LearnedForm, demand: &PlanDemand) -> bool {
    let spec = FormSpec::from_learned(form, None);
    if spec.scheme != FormScheme::Construction {
        return false;
    }
    for constraint in &form.constraints {
        if let Some((before, after)) = constraint.split_once("_before_") {
            let (Some(before), Some(after)) = (stage_name(before), stage_name(after)) else {
                return false;
            };
            let position = |phase: &str| demand.phases.iter().position(|known| *known == phase);
            let (Some(left), Some(right)) = (position(before), position(after)) else {
                return false;
            };
            if left >= right {
                return false;
            }
        }
    }
    if !form.phases.is_empty() {
        if !form
            .phases
            .iter()
            .all(|phase| stage_name(phase).is_some_and(|stage| demand.phases.contains(&stage)))
        {
            return false;
        }
    } else if spec.shared_slots(&demand.typed) == 0 {
        return false;
    }
    true
}

fn construction_obligation(form: &LearnedForm, demand: &PlanDemand) -> String {
    let mut parts = Vec::new();
    if !form.phases.is_empty() {
        parts.push(format!("phases {}", form.phases.join(" -> ")));
    } else if !demand.phases.is_empty() {
        parts.push(format!(
            "generalized loop over {}",
            demand.phases.join(" -> ")
        ));
    }
    if !form.constraints.is_empty() {
        parts.push(format!("constraints {}", form.constraints.join(", ")));
    }
    if !form.slots.is_empty() {
        let shared: Vec<&str> = form
            .slots
            .iter()
            .filter(|slot| demand.slots.iter().any(|known| known == &slot.as_str()))
            .map(String::as_str)
            .collect();
        if !shared.is_empty() {
            parts.push(format!("slots {}", shared.join(", ")));
        }
    }
    if parts.is_empty() {
        "construction form".to_string()
    } else {
        parts.join("; ")
    }
}

/// Collect the declared template names a plan emits (realizations + support).
fn plan_template_names(plan: &ProgramPlan) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for component in &plan.components {
        if let Realization::Template(name) = &component.realization {
            names.insert((*name).to_string());
        }
        for support in &component.support {
            names.insert((*support).to_string());
        }
    }
    names
}

/// Resolve learned template compositions against the plan's emitted templates.
/// A composition may only replace a declared template used by this plan; its
/// atoms are validated by the declared-template registry, never raw source.
pub fn resolve_templates(
    plan: &mut ProgramPlan,
    context: &LearnedContext,
) -> Result<Vec<LearnedContribution>, String> {
    if context.templates.is_empty() {
        return Ok(Vec::new());
    }
    let used = plan_template_names(plan);
    let mut templates: Vec<&LearnedTemplate> = context.templates.iter().collect();
    templates.sort_by(|left, right| {
        right
            .sources
            .len()
            .cmp(&left.sources.len())
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut contributions = Vec::new();
    let mut targets = BTreeSet::new();
    for template in templates {
        validate_learned_template(template)
            .map_err(|reason| format!("learned template conflict: {reason}"))?;
        let Some(replaces) = &template.replaces else {
            return Err(format!(
                "learned template conflict: `{}` has no replacement target",
                template.name
            ));
        };
        if !used.contains(replaces.as_str()) {
            continue;
        }
        if !targets.insert(replaces.clone()) {
            return Err(format!(
                "learned template conflict: multiple templates replace `{replaces}`"
            ));
        }
        plan.learned_templates.push(template.clone());
        contributions.push(LearnedContribution {
            scheme: "template".to_string(),
            form: template.name.clone(),
            obligation: format!(
                "composes atoms [{}] replacing `{replaces}`",
                template.atom_names().join(" + ")
            ),
            sources: template.sources.iter().take(4).cloned().collect(),
            replay: None,
            witness: None,
        });
    }
    Ok(contributions)
}

/// Apply learned structural forms to the composed plan. A learned spatial
/// composition replaces the cue-selected layout and a learned guarded
/// transition form replaces the base mode table. Incompatible forms refuse.
pub fn apply_structure(
    plan: &mut ProgramPlan,
    context: &LearnedContext,
) -> Result<Vec<LearnedContribution>, String> {
    let mut contributions = Vec::new();
    let spatial_surface = plan.components.iter().any(|component| {
        matches!(
            component.kind,
            ComponentKind::Adversary
                | ComponentKind::Spawn
                | ComponentKind::Goal
                | ComponentKind::Collision
        )
    });
    if !context.spatial.is_empty()
        && spatial_surface
        && let Some(current) = &plan.spatial
        && current.form != "declared_level"
    {
        let mut forms: Vec<&LearnedSpatial> = context.spatial.iter().collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
        });
        for learned in forms {
            if let Ok(layout) = crate::spatial::solve(plan.width, plan.height, &learned.composition)
            {
                let obligation = format!(
                    "induced composition {} over {} atoms",
                    learned.composition.name,
                    layout.atoms.len()
                );
                plan.start = layout.actor_start;
                plan.spatial = Some(layout);
                contributions.push(LearnedContribution {
                    scheme: "spatial".to_string(),
                    form: learned.name.clone(),
                    obligation,
                    sources: learned.sources.iter().take(4).cloned().collect(),
                    replay: None,
                    witness: None,
                });
                break;
            }
        }
    }
    if !context.kinetic.is_empty()
        && let Some(kinetic) = &mut plan.kinetic
        && kinetic
            .forms
            .iter()
            .any(|form| form == crate::kinetic::ROLE_MODE_MACHINE.name)
    {
        let supported = |role: &str, state: &str| {
            kinetic
                .states
                .iter()
                .any(|(known_role, known_state)| known_role == role && known_state == state)
        };
        let mut forms: Vec<&LearnedKinetic> = context.kinetic.iter().collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
        });
        let mut chosen = None;
        for learned in forms {
            let transitions = crate::kinetic::transitions_from_guarded(&learned.kinetic.form);
            if transitions.is_empty() {
                continue;
            }
            if transitions.iter().any(|transition| {
                !supported(&transition.role, &transition.from)
                    || !supported(&transition.role, &transition.to)
            }) {
                continue;
            }
            chosen = Some((learned, transitions));
            break;
        }
        let Some((learned, transitions)) = chosen else {
            return Err(format!(
                "learned kinetic conflict: no guarded transition form matches kinetic states {}",
                kinetic
                    .states
                    .iter()
                    .map(|(role, state)| format!("{role}.{state}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        };
        kinetic.transitions = transitions.clone();
        kinetic.forms.push(learned.name.clone());
        kinetic
            .obligations
            .extend(learned.kinetic.form.obligations.clone());
        for transition in &transitions {
            for state in [&transition.from, &transition.to] {
                let pair = (transition.role.clone(), state.clone());
                if !kinetic.states.contains(&pair) {
                    kinetic.states.push(pair);
                }
            }
        }
        kinetic.learned_form = Some(learned.name.clone());
        kinetic.sources = learned.sources.clone();
        let events = transitions
            .iter()
            .map(|transition| transition.event.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        contributions.push(LearnedContribution {
            scheme: "kinetic".to_string(),
            form: learned.name.clone(),
            obligation: format!(
                "guarded transitions: {} rules over events [{events}]",
                transitions.len()
            ),
            sources: learned.sources.iter().take(4).cloned().collect(),
            replay: None,
            witness: None,
        });
        if let Err(reason) = plan.presentation.check_states_against(kinetic) {
            return Err(format!("learned kinetic conflict: {reason}"));
        }
    }
    Ok(contributions)
}

/// Match learned library forms to the composed program plan.
/// Construction forms constrain the plan's phase order; applicable law forms
/// whose plan-fact bodies cannot derive refuse the plan by name.
pub fn match_plan(
    plan: &ProgramPlan,
    context: &LearnedContext,
) -> Result<Vec<LearnedContribution>, String> {
    if context.forms.is_empty() {
        return Ok(Vec::new());
    }
    let demand = demand_for(plan);
    let mut contributions = Vec::new();
    if !demand.phases.is_empty() {
        let mut forms: Vec<&LearnedForm> = context
            .forms
            .iter()
            .filter(|form| form.scheme == "construction" && construction_compatible(form, &demand))
            .collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.constraints.cmp(&right.constraints))
        });
        let construction_forms = context
            .forms
            .iter()
            .filter(|form| form.scheme == "construction")
            .count();
        let mut seen = BTreeSet::new();
        let mut matched = 0usize;
        for form in forms {
            let key = (
                form.name.clone(),
                form.phases.clone(),
                form.constraints.clone(),
            );
            if !seen.insert(key) {
                continue;
            }
            matched += 1;
            contributions.push(LearnedContribution {
                scheme: "construction".to_string(),
                form: if form.name.is_empty() {
                    "construction".to_string()
                } else {
                    form.name.clone()
                },
                obligation: construction_obligation(form, &demand),
                sources: form.sources.iter().take(4).cloned().collect(),
                replay: None,
                witness: None,
            });
            if contributions
                .iter()
                .filter(|item| item.scheme == "construction")
                .count()
                >= 2
            {
                break;
            }
        }
        if construction_forms > 0 && matched == 0 {
            return Err(format!(
                "learned form conflict: no construction form matches plan phases {}",
                demand.phases.join(" -> ")
            ));
        }
    }
    if demand.has_kinetic {
        let mut forms: Vec<&LearnedForm> = context
            .forms
            .iter()
            .filter(|form| {
                let spec = FormSpec::from_learned(form, None);
                spec.scheme == FormScheme::Conditional
                    && (spec
                        .slots
                        .iter()
                        .any(|slot| slot.name == "premise" || slot.name == "conclusion")
                        || spec.effects.iter().any(|token| token == "conditional")
                        || !spec.guards.is_empty())
            })
            .collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
        });
        if let Some(form) = forms.first() {
            contributions.push(LearnedContribution {
                scheme: "conditional".to_string(),
                form: if form.name.is_empty() {
                    "conditional".to_string()
                } else {
                    form.name.clone()
                },
                obligation: format!("guarded transition form (slots: {})", form.slots.join(", ")),
                sources: form.sources.iter().take(4).cloned().collect(),
                replay: None,
                witness: None,
            });
        }
    }
    if !demand.operation_tokens.is_empty() {
        let mut forms: Vec<(&LearnedForm, FormSpec)> = context
            .forms
            .iter()
            .filter_map(|form| {
                let spec = FormSpec::from_learned(form, None);
                (spec.scheme == FormScheme::Operation && spec.shared_effects(&demand.typed) > 0)
                    .then_some((form, spec))
            })
            .collect();
        forms.sort_by(|(left, left_spec), (right, right_spec)| {
            right_spec
                .shared_effects(&demand.typed)
                .cmp(&left_spec.shared_effects(&demand.typed))
                .then_with(|| right.sources.len().cmp(&left.sources.len()))
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.tokens.cmp(&right.tokens))
        });
        let mut seen = BTreeSet::new();
        for (form, spec) in forms {
            let shared: Vec<&str> = spec
                .effects
                .iter()
                .filter(|token| demand.typed.has_effect(token))
                .map(String::as_str)
                .collect();
            let key = (shared.join(","), form.sources.clone());
            if !seen.insert(key) {
                continue;
            }
            contributions.push(LearnedContribution {
                scheme: "operation".to_string(),
                form: format!("operations({})", shared.join("+")),
                obligation: format!("operations {}", shared.join(", ")),
                sources: form.sources.iter().take(4).cloned().collect(),
                replay: None,
                witness: None,
            });
            if contributions
                .iter()
                .filter(|item| item.scheme == "operation")
                .count()
                >= 10
            {
                break;
            }
        }
    }
    // Additional abstract forms learned from book shapes.
    add_shape_group(
        &mut contributions,
        plan,
        context,
        "component",
        &["role"],
        "role-bearing component form",
        1,
    );
    if demand.has_kinetic {
        let mut definition_tokens = BTreeSet::new();
        for form in context
            .forms
            .iter()
            .filter(|form| form.scheme == "definition")
        {
            for token in &form.tokens {
                if matches!(
                    token.as_str(),
                    "guard" | "predicate" | "action" | "transform"
                ) {
                    definition_tokens.insert(token.clone());
                }
            }
        }
        for token in definition_tokens.into_iter().take(3) {
            let matching: Vec<&LearnedForm> = context
                .forms
                .iter()
                .filter(|form| {
                    form.scheme == "definition" && form.tokens.iter().any(|known| known == &token)
                })
                .collect();
            if matching.is_empty() {
                continue;
            }
            let sources = merged_sources(&matching);
            contributions.push(LearnedContribution {
                scheme: "definition".to_string(),
                form: token.clone(),
                obligation: format!("defines `{token}` form"),
                sources,
                replay: None,
                witness: None,
            });
        }
        add_shape_group(
            &mut contributions,
            plan,
            context,
            "rule",
            &["body", "head"],
            "rule form body -> head",
            1,
        );
        add_shape_group(
            &mut contributions,
            plan,
            context,
            "argument",
            &["premise", "conclusion"],
            "argument form premise -> conclusion",
            1,
        );
    }
    if plan.components.iter().any(|component| {
        matches!(
            component.kind,
            ComponentKind::State
                | ComponentKind::Score
                | ComponentKind::Growth
                | ComponentKind::Motion
        )
    }) {
        add_shape_group(
            &mut contributions,
            plan,
            context,
            "equation",
            &["lhs", "rhs"],
            "equation form lhs -> rhs",
            1,
        );
    }
    for (scheme, slots, obligation) in [
        (
            "proof",
            &["claim", "support"][..],
            "claim supported by support",
        ),
        ("theorem", &["claim"][..], "theorem claim"),
        ("lemma", &["claim"][..], "lemma claim"),
    ] {
        add_shape_group(
            &mut contributions,
            plan,
            context,
            scheme,
            slots,
            obligation,
            1,
        );
    }
    add_document_contracts(&mut contributions, plan, context);
    // Domain-model term forms: vocabulary shared across books that matches the
    // plan's component/effect vocabulary.
    let mut term_demand: BTreeSet<&str> = BTreeSet::new();
    for component in &plan.components {
        term_demand.insert(component.kind.label());
    }
    for word in [
        "component",
        "effect",
        "role",
        "value",
        "function",
        "type",
        "result",
        "output",
        "input",
        "state",
        "render",
        "loop",
        "error",
        "option",
        "variable",
        "structure",
        "order",
        "motion",
        "score",
        "action",
    ] {
        term_demand.insert(word);
    }
    let mut term_groups: BTreeMap<String, (BTreeSet<String>, usize, String)> = BTreeMap::new();
    for form in context
        .forms
        .iter()
        .filter(|form| form.scheme == "term" && !form.name.is_empty())
    {
        let matched = form
            .tokens
            .iter()
            .filter(|token| term_demand.contains(token.as_str()))
            .count();
        if matched == 0 {
            continue;
        }
        let entry = term_groups
            .entry(form.name.clone())
            .or_insert_with(|| (BTreeSet::new(), 0, form.expression.clone()));
        entry.0.extend(form.sources.iter().cloned());
        entry.1 = entry.1.max(matched);
    }
    let mut terms = term_groups.into_iter().collect::<Vec<_>>();
    terms.sort_by(|left, right| {
        right
            .1
            .1
            .cmp(&left.1.1)
            .then_with(|| right.1.0.len().cmp(&left.1.0.len()))
            .then_with(|| left.0.cmp(&right.0))
    });
    for (name, (sources, _, expression)) in terms.into_iter().take(8) {
        contributions.push(LearnedContribution {
            scheme: "term".to_string(),
            form: name,
            obligation: if expression.is_empty() {
                "learned vocabulary form".to_string()
            } else {
                expression
            },
            sources: sources.into_iter().take(4).collect(),
            replay: None,
            witness: None,
        });
    }
    // Domain model rules/laws: merge identical rules across books, evaluate
    // each over plan facts, and keep only derivable laws with replay witnesses.
    let mut law_demand = BTreeSet::new();
    for component in &plan.components {
        law_demand.insert(component.kind.label());
    }
    for word in [
        "component",
        "effect",
        "role",
        "form",
        "structure",
        "state",
        "input",
        "render",
        "loop",
        "proof",
        "rule",
        "law",
        "valid",
        "claim",
        "conclusion",
        "premise",
        "uses",
        "output",
        "executed",
    ] {
        law_demand.insert(word);
    }
    #[derive(Default)]
    struct LawGroup {
        sources: BTreeSet<String>,
        matched: usize,
    }
    let mut law_groups: BTreeMap<(String, String), LawGroup> = BTreeMap::new();
    for form in context
        .forms
        .iter()
        .filter(|form| form.scheme == "law" && !form.expression.trim().is_empty())
    {
        let matched = form
            .tokens
            .iter()
            .filter(|token| law_demand.contains(token.as_str()))
            .count();
        if matched == 0 {
            continue;
        }
        let entry = law_groups
            .entry((form.name.clone(), form.expression.clone()))
            .or_default();
        entry.sources.extend(form.sources.iter().cloned());
        entry.matched = entry.matched.max(matched);
    }
    let base_facts = plan_facts(plan);
    let base_set: BTreeSet<String> = base_facts.iter().cloned().collect();
    let mut laws = law_groups.into_iter().collect::<Vec<_>>();
    laws.sort_by(|left, right| {
        right
            .1
            .matched
            .cmp(&left.1.matched)
            .then_with(|| right.1.sources.len().cmp(&left.1.sources.len()))
            .then_with(|| left.0.cmp(&right.0))
    });
    let all_rules: Vec<String> = laws
        .iter()
        .map(|((_, expression), _)| expression.clone())
        .collect();
    let potential_runtime: Vec<String> = base_facts
        .iter()
        .cloned()
        .chain([
            "has_true_premises(program)".to_string(),
            "has_runtime_witness(program)".to_string(),
        ])
        .collect();
    let static_closure = derive_facts(&all_rules, &base_facts);
    let runtime_closure = derive_facts(&all_rules, &potential_runtime);
    let head_fact = |closure: &BTreeSet<String>, expression: &str| -> Option<String> {
        let (head, _) = parse_horn_rule(expression)?;
        let prefix = format!("{}(", head.pred);
        closure
            .iter()
            .find(|fact| fact.starts_with(&prefix) && !base_set.contains(*fact))
            .cloned()
    };
    let plan_fact_predicates = [
        "has_component",
        "has_effect",
        "effect_role",
        "has_valid_form",
        "has_true_premises",
        "has_runtime_witness",
        "executed",
        "passed",
    ];
    let required_law = |expression: &str| -> bool {
        let Some((_, body)) = parse_horn_rule(expression) else {
            return false;
        };
        !body.is_empty()
            && body
                .iter()
                .all(|atom| plan_fact_predicates.contains(&atom.pred.as_str()))
    };
    let present_predicates: BTreeSet<String> = base_facts
        .iter()
        .filter_map(|fact| parse_horn_atom(fact).map(|atom| atom.pred))
        .collect();
    let mut law_count = 0usize;
    for ((name, expression), group) in laws {
        if law_count >= 8 {
            break;
        }
        let (derived, runtime) = if let Some(fact) = head_fact(&static_closure, &expression) {
            (fact, false)
        } else if let Some(fact) = head_fact(&runtime_closure, &expression) {
            (fact, true)
        } else {
            let applicable = parse_horn_rule(&expression).is_some_and(|(_, body)| {
                body.iter()
                    .any(|atom| present_predicates.contains(&atom.pred))
            });
            if applicable && required_law(&expression) {
                return Err(format!(
                    "learned law conflict: `{expression}` requires plan facts that do not derive"
                ));
            }
            continue;
        };
        contributions.push(LearnedContribution {
            scheme: "law".to_string(),
            form: if name.is_empty() {
                "law".to_string()
            } else {
                name.clone()
            },
            obligation: if name.is_empty() {
                expression.clone()
            } else {
                format!("{name}: {expression}")
            },
            sources: group.sources.into_iter().take(4).collect(),
            replay: Some(LearnedReplay {
                rule: expression,
                derived,
                runtime,
            }),
            witness: None,
        });
        law_count += 1;
    }
    Ok(contributions)
}

/// Supported document block forms constrain codegen only through their generic
/// component tokens. Each match derives a replayable contract fact over actual
/// plan facts; unsupported or unmatched forms never claim a codegen contract.
fn add_document_contracts(
    contributions: &mut Vec<LearnedContribution>,
    plan: &ProgramPlan,
    context: &LearnedContext,
) {
    let mut forms: Vec<(&LearnedForm, Vec<ComponentKind>)> = context
        .forms
        .iter()
        .filter(|form| {
            form.scheme == "document_form"
                && form.sources.len() >= 2
                && form.phases.iter().any(|block| block != "paragraph")
                && !form.tokens.is_empty()
        })
        .filter_map(|form| {
            let mut matched: Vec<ComponentKind> = plan
                .components
                .iter()
                .filter(|component| {
                    !matches!(component.realization, Realization::Missing(_))
                        && form
                            .tokens
                            .iter()
                            .any(|token| token == component.kind.label())
                })
                .map(|component| component.kind)
                .collect();
            matched.sort_by_key(|kind| kind.label());
            matched.dedup();
            (!matched.is_empty()).then_some((form, matched))
        })
        .collect();
    forms.sort_by(|(left, left_matched), (right, right_matched)| {
        right_matched
            .len()
            .cmp(&left_matched.len())
            .then_with(|| right.sources.len().cmp(&left.sources.len()))
            .then_with(|| left.name.cmp(&right.name))
    });
    let facts = plan_facts(plan);
    let mut seen = BTreeSet::new();
    let mut matched_count = 0usize;
    for (form, matched) in forms {
        if matched_count >= 4 {
            break;
        }
        let slug: String = form
            .name
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let body: Vec<String> = matched
            .iter()
            .take(3)
            .map(|kind| format!("has_component(program,{})", kind.label()))
            .collect();
        let rule = format!("learned_contract(program,{slug}) :- {}.", body.join(", "));
        let derived = format!("learned_contract(program,{slug})");
        if !derive_facts(std::slice::from_ref(&rule), &facts).contains(&derived) {
            continue;
        }
        let labels: Vec<&str> = matched.iter().map(|kind| kind.label()).collect();
        contributions.push(LearnedContribution {
            scheme: "document_form".to_string(),
            form: form.name.clone(),
            obligation: format!(
                "document blocks {} over components {}",
                form.phases.join(" -> "),
                labels.join("+")
            ),
            sources: form.sources.iter().take(4).cloned().collect(),
            replay: Some(LearnedReplay {
                rule,
                derived,
                runtime: false,
            }),
            witness: None,
        });
        matched_count += 1;
    }
}

fn merged_sources(forms: &[&LearnedForm]) -> Vec<String> {
    forms
        .iter()
        .flat_map(|form| form.sources.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(4)
        .collect()
}

fn add_shape_group(
    contributions: &mut Vec<LearnedContribution>,
    plan: &ProgramPlan,
    context: &LearnedContext,
    scheme: &str,
    expected_slots: &[&str],
    obligation: &str,
    limit: usize,
) {
    if plan.components.is_empty() {
        return;
    }
    let forms: Vec<&LearnedForm> = context
        .forms
        .iter()
        .filter(|form| {
            form.scheme == scheme
                && form
                    .slots
                    .iter()
                    .any(|slot| expected_slots.iter().any(|expected| expected == slot))
        })
        .collect();
    let mut seen = BTreeSet::new();
    for form in forms {
        let name = if form.name.is_empty() {
            scheme.to_string()
        } else {
            form.name.clone()
        };
        if !seen.insert(name.clone()) {
            continue;
        }
        contributions.push(LearnedContribution {
            scheme: scheme.to_string(),
            form: name,
            obligation: obligation.to_string(),
            sources: form.sources.iter().take(4).cloned().collect(),
            replay: None,
            witness: None,
        });
        if contributions
            .iter()
            .filter(|item| item.scheme == scheme)
            .count()
            >= limit
        {
            break;
        }
    }
}

pub fn plan_facts(plan: &ProgramPlan) -> Vec<String> {
    let mut facts = BTreeSet::new();
    for component in &plan.components {
        facts.insert(format!("has_component(program,{})", component.kind.label()));
        if let Realization::Template(name) = &component.realization {
            add_template_facts(name, &mut facts);
        }
        for support in &component.support {
            add_template_facts(support, &mut facts);
        }
    }
    if crate::form::highest_form(plan).is_some() {
        facts.insert("has_valid_form(program)".to_string());
    }
    facts.into_iter().collect()
}

fn add_template_facts(name: &str, facts: &mut BTreeSet<String>) {
    facts.insert(format!("has_effect(program,{name})"));
    if let Some(declared) = crate::template::get(name) {
        facts.insert(format!("effect_role({name},{})", declared.effect.label()));
    }
}

#[derive(Clone)]
struct HornAtom {
    pred: String,
    args: Vec<String>,
}

fn split_top(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in text.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                depth -= 1;
                current.push(ch);
            }
            ',' if depth == 0 => {
                out.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn parse_horn_atom(text: &str) -> Option<HornAtom> {
    let text = text.trim().trim_end_matches('.').trim();
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close < open {
        return None;
    }
    let pred = text[..open].trim().to_string();
    if pred.is_empty() {
        return None;
    }
    let inner = text[open + 1..close].trim();
    let args = if inner.is_empty() {
        Vec::new()
    } else {
        split_top(inner)
    };
    Some(HornAtom { pred, args })
}

fn parse_horn_rule(text: &str) -> Option<(HornAtom, Vec<HornAtom>)> {
    let text = text.trim().trim_end_matches('.').trim();
    match text.split_once(":-") {
        Some((head, body)) => Some((
            parse_horn_atom(head)?,
            split_top(body)
                .iter()
                .filter_map(|part| parse_horn_atom(part))
                .collect(),
        )),
        None => Some((parse_horn_atom(text)?, Vec::new())),
    }
}

fn is_horn_var(term: &str) -> bool {
    term.trim().starts_with('?')
}

fn clean_horn_term(term: &str) -> &str {
    term.trim().trim_matches('\'').trim_matches('"')
}

fn unify_horn(
    pattern: &HornAtom,
    fact: &HornAtom,
    bindings: &mut BTreeMap<String, String>,
) -> bool {
    if pattern.pred != fact.pred || pattern.args.len() != fact.args.len() {
        return false;
    }
    for (pattern_arg, fact_arg) in pattern.args.iter().zip(&fact.args) {
        if is_horn_var(pattern_arg) {
            match bindings.get(pattern_arg) {
                Some(bound) if bound != fact_arg => return false,
                None => {
                    bindings.insert(pattern_arg.clone(), fact_arg.clone());
                }
                _ => {}
            }
        } else if clean_horn_term(pattern_arg) != clean_horn_term(fact_arg) {
            return false;
        }
    }
    true
}

fn ground_horn(head: &HornAtom, bindings: &BTreeMap<String, String>) -> Option<String> {
    let mut args = Vec::new();
    for term in &head.args {
        if is_horn_var(term) {
            args.push(bindings.get(term)?.clone());
        } else {
            args.push(clean_horn_term(term).to_string());
        }
    }
    Some(format!("{}({})", head.pred, args.join(",")))
}

fn match_horn_body(
    body: &[HornAtom],
    known: &[HornAtom],
    index: usize,
    bindings: &BTreeMap<String, String>,
    head: &HornAtom,
    out: &mut BTreeSet<String>,
) {
    if index == body.len() {
        if let Some(fact) = ground_horn(head, bindings) {
            out.insert(fact);
        }
        return;
    }
    for fact in known {
        let mut next = bindings.clone();
        if unify_horn(&body[index], fact, &mut next) {
            match_horn_body(body, known, index + 1, &next, head, out);
        }
    }
}

pub fn derive_facts(rules: &[String], facts: &[String]) -> BTreeSet<String> {
    let parsed_rules: Vec<(HornAtom, Vec<HornAtom>)> = rules
        .iter()
        .filter_map(|rule| parse_horn_rule(rule))
        .collect();
    let mut known: BTreeSet<String> = facts.iter().cloned().collect();
    loop {
        let known_atoms: Vec<HornAtom> = known
            .iter()
            .filter_map(|fact| parse_horn_atom(fact))
            .collect();
        let mut added = false;
        for (head, body) in &parsed_rules {
            let mut out = BTreeSet::new();
            if body.is_empty() {
                if let Some(fact) = ground_horn(head, &BTreeMap::new()) {
                    out.insert(fact);
                }
            } else {
                match_horn_body(body, &known_atoms, 0, &BTreeMap::new(), head, &mut out);
            }
            for fact in out {
                if known.insert(fact) {
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    known
}

/// Rust test source that replays matched law derivations against the plan's
/// emitted component/effect facts.
pub fn replay_source(plan: &ProgramPlan) -> Option<String> {
    let replays: Vec<&LearnedReplay> = plan
        .learned
        .iter()
        .filter_map(|contribution| contribution.replay.as_ref())
        .filter(|replay| !replay.runtime)
        .collect();
    if replays.is_empty() {
        return None;
    }
    let facts = plan_facts(plan);
    let rules: Vec<String> = replays
        .iter()
        .map(|replay| replay.rule.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let derived: Vec<String> = replays
        .iter()
        .map(|replay| replay.derived.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let quote = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
    let facts = facts
        .iter()
        .map(|fact| format!("\"{}\"", quote(fact)))
        .collect::<Vec<_>>()
        .join(", ");
    let rules = rules
        .iter()
        .map(|rule| format!("\"{}\"", quote(rule)))
        .collect::<Vec<_>>()
        .join(", ");
    let derived = derived
        .iter()
        .map(|fact| format!("\"{}\"", quote(fact)))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "#[cfg(test)]\nmod learned_law_replay {{\n    use std::collections::{{BTreeMap, BTreeSet}};\n    const FACTS: &[&str] = &[{facts}];\n    const RULES: &[&str] = &[{rules}];\n    const DERIVED: &[&str] = &[{derived}];\n{}\n    #[test]\n    fn learned_laws_replay() {{\n        let derived = derive(&RULES.iter().map(|item| (*item).to_string()).collect::<Vec<_>>(), &FACTS.iter().map(|item| (*item).to_string()).collect::<Vec<_>>());\n        for expected in DERIVED {{\n            assert!(derived.contains(*expected), \"learned law did not derive {{expected}}\");\n        }}\n    }}\n}}\n",
        REPLAY_RUNTIME
    ))
}

const REPLAY_RUNTIME: &str = r#"    fn split_top(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut depth = 0i32;
        let mut current = String::new();
        for ch in text.chars() {
            match ch {
                '(' => { depth += 1; current.push(ch); }
                ')' => { depth -= 1; current.push(ch); }
                ',' if depth == 0 => { out.push(current.trim().to_string()); current.clear(); }
                _ => current.push(ch),
            }
        }
        if !current.trim().is_empty() { out.push(current.trim().to_string()); }
        out
    }
    fn parse_atom(text: &str) -> Option<(String, Vec<String>)> {
        let text = text.trim().trim_end_matches('.').trim();
        let open = text.find('(')?;
        let close = text.rfind(')')?;
        let pred = text[..open].trim().to_string();
        let inner = text[open + 1..close].trim();
        let args = if inner.is_empty() { Vec::new() } else { split_top(inner) };
        Some((pred, args))
    }
    fn parse_rule(text: &str) -> Option<((String, Vec<String>), Vec<(String, Vec<String>)>)> {
        let text = text.trim().trim_end_matches('.').trim();
        match text.split_once(":-") {
            Some((head, body)) => Some((parse_atom(head)?, split_top(body).iter().filter_map(|part| parse_atom(part)).collect())),
            None => Some((parse_atom(text)?, Vec::new())),
        }
    }
    fn clean(term: &str) -> &str { term.trim().trim_matches('\'').trim_matches('"') }
    fn is_var(term: &str) -> bool { term.trim().starts_with('?') }
    fn unify(pattern: &(String, Vec<String>), fact: &(String, Vec<String>), bindings: &mut BTreeMap<String, String>) -> bool {
        if pattern.0 != fact.0 || pattern.1.len() != fact.1.len() { return false; }
        for (p, f) in pattern.1.iter().zip(&fact.1) {
            if is_var(p) {
                match bindings.get(p) {
                    Some(bound) if bound != f => return false,
                    None => { bindings.insert(p.clone(), f.clone()); }
                    _ => {}
                }
            } else if clean(p) != clean(f) { return false; }
        }
        true
    }
    fn ground(head: &(String, Vec<String>), bindings: &BTreeMap<String, String>) -> Option<String> {
        let mut args = Vec::new();
        for term in &head.1 {
            if is_var(term) { args.push(bindings.get(term)?.clone()); } else { args.push(clean(term).to_string()); }
        }
        Some(format!("{}({})", head.0, args.join(",")))
    }
    fn match_body(body: &[(String, Vec<String>)], known: &[(String, Vec<String>)], index: usize, bindings: &BTreeMap<String, String>, head: &(String, Vec<String>), out: &mut BTreeSet<String>) {
        if index == body.len() {
            if let Some(fact) = ground(head, bindings) { out.insert(fact); }
            return;
        }
        for fact in known {
            let mut next = bindings.clone();
            if unify(&body[index], fact, &mut next) { match_body(body, known, index + 1, &next, head, out); }
        }
    }
    fn derive(rules: &[String], facts: &[String]) -> BTreeSet<String> {
        let parsed: Vec<((String, Vec<String>), Vec<(String, Vec<String>)>)> = rules.iter().filter_map(|rule| parse_rule(rule)).collect();
        let mut known: BTreeSet<String> = facts.iter().cloned().collect();
        loop {
            let atoms: Vec<(String, Vec<String>)> = known.iter().filter_map(|fact| parse_atom(fact)).collect();
            let mut added = false;
            for (head, body) in &parsed {
                let mut out = BTreeSet::new();
                if body.is_empty() {
                    if let Some(fact) = ground(head, &BTreeMap::new()) { out.insert(fact); }
                } else {
                    match_body(body, &atoms, 0, &BTreeMap::new(), head, &mut out);
                }
                for fact in out { if known.insert(fact) { added = true; } }
            }
            if !added { break; }
        }
        known
    }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_plan::{plan_program, plan_program_with_learned};

    fn form(
        scheme: &str,
        name: &str,
        constraints: &[&str],
        slots: &[&str],
        phases: &[&str],
        tokens: &[&str],
        source: &str,
    ) -> LearnedForm {
        LearnedForm {
            scheme: scheme.to_string(),
            name: name.to_string(),
            constraints: constraints.iter().map(|item| (*item).to_string()).collect(),
            slots: slots.iter().map(|item| (*item).to_string()).collect(),
            phases: phases.iter().map(|item| (*item).to_string()).collect(),
            tokens: tokens.iter().map(|item| (*item).to_string()).collect(),
            expression: String::new(),
            sources: vec![source.to_string()],
            provenance: vec![source.to_string()],
        }
    }

    #[test]
    fn learned_forms_match_plan_demands_and_reject_incompatible_phases() {
        let context = LearnedContext {
            model_id: Some("model_test".to_string()),
            forms: vec![
                form(
                    "construction",
                    "generalized_loop",
                    &["phases_sequential", "state_shared"],
                    &["state", "input", "rules", "render", "running"],
                    &[],
                    &[],
                    "library:books/rust_book.pdf",
                ),
                form(
                    "construction",
                    "output_only",
                    &["phases_sequential"],
                    &["state"],
                    &["persist"],
                    &[],
                    "library:books/ignored.pdf",
                ),
                form(
                    "conditional",
                    "conditional",
                    &[],
                    &["premise", "conclusion"],
                    &[],
                    &["conditional"],
                    "library:books/Improve_your_Writing_Skills.pdf",
                ),
                form(
                    "operation",
                    "read_input",
                    &[],
                    &["effect"],
                    &[],
                    &["input"],
                    "library:books/rust_book.pdf",
                ),
                LearnedForm {
                    expression: "provides_role(?x, ?role) :- has_effect(?x, ?effect), effect_role(?effect, ?role).".to_string(),
                    ..form(
                        "law",
                        "provides_role",
                        &[],
                        &[],
                        &[],
                        &["provides", "role", "has", "effect", "effect", "role"],
                        "library:books/rust_book.pdf",
                    )
                },
                LearnedForm {
                    expression: "valid(?a) :- has_valid_form(?a).".to_string(),
                    ..form(
                        "law",
                        "valid",
                        &[],
                        &[],
                        &[],
                        &["valid", "form"],
                        "library:books/stem/OpenLogic-forallx-Calgary.txt",
                    )
                },
                LearnedForm {
                    expression: "sound(?a) :- valid(?a), has_true_premises(?a).".to_string(),
                    ..form(
                        "law",
                        "sound",
                        &[],
                        &[],
                        &[],
                        &["sound", "valid", "true", "premises"],
                        "library:books/stem/OpenLogic-forallx-Calgary.txt",
                    )
                },
                form(
                    "component",
                    "component",
                    &[],
                    &["role"],
                    &[],
                    &["component"],
                    "library:books/rust_book.pdf",
                ),
                form(
                    "equation",
                    "equation",
                    &[],
                    &["lhs", "rhs"],
                    &[],
                    &["equation"],
                    "library:books/1984_Book_CliffordAlgebraToGeometricCalc.pdf",
                ),
                form(
                    "definition",
                    "guard",
                    &[],
                    &[],
                    &[],
                    &["guard"],
                    "library:books/BOOK-Improve_your_Writing_Skills.pdf",
                ),
                form(
                    "rule",
                    "rule",
                    &[],
                    &["body", "head"],
                    &[],
                    &["rule"],
                    "library:books/stem/OpenStax-Calculus-Volume-1.txt",
                ),
                form(
                    "proof",
                    "proof",
                    &[],
                    &["claim", "support"],
                    &[],
                    &["proof"],
                    "library:books/stem/OpenLogic-forallx-Calgary.txt",
                ),
                form(
                    "term",
                    "input",
                    &[],
                    &[],
                    &[],
                    &["input", "element"],
                    "library:books/HTML5 Cookbook (1449396798).txt",
                ),
            ],
            ..Default::default()
        };
        let request = "a 28x31 maze with pellets, ghosts, score, arrows and tunnels";
        let plain = plan_program(request).expect("plan");
        assert!(plain.learned.is_empty());
        let plan = plan_program_with_learned(request, &context).expect("learned plan");
        assert_eq!(plan.learned_model.as_deref(), Some("model_test"));
        assert!(
            plan.learned
                .iter()
                .any(|item| item.scheme == "construction" && item.form == "generalized_loop")
        );
        assert!(plan.learned.iter().any(|item| item.scheme == "conditional"));
        assert!(
            plan.learned
                .iter()
                .any(|item| item.scheme == "operation" && item.obligation.contains("input"))
        );
        assert!(
            plan.learned
                .iter()
                .any(|item| item.scheme == "law" && item.obligation.contains("provides_role"))
        );
        for scheme in [
            "component",
            "equation",
            "definition",
            "rule",
            "proof",
            "term",
        ] {
            assert!(
                plan.learned.iter().any(|item| item.scheme == scheme),
                "missing {scheme} in {:?}",
                plan.learned
            );
        }
        assert!(plan.learned.iter().any(|item| item.replay.is_some()));
        let static_source = replay_source(&plan).expect("static replay source");
        assert!(static_source.contains("learned_laws_replay"));
        assert!(!static_source.contains("sound(program)"));
        assert!(plan.learned.iter().any(|item| item.scheme == "law"
            && item.form == "sound"
            && item.replay.as_ref().is_some_and(|replay| replay.runtime)));
        assert!(plan.learned.iter().any(|item| item.scheme == "law"
            && item.form == "valid"
            && item.replay.as_ref().is_some_and(|replay| !replay.runtime)));
        assert!(!plan.learned.iter().any(|item| item.form == "output_only"));
        assert!(plan.learned.iter().all(|item| {
            item.sources
                .iter()
                .all(|source| source.starts_with("library:"))
        }));
    }

    #[test]
    fn inapplicable_learned_laws_do_not_break_template_free_application_plans() {
        use crate::program_plan::{
            CliSurface, PlanSurface, ProgramComponent, application_plan, apply_learned,
        };
        let plan = application_plan(
            "retry",
            PlanSurface::Cli(CliSurface::Retry { attempts: 3 }),
            vec![ProgramComponent {
                kind: ComponentKind::Retry,
                obligation: "retry an operation with exponential backoff".to_string(),
                realization: Realization::Derived("doubling retry law"),
                params: Vec::new(),
                support: Vec::new(),
            }],
        );
        let context = LearnedContext {
            model_id: Some("model_law".to_string()),
            forms: vec![LearnedForm {
                expression: "provides_role(?x, ?role) :- has_effect(?x, ?effect), effect_role(?effect, ?role).".to_string(),
                ..form(
                    "law",
                    "provides_role",
                    &[],
                    &[],
                    &[],
                    &["provides", "role", "has", "effect", "effect", "role"],
                    "library:books/rust_book.pdf",
                )
            }],
            ..Default::default()
        };
        let learned = apply_learned(plan, &context).expect("inapplicable law is skipped");
        assert!(
            learned.learned.iter().all(|item| item.scheme != "law"),
            "a law whose body predicates have no plan facts must not be claimed: {learned:?}"
        );
    }

    #[test]
    fn learned_forms_constrain_plans_and_refuse_conflicts() {
        let request = "a 20x20 maze with ghosts, pellets, score, arrows";
        // A learned construction form whose phases do not fit the plan refuses.
        let incompatible = LearnedContext {
            model_id: Some("model_bad".to_string()),
            forms: vec![form(
                "construction",
                "output_only",
                &["phases_sequential"],
                &["state"],
                &["persist"],
                &[],
                "library:books/rust_book.pdf",
            )],
            ..Default::default()
        };
        let error =
            plan_program_with_learned(request, &incompatible).expect_err("construction conflict");
        assert!(error.contains("learned form conflict"), "{error}");
        // A required law whose plan-fact body cannot derive refuses.
        let unmet = LearnedContext {
            model_id: Some("model_law".to_string()),
            forms: vec![LearnedForm {
                expression: "observed(?x) :- has_component(program, ?k), executed(?x, ?y)."
                    .to_string(),
                ..form(
                    "law",
                    "observed",
                    &[],
                    &[],
                    &[],
                    &["observed", "executed"],
                    "library:books/rust_book.pdf",
                )
            }],
            ..Default::default()
        };
        let error = plan_program_with_learned(request, &unmet).expect_err("law conflict");
        assert!(error.contains("learned law conflict"), "{error}");
    }

    #[test]
    fn learned_spatial_and_guarded_forms_drive_layout_and_modes() {
        use crate::kinetic::GuardedExample;
        use crate::spatial::{Axis, Enclosure, Lattice, SpatialAtom, SpatialComposition};
        let request = "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrows and wrap tunnels";
        let plain = plan_program(request).expect("plain");
        let composition = SpatialComposition {
            name: "learned_portal",
            atoms: vec![
                SpatialAtom::ClosedBoundary,
                SpatialAtom::WallLattice(Lattice {
                    block_w: 1,
                    block_h: 2,
                    pitch_x: 5,
                    pitch_y: 4,
                    offset_x: 2,
                    offset_y: 3,
                }),
                SpatialAtom::CentralEnclosure(Enclosure {
                    half_width: 4,
                    half_height: 2,
                }),
                SpatialAtom::PortalEdge,
                SpatialAtom::MirrorAxis(Axis::Vertical),
                SpatialAtom::ConnectedFree,
                SpatialAtom::StartAnchors,
            ],
        };
        let guarded = crate::kinetic::induce_guarded(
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
        let context = LearnedContext {
            model_id: Some("structural_test".to_string()),
            spatial: vec![LearnedSpatial {
                name: "learned_portal".to_string(),
                composition: composition.clone(),
                sources: vec!["structural:test".to_string()],
                provenance: vec!["structural:test#spatial".to_string()],
            }],
            kinetic: vec![LearnedKinetic {
                name: "guarded_modes".to_string(),
                kinetic: guarded,
                sources: vec!["structural:test".to_string()],
                provenance: vec!["structural:test#kinetic".to_string()],
            }],
            ..Default::default()
        };
        let learned = plan_program_with_learned(request, &context).expect("learned");
        let learned_layout = learned.spatial.as_ref().expect("layout");
        assert_eq!(learned_layout.form, composition.name);
        assert_eq!(learned_layout.atoms, composition.atoms);
        assert_ne!(
            learned_layout.rows,
            plain.spatial.as_ref().expect("plain layout").rows,
            "learned spatial composition must change the generated layout"
        );
        assert!(
            learned
                .learned
                .iter()
                .any(|item| item.scheme == "spatial" && item.form == "learned_portal")
        );
        let kinetic = learned.kinetic.as_ref().expect("kinetic");
        assert_eq!(kinetic.learned_form.as_deref(), Some("guarded_modes"));
        assert!(kinetic.transitions.iter().any(|transition| {
            transition.event == "contact"
                && transition.guards == vec![("window".to_string(), "open".to_string())]
                && transition.to == "return"
        }));
        assert!(
            plain
                .kinetic
                .as_ref()
                .expect("plain kinetic")
                .transitions
                .iter()
                .all(|transition| transition.guards.is_empty())
        );
        assert!(
            learned
                .learned
                .iter()
                .any(|item| item.scheme == "kinetic" && item.form == "guarded_modes")
        );
        let specs = context.all_form_specs();
        assert_eq!(specs.len(), 2);
        assert!(specs.iter().any(|spec| {
            spec.scheme == FormScheme::Spatial
                && spec.id == "learned_portal"
                && spec.effects.contains(&"closed_boundary".to_string())
        }));
        let kinetic_spec = specs
            .iter()
            .find(|spec| spec.scheme == FormScheme::Kinetic)
            .expect("kinetic spec");
        assert_eq!(kinetic_spec.id, "guarded_modes");
        assert!(kinetic_spec.effects.contains(&"contact".to_string()));
        assert!(kinetic_spec.guards.contains(&"window".to_string()));
        assert_eq!(
            kinetic_spec.provenance.model_id.as_deref(),
            Some("structural_test")
        );

        // A spatial form that cannot solve the board refuses by name.
        let huge = SpatialComposition {
            name: "too_large",
            atoms: vec![SpatialAtom::CentralEnclosure(Enclosure {
                half_width: 40,
                half_height: 40,
            })],
        };
        let invalid_spatial = LearnedContext {
            model_id: Some("bad".to_string()),
            spatial: vec![LearnedSpatial {
                name: "too_large".to_string(),
                composition: huge,
                sources: vec!["structural:test".to_string()],
                provenance: vec![],
            }],
            ..Default::default()
        };
        let fallback =
            plan_program_with_learned(request, &invalid_spatial).expect("base spatial fallback");
        assert!(
            fallback.spatial.is_some(),
            "an incompatible learned spatial form leaves the base layout in place"
        );
        assert!(
            !fallback
                .learned
                .iter()
                .any(|item| item.scheme == "spatial" && item.form == "too_large"),
            "{fallback:?}"
        );

        // A guarded form using a state outside the composed kinetic form refuses.
        let bad_kinetic = crate::kinetic::induce_guarded(
            &[GuardedExample::new(
                "adversary",
                "dancing",
                "special",
                &[],
                "dancing",
            )],
            &[],
        )
        .expect("guarded");
        let invalid_kinetic = LearnedContext {
            model_id: Some("bad".to_string()),
            kinetic: vec![LearnedKinetic {
                name: "dancing".to_string(),
                kinetic: bad_kinetic,
                sources: vec!["structural:test".to_string()],
                provenance: vec![],
            }],
            ..Default::default()
        };
        let error =
            plan_program_with_learned(request, &invalid_kinetic).expect_err("kinetic conflict");
        assert!(error.contains("learned kinetic conflict"), "{error}");
    }

    #[test]
    fn supported_document_forms_derive_replayable_plan_contracts() {
        let mut document = form(
            "document_form",
            "doc_procedure_constraint",
            &["order:procedure_before_constraint"],
            &["procedure", "constraint"],
            &["procedure", "constraint"],
            &["render", "loop"],
            "library:books/guide.pdf",
        );
        document.sources = vec![
            "library:books/guide.pdf".to_string(),
            "library:books/manual.pdf".to_string(),
        ];
        document.provenance = document
            .sources
            .iter()
            .map(|source| format!("{source}#line:1-6"))
            .collect();
        let context = LearnedContext {
            model_id: Some("document_model".to_string()),
            forms: vec![document.clone()],
            ..Default::default()
        };
        let request = "a 20x20 maze with ghosts, pellets, score, arrows";
        let plan = plan_program_with_learned(request, &context).expect("document plan");
        let contribution = plan
            .learned
            .iter()
            .find(|item| item.scheme == "document_form")
            .expect("document form contribution");
        assert_eq!(contribution.form, "doc_procedure_constraint");
        assert!(contribution.replay.is_some(), "{contribution:?}");
        let witness = contribution.witness.as_ref().expect("causal witness");
        assert_eq!(witness.scope, "test");
        assert_ne!(witness.before, witness.after);
        let source = replay_source(&plan).expect("replay source");
        assert!(
            source.contains("learned_contract(program,doc_procedure_constraint)"),
            "{source}"
        );
        assert!(source.contains("has_component(program,render)"), "{source}");

        let unmatched = LearnedContext {
            model_id: Some("document_model".to_string()),
            forms: vec![LearnedForm {
                tokens: vec!["persist".to_string()],
                ..document
            }],
            ..Default::default()
        };
        let plan = plan_program_with_learned(request, &unmatched).expect("unmatched plan");
        assert!(
            !plan
                .learned
                .iter()
                .any(|item| item.scheme == "document_form"),
            "{:?}",
            plan.learned
        );

        let single = form(
            "document_form",
            "doc_procedure",
            &[],
            &["procedure"],
            &["procedure"],
            &["render", "loop"],
            "library:books/guide.pdf",
        );
        let single_context = LearnedContext {
            model_id: Some("document_model".to_string()),
            forms: vec![single],
            ..Default::default()
        };
        let plan = plan_program_with_learned(request, &single_context).expect("single plan");
        assert!(
            !plan
                .learned
                .iter()
                .any(|item| item.scheme == "document_form"),
            "single-source document forms must abstain: {:?}",
            plan.learned
        );
    }
}
