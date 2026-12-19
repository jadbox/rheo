//! Higher forms from similar differences (Bohm & Hiley, order of orders):
//! two or more forms in different domains are anti-unified into one common
//! form plus explicit difference variables; unfolding with a parent binding
//! reconstructs the parent exactly.
//!
//! The n-ary join is the `FormSpec` adapter of [`crate::order`]: the fold,
//! verification and highest-form selection are the one order law.

use crate::canonical::fnv1a64;
use crate::form_spec::{
    FormBody, FormProvenance, FormScheme, FormScope, FormSlot, FormSpec, FormTier, canonical,
};
use crate::order::DistinctionGrid;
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
    pub scope: FormScope,
    pub provenance: FormProvenance,
    pub tier: FormTier,
}

/// A higher form: the common structural core plus explicit difference
/// variables. It is a form of forms, not a copy of any parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HigherForm {
    pub id: String,
    pub scheme: FormScheme,
    /// A derived connector is `Inferred`, or `Hypothetical` if any parent is
    /// hypothetical; it is never `Observed`.
    pub tier: FormTier,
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
        form.scope = parent.scope.clone();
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

    /// True when the common core is empty: the connector erased every
    /// distinction and is not a law.
    pub fn is_vacuous(&self) -> bool {
        self.common_slots.is_empty()
            && self.common_effects.is_empty()
            && self.common_requires.is_empty()
            && self.common_conflicts.is_empty()
            && self.common_order.is_empty()
            && self.common_guards.is_empty()
            && self.common_obligations.is_empty()
    }

    /// The explicit differences that keep this connector from erasing its
    /// parents.
    pub fn differences(&self) -> usize {
        self.variables.len()
    }

    /// The common core lowered to the one distinction grid.
    pub fn grid(&self) -> DistinctionGrid {
        let mut grid = DistinctionGrid::new();
        push_form_fields(
            &mut grid,
            &FormFields {
                slots: &self.common_slots,
                effects: &self.common_effects,
                requires: &self.common_requires,
                conflicts: &self.common_conflicts,
                order: &self.common_order,
                guards: &self.common_guards,
                obligations: &self.common_obligations,
            },
        );
        grid
    }

    /// Stable digest of the common core and the difference table.
    pub fn difference_key(&self) -> String {
        let payload = format!(
            "id={};tier={:?};common={:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?};variables={:?}",
            self.id,
            self.tier,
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

fn common_strings(forms: &[&[String]]) -> Vec<String> {
    let Some((first, rest)) = forms.split_first() else {
        return Vec::new();
    };
    let mut common: BTreeSet<String> = first.iter().cloned().collect();
    for list in rest {
        let set: BTreeSet<String> = list.iter().cloned().collect();
        common = common.intersection(&set).cloned().collect();
    }
    common.into_iter().collect()
}

fn common_orders(forms: &[&[(String, String)]]) -> Vec<(String, String)> {
    let Some((first, rest)) = forms.split_first() else {
        return Vec::new();
    };
    let mut common: BTreeSet<(String, String)> = first.iter().cloned().collect();
    for list in rest {
        let set: BTreeSet<(String, String)> = list.iter().cloned().collect();
        common = common.intersection(&set).cloned().collect();
    }
    common.into_iter().collect()
}

fn residuals(items: &[String], common: &[String]) -> Vec<String> {
    let common: BTreeSet<&String> = common.iter().collect();
    items
        .iter()
        .filter(|item| !common.contains(item))
        .cloned()
        .collect()
}

fn residual_orders(
    items: &[(String, String)],
    common: &[(String, String)],
) -> Vec<(String, String)> {
    let common: BTreeSet<&(String, String)> = common.iter().collect();
    items
        .iter()
        .filter(|item| !common.contains(item))
        .cloned()
        .collect()
}

fn push_string_variables(
    variables: &mut Vec<FormDifferenceVariable>,
    kind: &'static str,
    parents: &[(String, Vec<String>)],
    atom: fn(String) -> FormAtom,
) {
    let count = parents
        .iter()
        .map(|(_, items)| items.len())
        .max()
        .unwrap_or(0);
    for index in 0..count {
        let mut values = BTreeMap::new();
        for (id, items) in parents {
            values.insert(
                id.clone(),
                items.get(index).cloned().map(atom).into_iter().collect(),
            );
        }
        variables.push(FormDifferenceVariable {
            placeholder: format!("{kind}#{}", variables.len()),
            kind,
            values,
        });
    }
}

fn push_order_variables(
    variables: &mut Vec<FormDifferenceVariable>,
    parents: &[(String, Vec<(String, String)>)],
) {
    let count = parents
        .iter()
        .map(|(_, items)| items.len())
        .max()
        .unwrap_or(0);
    for index in 0..count {
        let mut values = BTreeMap::new();
        for (id, items) in parents {
            values.insert(
                id.clone(),
                items
                    .get(index)
                    .cloned()
                    .map(|(left, right)| FormAtom::Order(left, right))
                    .into_iter()
                    .collect(),
            );
        }
        variables.push(FormDifferenceVariable {
            placeholder: format!("order#{}", variables.len()),
            kind: "order",
            values,
        });
    }
}

/// Bind each input to a unique parent id, preserving input order. A repeated
/// id is suffixed `#2`, `#3`, and so on.
fn parent_ids<'a>(forms: &[&'a FormSpec]) -> Vec<(String, &'a FormSpec)> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for form in forms {
        let count = seen.entry(form.id.clone()).or_insert(0);
        *count += 1;
        let id = if *count == 1 {
            form.id.clone()
        } else {
            format!("{}#{}", form.id, count)
        };
        out.push((id, *form));
    }
    out
}

/// Anti-unify any number of forms into one higher order of similar
/// differences. Every parent keeps its own identity, body, provenance, scope
/// and tier; the common structural core is the intersection, and every
/// difference becomes a named variable bound per parent. `None` only when
/// the set is empty.
pub fn anti_unify_all(forms: &[&FormSpec], id: impl Into<String>) -> Option<HigherForm> {
    let parents = parent_ids(forms);
    if parents.is_empty() {
        return None;
    }

    let slot_maps: Vec<BTreeMap<String, FormSlot>> =
        parents.iter().map(|(_, form)| slot_map(form)).collect();
    let names: BTreeSet<String> = slot_maps
        .iter()
        .flat_map(|map| map.keys().cloned())
        .collect();
    let mut common_slots = Vec::new();
    let mut variables = Vec::new();
    for name in names {
        let slots: Vec<Option<&FormSlot>> = slot_maps.iter().map(|map| map.get(&name)).collect();
        let all_same = slots[0].is_some() && slots.iter().all(|slot| *slot == slots[0]);
        if all_same {
            common_slots.push(slots[0].expect("checked present").clone());
        } else {
            let mut values = BTreeMap::new();
            for ((parent_id, _), slot) in parents.iter().zip(&slots) {
                values.insert(
                    parent_id.clone(),
                    slot.cloned().map(FormAtom::Slot).into_iter().collect(),
                );
            }
            variables.push(FormDifferenceVariable {
                placeholder: format!("slot#{}", variables.len()),
                kind: "slot",
                values,
            });
        }
    }
    common_slots.sort_by(|left, right| canonical(&left.name).cmp(canonical(&right.name)));

    let effect_lists: Vec<&[String]> = parents
        .iter()
        .map(|(_, form)| form.effects.as_slice())
        .collect();
    let common_effects = common_strings(&effect_lists);
    let effect_residuals: Vec<(String, Vec<String>)> = parents
        .iter()
        .map(|(parent_id, form)| (parent_id.clone(), residuals(&form.effects, &common_effects)))
        .collect();
    push_string_variables(
        &mut variables,
        "effect",
        &effect_residuals,
        FormAtom::Effect,
    );

    let requires_lists: Vec<&[String]> = parents
        .iter()
        .map(|(_, form)| form.requires.as_slice())
        .collect();
    let common_requires = common_strings(&requires_lists);
    let requires_residuals: Vec<(String, Vec<String>)> = parents
        .iter()
        .map(|(parent_id, form)| {
            (
                parent_id.clone(),
                residuals(&form.requires, &common_requires),
            )
        })
        .collect();
    push_string_variables(
        &mut variables,
        "requires",
        &requires_residuals,
        FormAtom::Requires,
    );

    let conflict_lists: Vec<&[String]> = parents
        .iter()
        .map(|(_, form)| form.conflicts.as_slice())
        .collect();
    let common_conflicts = common_strings(&conflict_lists);
    let conflict_residuals: Vec<(String, Vec<String>)> = parents
        .iter()
        .map(|(parent_id, form)| {
            (
                parent_id.clone(),
                residuals(&form.conflicts, &common_conflicts),
            )
        })
        .collect();
    push_string_variables(
        &mut variables,
        "conflict",
        &conflict_residuals,
        FormAtom::Conflict,
    );

    let order_lists: Vec<&[(String, String)]> = parents
        .iter()
        .map(|(_, form)| form.order.as_slice())
        .collect();
    let common_order = common_orders(&order_lists);
    let order_residuals: Vec<(String, Vec<(String, String)>)> = parents
        .iter()
        .map(|(parent_id, form)| {
            (
                parent_id.clone(),
                residual_orders(&form.order, &common_order),
            )
        })
        .collect();
    push_order_variables(&mut variables, &order_residuals);

    let guard_lists: Vec<&[String]> = parents
        .iter()
        .map(|(_, form)| form.guards.as_slice())
        .collect();
    let common_guards = common_strings(&guard_lists);
    let guard_residuals: Vec<(String, Vec<String>)> = parents
        .iter()
        .map(|(parent_id, form)| (parent_id.clone(), residuals(&form.guards, &common_guards)))
        .collect();
    push_string_variables(&mut variables, "guard", &guard_residuals, FormAtom::Guard);

    let obligation_lists: Vec<&[String]> = parents
        .iter()
        .map(|(_, form)| form.obligations.as_slice())
        .collect();
    let common_obligations = common_strings(&obligation_lists);
    let obligation_residuals: Vec<(String, Vec<String>)> = parents
        .iter()
        .map(|(parent_id, form)| {
            (
                parent_id.clone(),
                residuals(&form.obligations, &common_obligations),
            )
        })
        .collect();
    push_string_variables(
        &mut variables,
        "obligation",
        &obligation_residuals,
        FormAtom::Obligation,
    );

    let mut parent_map = BTreeMap::new();
    for (parent_id, form) in &parents {
        parent_map.insert(
            parent_id.clone(),
            HigherParent {
                id: parent_id.clone(),
                scheme: form.scheme.clone(),
                body: form.body.clone(),
                defaults: form.defaults.clone(),
                styles: form.styles.clone(),
                scope: form.scope.clone(),
                provenance: form.provenance.clone(),
                tier: form.tier,
            },
        );
    }

    Some(HigherForm {
        id: id.into(),
        scheme: FormScheme::Higher,
        tier: derived_tier(forms),
        common_slots,
        common_effects,
        common_requires,
        common_conflicts,
        common_order,
        common_guards,
        common_obligations,
        variables,
        parents: parent_map,
    })
}

/// Anti-unify two forms into a higher order of similar differences. The
/// parents may have different identities, bodies, provenance and domains; the
/// common structural core is retained and every difference becomes a named
/// variable bound to each parent.
pub fn anti_unify(left: &FormSpec, right: &FormSpec, id: impl Into<String>) -> HigherForm {
    anti_unify_all(&[left, right], id).expect("two forms always have a higher form")
}

/// A derived connector never upgrades: every hypothetical parent makes it
/// hypothetical; otherwise it is inferred.
fn derived_tier(forms: &[&FormSpec]) -> FormTier {
    if forms.iter().any(|form| form.tier == FormTier::Hypothetical) {
        FormTier::Hypothetical
    } else {
        FormTier::Inferred
    }
}

/// The distinctions of a form that can be a shared point of contact. Two
/// forms share an atom exactly when the anti-unification's common core is
/// non-empty.
pub fn distinction_atoms(form: &FormSpec) -> BTreeSet<String> {
    form_grid(form).atoms()
}

struct FormFields<'a> {
    slots: &'a [FormSlot],
    effects: &'a [String],
    requires: &'a [String],
    conflicts: &'a [String],
    order: &'a [(String, String)],
    guards: &'a [String],
    obligations: &'a [String],
}

fn push_form_fields(grid: &mut DistinctionGrid, fields: &FormFields<'_>) {
    let slots = fields.slots;
    let effects = fields.effects;
    let requires = fields.requires;
    let conflicts = fields.conflicts;
    let order = fields.order;
    let guards = fields.guards;
    let obligations = fields.obligations;
    grid.insert(&[], "form", false);
    grid.insert(&["field"], "group", false);
    grid.insert(&["field", "slot"], "group", false);
    for slot in slots {
        grid.insert_owned(
            vec![
                "field".to_string(),
                "slot".to_string(),
                canonical(&slot.name).to_string(),
            ],
            format!(
                "{}:{}:{}:{}",
                slot.kind.label(),
                slot.required,
                slot.cardinality.label(),
                slot.grounding.label()
            ),
            true,
        );
    }
    for (field, items) in [
        ("effect", effects),
        ("requires", requires),
        ("conflict", conflicts),
        ("guard", guards),
        ("obligation", obligations),
    ] {
        grid.insert(&["field", field], "group", false);
        for item in items {
            grid.insert_owned(
                vec!["field".to_string(), field.to_string(), item.clone()],
                "present",
                true,
            );
        }
    }
    grid.insert(&["field", "order"], "group", false);
    for (left, right) in order {
        grid.insert_owned(
            vec![
                "field".to_string(),
                "order".to_string(),
                format!("{left}->{right}"),
            ],
            "present",
            true,
        );
    }
}

/// The full form lowered to the one distinction grid.
pub fn form_grid(form: &FormSpec) -> DistinctionGrid {
    let mut grid = DistinctionGrid::new();
    push_form_fields(
        &mut grid,
        &FormFields {
            slots: &form.slots,
            effects: &form.effects,
            requires: &form.requires,
            conflicts: &form.conflicts,
            order: &form.order,
            guards: &form.guards,
            obligations: &form.obligations,
        },
    );
    grid
}

fn connecting_id(members: &[FormSpec]) -> String {
    let mut keys: Vec<String> = members.iter().map(|form| form_key(form).0).collect();
    keys.sort();
    format!("higher_{:016x}", fnv1a64(keys.join("|").as_bytes()))
}

impl crate::order::Distinction for FormSpec {
    type Form = HigherForm;
    type Key = String;

    fn key(&self) -> String {
        form_key(self).0
    }

    fn grid(&self) -> DistinctionGrid {
        form_grid(self)
    }

    fn form_grid(form: &HigherForm) -> DistinctionGrid {
        form.grid()
    }

    fn enfold(members: &[FormSpec]) -> Option<HigherForm> {
        if members.len() < 2 {
            return None;
        }
        let refs: Vec<&FormSpec> = members.iter().collect();
        let higher = anti_unify_all(&refs, connecting_id(members))?;
        (!higher.is_vacuous()).then_some(higher)
    }

    fn unfold(higher: &HigherForm, member: &FormSpec) -> Option<FormSpec> {
        let want = form_key(member);
        if let Ok(candidate) = higher.unfold(&member.id)
            && form_key(&candidate) == want
        {
            return Some(candidate);
        }
        higher.parents.keys().find_map(|id| {
            let candidate = higher.unfold(id).ok()?;
            (form_key(&candidate) == want).then_some(candidate)
        })
    }

    fn is_vacuous(higher: &HigherForm) -> bool {
        higher.is_vacuous()
    }

    fn differences(higher: &HigherForm) -> usize {
        higher.differences()
    }
}

/// The highest connecting form for a set of forms: one verified connector, a
/// frontier of incomparable maxima, or a named refusal.
pub fn highest_connecting_form(forms: &[FormSpec]) -> crate::order::Highest<FormSpec> {
    crate::order::highest(forms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_spec::FormCatalog;
    use crate::learned::LearnedContext;
    use crate::order::Highest;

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
        form.scope = FormScope {
            excludes: vec![format!("{id}_outside")],
            falsifier: format!("{id} counterexample"),
        };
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
        assert_eq!(unfolded_game.scope, game.scope);
        assert_eq!(unfolded_cli.scope, cli.scope);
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

    #[test]
    fn anti_unify_all_joins_three_forms_in_one_order() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let game = catalog.find("game_loop").expect("game_loop");
        let maze = catalog.find("maze").expect("maze");
        let collect = catalog.find("collect").expect("collect");
        let higher = anti_unify_all(&[game, maze, collect], "higher_game").expect("three forms");
        assert_eq!(higher.parents.len(), 3);
        for parent in [game, maze, collect] {
            let unfolded = higher.unfold(&parent.id).expect("parent unfolds");
            assert_eq!(form_key(&unfolded), form_key(parent));
        }
    }

    #[test]
    fn highest_connector_finds_one_form_across_builtin_forms() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let forms = vec![
            catalog.find("maze").unwrap().clone(),
            catalog.find("collect").unwrap().clone(),
        ];
        match highest_connecting_form(&forms) {
            Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert!(found.uncovered.is_empty());
                assert!(!HigherForm::is_vacuous(&found.form));
                for form in &forms {
                    let unfolded =
                        <FormSpec as crate::order::Distinction>::unfold(&found.form, form)
                            .expect("unfolds");
                    assert_eq!(form_key(&unfolded), form_key(form));
                }
            }
            other => panic!("expected the shared game-loop core, got {other:?}"),
        }
    }

    #[test]
    fn an_unrelated_form_is_named_uncovered_not_dropped() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let game = catalog.find("game_loop").unwrap().clone();
        let maze = catalog.find("maze").unwrap().clone();
        let collect = catalog.find("collect").unwrap().clone();
        match highest_connecting_form(&[game.clone(), maze, collect]) {
            Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert_eq!(found.uncovered, vec![form_key(&game).0]);
            }
            other => panic!("expected the shared core with a gap, got {other:?}"),
        }
    }

    #[test]
    fn the_global_order_lattice_covers_forms_and_connectors() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let forms = vec![
            catalog.find("maze").unwrap().clone(),
            catalog.find("collect").unwrap().clone(),
        ];
        let lattice = crate::order::build_lattice(&forms);
        assert!(lattice.refusals.is_empty());
        assert_eq!(lattice.nodes.len(), 3, "two leaves and one connector");
        assert_eq!(lattice.height(), 1);
        assert_eq!(lattice.maximal_nodes().len(), 1);
        assert_eq!(lattice.edges.len(), 2);
        let grid = <FormSpec as crate::order::Distinction>::grid(&forms[0]);
        assert!(grid.is_rooted() && grid.is_prefix_closed());
        assert_eq!(
            lattice.digest(),
            crate::order::build_lattice(&forms).digest()
        );
    }

    #[test]
    fn a_derived_connector_is_inferred_or_hypothetical_never_observed() {
        let left = sample_form("left", "one");
        let right = sample_form("right", "two");
        let observed = anti_unify(&left, &right, "higher_observed");
        assert_eq!(observed.tier, FormTier::Inferred);

        let mut hypothetical = right.clone();
        hypothetical.tier = FormTier::Hypothetical;
        let higher = anti_unify(&left, &hypothetical, "higher_hypothetical");
        assert_eq!(higher.tier, FormTier::Hypothetical);

        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let maze = catalog.find("maze").unwrap();
        let collect = catalog.find("collect").unwrap();
        let builtin = anti_unify(maze, collect, "higher_builtin");
        assert_eq!(builtin.tier, FormTier::Inferred);
        assert_ne!(builtin.tier, FormTier::Observed);
    }

    #[test]
    fn highest_connector_refuses_disjoint_forms_without_guessing() {
        let left = sample_form("left", "effect_left");
        let mut right = sample_form("right", "effect_right");
        right.slots = vec![FormSlot::new("unrelated")];
        right.effects = vec!["effect_only_right".to_string()];
        right.order.clear();
        right.requires.clear();
        right.obligations = vec!["right keeps its own loop".to_string()];
        match highest_connecting_form(&[left, right]) {
            Highest::Refused(refusal) => {
                assert!(matches!(
                    refusal,
                    crate::order::Refusal::NoCommonForm { .. }
                ));
            }
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }
}
