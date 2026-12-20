//! The order field: one carrier, one movement, one law, many projections.
//!
//! Bohm & Hiley (*The Undivided Universe*) treat the whole movement as prior
//! to its separable parts: a distinction is a cut in a context, not a
//! pre-given atom, and an explicit projection is a partial view of the field.
//! This module is the small engineering carrier for that ontology.
//!
//! - [`Cell`] is one content-addressed distinction: an order path, label,
//!   polarity, provenance tier, scope, and support. Its identity excludes
//!   support, so repeated observations are one form with many spans.
//! - [`Cell::grid`] lowers a cell to the shared [`DistinctionGrid`], where
//!   polarity, tier, scope, and label are part of the contact value.
//! - [`Field`] is one append-only movement of observe/admit/retract events;
//!   its materialized cells are a projection, rebuildable by [`Field::replay`].
//!
//! Formulas, specs, claims, proofs, and envelopes are views over cells, not
//! separate semantic stores. The book is an engineering analogy, not a claim
//! that this module implements quantum theory.

use crate::canonical::fnv1a64;
use crate::complex::Tier;
use crate::order::DistinctionGrid;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Positive,
    Negative,
}

impl Polarity {
    pub fn code(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
        }
    }
}

/// Explicit scope of a distinction: context, guards, exclusions, falsifier.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scope {
    pub context: Vec<String>,
    pub guards: Vec<String>,
    pub exclusions: Vec<String>,
    pub falsifier: Option<String>,
}

impl Scope {
    pub fn key(&self) -> String {
        encode_parts(&[
            encode_list(&self.context),
            encode_list(&self.guards),
            encode_list(&self.exclusions),
            self.falsifier.clone().unwrap_or_default(),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellSpan {
    pub source: String,
    pub line: usize,
}

impl CellSpan {
    pub fn new(source: impl Into<String>, line: usize) -> Self {
        Self {
            source: source.into(),
            line,
        }
    }
}

/// Evidence for a distinction. Support is excluded from cell identity.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Support {
    pub spans: Vec<CellSpan>,
    pub premises: Vec<String>,
    pub rule: Option<String>,
}

impl Support {
    pub fn merge(&mut self, other: &Support) {
        for span in &other.spans {
            if !self.spans.contains(span) {
                self.spans.push(span.clone());
            }
        }
        for premise in &other.premises {
            if !self.premises.contains(premise) {
                self.premises.push(premise.clone());
            }
        }
        if self.rule.is_none() {
            self.rule.clone_from(&other.rule);
        }
    }

    fn key(&self) -> String {
        let spans = self
            .spans
            .iter()
            .map(|span| format!("{}@{}", span.source, span.line))
            .collect::<Vec<_>>();
        encode_parts(&[
            encode_list(&spans),
            encode_list(&self.premises),
            self.rule.clone().unwrap_or_default(),
        ])
    }
}

/// One distinction in the order field.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    /// Order address: a prefix path of contexts/roles, rooted at the field.
    pub path: Vec<String>,
    pub label: String,
    pub contact: bool,
    pub polarity: Polarity,
    pub tier: Tier,
    pub scope: Scope,
    pub support: Support,
}

impl Cell {
    pub fn new(path: Vec<String>, label: impl Into<String>) -> Self {
        Self {
            path,
            label: label.into(),
            contact: true,
            polarity: Polarity::Positive,
            tier: Tier::Observed,
            scope: Scope::default(),
            support: Support::default(),
        }
    }

    pub fn with_contact(mut self, contact: bool) -> Self {
        self.contact = contact;
        self
    }

    pub fn with_polarity(mut self, polarity: Polarity) -> Self {
        self.polarity = polarity;
        self
    }

    pub fn with_tier(mut self, tier: Tier) -> Self {
        self.tier = tier;
        self
    }

    pub fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    pub fn with_support(mut self, support: Support) -> Self {
        self.support = support;
        self
    }

    pub fn with_span(mut self, source: impl Into<String>, line: usize) -> Self {
        self.support.spans.push(CellSpan::new(source, line));
        self
    }

    /// Replace support spans for a projection onto a named source.
    pub fn respan(mut self, source: &str, line: usize) -> Self {
        self.support.spans = vec![CellSpan::new(source, line)];
        self
    }

    /// Content-addressed form identity, excluding support. Repetition adds
    /// spans, not another cell.
    pub fn key(&self) -> String {
        let payload = encode_parts(&[
            encode_list(&self.path),
            self.label.clone(),
            self.contact.to_string(),
            self.polarity.code().to_string(),
            self.tier.label().to_string(),
            self.scope.key(),
        ]);
        format!("cell_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// Full materialized record identity, including support.
    pub fn digest(&self) -> String {
        let payload = encode_parts(&[self.key(), self.support.key()]);
        format!("record_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// Lower this cell to the one shared distinction grid. The contact atom
    /// carries polarity, tier, scope, and label so qualifiers cannot silently
    /// join with opposite ones.
    pub fn grid(&self) -> DistinctionGrid {
        let leaf = self.contact_value();
        let mut grid = DistinctionGrid::new();
        if self.path.is_empty() {
            grid.insert(&[], leaf, self.contact);
            return grid;
        }
        grid.insert(&[], "field", false);
        let mut path = Vec::new();
        for segment in &self.path {
            path.push(segment.clone());
            let is_leaf = path.len() == self.path.len();
            let value = if is_leaf {
                leaf.clone()
            } else {
                segment.clone()
            };
            grid.insert_owned(path.clone(), value, is_leaf && self.contact);
        }
        grid
    }

    fn contact_value(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.polarity.code(),
            self.tier.label(),
            self.scope.key(),
            self.label
        )
    }
}

/// One event in the append-only movement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    Observe { cell: Cell },
    Admit { cell: Cell, law: String },
    Retract { cell: String, reason: String },
}

/// One movement: events are authoritative; cells are a rebuildable projection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    cells: BTreeMap<String, Cell>,
    events: Vec<FieldEvent>,
}

impl Field {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&Cell> {
        self.cells.get(key)
    }

    pub fn cells(&self) -> impl Iterator<Item = (&String, &Cell)> {
        self.cells.iter()
    }

    pub fn events(&self) -> &[FieldEvent] {
        &self.events
    }

    pub fn observe(&mut self, cell: Cell) -> String {
        let key = Self::insert(&mut self.cells, &cell);
        self.events.push(FieldEvent::Observe { cell });
        key
    }

    pub fn admit(&mut self, cell: Cell, law: impl Into<String>) -> String {
        let key = Self::insert(&mut self.cells, &cell);
        self.events.push(FieldEvent::Admit {
            cell,
            law: law.into(),
        });
        key
    }

    pub fn retract(&mut self, key: &str, reason: impl Into<String>) -> bool {
        if self.cells.remove(key).is_none() {
            return false;
        }
        self.events.push(FieldEvent::Retract {
            cell: key.to_string(),
            reason: reason.into(),
        });
        true
    }

    /// Rebuild the materialized cells from the movement.
    pub fn replay(events: &[FieldEvent]) -> Self {
        let mut cells = BTreeMap::new();
        for event in events {
            match event {
                FieldEvent::Observe { cell } | FieldEvent::Admit { cell, .. } => {
                    Self::insert(&mut cells, cell);
                }
                FieldEvent::Retract { cell, .. } => {
                    cells.remove(cell);
                }
            }
        }
        Self {
            cells,
            events: events.to_vec(),
        }
    }

    /// Deterministic digest of the materialized state, including support.
    pub fn digest(&self) -> String {
        let payload = self
            .cells
            .iter()
            .map(|(key, cell)| format!("{key}:{}", cell.digest()))
            .collect::<Vec<_>>()
            .join("|");
        format!("field_{:016x}", fnv1a64(payload.as_bytes()))
    }

    fn insert(cells: &mut BTreeMap<String, Cell>, cell: &Cell) -> String {
        let key = cell.key();
        if let Some(existing) = cells.get_mut(&key) {
            existing.support.merge(&cell.support);
        } else {
            cells.insert(key.clone(), cell.clone());
        }
        key
    }
}

fn encode_list(items: &[String]) -> String {
    let mut out = format!("{}[", items.len());
    for item in items {
        out.push_str(&format!("{}:{};", item.len(), item));
    }
    out.push(']');
    out
}

fn encode_parts(parts: &[String]) -> String {
    encode_list(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(label: &str) -> Cell {
        Cell::new(
            vec!["effect".to_string(), "0".to_string(), "kind".to_string()],
            label,
        )
        .with_span("p1", 1)
    }

    #[test]
    fn repeated_observation_is_one_form_with_many_spans() {
        let mut field = Field::new();
        let first = field.observe(cell("predicate"));
        let second = field.observe(cell("predicate").with_span("p2", 2));
        assert_eq!(first, second);
        assert_eq!(field.len(), 1);
        let stored = field.get(&first).expect("cell");
        assert_eq!(
            stored.support.spans,
            vec![CellSpan::new("p1", 1), CellSpan::new("p2", 2)]
        );
        assert_eq!(field.events().len(), 2);
        assert_eq!(Field::replay(field.events()), field);
    }

    #[test]
    fn field_is_append_only_and_retraction_is_named() {
        let mut field = Field::new();
        let key = field.admit(cell("predicate"), "formula_effect");
        let digest = field.digest();
        assert!(field.retract(&key, "removed by a later source"));
        assert!(field.is_empty());
        assert_ne!(field.digest(), digest);
        assert!(!field.retract(&key, "already gone"));
        assert_eq!(Field::replay(field.events()), field);
    }

    #[test]
    fn cell_grid_is_rooted_prefix_closed_and_qualifiers_are_contact() {
        let grid = cell("predicate").grid();
        assert!(grid.is_rooted());
        assert!(grid.is_prefix_closed());
        assert_eq!(grid.atoms().len(), 1);
        let positive = cell("predicate").grid();
        let negative = cell("predicate").with_polarity(Polarity::Negative).grid();
        assert_ne!(positive.atoms(), negative.atoms());
        let guarded = cell("predicate")
            .with_scope(Scope {
                guards: vec!["guard:animal".to_string()],
                ..Scope::default()
            })
            .grid();
        assert_ne!(positive.atoms(), guarded.atoms());
    }
}
