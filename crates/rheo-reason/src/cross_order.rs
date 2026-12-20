//! Cross-IR order: one grid over prose `Spec`/`Effect` and code `CoreIR`.
//!
//! A prose mechanism sentence projects to a `Spec`, then to the same lowered
//! body a Rust `CoreIR` body uses. Both members lower to one rooted
//! `DistinctionGrid` (the structural body grid plus the effect atoms), so one
//! order law finds their common form, preserves their keys, and refuses
//! unrelated claims/bodies. This is the prose↔code bridge of the north star:
//! one effect/contract representation, not a second reasoner.

use crate::anti_unify::core_grid;
use crate::canonical::fnv1a64;
use crate::core_ir::CoreIR;
use crate::higher_form::GridDifferenceVariable;
use crate::order::{Distinction, DistinctionGrid};
use crate::spec::Spec;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrossMember {
    Spec {
        id: String,
        spec: Spec,
    },
    /// A code-side contract/claim `Spec`; its key is projection-distinct from a
    /// prose `Spec` so equal contracts still form a two-member connector.
    Contract {
        id: String,
        spec: Spec,
    },
    Core {
        id: String,
        core: CoreIR,
    },
}

impl CrossMember {
    pub fn spec(id: impl Into<String>, spec: Spec) -> Self {
        Self::Spec {
            id: id.into(),
            spec,
        }
    }

    pub fn contract(id: impl Into<String>, spec: Spec) -> Self {
        Self::Contract {
            id: id.into(),
            spec,
        }
    }

    pub fn core(id: impl Into<String>, core: CoreIR) -> Self {
        Self::Core {
            id: id.into(),
            core,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Spec { id, .. } | Self::Contract { id, .. } | Self::Core { id, .. } => id,
        }
    }

    fn key_string(&self) -> String {
        match self {
            Self::Spec { spec, .. } => format!("spec:{}", spec.key()),
            Self::Contract { spec, .. } => format!("contract:{}", spec.key()),
            Self::Core { core, .. } => format!("core:{}", core.key()),
        }
    }
}

/// One verified cross-IR connector: common grid atoms plus differences-of-
/// differences bound to each prose/code member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrossForm {
    pub id: String,
    pub common: DistinctionGrid,
    pub differences: Vec<GridDifferenceVariable>,
    pub children: BTreeMap<String, CrossMember>,
}

impl CrossForm {
    pub fn child_ids(&self) -> Vec<String> {
        self.children.keys().cloned().collect()
    }
}

fn spec_grid(spec: &Spec) -> DistinctionGrid {
    let mut grid = match crate::synth_body::body_from_spec(spec) {
        Ok(body) => core_grid(&body.lower()),
        Err(_) => {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "spec", false);
            grid
        }
    };
    grid.insert(&["effect"], "group", false);
    for (index, effect) in spec.effects.iter().enumerate() {
        for (field, value) in [
            ("kind", effect.kind.to_string()),
            ("subject", effect.subject.clone()),
            ("relation", effect.relation.clone()),
            ("object", effect.object.clone()),
            ("declaration", effect.declaration.clone()),
            ("form", effect.form.clone()),
            ("binders", effect.binders.clone()),
        ] {
            if !value.is_empty() {
                grid.insert_owned(
                    vec!["effect".to_string(), format!("{index}.{field}")],
                    value,
                    true,
                );
            }
        }
    }
    grid
}

impl Distinction for CrossMember {
    type Form = CrossForm;
    type Key = String;

    fn key(&self) -> String {
        self.key_string()
    }

    fn grid(&self) -> DistinctionGrid {
        match self {
            Self::Spec { spec, .. } | Self::Contract { spec, .. } => spec_grid(spec),
            Self::Core { core, .. } => core_grid(core),
        }
    }

    fn form_grid(form: &CrossForm) -> DistinctionGrid {
        form.common.clone()
    }

    fn enfold(members: &[CrossMember]) -> Option<CrossForm> {
        if members.len() < 2 {
            return None;
        }
        let grids: Vec<DistinctionGrid> = members.iter().map(CrossMember::grid).collect();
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
            let count = seen.entry(member.id().to_string()).or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                member.id().to_string()
            } else {
                format!("{}#{}", member.id(), count)
            };
            child_ids.push(id.clone());
            children.insert(id, member.clone());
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
        let mut keys: Vec<String> = members.iter().map(CrossMember::key_string).collect();
        keys.sort();
        Some(CrossForm {
            id: format!("cross_{:016x}", fnv1a64(keys.join("|").as_bytes())),
            common,
            differences,
            children,
        })
    }

    fn unfold(form: &CrossForm, member: &CrossMember) -> Option<CrossMember> {
        let want = member.key_string();
        form.children
            .values()
            .find(|child| child.key_string() == want)
            .cloned()
    }

    fn is_vacuous(form: &CrossForm) -> bool {
        form.common.atoms().is_empty()
    }

    fn differences(form: &CrossForm) -> usize {
        form.differences.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::Highest;

    #[test]
    fn a_prose_spec_and_a_rust_body_join_on_one_grid() {
        let spec =
            crate::spec::project_prose("prose", "`t` returns `2.5` when `n > 0`; otherwise `1.5`.")
                .expect("prose spec");
        let body = crate::synth_body::body_from_spec(&spec).expect("body");
        let prose = CrossMember::spec("prose", spec);
        let rust = CrossMember::core("src/lib.rs", body.lower());
        match crate::order::highest(&[prose.clone(), rust.clone()]) {
            Highest::Found(found) => {
                assert!(!found.form.common.atoms().is_empty());
                for member in [&prose, &rust] {
                    let rebuilt = <CrossMember as Distinction>::unfold(&found.form, member)
                        .expect("member unfolds");
                    assert_eq!(
                        <CrossMember as Distinction>::key(&rebuilt),
                        <CrossMember as Distinction>::key(member)
                    );
                }
            }
            other => panic!("prose and its lowered body must share an order: {other:?}"),
        }
    }

    #[test]
    fn an_unrelated_body_is_refused_across_irs() {
        let spec =
            crate::spec::project_prose("prose", "`t` returns `2.5` when `n > 0`; otherwise `1.5`.")
                .expect("prose spec");
        let prose = CrossMember::spec("prose", spec);
        let unrelated = CrossMember::core("other.rs", CoreIR::lit("unrelated"));
        match crate::order::highest(&[prose, unrelated]) {
            Highest::Refused(crate::order::Refusal::NoCommonForm { .. }) => {}
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }
}
