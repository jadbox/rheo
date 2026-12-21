//! Higher forms from similar differences (Bohm & Hiley, order of orders):
//! two or more forms in different domains are anti-unified into one common
//! form plus explicit difference variables; unfolding with a parent binding
//! reconstructs the parent exactly.
//!
//! The n-ary join is the `FormSpec` adapter of [`crate::order`]: the fold,
//! verification and highest-form selection are the one order law.

use crate::canonical::fnv1a64;
use crate::form_spec::{
    FormBody, FormCatalog, FormMember, FormProvenance, FormScheme, FormScope, FormSlot, FormSpec,
    FormTier, canonical,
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

/// One body difference binding for a parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodyAtom {
    Whole(FormBody),
    Member(FormMember),
    Requirement(String, String),
    Text(String),
    Parent(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormBodyVariable {
    pub placeholder: String,
    pub kind: &'static str,
    pub slot: usize,
    /// Parent id -> the atom this parent supplies (empty when a sequence is
    /// shorter than the skeleton position).
    pub values: BTreeMap<String, Vec<BodyAtom>>,
}

/// One position of a generalized sequence or scalar field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkeletonItem<T> {
    Common(T),
    Difference(usize),
}

/// A generative body skeleton: common parts plus explicit difference slots.
/// Unfolding binds each difference slot to reconstruct the parent body, not
/// copy it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodySkeleton {
    Composite {
        members: Vec<SkeletonItem<FormMember>>,
    },
    Atom {
        effect: SkeletonItem<String>,
        backend: SkeletonItem<String>,
        params: Vec<SkeletonItem<String>>,
        fields: Vec<SkeletonItem<String>>,
    },
    Core {
        parent: SkeletonItem<Option<String>>,
        requirements: Vec<SkeletonItem<(String, String)>>,
        observation: Vec<SkeletonItem<String>>,
    },
    Spatial,
    Kinetic,
    Learned {
        constraints: Vec<SkeletonItem<String>>,
        phases: Vec<SkeletonItem<String>>,
        tokens: Vec<SkeletonItem<String>>,
        expression: SkeletonItem<String>,
    },
    /// Different body variants: the whole body is one explicit difference.
    Whole(SkeletonItem<FormBody>),
}

/// A parent scope exclusion that names another parent: the join is formally
/// possible but the intersected scope is contradictory.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeConflict {
    pub parent: String,
    pub excludes: String,
    pub conflicts_with: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HigherParent {
    pub id: String,
    pub scheme: FormScheme,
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
    pub body: BodySkeleton,
    pub body_variables: Vec<FormBodyVariable>,
    /// Intersection of the parent scopes: union of exclusions and a combined
    /// falsifier.
    pub scope: FormScope,
    /// Parent exclusions that contradict another parent's identity.
    pub scope_conflicts: Vec<ScopeConflict>,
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
            self.reconstruct_body(parent_id)?,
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

    fn reconstruct_body(&self, parent_id: &str) -> Result<FormBody, String> {
        let text = |atom: &BodyAtom| match atom {
            BodyAtom::Text(value) => Some(value.clone()),
            _ => None,
        };
        match &self.body {
            BodySkeleton::Composite { members } => Ok(FormBody::Composite {
                members: self.sequence_items(members, parent_id, |atom| match atom {
                    BodyAtom::Member(member) => Some(member.clone()),
                    _ => None,
                })?,
            }),
            BodySkeleton::Atom {
                effect,
                backend,
                params,
                fields,
            } => Ok(FormBody::Atom {
                effect: self.scalar_item(effect, parent_id, text)?,
                backend: self.scalar_item(backend, parent_id, text)?,
                params: self.sequence_items(params, parent_id, text)?,
                fields: self.sequence_items(fields, parent_id, text)?,
            }),
            BodySkeleton::Core {
                parent,
                requirements,
                observation,
            } => Ok(FormBody::Core {
                parent: self.scalar_item(parent, parent_id, |atom| match atom {
                    BodyAtom::Parent(parent) => Some(parent.clone()),
                    _ => None,
                })?,
                requirements: self.sequence_items(requirements, parent_id, |atom| match atom {
                    BodyAtom::Requirement(slot, obligation) => {
                        Some((slot.clone(), obligation.clone()))
                    }
                    _ => None,
                })?,
                observation: self.sequence_items(observation, parent_id, text)?,
            }),
            BodySkeleton::Spatial => Ok(FormBody::Spatial),
            BodySkeleton::Kinetic => Ok(FormBody::Kinetic),
            BodySkeleton::Learned {
                constraints,
                phases,
                tokens,
                expression,
            } => Ok(FormBody::Learned {
                constraints: self.sequence_items(constraints, parent_id, text)?,
                phases: self.sequence_items(phases, parent_id, text)?,
                tokens: self.sequence_items(tokens, parent_id, text)?,
                expression: self.scalar_item(expression, parent_id, text)?,
            }),
            BodySkeleton::Whole(item) => self.scalar_item(item, parent_id, |atom| match atom {
                BodyAtom::Whole(body) => Some(body.clone()),
                _ => None,
            }),
        }
    }

    fn scalar_item<T: Clone>(
        &self,
        item: &SkeletonItem<T>,
        parent_id: &str,
        atom: impl Fn(&BodyAtom) -> Option<T>,
    ) -> Result<T, String> {
        match item {
            SkeletonItem::Common(value) => Ok(value.clone()),
            SkeletonItem::Difference(index) => {
                let value = self
                    .body_variables
                    .get(*index)
                    .and_then(|variable| variable.values.get(parent_id))
                    .and_then(|values| values.first())
                    .ok_or_else(|| {
                        format!(
                            "higher form `{}`: body variable #{index} has no value for parent `{parent_id}`",
                            self.id
                        )
                    })?;
                atom(value).ok_or_else(|| {
                    format!(
                        "higher form `{}`: body variable #{index} has the wrong atom kind for parent `{parent_id}`",
                        self.id
                    )
                })
            }
        }
    }

    fn sequence_items<T: Clone>(
        &self,
        items: &[SkeletonItem<T>],
        parent_id: &str,
        atom: impl Fn(&BodyAtom) -> Option<T>,
    ) -> Result<Vec<T>, String> {
        let mut out = Vec::new();
        for item in items {
            match item {
                SkeletonItem::Common(value) => out.push(value.clone()),
                SkeletonItem::Difference(index) => {
                    let Some(value) = self
                        .body_variables
                        .get(*index)
                        .and_then(|variable| variable.values.get(parent_id))
                        .and_then(|values| values.first())
                    else {
                        continue;
                    };
                    let Some(value) = atom(value) else {
                        return Err(format!(
                            "higher form `{}`: body variable #{index} has the wrong atom kind for parent `{parent_id}`",
                            self.id
                        ));
                    };
                    out.push(value);
                }
            }
        }
        Ok(out)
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
            && !body_skeleton_has_contact(&self.body)
    }

    /// The explicit differences that keep this connector from erasing its
    /// parents.
    pub fn differences(&self) -> usize {
        self.variables.len() + self.body_variables.len()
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
        push_body_skeleton_grid(&mut grid, &self.body);
        grid
    }

    /// Stable digest of the common core and the difference table.
    pub fn difference_key(&self) -> String {
        let payload = format!(
            "id={};tier={:?};common={:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?};body={:?};body_variables={:?};scope={:?};scope_conflicts={:?};variables={:?}",
            self.id,
            self.tier,
            self.common_slots,
            self.common_effects,
            self.common_requires,
            self.common_conflicts,
            self.common_order,
            self.common_guards,
            self.common_obligations,
            self.body,
            self.body_variables,
            self.scope,
            self.scope_conflicts,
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

fn sequence_skeleton<T: Clone + PartialEq + Eq>(
    values: &[Vec<T>],
    bindings: &[(String, &FormSpec)],
    variables: &mut Vec<FormBodyVariable>,
    kind: &'static str,
    atom: fn(T) -> BodyAtom,
) -> Vec<SkeletonItem<T>> {
    let count = values.iter().map(Vec::len).max().unwrap_or(0);
    let mut items = Vec::new();
    for index in 0..count {
        let slice: Vec<Option<&T>> = values.iter().map(|items| items.get(index)).collect();
        let all_same = slice[0].is_some() && slice.iter().all(|item| *item == slice[0]);
        if all_same {
            items.push(SkeletonItem::Common(
                slice[0].expect("checked present").clone(),
            ));
        } else {
            let variable_index = variables.len();
            let mut var_values = BTreeMap::new();
            for ((parent_id, _), item) in bindings.iter().zip(&slice) {
                var_values.insert(
                    parent_id.clone(),
                    item.cloned().map(atom).into_iter().collect(),
                );
            }
            variables.push(FormBodyVariable {
                placeholder: format!("body_{kind}#{variable_index}"),
                kind,
                slot: index,
                values: var_values,
            });
            items.push(SkeletonItem::Difference(variable_index));
        }
    }
    items
}

fn scalar_skeleton<T: Clone + PartialEq + Eq>(
    values: &[T],
    bindings: &[(String, &FormSpec)],
    variables: &mut Vec<FormBodyVariable>,
    kind: &'static str,
    atom: fn(T) -> BodyAtom,
) -> SkeletonItem<T> {
    if values.iter().all(|value| value == &values[0]) {
        return SkeletonItem::Common(values[0].clone());
    }
    let variable_index = variables.len();
    let mut var_values = BTreeMap::new();
    for ((parent_id, _), value) in bindings.iter().zip(values) {
        var_values.insert(parent_id.clone(), vec![atom(value.clone())]);
    }
    variables.push(FormBodyVariable {
        placeholder: format!("body_{kind}#{variable_index}"),
        kind,
        slot: 0,
        values: var_values,
    });
    SkeletonItem::Difference(variable_index)
}

fn body_variant(body: &FormBody) -> &'static str {
    match body {
        FormBody::Composite { .. } => "composite",
        FormBody::Atom { .. } => "atom",
        FormBody::Core { .. } => "core",
        FormBody::Spatial => "spatial",
        FormBody::Kinetic => "kinetic",
        FormBody::Learned { .. } => "learned",
    }
}

pub fn member_label(member: &FormMember) -> String {
    format!(
        "{}:{}:{}:{}",
        member.component,
        member.realization,
        member.obligation,
        member.support.join(",")
    )
}

fn body_skeleton(
    forms: &[&FormSpec],
    bindings: &[(String, &FormSpec)],
    variables: &mut Vec<FormBodyVariable>,
) -> BodySkeleton {
    let same_variant = forms
        .windows(2)
        .all(|pair| body_variant(&pair[0].body) == body_variant(&pair[1].body));
    if !same_variant {
        let bodies: Vec<FormBody> = forms.iter().map(|form| form.body.clone()).collect();
        return BodySkeleton::Whole(scalar_skeleton(
            &bodies,
            bindings,
            variables,
            "body",
            BodyAtom::Whole,
        ));
    }
    match &forms[0].body {
        FormBody::Composite { .. } => {
            let member_lists: Vec<Vec<FormMember>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Composite { members } => members.clone(),
                    _ => Vec::new(),
                })
                .collect();
            BodySkeleton::Composite {
                members: sequence_skeleton(
                    &member_lists,
                    bindings,
                    variables,
                    "member",
                    BodyAtom::Member,
                ),
            }
        }
        FormBody::Atom { .. } => {
            let effects: Vec<String> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Atom { effect, .. } => effect.clone(),
                    _ => String::new(),
                })
                .collect();
            let backends: Vec<String> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Atom { backend, .. } => backend.clone(),
                    _ => String::new(),
                })
                .collect();
            let params: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Atom { params, .. } => params.clone(),
                    _ => Vec::new(),
                })
                .collect();
            let fields: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Atom { fields, .. } => fields.clone(),
                    _ => Vec::new(),
                })
                .collect();
            BodySkeleton::Atom {
                effect: scalar_skeleton(&effects, bindings, variables, "effect", BodyAtom::Text),
                backend: scalar_skeleton(&backends, bindings, variables, "backend", BodyAtom::Text),
                params: sequence_skeleton(&params, bindings, variables, "param", BodyAtom::Text),
                fields: sequence_skeleton(&fields, bindings, variables, "field", BodyAtom::Text),
            }
        }
        FormBody::Core { .. } => {
            let parents: Vec<Option<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Core { parent, .. } => parent.clone(),
                    _ => None,
                })
                .collect();
            let requirements: Vec<Vec<(String, String)>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Core { requirements, .. } => requirements.clone(),
                    _ => Vec::new(),
                })
                .collect();
            let observation: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Core { observation, .. } => observation.clone(),
                    _ => Vec::new(),
                })
                .collect();
            BodySkeleton::Core {
                parent: scalar_skeleton(&parents, bindings, variables, "parent", BodyAtom::Parent),
                requirements: sequence_skeleton(
                    &requirements,
                    bindings,
                    variables,
                    "requirement",
                    |(slot, obligation)| BodyAtom::Requirement(slot, obligation),
                ),
                observation: sequence_skeleton(
                    &observation,
                    bindings,
                    variables,
                    "observation",
                    BodyAtom::Text,
                ),
            }
        }
        FormBody::Spatial => BodySkeleton::Spatial,
        FormBody::Kinetic => BodySkeleton::Kinetic,
        FormBody::Learned { .. } => {
            let constraints: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Learned { constraints, .. } => constraints.clone(),
                    _ => Vec::new(),
                })
                .collect();
            let phases: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Learned { phases, .. } => phases.clone(),
                    _ => Vec::new(),
                })
                .collect();
            let tokens: Vec<Vec<String>> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Learned { tokens, .. } => tokens.clone(),
                    _ => Vec::new(),
                })
                .collect();
            let expressions: Vec<String> = forms
                .iter()
                .map(|form| match &form.body {
                    FormBody::Learned { expression, .. } => expression.clone(),
                    _ => String::new(),
                })
                .collect();
            BodySkeleton::Learned {
                constraints: sequence_skeleton(
                    &constraints,
                    bindings,
                    variables,
                    "constraint",
                    BodyAtom::Text,
                ),
                phases: sequence_skeleton(&phases, bindings, variables, "phase", BodyAtom::Text),
                tokens: sequence_skeleton(&tokens, bindings, variables, "token", BodyAtom::Text),
                expression: scalar_skeleton(
                    &expressions,
                    bindings,
                    variables,
                    "expression",
                    BodyAtom::Text,
                ),
            }
        }
    }
}

fn intersect_scopes(forms: &[&FormSpec]) -> FormScope {
    let mut excludes: Vec<String> = forms
        .iter()
        .flat_map(|form| form.scope.excludes.iter().cloned())
        .collect();
    excludes.sort();
    excludes.dedup();
    let falsifiers: BTreeSet<String> = forms
        .iter()
        .map(|form| form.scope.falsifier.clone())
        .collect();
    let falsifier = if falsifiers.len() == 1 {
        falsifiers.into_iter().next().unwrap_or_default()
    } else {
        format!(
            "any parent falsifier revises the higher form: {}",
            falsifiers.into_iter().collect::<Vec<_>>().join(" | ")
        )
    };
    FormScope {
        excludes,
        falsifier,
    }
}

fn form_conflicts_with(form: &FormSpec, token: &str) -> bool {
    form.id.eq_ignore_ascii_case(token)
        || form
            .slots
            .iter()
            .any(|slot| slot.name.eq_ignore_ascii_case(token))
        || form
            .effects
            .iter()
            .any(|effect| effect.eq_ignore_ascii_case(token))
        || form
            .requires
            .iter()
            .any(|require| require.eq_ignore_ascii_case(token))
}

fn derive_scope_conflicts(forms: &[&FormSpec]) -> Vec<ScopeConflict> {
    let mut conflicts = Vec::new();
    for source in forms {
        for exclude in &source.scope.excludes {
            let token = exclude.trim();
            if token.is_empty() {
                continue;
            }
            for target in forms {
                if target.id == source.id {
                    continue;
                }
                if form_conflicts_with(target, token) {
                    conflicts.push(ScopeConflict {
                        parent: source.id.clone(),
                        excludes: token.to_string(),
                        conflicts_with: target.id.clone(),
                    });
                }
            }
        }
    }
    conflicts.sort();
    conflicts.dedup();
    conflicts
}

/// Anti-unify any number of forms into one higher order of similar
/// differences. Every parent keeps its own identity, provenance, scope and
/// tier; the common structural core and body skeleton are shared, and every
/// difference becomes a named variable bound per parent. `None` only when the
/// set is empty.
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

    let mut body_variables = Vec::new();
    let body = body_skeleton(forms, &parents, &mut body_variables);
    let scope = intersect_scopes(forms);
    let scope_conflicts = derive_scope_conflicts(forms);

    let mut parent_map = BTreeMap::new();
    for (parent_id, form) in &parents {
        parent_map.insert(
            parent_id.clone(),
            HigherParent {
                id: parent_id.clone(),
                scheme: form.scheme.clone(),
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
        body,
        body_variables,
        scope,
        scope_conflicts,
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

fn common_text_has_contact(item: &SkeletonItem<String>) -> bool {
    matches!(item, SkeletonItem::Common(text) if !text.is_empty())
}

fn body_skeleton_has_contact(body: &BodySkeleton) -> bool {
    match body {
        BodySkeleton::Composite { members } => members
            .iter()
            .any(|item| matches!(item, SkeletonItem::Common(_))),
        BodySkeleton::Atom {
            effect,
            backend,
            params,
            fields,
        } => {
            common_text_has_contact(effect)
                || common_text_has_contact(backend)
                || params.iter().any(common_text_has_contact)
                || fields.iter().any(common_text_has_contact)
        }
        BodySkeleton::Core {
            parent,
            requirements,
            observation,
        } => {
            matches!(parent, SkeletonItem::Common(Some(_)))
                || requirements
                    .iter()
                    .any(|item| matches!(item, SkeletonItem::Common((slot, obligation)) if !slot.is_empty() || !obligation.is_empty()))
                || observation.iter().any(common_text_has_contact)
        }
        BodySkeleton::Spatial | BodySkeleton::Kinetic => false,
        BodySkeleton::Learned {
            constraints,
            phases,
            tokens,
            expression,
        } => {
            common_text_has_contact(expression)
                || constraints.iter().any(common_text_has_contact)
                || phases.iter().any(common_text_has_contact)
                || tokens.iter().any(common_text_has_contact)
        }
        BodySkeleton::Whole(item) => matches!(item, SkeletonItem::Common(_)),
    }
}

fn push_body_sequence_grid(
    grid: &mut DistinctionGrid,
    field: &str,
    items: &[SkeletonItem<String>],
) {
    if !items.iter().any(common_text_has_contact) {
        return;
    }
    grid.insert(&["field", "body", field], "group", false);
    for (index, item) in items.iter().enumerate() {
        if let SkeletonItem::Common(text) = item
            && !text.is_empty()
        {
            grid.insert_owned(
                vec![
                    "field".to_string(),
                    "body".to_string(),
                    field.to_string(),
                    index.to_string(),
                ],
                text.clone(),
                true,
            );
        }
    }
}

fn push_form_body_grid(grid: &mut DistinctionGrid, body: &FormBody) {
    grid.insert(&["field", "body"], body_variant(body), false);
    match body {
        FormBody::Composite { members } => {
            if !members.is_empty() {
                grid.insert(&["field", "body", "member"], "group", false);
            }
            for (index, member) in members.iter().enumerate() {
                grid.insert_owned(
                    vec![
                        "field".to_string(),
                        "body".to_string(),
                        "member".to_string(),
                        index.to_string(),
                    ],
                    member_label(member),
                    true,
                );
            }
        }
        FormBody::Atom {
            effect,
            backend,
            params,
            fields,
        } => {
            if !effect.is_empty() {
                grid.insert(&["field", "body", "effect"], effect, true);
            }
            if !backend.is_empty() {
                grid.insert(&["field", "body", "backend"], backend, true);
            }
            if !params.is_empty() {
                grid.insert(&["field", "body", "param"], "group", false);
            }
            for (index, param) in params.iter().enumerate() {
                if !param.is_empty() {
                    grid.insert_owned(
                        vec![
                            "field".to_string(),
                            "body".to_string(),
                            "param".to_string(),
                            index.to_string(),
                        ],
                        param.clone(),
                        true,
                    );
                }
            }
            if !fields.is_empty() {
                grid.insert(&["field", "body", "field"], "group", false);
            }
            for (index, field) in fields.iter().enumerate() {
                if !field.is_empty() {
                    grid.insert_owned(
                        vec![
                            "field".to_string(),
                            "body".to_string(),
                            "field".to_string(),
                            index.to_string(),
                        ],
                        field.clone(),
                        true,
                    );
                }
            }
        }
        FormBody::Core {
            parent,
            requirements,
            observation,
        } => {
            if let Some(parent) = parent {
                grid.insert(&["field", "body", "parent"], parent, true);
            }
            if !requirements.is_empty() {
                grid.insert(&["field", "body", "requirement"], "group", false);
            }
            for (index, (slot, obligation)) in requirements.iter().enumerate() {
                grid.insert_owned(
                    vec![
                        "field".to_string(),
                        "body".to_string(),
                        "requirement".to_string(),
                        index.to_string(),
                    ],
                    format!("{slot}:{obligation}"),
                    true,
                );
            }
            if !observation.is_empty() {
                grid.insert(&["field", "body", "observation"], "group", false);
            }
            for (index, item) in observation.iter().enumerate() {
                if !item.is_empty() {
                    grid.insert_owned(
                        vec![
                            "field".to_string(),
                            "body".to_string(),
                            "observation".to_string(),
                            index.to_string(),
                        ],
                        item.clone(),
                        true,
                    );
                }
            }
        }
        FormBody::Learned {
            constraints,
            phases,
            tokens,
            expression,
        } => {
            if !expression.is_empty() {
                grid.insert(&["field", "body", "expression"], expression, true);
            }
            for (field, items) in [
                ("constraint", constraints),
                ("phase", phases),
                ("token", tokens),
            ] {
                if items.is_empty() {
                    continue;
                }
                grid.insert(&["field", "body", field], "group", false);
                for (index, item) in items.iter().enumerate() {
                    if !item.is_empty() {
                        grid.insert_owned(
                            vec![
                                "field".to_string(),
                                "body".to_string(),
                                field.to_string(),
                                index.to_string(),
                            ],
                            item.clone(),
                            true,
                        );
                    }
                }
            }
        }
        FormBody::Spatial | FormBody::Kinetic => {}
    }
}

fn push_body_skeleton_grid(grid: &mut DistinctionGrid, body: &BodySkeleton) {
    if let BodySkeleton::Whole(SkeletonItem::Common(body)) = body {
        push_form_body_grid(grid, body);
        return;
    }
    let variant = match body {
        BodySkeleton::Composite { .. } => "composite",
        BodySkeleton::Atom { .. } => "atom",
        BodySkeleton::Core { .. } => "core",
        BodySkeleton::Spatial => "spatial",
        BodySkeleton::Kinetic => "kinetic",
        BodySkeleton::Learned { .. } => "learned",
        BodySkeleton::Whole(_) => "mixed",
    };
    grid.insert(&["field", "body"], variant, false);
    match body {
        BodySkeleton::Composite { members } => {
            if !members
                .iter()
                .any(|item| matches!(item, SkeletonItem::Common(_)))
            {
                return;
            }
            grid.insert(&["field", "body", "member"], "group", false);
            for (index, item) in members.iter().enumerate() {
                if let SkeletonItem::Common(member) = item {
                    grid.insert_owned(
                        vec![
                            "field".to_string(),
                            "body".to_string(),
                            "member".to_string(),
                            index.to_string(),
                        ],
                        member_label(member),
                        true,
                    );
                }
            }
        }
        BodySkeleton::Atom {
            effect,
            backend,
            params,
            fields,
        } => {
            if let SkeletonItem::Common(effect) = effect
                && !effect.is_empty()
            {
                grid.insert(&["field", "body", "effect"], effect, true);
            }
            if let SkeletonItem::Common(backend) = backend
                && !backend.is_empty()
            {
                grid.insert(&["field", "body", "backend"], backend, true);
            }
            push_body_sequence_grid(grid, "param", params);
            push_body_sequence_grid(grid, "field", fields);
        }
        BodySkeleton::Core {
            parent,
            requirements,
            observation,
        } => {
            if let SkeletonItem::Common(Some(parent)) = parent {
                grid.insert(&["field", "body", "parent"], parent, true);
            }
            if requirements
                .iter()
                .any(|item| matches!(item, SkeletonItem::Common((slot, obligation)) if !slot.is_empty() || !obligation.is_empty()))
            {
                grid.insert(&["field", "body", "requirement"], "group", false);
                for (index, item) in requirements.iter().enumerate() {
                    if let SkeletonItem::Common((slot, obligation)) = item {
                        grid.insert_owned(
                            vec![
                                "field".to_string(),
                                "body".to_string(),
                                "requirement".to_string(),
                                index.to_string(),
                            ],
                            format!("{slot}:{obligation}"),
                            true,
                        );
                    }
                }
            }
            if observation.iter().any(common_text_has_contact) {
                grid.insert(&["field", "body", "observation"], "group", false);
                for (index, item) in observation.iter().enumerate() {
                    if let SkeletonItem::Common(text) = item
                        && !text.is_empty()
                    {
                        grid.insert_owned(
                            vec![
                                "field".to_string(),
                                "body".to_string(),
                                "observation".to_string(),
                                index.to_string(),
                            ],
                            text.clone(),
                            true,
                        );
                    }
                }
            }
        }
        BodySkeleton::Learned {
            constraints,
            phases,
            tokens,
            expression,
        } => {
            if let SkeletonItem::Common(expression) = expression
                && !expression.is_empty()
            {
                grid.insert(&["field", "body", "expression"], expression, true);
            }
            push_body_sequence_grid(grid, "constraint", constraints);
            push_body_sequence_grid(grid, "phase", phases);
            push_body_sequence_grid(grid, "token", tokens);
        }
        BodySkeleton::Spatial | BodySkeleton::Kinetic | BodySkeleton::Whole(_) => {}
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
    push_form_body_grid(&mut grid, &form.body);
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

    fn conflict(higher: &HigherForm) -> Option<String> {
        if higher.scope_conflicts.is_empty() {
            return None;
        }
        Some(
            higher
                .scope_conflicts
                .iter()
                .map(|conflict| {
                    format!(
                        "`{}` excludes `{}` from `{}`",
                        conflict.parent, conflict.excludes, conflict.conflicts_with
                    )
                })
                .collect::<Vec<_>>()
                .join("; "),
        )
    }
}

/// Maximum explicit order-of-orders level before the join refuses with
/// `FuelExhausted`. The book describes an open hierarchy; an engine bound is
/// a named limit, not a guess.
pub const MAX_ORDER_LEVEL: usize = 4;

/// A difference variable of an order of orders: one grid atom bound per child
/// (empty when that child does not carry the atom).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridDifferenceVariable {
    pub placeholder: String,
    pub kind: &'static str,
    pub values: BTreeMap<String, Vec<String>>,
}

/// One child of an explicit order of orders: a first-order connector or a
/// lower-level order of orders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderChild {
    Connector(Box<HigherForm>),
    Order(Box<HigherOrderForm>),
}

/// An explicit order of orders at any level: the join of children at the same
/// level, with differences-of-differences. Level 2 joins first-order
/// connectors; level 3 joins level-2 orders, and so on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HigherOrderForm {
    pub id: String,
    pub level: usize,
    pub tier: FormTier,
    pub common: DistinctionGrid,
    pub differences: Vec<GridDifferenceVariable>,
    pub children: BTreeMap<String, OrderChild>,
}

/// The level-2 name kept for callers and reports.
pub type SecondOrderForm = HigherOrderForm;

impl HigherOrderForm {
    /// The child ids (the higher-order parents).
    pub fn child_ids(&self) -> Vec<String> {
        self.children.keys().cloned().collect()
    }

    fn order_key(&self) -> String {
        let mut payload = format!(
            "level={};common={};differences={:?};",
            self.level,
            self.common.digest(),
            self.differences
        );
        for (id, child) in &self.children {
            payload.push_str(id);
            payload.push('=');
            match child {
                OrderChild::Connector(connector) => payload.push_str(&connector.difference_key()),
                OrderChild::Order(order) => payload.push_str(&order.order_key()),
            }
            payload.push(';');
        }
        format!("order_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// Stable identity of this higher-order form for reports and the ledger.
    pub fn difference_key(&self) -> String {
        self.order_key()
    }
}

/// Stable digest over a set of higher-order forms.
pub fn higher_order_digest(orders: &[HigherOrderForm]) -> String {
    let mut keys: Vec<String> = orders.iter().map(HigherOrderForm::difference_key).collect();
    keys.sort();
    format!("higher_{:016x}", fnv1a64(keys.join("|").as_bytes()))
}

/// Join the maximal connectors of local provenance orders into higher orders,
/// recursing level by level until no two children share a contact or the
/// level cap refuses. When a connector set exceeds the order member bound,
/// sorted deterministic chunks up to `MAX_ORDER_MEMBERS` are joined so large
/// library catalogs still project higher-order structure without exploding.
pub fn maximal_higher_orders(first_order: &[HigherForm]) -> Vec<HigherOrderForm> {
    let mut result = Vec::new();
    let mut seen_orders: BTreeSet<String> = BTreeSet::new();
    let mut sorted_first: Vec<HigherForm> = Vec::new();
    let mut seen_first: BTreeSet<String> = BTreeSet::new();
    for form in first_order {
        if seen_first.insert(form.difference_key()) {
            sorted_first.push(form.clone());
        }
    }
    sorted_first.sort_by_key(HigherForm::difference_key);
    if sorted_first.len() < 2 {
        return result;
    }
    let mut current = highest_bounded(&sorted_first);
    while !current.is_empty() {
        let mut next_round = Vec::new();
        for order in current {
            if seen_orders.insert(order.order_key()) {
                result.push(order.clone());
                next_round.push(order);
            }
        }
        if next_round.len() < 2 {
            break;
        }
        next_round.sort_by_key(HigherOrderForm::order_key);
        let next = highest_bounded(&next_round);
        if next.is_empty() {
            break;
        }
        current = next;
    }
    result
}

fn highest_bounded<D: crate::order::Distinction>(members: &[D]) -> Vec<D::Form>
where
    D::Form: Clone,
{
    let cap = crate::order::MAX_ORDER_MEMBERS;
    let mut out = Vec::new();
    for chunk in members.chunks(cap) {
        if chunk.len() < 2 {
            continue;
        }
        match crate::order::highest(chunk) {
            crate::order::Highest::Found(found) => out.push(found.form),
            crate::order::Highest::Frontier(items) => {
                out.extend(items.into_iter().map(|item| item.form));
            }
            crate::order::Highest::Refused(_) => {}
        }
    }
    out
}

/// Higher-order forms derived from the catalog's local provenance orders.
/// Forms are grouped by their first provenance source, each group's maximal
/// connectors form one order, and cross-group orders join at higher levels.
pub fn higher_orders_of_catalog(catalog: &FormCatalog) -> Vec<HigherOrderForm> {
    let mut groups: BTreeMap<String, Vec<FormSpec>> = BTreeMap::new();
    for form in catalog.all() {
        let source = form
            .provenance
            .sources
            .first()
            .cloned()
            .unwrap_or_else(|| "unattested".to_string());
        groups.entry(source).or_default().push(form.clone());
    }
    let mut connectors = Vec::new();
    for forms in groups.values() {
        let lattice = crate::order::build_lattice(forms);
        connectors.extend(
            lattice
                .maximal_nodes()
                .into_iter()
                .filter_map(|node| node.connector.clone()),
        );
    }
    maximal_higher_orders(&connectors)
}

impl crate::order::Distinction for HigherForm {
    type Form = HigherOrderForm;
    type Key = String;

    fn key(&self) -> String {
        self.difference_key()
    }

    fn grid(&self) -> DistinctionGrid {
        HigherForm::grid(self)
    }

    fn form_grid(form: &HigherOrderForm) -> DistinctionGrid {
        form.common.clone()
    }

    fn enfold(members: &[HigherForm]) -> Option<HigherOrderForm> {
        if members.len() < 2 {
            return None;
        }
        let grids: Vec<DistinctionGrid> = members.iter().map(HigherForm::grid).collect();
        let grid_refs: Vec<&DistinctionGrid> = grids.iter().collect();
        let common = DistinctionGrid::common(&grid_refs);
        let common_atoms = common.atoms();
        if common_atoms.is_empty() {
            return None;
        }
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut children = BTreeMap::new();
        let mut child_ids = Vec::new();
        for member in members {
            let count = seen.entry(member.id.clone()).or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                member.id.clone()
            } else {
                format!("{}#{}", member.id, count)
            };
            child_ids.push(id.clone());
            children.insert(id, OrderChild::Connector(Box::new(member.clone())));
        }
        let mut all_atoms: BTreeSet<String> = BTreeSet::new();
        for grid in &grids {
            all_atoms.extend(grid.atoms());
        }
        let mut differences = Vec::new();
        for atom in all_atoms {
            if common_atoms.contains(&atom) {
                continue;
            }
            let mut values = BTreeMap::new();
            for (id, grid) in child_ids.iter().zip(&grids) {
                let present = grid.atoms().contains(&atom);
                values.insert(
                    id.clone(),
                    if present {
                        vec![atom.clone()]
                    } else {
                        Vec::new()
                    },
                );
            }
            differences.push(GridDifferenceVariable {
                placeholder: format!("difference#{}", differences.len()),
                kind: "atom",
                values,
            });
        }
        let mut ids: Vec<String> = child_ids.clone();
        ids.sort();
        let tier = if members
            .iter()
            .any(|member| member.tier == FormTier::Hypothetical)
        {
            FormTier::Hypothetical
        } else {
            FormTier::Inferred
        };
        Some(HigherOrderForm {
            id: format!("order_{:016x}", fnv1a64(ids.join("|").as_bytes())),
            level: 2,
            tier,
            common,
            differences,
            children,
        })
    }

    fn unfold(form: &HigherOrderForm, member: &HigherForm) -> Option<HigherForm> {
        let want = member.difference_key();
        form.children.values().find_map(|child| match child {
            OrderChild::Connector(connector) if connector.difference_key() == want => {
                Some((**connector).clone())
            }
            _ => None,
        })
    }

    fn is_vacuous(form: &HigherOrderForm) -> bool {
        form.common.atoms().is_empty()
    }

    fn differences(form: &HigherOrderForm) -> usize {
        form.differences.len()
    }
}

impl crate::order::Distinction for HigherOrderForm {
    type Form = HigherOrderForm;
    type Key = String;

    fn key(&self) -> String {
        self.order_key()
    }

    fn grid(&self) -> DistinctionGrid {
        self.common.clone()
    }

    fn form_grid(form: &HigherOrderForm) -> DistinctionGrid {
        form.common.clone()
    }

    fn enfold(members: &[HigherOrderForm]) -> Option<HigherOrderForm> {
        let first = members.first()?;
        if members.len() < 2 || members.iter().any(|member| member.level != first.level) {
            return None;
        }
        let grids: Vec<DistinctionGrid> =
            members.iter().map(|member| member.common.clone()).collect();
        let grid_refs: Vec<&DistinctionGrid> = grids.iter().collect();
        let common = DistinctionGrid::common(&grid_refs);
        let common_atoms = common.atoms();
        if common_atoms.is_empty() {
            return None;
        }
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut children = BTreeMap::new();
        let mut child_ids = Vec::new();
        for member in members {
            let count = seen.entry(member.id.clone()).or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                member.id.clone()
            } else {
                format!("{}#{}", member.id, count)
            };
            child_ids.push(id.clone());
            children.insert(id, OrderChild::Order(Box::new(member.clone())));
        }
        let mut all_atoms: BTreeSet<String> = BTreeSet::new();
        for grid in &grids {
            all_atoms.extend(grid.atoms());
        }
        let mut differences = Vec::new();
        for atom in all_atoms {
            if common_atoms.contains(&atom) {
                continue;
            }
            let mut values = BTreeMap::new();
            for (id, grid) in child_ids.iter().zip(&grids) {
                let present = grid.atoms().contains(&atom);
                values.insert(
                    id.clone(),
                    if present {
                        vec![atom.clone()]
                    } else {
                        Vec::new()
                    },
                );
            }
            differences.push(GridDifferenceVariable {
                placeholder: format!("difference#{}", differences.len()),
                kind: "atom",
                values,
            });
        }
        let mut ids: Vec<String> = child_ids.clone();
        ids.sort();
        let tier = if members
            .iter()
            .any(|member| member.tier == FormTier::Hypothetical)
        {
            FormTier::Hypothetical
        } else {
            FormTier::Inferred
        };
        Some(HigherOrderForm {
            id: format!("order_{:016x}", fnv1a64(ids.join("|").as_bytes())),
            level: first.level + 1,
            tier,
            common,
            differences,
            children,
        })
    }

    fn unfold(form: &HigherOrderForm, member: &HigherOrderForm) -> Option<HigherOrderForm> {
        let want = member.order_key();
        form.children.values().find_map(|child| match child {
            OrderChild::Order(order) if order.order_key() == want => Some((**order).clone()),
            _ => None,
        })
    }

    fn is_vacuous(form: &HigherOrderForm) -> bool {
        form.common.atoms().is_empty()
    }

    fn differences(form: &HigherOrderForm) -> usize {
        form.differences.len()
    }

    fn fuel(form: &HigherOrderForm) -> Option<(usize, usize)> {
        (form.level > MAX_ORDER_LEVEL).then_some((form.level, MAX_ORDER_LEVEL))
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
        let unrelated = sample_form("unrelated", "effect_unrelated");
        let maze = catalog.find("maze").unwrap().clone();
        let collect = catalog.find("collect").unwrap().clone();
        match highest_connecting_form(&[unrelated.clone(), maze, collect]) {
            Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert_eq!(found.uncovered, vec![form_key(&unrelated).0]);
            }
            other => panic!("expected the shared core with a gap, got {other:?}"),
        }
    }

    fn member(component: &str, obligation: &str) -> FormMember {
        FormMember {
            component: component.to_string(),
            obligation: obligation.to_string(),
            realization: format!("template:{component}"),
            support: vec![format!("support:{obligation}")],
        }
    }

    fn body_form(id: &str, members: Vec<FormMember>) -> FormSpec {
        let mut form = FormSpec::new(
            id,
            FormScheme::Composite,
            FormBody::Composite { members },
            FormTier::Builtin,
        );
        form.obligations = vec![format!("{id}_obligation")];
        form
    }

    #[test]
    fn body_skeleton_generalizes_members_and_reconstructs_exactly() {
        let shared = member("render", "writes the frame");
        let left = body_form(
            "left_body",
            vec![shared.clone(), member("input", "reads keys")],
        );
        let right = body_form(
            "right_body",
            vec![
                shared.clone(),
                member("state", "stores progress"),
                member("score", "adds points"),
            ],
        );
        let higher = anti_unify(&left, &right, "higher_body");
        assert!(
            !higher.body_variables.is_empty(),
            "differing body members become explicit differences"
        );
        let body_grid = higher.grid();
        assert!(
            body_grid
                .atoms()
                .iter()
                .any(|atom| atom.contains(&member_label(&shared))),
            "a common body member is a point of contact"
        );
        assert_eq!(higher.unfold("left_body").unwrap().body, left.body);
        assert_eq!(higher.unfold("right_body").unwrap().body, right.body);
    }

    #[test]
    fn a_shared_body_member_alone_connects_two_forms() {
        let shared = member("render", "writes the frame");
        let left = body_form("left_only_body", vec![shared.clone()]);
        let right = body_form("right_only_body", vec![shared]);
        match highest_connecting_form(&[left, right]) {
            Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert!(!HigherForm::is_vacuous(&found.form));
            }
            other => panic!("expected the shared body member to connect, got {other:?}"),
        }
    }

    #[test]
    fn scope_intersection_unions_exclusions_and_restores_parent_scope() {
        let mut left = sample_form("left_scope", "e1");
        left.scope = FormScope {
            excludes: vec!["quantum".to_string(), "z".to_string()],
            falsifier: "left counterexample".to_string(),
        };
        let mut right = sample_form("right_scope", "e2");
        right.scope = FormScope {
            excludes: vec!["classical".to_string(), "z".to_string()],
            falsifier: "right counterexample".to_string(),
        };
        let higher = anti_unify(&left, &right, "higher_scope");
        assert_eq!(
            higher.scope.excludes,
            vec![
                "classical".to_string(),
                "quantum".to_string(),
                "z".to_string()
            ]
        );
        assert!(higher.scope.falsifier.contains("any parent falsifier"));
        assert!(higher.scope_conflicts.is_empty());
        assert_eq!(higher.unfold("left_scope").unwrap().scope, left.scope);
        assert_eq!(higher.unfold("right_scope").unwrap().scope, right.scope);
    }

    #[test]
    fn a_scope_that_excludes_another_parent_is_a_named_conflict() {
        let mut left = sample_form("alpha", "shared_one");
        left.scope.excludes = vec!["beta".to_string()];
        let right = sample_form("beta", "shared_two");
        let direct = anti_unify(&left, &right, "higher_conflict");
        assert_eq!(direct.scope_conflicts.len(), 1);
        assert_eq!(direct.scope_conflicts[0].parent, "alpha");
        assert_eq!(direct.scope_conflicts[0].conflicts_with, "beta");
        match highest_connecting_form(&[left, right]) {
            Highest::Refused(crate::order::Refusal::Conflict { reason, .. }) => {
                assert!(
                    reason.contains("alpha") && reason.contains("beta"),
                    "{reason}"
                );
            }
            other => panic!("expected a scope conflict refusal, got {other:?}"),
        }
    }

    fn synth_connector(id: &str, common: &[&str], unique: &str) -> HigherForm {
        let mut left = body_form(&format!("{id}_left"), Vec::new());
        left.obligations = vec![format!("{id}_left_obligation")];
        left.effects = common
            .iter()
            .map(|effect| (*effect).to_string())
            .chain(std::iter::once(unique.to_string()))
            .collect();
        let mut right = left.clone();
        right.id = format!("{id}_right");
        right.obligations = vec![format!("{id}_right_obligation")];
        anti_unify(&left, &right, id)
    }

    #[test]
    fn higher_orders_recursively_join_to_level_three() {
        let c1 = synth_connector("c1", &["loop", "alpha"], "u1");
        let c2 = synth_connector("c2", &["loop", "alpha"], "u2");
        let c3 = synth_connector("c3", &["loop", "beta"], "u3");
        let c4 = synth_connector("c4", &["loop", "beta"], "u4");
        let level_two =
            |left: HigherForm, right: HigherForm| match crate::order::highest(&[left, right]) {
                Highest::Found(found) => found.form,
                other => panic!("expected level two, got {other:?}"),
            };
        let a = level_two(c1, c2);
        let b = level_two(c3, c4);
        assert_eq!(a.level, 2);
        assert_eq!(b.level, 2);
        match crate::order::highest(&[a.clone(), b.clone()]) {
            Highest::Found(found) => {
                assert_eq!(found.form.level, 3);
                assert!(!found.form.common.atoms().is_empty());
                assert!(!found.form.differences.is_empty());
                for child in [&a, &b] {
                    let rebuilt =
                        <HigherOrderForm as crate::order::Distinction>::unfold(&found.form, child)
                            .expect("child order unfolds");
                    assert_eq!(
                        <HigherOrderForm as crate::order::Distinction>::key(&rebuilt),
                        <HigherOrderForm as crate::order::Distinction>::key(child)
                    );
                }
            }
            other => panic!("expected a level-three order, got {other:?}"),
        }
    }

    #[test]
    fn the_order_level_cap_refuses_with_fuel_exhausted() {
        let grid = |extra: &str| {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "form", false);
            grid.insert(&["field"], "group", false);
            grid.insert(&["field", "effect"], "group", false);
            grid.insert(&["field", "effect", "loop"], "present", true);
            if !extra.is_empty() {
                grid.insert(&["field", "effect", extra], "present", true);
            }
            grid
        };
        let over_one = HigherOrderForm {
            id: "cap_one".to_string(),
            level: MAX_ORDER_LEVEL,
            tier: FormTier::Inferred,
            common: grid("alpha"),
            differences: Vec::new(),
            children: BTreeMap::new(),
        };
        let over_two = HigherOrderForm {
            id: "cap_two".to_string(),
            level: MAX_ORDER_LEVEL,
            tier: FormTier::Inferred,
            common: grid("beta"),
            differences: Vec::new(),
            children: BTreeMap::new(),
        };
        match crate::order::highest(&[over_one, over_two]) {
            Highest::Refused(crate::order::Refusal::FuelExhausted { level, cap }) => {
                assert_eq!(level, MAX_ORDER_LEVEL + 1);
                assert_eq!(cap, MAX_ORDER_LEVEL);
            }
            other => panic!("expected fuel refusal, got {other:?}"),
        }
    }

    #[test]
    fn first_order_connectors_enfold_into_a_second_order_form() {
        let left = body_form(
            "left_order",
            vec![
                member("render", "writes"),
                FormMember {
                    component: "shared".to_string(),
                    obligation: "one".to_string(),
                    realization: "template:shared".to_string(),
                    support: vec![],
                },
            ],
        );
        let right = body_form(
            "right_order",
            vec![
                member("state", "stores"),
                FormMember {
                    component: "shared".to_string(),
                    obligation: "two".to_string(),
                    realization: "template:shared".to_string(),
                    support: vec![],
                },
            ],
        );
        let mut a = left.clone();
        a.effects = vec!["loop".to_string(), "render".to_string()];
        let mut b = right.clone();
        b.effects = vec!["loop".to_string(), "render".to_string()];
        let first = anti_unify(&a, &b, "first_order");
        let mut c = left;
        c.effects = vec!["loop".to_string(), "state".to_string()];
        let mut d = right;
        d.effects = vec!["loop".to_string(), "state".to_string()];
        let second = anti_unify(&c, &d, "second_order_child");
        match crate::order::highest(&[first.clone(), second.clone()]) {
            Highest::Found(found) => {
                assert_eq!(found.members.len(), 2);
                assert!(!found.form.common.atoms().is_empty());
                assert!(!found.form.differences.is_empty());
                for child in [&first, &second] {
                    let rebuilt =
                        <HigherForm as crate::order::Distinction>::unfold(&found.form, child)
                            .expect("child unfolds");
                    assert_eq!(rebuilt.difference_key(), child.difference_key());
                }
            }
            other => panic!("expected one second-order connector, got {other:?}"),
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
    fn catalog_higher_orders_join_local_provenance_orders() {
        let mut forms = Vec::new();
        for (group, effects) in [
            ("library:one.pdf", ["loop", "alpha"]),
            ("library:two.pdf", ["loop", "beta"]),
        ] {
            for side in ["left", "right"] {
                let id = format!("{}_{}", group.replace([':', '.'], "_"), side);
                let mut form = body_form(&id, Vec::new());
                form.effects = effects.iter().map(|effect| (*effect).to_string()).collect();
                form.provenance.sources = vec![group.to_string()];
                forms.push(form);
            }
        }
        let catalog = FormCatalog {
            builtin: Vec::new(),
            learned: forms,
            guide_digests: BTreeMap::new(),
        };
        let orders = higher_orders_of_catalog(&catalog);
        assert!(!orders.is_empty(), "two provenance orders must join");
        assert_eq!(orders[0].level, 2);
        assert!(
            orders[0]
                .common
                .atoms()
                .iter()
                .any(|atom| atom.contains("loop=present"))
        );
        assert!(!orders[0].differences.is_empty());
        assert_eq!(
            higher_order_digest(&orders),
            higher_order_digest(&higher_orders_of_catalog(&catalog))
        );
    }

    #[test]
    fn catalog_higher_orders_fold_deterministically_beyond_member_cap() {
        let mut forms = Vec::new();
        for index in 0..40 {
            let group = format!("library:book_{index:02}.txt");
            let tag = format!("tag_{index:02}");
            for side in ["left", "right"] {
                let id = format!("book_{index:02}_{side}");
                let mut form = body_form(&id, Vec::new());
                form.effects = vec!["loop".to_string(), tag.clone()];
                form.provenance.sources = vec![group.clone()];
                forms.push(form);
            }
        }
        let catalog = FormCatalog {
            builtin: Vec::new(),
            learned: forms,
            guide_digests: BTreeMap::new(),
        };
        let orders = higher_orders_of_catalog(&catalog);
        assert!(
            !orders.is_empty(),
            "catalog exceeding MAX_ORDER_MEMBERS must fold deterministic chunks"
        );
        assert_eq!(
            higher_order_digest(&orders),
            higher_order_digest(&higher_orders_of_catalog(&catalog))
        );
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
