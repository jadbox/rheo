//! V26.3: Interference pruning and irreversible narrowing.
//!
//! Bohm & Hiley (§15.7, §5.2): a flat frontier bag is a classical mixed state.
//! Here candidate derivations carry `(derivation_path, context_constraint)`
//! pairs; conflicting constraints cancel before unfolding/codegen, mutually
//! exclusive surviving paths are reported as `Interfering` rather than
//! committed, oracle-narrowed paths become irreversibly `Inactive` for the
//! same attested context digest, and caches/summaries/BM25 stay `Passive`
//! (never causal).

use std::collections::{BTreeMap, BTreeSet};

/// One candidate derivation path and its demanded context constraints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidatePath {
    pub id: String,
    pub constraints: BTreeMap<String, String>,
    pub passive: bool,
}

impl CandidatePath {
    pub fn new(id: impl Into<String>, constraints: BTreeMap<String, String>) -> Self {
        Self {
            id: id.into(),
            constraints,
            passive: false,
        }
    }

    /// A passive projection (cache/summary/BM25). It is retained for inspection
    /// but never enters the active or causal set.
    pub fn passive(id: impl Into<String>, constraints: BTreeMap<String, String>) -> Self {
        Self {
            id: id.into(),
            constraints,
            passive: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathState {
    Active,
    Interfering,
    Inactive { reason: String },
    Passive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPath {
    pub id: String,
    pub state: PathState,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolution {
    pub active: Vec<String>,
    pub interfering: Vec<String>,
    pub inactive: Vec<String>,
    pub passive: Vec<String>,
    pub states: Vec<ResolvedPath>,
}

impl Resolution {
    /// Only active paths may be causal; interfering/inactive/passive never are.
    pub fn causal_candidates(&self) -> &[String] {
        &self.active
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InterferenceField {
    paths: Vec<CandidatePath>,
    /// Narrowed path id -> (reason, attested context digest).
    narrowings: BTreeMap<String, (String, String)>,
}

impl InterferenceField {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, path: CandidatePath) {
        self.paths.push(path);
    }

    pub fn paths(&self) -> &[CandidatePath] {
        &self.paths
    }

    /// Record an irreversible oracle/compiler/test narrowing for a path under
    /// one attested context digest.
    pub fn narrow(&mut self, id: &str, reason: impl Into<String>, context_digest: &str) {
        if self.paths.iter().any(|path| path.id == id) {
            self.narrowings
                .insert(id.to_string(), (reason.into(), context_digest.to_string()));
        }
    }

    /// Resolve all paths against attested constraints and the current context
    /// digest. Contradicted paths are cancelled; mutually exclusive surviving
    /// paths stay `Interfering` and are not committed; a narrowed path stays
    /// inactive for the same digest.
    pub fn resolve(&self, facts: &BTreeMap<String, String>, context_digest: &str) -> Resolution {
        let mut resolution = Resolution::default();
        let mut surviving: Vec<&CandidatePath> = Vec::new();
        for path in &self.paths {
            if path.passive {
                resolution.passive.push(path.id.clone());
                resolution.states.push(ResolvedPath {
                    id: path.id.clone(),
                    state: PathState::Passive,
                });
                continue;
            }
            if let Some((reason, digest)) = self.narrowings.get(&path.id)
                && digest == context_digest
            {
                resolution.inactive.push(path.id.clone());
                resolution.states.push(ResolvedPath {
                    id: path.id.clone(),
                    state: PathState::Inactive {
                        reason: reason.clone(),
                    },
                });
                continue;
            }
            if path
                .constraints
                .iter()
                .any(|(key, value)| facts.get(key).is_some_and(|actual| actual != value))
            {
                resolution.inactive.push(path.id.clone());
                resolution.states.push(ResolvedPath {
                    id: path.id.clone(),
                    state: PathState::Inactive {
                        reason: "constraint contradicts attested context".to_string(),
                    },
                });
                continue;
            }
            surviving.push(path);
        }

        let mut conflicting: BTreeSet<String> = BTreeSet::new();
        for (index, left) in surviving.iter().enumerate() {
            for right in surviving.iter().skip(index + 1) {
                if paths_conflict(left, right) {
                    conflicting.insert(left.id.clone());
                    conflicting.insert(right.id.clone());
                }
            }
        }
        let mut active_paths = Vec::new();
        for path in surviving {
            if conflicting.contains(&path.id) {
                resolution.interfering.push(path.id.clone());
                resolution.states.push(ResolvedPath {
                    id: path.id.clone(),
                    state: PathState::Interfering,
                });
            } else {
                active_paths.push(path.id.clone());
                resolution.states.push(ResolvedPath {
                    id: path.id.clone(),
                    state: PathState::Active,
                });
            }
        }
        resolution.active = active_paths;
        resolution
    }
}

fn paths_conflict(left: &CandidatePath, right: &CandidatePath) -> bool {
    left.constraints.iter().any(|(key, value)| {
        right
            .constraints
            .get(key)
            .is_some_and(|other| other != value)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constraints(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn mutually_exclusive_paths_stay_interfering_not_flat_frontier() {
        let mut field = InterferenceField::new();
        field.add(CandidatePath::new(
            "cache-ttl",
            constraints(&[("cache", "on"), ("ttl", "60")]),
        ));
        field.add(CandidatePath::new(
            "cache-zero",
            constraints(&[("cache", "on"), ("ttl", "0")]),
        ));
        assert_eq!(field.paths().len(), 2);
        let resolution = field.resolve(&BTreeMap::new(), "ctx-1");
        assert!(resolution.active.is_empty());
        assert_eq!(resolution.interfering.len(), 2);
        assert!(resolution.causal_candidates().is_empty());
    }

    #[test]
    fn contradicted_path_cancels_and_compatible_path_is_active() {
        let mut field = InterferenceField::new();
        field.add(CandidatePath::new(
            "bad",
            constraints(&[("freshness", "off")]),
        ));
        field.add(CandidatePath::new(
            "good",
            constraints(&[("freshness", "strict")]),
        ));
        let facts = constraints(&[("freshness", "strict")]);
        let resolution = field.resolve(&facts, "ctx-1");
        assert_eq!(resolution.active, vec!["good".to_string()]);
        assert!(resolution.inactive.contains(&"bad".to_string()));
    }

    #[test]
    fn oracle_narrowing_is_irreversible_until_context_digest_changes() {
        let mut field = InterferenceField::new();
        field.add(CandidatePath::new(
            "candidate",
            constraints(&[("cache", "on")]),
        ));
        let facts = constraints(&[("cache", "on")]);
        assert_eq!(field.resolve(&facts, "ctx-1").active.len(), 1);
        field.narrow("candidate", "stale cache oracle failed", "ctx-1");
        let same = field.resolve(&facts, "ctx-1");
        assert!(same.active.is_empty());
        assert!(same.inactive.contains(&"candidate".to_string()));
        let changed = field.resolve(&facts, "ctx-2");
        assert_eq!(changed.active, vec!["candidate".to_string()]);
    }

    #[test]
    fn passive_projection_never_becomes_causal() {
        let mut field = InterferenceField::new();
        field.add(CandidatePath::passive(
            "bm25",
            constraints(&[("cache", "on")]),
        ));
        field.add(CandidatePath::new(
            "proof-path",
            constraints(&[("cache", "off")]),
        ));
        let resolution = field.resolve(&BTreeMap::new(), "ctx-1");
        assert_eq!(resolution.passive, vec!["bm25".to_string()]);
        assert_eq!(resolution.active, vec!["proof-path".to_string()]);
        assert!(!resolution.causal_candidates().contains(&"bm25".to_string()));
    }
}
