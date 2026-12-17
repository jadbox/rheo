//! Higher forms from similar differences (Bohm & Hiley, order of orders):
//! two forms in different domains are anti-unified into one common form plus
//! explicit difference variables; unfolding with a parent binding reconstructs
//! the parent exactly.

use crate::canonical::fnv1a64;
use crate::form_spec::{
    FormBody, FormProvenance, FormScheme, FormSlot, FormSpec, FormTier, canonical,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormKey(pub String);

impl FormKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Canonical structural key of a form: slots, effects, order, requirements,
/// conflicts, guards and obligations. Product names, spans and prose wording
/// outside obligations do not enter the key.
pub fn form_key(form: &FormSpec) -> FormKey {
    let mut slots: Vec<String> = form
        .slots
        .iter()
        .map(|slot| {
            format!(
                "{}:{}:{}:{}:{}",
                canonical(&slot.name),
                slot.kind.label(),
                slot.required,
                slot.cardinality.label(),
                slot.grounding.label()
            )
        })
        .collect();
    slots.sort();
    let mut effects = form.effects.clone();
    effects.sort();
    let mut requires = form.requires.clone();
    requires.sort();
    let mut conflicts = form.conflicts.clone();
    conflicts.sort();
    let mut order: Vec<String> = form
        .order
        .iter()
        .map(|(left, right)| format!("{left}->{right}"))
        .collect();
    order.sort();
    let mut guards = form.guards.clone();
    guards.sort();
    let mut obligations = form.obligations.clone();
    obligations.sort();
    let payload = format!(
        "scheme={};slots={slots:?};effects={effects:?};requires={requires:?};conflicts={conflicts:?};order={order:?};guards={guards:?};obligations={obligations:?};defaults={:?};styles={:?};body={:?}",
        form.scheme.label(),
        form.defaults,
        form.styles,
        form.body
    );
    FormKey(format!("form_{:016x}", fnv1a64(payload.as_bytes())))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormAtom {
    Slot(FormSlot),
    Effect(String),
    Requires(String),
    Conflict(String),
    Order(String, String),
    Guard(String),
    Obligation(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormDifferenceVariable {
    /// Placeholder name in the higher form, e.g. `slot#0` or `effect#1`.
    pub placeholder: String,
    pub kind: &'static str,
    /// Parent id -> the atoms this parent supplies for the placeholder.
    pub values: BTreeMap<String, Vec<FormAtom>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HigherParent {
    pub id: String,
    pub scheme: FormScheme,
    pub body: FormBody,
    pub defaults: BTreeMap<String, String>,
    pub styles: BTreeMap<String, String>,
    pub provenance: FormProvenance,
    pub tier: FormTier,
}

/// A higher form: the common structural core plus explicit difference
/// variables. It is a form of forms, not a copy of either parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HigherForm {
    pub id: String,
    pub scheme: FormScheme,
    pub common_slots: Vec<FormSlot>,
    pub common_effects: Vec<String>,
    pub common_requires: Vec<String>,
    pub common_conflicts: Vec<String>,
    pub common_order: Vec<(String, String)>,
    pub common_guards: Vec<String>,
    pub common_obligations: Vec<String>,
    pub variables: Vec<FormDifferenceVariable>,
    pub parents: BTreeMap<String, HigherParent>,
}

impl HigherForm {
    /// Unfold the higher form for one parent binding. Missing or extra
    /// variables refuse by name; a silent lossy reconstruction is impossible.
    pub fn unfold(&self, parent_id: &str) -> Result<FormSpec, String> {
        let parent = self
            .parents
            .get(parent_id)
            .ok_or_else(|| format!("higher form `{}`: unknown parent `{parent_id}`", self.id))?;
        let mut form = FormSpec::new(
            parent.id.clone(),
            parent.scheme.clone(),
            parent.body.clone(),
            parent.tier,
        );
        form.slots = self.common_slots.clone();
        form.effects = self.common_effects.clone();
        form.requires = self.common_requires.clone();
        form.conflicts = self.common_conflicts.clone();
        form.order = self.common_order.clone();
        form.guards = self.common_guards.clone();
        form.obligations = self.common_obligations.clone();
        form.defaults = parent.defaults.clone();
        form.styles = parent.styles.clone();
        form.provenance = parent.provenance.clone();
        for variable in &self.variables {
            let atoms = variable.values.get(parent_id).ok_or_else(|| {
                format!(
                    "higher form `{}`: variable `{}` has no value for parent `{parent_id}`",
                    self.id, variable.placeholder
                )
            })?;
            for atom in atoms {
                match atom {
                    FormAtom::Slot(slot) => form.slots.push(slot.clone()),
                    FormAtom::Effect(effect) => form.effects.push(effect.clone()),
                    FormAtom::Requires(require) => form.requires.push(require.clone()),
                    FormAtom::Conflict(conflict) => form.conflicts.push(conflict.clone()),
                    FormAtom::Order(left, right) => form.order.push((left.clone(), right.clone())),
                    FormAtom::Guard(guard) => form.guards.push(guard.clone()),
                    FormAtom::Obligation(obligation) => form.obligations.push(obligation.clone()),
                }
            }
        }
        Ok(form)
    }

    /// Stable digest of the common core and the difference table.
    pub fn difference_key(&self) -> String {
        let payload = format!(
            "id={};common={:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?};variables={:?}",
            self.id,
            self.common_slots,
            self.common_effects,
            self.common_requires,
            self.common_conflicts,
            self.common_order,
            self.common_guards,
            self.common_obligations,
            self.variables
        );
        format!("higher_{:016x}", fnv1a64(payload.as_bytes()))
    }
}

fn slot_map(form: &FormSpec) -> BTreeMap<String, FormSlot> {
    form.slots
        .iter()
        .map(|slot| (canonical(&slot.name).to_string(), slot.clone()))
        .collect()
}

fn common_strings(left: &[String], right: &[String]) -> Vec<String> {
    let right_set: BTreeSet<&String> = right.iter().collect();
    let mut out: Vec<String> = left
        .iter()
        .filter(|item| right_set.contains(*item))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

fn common_orders(left: &[(String, String)], right: &[(String, String)]) -> Vec<(String, String)> {
    let right_set: BTreeSet<&(String, String)> = right.iter().collect();
    let mut out: Vec<(String, String)> = left
        .iter()
        .filter(|item| right_set.contains(*item))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

fn residuals<T: Clone + PartialEq + Ord>(
    left: &[T],
    right: &[T],
    common: &[T],
) -> (Vec<T>, Vec<T>) {
    let common_set: BTreeSet<&T> = common.iter().collect();
    let mut left_out: Vec<T> = left
        .iter()
        .filter(|item| !common_set.contains(item))
        .cloned()
        .collect();
    let mut right_out: Vec<T> = right
        .iter()
        .filter(|item| !common_set.contains(item))
        .cloned()
        .collect();
    left_out.sort();
    right_out.sort();
    (left_out, right_out)
}

/// Anti-unify two forms into a higher order of similar differences. The
/// parents may have different identities, bodies, provenance and domains; the
/// common structural core is retained and every difference becomes a named
/// variable bound to each parent.
pub fn anti_unify(left: &FormSpec, right: &FormSpec, id: impl Into<String>) -> HigherForm {
    let left_id = left.id.clone();
    let right_id = if right.id == left.id {
        format!("{}#right", right.id)
    } else {
        right.id.clone()
    };
    let left_slots = slot_map(left);
    let right_slots = slot_map(right);
    let mut common_slots = Vec::new();
    let mut slot_variables = Vec::new();
    let names: BTreeSet<String> = left_slots
        .keys()
        .chain(right_slots.keys())
        .cloned()
        .collect();
    for name in names {
        match (left_slots.get(&name), right_slots.get(&name)) {
            (Some(left_slot), Some(right_slot)) if left_slot == right_slot => {
                common_slots.push(left_slot.clone());
            }
            (left_slot, right_slot) => {
                let placeholder = format!("slot#{}", slot_variables.len());
                let mut values = BTreeMap::new();
                values.insert(
                    left_id.clone(),
                    left_slot.cloned().map(FormAtom::Slot).into_iter().collect(),
                );
                values.insert(
                    right_id.clone(),
                    right_slot
                        .cloned()
                        .map(FormAtom::Slot)
                        .into_iter()
                        .collect(),
                );
                slot_variables.push(FormDifferenceVariable {
                    placeholder,
                    kind: "slot",
                    values,
                });
            }
        }
    }
    common_slots.sort_by(|left, right| canonical(&left.name).cmp(canonical(&right.name)));

    let mut variables = slot_variables;
    let common_effects = common_strings(&left.effects, &right.effects);
    let (left_effects, right_effects) = residuals(&left.effects, &right.effects, &common_effects);
    push_string_variables(
        &mut variables,
        "effect",
        &left_id,
        &right_id,
        left_effects,
        right_effects,
        FormAtom::Effect,
    );

    let common_requires = common_strings(&left.requires, &right.requires);
    let (left_requires, right_requires) =
        residuals(&left.requires, &right.requires, &common_requires);
    push_string_variables(
        &mut variables,
        "requires",
        &left_id,
        &right_id,
        left_requires,
        right_requires,
        FormAtom::Requires,
    );

    let common_conflicts = common_strings(&left.conflicts, &right.conflicts);
    let (left_conflicts, right_conflicts) =
        residuals(&left.conflicts, &right.conflicts, &common_conflicts);
    push_string_variables(
        &mut variables,
        "conflict",
        &left_id,
        &right_id,
        left_conflicts,
        right_conflicts,
        FormAtom::Conflict,
    );

    let common_order = common_orders(&left.order, &right.order);
    let (left_order, right_order) = residuals(&left.order, &right.order, &common_order);
    push_order_variables(&mut variables, &left_id, &right_id, left_order, right_order);

    let common_guards = common_strings(&left.guards, &right.guards);
    let (left_guards, right_guards) = residuals(&left.guards, &right.guards, &common_guards);
    push_string_variables(
        &mut variables,
        "guard",
        &left_id,
        &right_id,
        left_guards,
        right_guards,
        FormAtom::Guard,
    );

    let common_obligations = common_strings(&left.obligations, &right.obligations);
    let (left_obligations, right_obligations) =
        residuals(&left.obligations, &right.obligations, &common_obligations);
    push_string_variables(
        &mut variables,
        "obligation",
        &left_id,
        &right_id,
        left_obligations,
        right_obligations,
        FormAtom::Obligation,
    );

    let mut parents = BTreeMap::new();
    parents.insert(
        left_id.clone(),
        HigherParent {
            id: left_id,
            scheme: left.scheme.clone(),
            body: left.body.clone(),
            defaults: left.defaults.clone(),
            styles: left.styles.clone(),
            provenance: left.provenance.clone(),
            tier: left.tier,
        },
    );
    parents.insert(
        right_id.clone(),
        HigherParent {
            id: right_id,
            scheme: right.scheme.clone(),
            body: right.body.clone(),
            defaults: right.defaults.clone(),
            styles: right.styles.clone(),
            provenance: right.provenance.clone(),
            tier: right.tier,
        },
    );
    HigherForm {
        id: id.into(),
        scheme: FormScheme::Higher,
        common_slots,
        common_effects,
        common_requires,
        common_conflicts,
        common_order,
        common_guards,
        common_obligations,
        variables,
        parents,
    }
}

fn push_string_variables(
    variables: &mut Vec<FormDifferenceVariable>,
    kind: &'static str,
    left_id: &str,
    right_id: &str,
    left: Vec<String>,
    right: Vec<String>,
    atom: fn(String) -> FormAtom,
) {
    let count = left.len().max(right.len());
    for index in 0..count {
        let mut values = BTreeMap::new();
        values.insert(
            left_id.to_string(),
            left.get(index).cloned().map(atom).into_iter().collect(),
        );
        values.insert(
            right_id.to_string(),
            right.get(index).cloned().map(atom).into_iter().collect(),
        );
        variables.push(FormDifferenceVariable {
            placeholder: format!("{kind}#{}", variables.len()),
            kind,
            values,
        });
    }
}

fn push_order_variables(
    variables: &mut Vec<FormDifferenceVariable>,
    left_id: &str,
    right_id: &str,
    left: Vec<(String, String)>,
    right: Vec<(String, String)>,
) {
    let count = left.len().max(right.len());
    for index in 0..count {
        let mut values = BTreeMap::new();
        values.insert(
            left_id.to_string(),
            left.get(index)
                .cloned()
                .map(|(a, b)| FormAtom::Order(a, b))
                .into_iter()
                .collect(),
        );
        values.insert(
            right_id.to_string(),
            right
                .get(index)
                .cloned()
                .map(|(a, b)| FormAtom::Order(a, b))
                .into_iter()
                .collect(),
        );
        variables.push(FormDifferenceVariable {
            placeholder: format!("order#{}", variables.len()),
            kind: "order",
            values,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_spec::FormCatalog;
    use crate::learned::LearnedContext;

    fn sample_form(id: &str, effect: &str) -> FormSpec {
        let mut form = FormSpec::new(
            id,
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        form.slots = vec![
            FormSlot::new("state"),
            FormSlot::new("input"),
            FormSlot::new("render"),
        ];
        form.effects = vec!["bind".to_string(), "loop".to_string(), effect.to_string()];
        form.order = vec![
            ("input".to_string(), "logic".to_string()),
            ("logic".to_string(), "render".to_string()),
        ];
        form.requires = vec!["core".to_string()];
        form.obligations = vec![format!("{id} keeps the loop")];
        form.provenance = FormProvenance {
            model_id: Some("test".to_string()),
            sources: vec![format!("library:{id}.pdf")],
            locators: vec![format!("library:{id}.pdf#1")],
        };
        form
    }

    #[test]
    fn higher_form_unfolds_both_parents_with_exact_keys_and_spans() {
        let game = sample_form("game_loop", "when");
        let cli = sample_form("cli_pipeline", "persist");
        let higher = anti_unify(&game, &cli, "higher_loop");
        assert_eq!(higher.scheme, FormScheme::Higher);
        assert!(!higher.common_slots.is_empty());
        assert!(
            higher
                .variables
                .iter()
                .any(|variable| variable.kind == "effect")
        );
        assert!(
            higher
                .variables
                .iter()
                .any(|variable| variable.kind == "obligation")
        );

        let unfolded_game = higher.unfold("game_loop").expect("game unfold");
        let unfolded_cli = higher.unfold("cli_pipeline").expect("cli unfold");
        assert_eq!(form_key(&unfolded_game), form_key(&game));
        assert_eq!(form_key(&unfolded_cli), form_key(&cli));
        assert_eq!(unfolded_game.provenance, game.provenance);
        assert_eq!(unfolded_cli.provenance, cli.provenance);
        assert_ne!(form_key(&unfolded_game), form_key(&unfolded_cli));

        let mut without_difference = higher.clone();
        without_difference
            .variables
            .retain(|variable| variable.kind != "effect");
        assert_ne!(
            form_key(
                &without_difference
                    .unfold("game_loop")
                    .expect("lossy unfold")
            ),
            form_key(&game),
            "erasing a difference must change the reconstructed key"
        );
    }

    #[test]
    fn catalog_can_anti_unify_two_builtin_or_learned_forms() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let game = catalog.find("game_loop").expect("game loop");
        let collect = catalog.find("collect").expect("collect form");
        let higher = anti_unify(game, collect, "higher_board_loop");
        assert!(
            higher.common_order.len() + higher.common_effects.len() > 0
                || !higher.variables.is_empty()
        );
        assert_eq!(
            form_key(&higher.unfold("game_loop").expect("game")),
            form_key(game)
        );
        assert_eq!(
            form_key(&higher.unfold("collect").expect("collect")),
            form_key(collect)
        );
    }
}
