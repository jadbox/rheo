//! V26.5: Contact matrix locality and curvature horizon.
//!
//! Bohm & Hiley (§15.10): `C_ij` expresses local contact; a matrix reducible
//! to disjoint local blocks is locally explicate, while cyclic cross-region
//! contact that cannot be flattened is curvature — a horizon where unfolding
//! stops with a named obstruction rather than a forced answer.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContactMatrix {
    regions: BTreeSet<String>,
    /// Transform id -> regions whose unfoldings it constrains.
    transforms: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Locality {
    Explicate {
        components: Vec<BTreeSet<String>>,
    },
    Curvature {
        cycle: Vec<String>,
        components: Vec<BTreeSet<String>>,
    },
}

impl ContactMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_contact(&mut self, transform: impl Into<String>, region: impl Into<String>) {
        let region = region.into();
        self.regions.insert(region.clone());
        self.transforms
            .entry(transform.into())
            .or_default()
            .insert(region);
    }

    pub fn regions(&self) -> &BTreeSet<String> {
        &self.regions
    }

    /// Undirected region-contact edges induced by shared transforms.
    pub fn edges(&self) -> BTreeSet<(String, String)> {
        let mut edges = BTreeSet::new();
        for regions in self.transforms.values() {
            let list: Vec<&String> = regions.iter().collect();
            for (index, left) in list.iter().enumerate() {
                for right in list.iter().skip(index + 1) {
                    let (a, b) = if left <= right {
                        ((*left).clone(), (*right).clone())
                    } else {
                        ((*right).clone(), (*left).clone())
                    };
                    edges.insert((a, b));
                }
            }
        }
        edges
    }

    pub fn adjacency(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = self
            .regions
            .iter()
            .map(|region| (region.clone(), BTreeSet::new()))
            .collect();
        for (left, right) in self.edges() {
            adjacency
                .entry(left.clone())
                .or_default()
                .insert(right.clone());
            adjacency.entry(right).or_default().insert(left);
        }
        adjacency
    }

    /// Connected region components; each disjoint block is an independent
    /// locally explicate module.
    pub fn components(&self) -> Vec<BTreeSet<String>> {
        let adjacency = self.adjacency();
        let mut seen = BTreeSet::new();
        let mut components = Vec::new();
        for region in &self.regions {
            if !seen.insert(region.clone()) {
                continue;
            }
            let mut stack = vec![region.clone()];
            let mut component = BTreeSet::new();
            while let Some(current) = stack.pop() {
                if !component.insert(current.clone()) {
                    continue;
                }
                if let Some(neighbors) = adjacency.get(&current) {
                    for neighbor in neighbors {
                        if !component.contains(neighbor) {
                            stack.push(neighbor.clone());
                        }
                    }
                }
            }
            seen.extend(component.iter().cloned());
            components.push(component);
        }
        components.sort_by(|left, right| {
            left.iter()
                .next()
                .cmp(&right.iter().next())
                .then_with(|| left.len().cmp(&right.len()))
        });
        components
    }

    /// Find one irreducible cross-region contact cycle, if any.
    pub fn find_cycle(&self) -> Option<Vec<String>> {
        let adjacency = self.adjacency();
        let mut visited = BTreeSet::new();
        for start in &self.regions {
            if visited.contains(start) {
                continue;
            }
            let mut parent: BTreeMap<String, Option<String>> = BTreeMap::new();
            let mut depth: BTreeMap<String, usize> = BTreeMap::new();
            parent.insert(start.clone(), None);
            depth.insert(start.clone(), 0);
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(start.clone());
            while let Some(current) = queue.pop_front() {
                visited.insert(current.clone());
                let current_depth = depth[&current];
                if let Some(neighbors) = adjacency.get(&current) {
                    for neighbor in neighbors {
                        if neighbor == &current {
                            continue;
                        }
                        if !depth.contains_key(neighbor) {
                            depth.insert(neighbor.clone(), current_depth + 1);
                            parent.insert(neighbor.clone(), Some(current.clone()));
                            queue.push_back(neighbor.clone());
                        } else if parent.get(&current).and_then(Option::as_ref) != Some(neighbor) {
                            // Reconstruct the cycle: walk both nodes to their lowest common ancestor.
                            let mut left_path = vec![current.clone()];
                            let mut right_path = vec![neighbor.clone()];
                            let mut left = current.clone();
                            let mut right = neighbor.clone();
                            while depth[&left] > depth[&right] {
                                left = parent[&left].clone().unwrap_or_else(|| left.clone());
                                left_path.push(left.clone());
                            }
                            while depth[&right] > depth[&left] {
                                right = parent[&right].clone().unwrap_or_else(|| right.clone());
                                right_path.push(right.clone());
                            }
                            while left != right {
                                left = parent[&left].clone().unwrap_or_else(|| left.clone());
                                right = parent[&right].clone().unwrap_or_else(|| right.clone());
                                left_path.push(left.clone());
                                right_path.push(right.clone());
                            }
                            let mut cycle = left_path;
                            right_path.pop(); // drop duplicate common ancestor
                            right_path.reverse();
                            cycle.extend(right_path);
                            cycle.push(current.clone());
                            return Some(cycle);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn classify(&self) -> Locality {
        let components = self.components();
        if let Some(cycle) = self.find_cycle() {
            Locality::Curvature { cycle, components }
        } else {
            Locality::Explicate { components }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_contact_blocks_are_locally_explicate_modules() {
        let mut matrix = ContactMatrix::new();
        matrix.add_contact("t_ab", "A");
        matrix.add_contact("t_ab", "B");
        matrix.add_contact("t_cd", "C");
        matrix.add_contact("t_cd", "D");
        match matrix.classify() {
            Locality::Explicate { components } => {
                assert_eq!(components.len(), 2);
                assert!(components.contains(&BTreeSet::from(["A".to_string(), "B".to_string()])));
                assert!(components.contains(&BTreeSet::from(["C".to_string(), "D".to_string()])));
            }
            other => panic!("expected explicate blocks, got {other:?}"),
        }
    }

    #[test]
    fn cyclic_cross_region_contact_is_a_named_curvature_horizon() {
        let mut matrix = ContactMatrix::new();
        matrix.add_contact("t_ab", "A");
        matrix.add_contact("t_ab", "B");
        matrix.add_contact("t_bc", "B");
        matrix.add_contact("t_bc", "C");
        matrix.add_contact("t_ca", "C");
        matrix.add_contact("t_ca", "A");
        match matrix.classify() {
            Locality::Curvature { cycle, components } => {
                assert_eq!(components.len(), 1);
                assert!(cycle.len() >= 4, "closed cycle: {cycle:?}");
                assert_eq!(cycle.first(), cycle.last());
                let unique: BTreeSet<&String> = cycle.iter().collect();
                assert_eq!(unique.len(), 3, "A, B, C cycle: {cycle:?}");
            }
            other => panic!("expected curvature horizon, got {other:?}"),
        }
    }

    #[test]
    fn a_tree_of_contacts_is_explicate_not_curved() {
        let mut matrix = ContactMatrix::new();
        matrix.add_contact("t_ab", "A");
        matrix.add_contact("t_ab", "B");
        matrix.add_contact("t_bc", "B");
        matrix.add_contact("t_bc", "C");
        assert!(matches!(matrix.classify(), Locality::Explicate { .. }));
        assert!(matrix.find_cycle().is_none());
        assert_eq!(matrix.regions().len(), 3);
    }
}
