//! V26.4: Non-commutative `Transform` algebra and exact generator certificate.
//!
//! Bohm & Hiley (§15.7, eq. 15.5–15.9): the implicate order is
//! `ρ = Σₙ aₙ Tⁿ ρ₀` plus explicit residual, with transformations that need
//! not commute. Overlapping supports keep explicit composition order; only
//! disjoint supports commute. Admission requires exact multiset and
//! `Field::replay` digest equality — no over- or under-generation.

use crate::field::{Cell, Field, FieldEvent};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransformOp {
    ReplaceLabel { from: String, to: String },
    IncrementMarker { marker: String, delta: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transform {
    pub id: String,
    pub op: TransformOp,
    /// Region/support ids this transformation touches.
    pub support: BTreeSet<String>,
}

impl Transform {
    pub fn new(
        id: impl Into<String>,
        op: TransformOp,
        support: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            id: id.into(),
            op,
            support: support.into_iter().collect(),
        }
    }

    /// Commutativity is guaranteed only when the touched supports are disjoint.
    pub fn commutes_with(&self, other: &Self) -> bool {
        self.support.is_disjoint(&other.support)
    }

    /// Explicit ordered composition `self ∘ other` (apply `other`, then `self`).
    pub fn compose(&self, other: &Self) -> Composition {
        Composition {
            first: self.clone(),
            second: other.clone(),
        }
    }

    pub fn apply_label(&self, label: &str) -> String {
        match &self.op {
            TransformOp::ReplaceLabel { from, to } => label.replace(from, to),
            TransformOp::IncrementMarker { marker, delta } => {
                let Some(at) = label.find(marker) else {
                    return label.to_string();
                };
                let start = at + marker.len();
                let digits_end = label[start..]
                    .find(|ch: char| !ch.is_ascii_digit())
                    .map(|offset| start + offset)
                    .unwrap_or(label.len());
                if digits_end == start {
                    return label.to_string();
                }
                let Ok(number) = label[start..digits_end].parse::<i64>() else {
                    return label.to_string();
                };
                format!(
                    "{}{}{}",
                    &label[..start],
                    number + delta,
                    &label[digits_end..]
                )
            }
        }
    }

    pub fn apply_cell(&self, cell: &Cell) -> Cell {
        let mut out = cell.clone();
        out.label = self.apply_label(&cell.label);
        out
    }

    pub fn apply_event(&self, event: &FieldEvent) -> FieldEvent {
        let mut out = event.clone();
        match &mut out {
            FieldEvent::Observe { cell }
            | FieldEvent::Admit { cell, .. }
            | FieldEvent::Enfold { cell, .. } => {
                *cell = self.apply_cell(cell);
            }
            FieldEvent::Retract { .. } => {}
        }
        out
    }

    pub fn apply_events(&self, events: &[FieldEvent]) -> Vec<FieldEvent> {
        events.iter().map(|event| self.apply_event(event)).collect()
    }
}

/// Ordered composition `first ∘ second`: apply `second`, then `first`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composition {
    pub first: Transform,
    pub second: Transform,
}

impl Composition {
    pub fn apply_event(&self, event: &FieldEvent) -> FieldEvent {
        let after_second = self.second.apply_event(event);
        self.first.apply_event(&after_second)
    }

    pub fn apply_events(&self, events: &[FieldEvent]) -> Vec<FieldEvent> {
        events.iter().map(|event| self.apply_event(event)).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeneratorRefusal {
    OverGenerated { key: String },
    UnderGenerated { key: String },
    DigestMismatch { expected: String, actual: String },
    BoundExceeded { iterations: usize, cap: usize },
}

/// Exact certificate: `target = Σₙ aₙ Tⁿ ρ₀ + residual`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorCertificate {
    pub transform: Transform,
    pub seed: Vec<FieldEvent>,
    /// Iterate n -> multiplicity aₙ (zero coefficients omitted).
    pub multiplicities: BTreeMap<usize, usize>,
    pub residual: Vec<FieldEvent>,
}

impl GeneratorCertificate {
    pub fn multiplicity_total(&self) -> usize {
        self.multiplicities.values().sum()
    }

    /// Model cost: one generator plus coefficients plus explicit residual.
    pub fn compressed_cost(&self) -> usize {
        1 + self.multiplicity_total() + self.residual.len()
    }

    pub fn gain(&self, target: &[FieldEvent]) -> isize {
        target.len() as isize - self.compressed_cost() as isize
    }

    pub fn verify(&self, target: &[FieldEvent]) -> Result<(), GeneratorRefusal> {
        let mut generated = Vec::new();
        let mut current = self.seed.clone();
        let max_iteration = self.multiplicities.keys().copied().max().unwrap_or(0);
        for iteration in 0..=max_iteration {
            if let Some(count) = self.multiplicities.get(&iteration) {
                for _ in 0..*count {
                    generated.extend(current.clone());
                }
            }
            if iteration < max_iteration {
                current = self.transform.apply_events(&current);
            }
        }
        let mut all = generated.clone();
        all.extend(self.residual.iter().cloned());
        let all_counts = event_multiset(&all);
        let target_counts = event_multiset(target);
        for (key, count) in &all_counts {
            let expected = target_counts.get(key).copied().unwrap_or(0);
            if *count > expected {
                return Err(GeneratorRefusal::OverGenerated { key: key.clone() });
            }
        }
        for (key, count) in &target_counts {
            let actual = all_counts.get(key).copied().unwrap_or(0);
            if actual < *count {
                return Err(GeneratorRefusal::UnderGenerated { key: key.clone() });
            }
        }
        let expected = Field::replay(target).digest();
        let actual = Field::replay(&all).digest();
        if expected != actual {
            return Err(GeneratorRefusal::DigestMismatch { expected, actual });
        }
        Ok(())
    }
}

fn event_identity(event: &FieldEvent) -> String {
    match event {
        FieldEvent::Observe { cell } => format!("observe|{}", cell.key()),
        FieldEvent::Admit { cell, law } => format!("admit|{}|{law}", cell.key()),
        FieldEvent::Enfold {
            cell,
            law,
            premises,
        } => format!("enfold|{}|{law}|{}", cell.key(), premises.join(",")),
        FieldEvent::Retract { cell, reason } => format!("retract|{cell}|{reason}"),
    }
}

fn event_multiset(events: &[FieldEvent]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for event in events {
        *counts.entry(event_identity(event)).or_insert(0) += 1;
    }
    counts
}

fn take_copies(remaining: &mut Vec<FieldEvent>, current: &[FieldEvent]) -> usize {
    if current.is_empty() {
        return 0;
    }
    let current_counts = event_multiset(current);
    let remaining_counts = event_multiset(remaining);
    let mut copies = usize::MAX;
    for (key, count) in &current_counts {
        let available = remaining_counts.get(key).copied().unwrap_or(0);
        if available < *count {
            return 0;
        }
        copies = copies.min(available / count);
    }
    if copies == usize::MAX || copies == 0 {
        return 0;
    }
    let mut need: BTreeMap<String, usize> = current_counts
        .iter()
        .map(|(key, count)| (key.clone(), count * copies))
        .collect();
    let mut keep = Vec::with_capacity(remaining.len());
    for event in remaining.drain(..) {
        let key = event_identity(&event);
        if let Some(remaining_need) = need.get_mut(&key)
            && *remaining_need > 0
        {
            *remaining_need -= 1;
            continue;
        }
        keep.push(event);
    }
    *remaining = keep;
    copies
}

pub fn decompose(
    seed: &[FieldEvent],
    transform: &Transform,
    target: &[FieldEvent],
    max_iterations: usize,
) -> Result<GeneratorCertificate, GeneratorRefusal> {
    if max_iterations > 64 {
        return Err(GeneratorRefusal::BoundExceeded {
            iterations: max_iterations,
            cap: 64,
        });
    }
    let mut remaining = target.to_vec();
    let mut multiplicities = BTreeMap::new();
    let mut current = seed.to_vec();
    for iteration in 0..=max_iterations {
        let copies = take_copies(&mut remaining, &current);
        if copies > 0 {
            multiplicities.insert(iteration, copies);
        }
        let next = transform.apply_events(&current);
        if next == current {
            break;
        }
        current = next;
    }
    let certificate = GeneratorCertificate {
        transform: transform.clone(),
        seed: seed.to_vec(),
        multiplicities,
        residual: remaining,
    };
    certificate.verify(target)?;
    Ok(certificate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(label: &str) -> Cell {
        Cell::new(vec!["item".to_string()], label)
    }

    fn observe(label: &str) -> FieldEvent {
        FieldEvent::Observe { cell: cell(label) }
    }

    fn marker_transform(delta: i64, support: &str) -> Transform {
        Transform::new(
            "renumber",
            TransformOp::IncrementMarker {
                marker: "#".to_string(),
                delta,
            },
            [support.to_string()],
        )
    }

    #[test]
    fn overlapping_transforms_do_not_commute_while_disjoint_supports_do() {
        let increment = marker_transform(1, "src/a.rs");
        let replace = Transform::new(
            "replace-2",
            TransformOp::ReplaceLabel {
                from: "item#2".to_string(),
                to: "done#2".to_string(),
            },
            ["src/a.rs".to_string()],
        );
        assert!(!increment.commutes_with(&replace));
        let seed = observe("item#1");
        let increment_then_replace = increment.compose(&replace).apply_event(&seed);
        let replace_then_increment = replace.compose(&increment).apply_event(&seed);
        assert_ne!(increment_then_replace, replace_then_increment);
        let disjoint = marker_transform(1, "src/b.rs");
        assert!(increment.commutes_with(&disjoint));
        assert_eq!(
            increment.compose(&disjoint).apply_event(&seed),
            disjoint.compose(&increment).apply_event(&seed)
        );
    }

    #[test]
    fn generated_blocks_decompose_into_generator_plus_coefficients() {
        let transform = marker_transform(1, "generated");
        let seed = vec![observe("step#1"), observe("test#1"), observe("state#1")];
        let mut target = Vec::new();
        for index in 1..=4 {
            target.push(observe(&format!("step#{index}")));
            target.push(observe(&format!("test#{index}")));
            target.push(observe(&format!("state#{index}")));
        }
        let certificate = decompose(&seed, &transform, &target, 16).unwrap();
        assert!(certificate.residual.is_empty());
        assert_eq!(certificate.multiplicity_total(), 4);
        assert_eq!(certificate.compressed_cost(), 5);
        assert!(certificate.gain(&target) > 0);
        assert!(certificate.verify(&target).is_ok());

        // Over-generation is refused: a fifth block is not in the target.
        let mut tampered = certificate.clone();
        tampered.multiplicities.insert(4, 1);
        assert!(matches!(
            tampered.verify(&target),
            Err(GeneratorRefusal::OverGenerated { .. })
        ));
        // Under-generation (dropping a residual/generated block) is refused too.
        let shortened = &target[..9];
        assert!(matches!(
            certificate.verify(shortened),
            Err(GeneratorRefusal::OverGenerated { .. }
                | GeneratorRefusal::UnderGenerated { .. }
                | GeneratorRefusal::DigestMismatch { .. })
        ));
    }

    #[test]
    fn hand_minimised_prose_keeps_high_residual_and_negative_gain() {
        let transform = marker_transform(1, "prose");
        let seed = vec![observe("Observation never upgrades.")];
        let target = vec![
            observe("Observation never upgrades."),
            observe("Rely on attested spans."),
            observe("A decline is not a fix."),
        ];
        let certificate = decompose(&seed, &transform, &target, 16).unwrap();
        assert_eq!(certificate.residual.len(), 2);
        assert!(certificate.gain(&target) <= 0, "no fake compression");
        assert!(certificate.verify(&target).is_ok());
    }

    #[test]
    fn marker_transform_is_deterministic() {
        let transform = marker_transform(2, "region");
        assert_eq!(transform.apply_label("step#3:body"), "step#5:body");
        assert_eq!(transform.apply_label("no-number#"), "no-number#");
        assert_eq!(transform.apply_label("plain"), "plain");
    }
}
