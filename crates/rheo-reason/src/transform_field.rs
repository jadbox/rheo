//! V26.2: Contextual transform field with dual `PSet` invariance.
//!
//! Bohm & Hiley (§15.10): the invariant pairing of a field and a region is
//! `e^ρ_i = ∫_{R_i} φ^ρ`, preserved under dual transformations of regions and
//! fields. Every cell here carries an explicit `Arrangement`/scope context
//! (no bare context-free assertion, §6.5); a region transform preserves the
//! folded transform digest, while a form/field transform preserves the `PSet`
//! relation structure under an explicit equivalence map.

use crate::canonical::fnv1a64;
use crate::field::{Cell, Field};
use std::collections::{BTreeMap, BTreeSet};

/// Explicit context and region of an observation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Arrangement {
    pub context: String,
    pub region: String,
}

impl Arrangement {
    pub fn new(context: impl Into<String>, region: impl Into<String>) -> Self {
        Self {
            context: context.into(),
            region: region.into(),
        }
    }

    pub fn is_explicit(&self) -> bool {
        !self.context.trim().is_empty() && !self.region.trim().is_empty()
    }
}

/// One invariant field-region pairing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PSet {
    pub form: String,
    pub region: String,
}

/// A field whose observations must name an explicit arrangement context.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransformField {
    field: Field,
    p_sets: BTreeSet<PSet>,
}

impl TransformField {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn field(&self) -> &Field {
        &self.field
    }

    pub fn p_sets(&self) -> &BTreeSet<PSet> {
        &self.p_sets
    }

    /// Observe a cell under an explicit arrangement. A bare context-free cell
    /// or an arrangement with an empty context/region is refused by name.
    pub fn observe(&mut self, arrangement: Arrangement, mut cell: Cell) -> Result<String, String> {
        if !arrangement.is_explicit() {
            return Err(
                "transform field: explicit arrangement context and region required".to_string(),
            );
        }
        if !cell.scope.context.contains(&arrangement.context) {
            cell.scope.context.push(arrangement.context.clone());
            cell.scope.context.sort();
            cell.scope.context.dedup();
        }
        if cell.scope.context.is_empty() {
            return Err("transform field: context-free cell refused".to_string());
        }
        let key = self.field.observe(cell);
        self.p_sets.insert(PSet {
            form: key.clone(),
            region: arrangement.region,
        });
        Ok(key)
    }

    /// Folded transform digest: cell identities plus premise/law support,
    /// deliberately excluding layout spans so a pure region move is invariant.
    pub fn folded_digest(&self) -> String {
        let mut pieces = Vec::new();
        for (key, cell) in self.field.cells() {
            let premises = cell.support.premises.join("\u{1f}");
            let mut laws: Vec<&String> = cell.support.laws.iter().collect();
            laws.sort();
            let laws = laws
                .into_iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\u{1f}");
            pieces.push(format!("{key}|{premises}|{laws}"));
        }
        pieces.sort();
        format!(
            "transform_{:016x}",
            fnv1a64(pieces.join("\u{1e}").as_bytes())
        )
    }

    /// Apply a dual region transformation `b^j_i`. Every observed region must
    /// be mapped; the returned field has the same folded digest.
    pub fn region_transform(&self, map: &BTreeMap<String, String>) -> Result<Self, String> {
        let mut p_sets = BTreeSet::new();
        for p_set in &self.p_sets {
            let region = map.get(&p_set.region).ok_or_else(|| {
                format!(
                    "transform field: region `{}` has no dual image",
                    p_set.region
                )
            })?;
            p_sets.insert(PSet {
                form: p_set.form.clone(),
                region: region.clone(),
            });
        }
        Ok(Self {
            field: self.field.clone(),
            p_sets,
        })
    }

    /// Check that the `PSet` relation is preserved under a field/form map and
    /// a region map (unmapped entries are the identity).
    pub fn preserves_pset_relations(
        &self,
        other: &Self,
        form_map: &BTreeMap<String, String>,
        region_map: &BTreeMap<String, String>,
    ) -> bool {
        let mapped: BTreeSet<PSet> = self
            .p_sets
            .iter()
            .map(|p_set| PSet {
                form: form_map
                    .get(&p_set.form)
                    .cloned()
                    .unwrap_or_else(|| p_set.form.clone()),
                region: region_map
                    .get(&p_set.region)
                    .cloned()
                    .unwrap_or_else(|| p_set.region.clone()),
            })
            .collect();
        mapped == other.p_sets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_context_free_observation_is_refused() {
        let mut field = TransformField::new();
        let cell = Cell::new(vec!["rust".to_string()], "body");
        assert!(
            field
                .observe(Arrangement::new("", "src/lib.rs:1"), cell.clone())
                .is_err()
        );
        assert!(
            field
                .observe(Arrangement::new("rust:function", ""), cell.clone())
                .is_err()
        );
        assert!(
            field
                .observe(Arrangement::new("rust:function", "src/lib.rs:1"), cell)
                .is_ok()
        );
        let (_, observed) = field.field().cells().next().unwrap();
        assert!(!observed.scope.context.is_empty());
    }
}
