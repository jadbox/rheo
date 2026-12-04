//! The live oracle: a rewrite is accepted only when a deterministic
//! differential grid distinguishes it from every seeded behavioral mutant.
//!
//! The argmin law is the first witness. The reference is
//! `first(sort_by(xs, key))`; the candidate is `argmin(xs, key)`. The grid
//! enumerates every list of length 0..=4 over three keys (121 cases), so the
//! empty case and the duplicate-key tie are both present. A candidate that
//! agrees on all 121 cases is `Live`; a seeded mutant that differs on one is
//! `UnknownWeakOracle` and the rewrite is refused.
//!
//! This is a behavioral oracle for one law, not a general test synthesizer.

/// One element: the key the law sorts by and a source-order tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub key: i64,
    pub tag: usize,
}

/// The verdict a rewrite needs before it is applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OracleVerdict {
    /// The candidate agreed with the reference on every grid case.
    Live { checked: usize },
    /// A seeded mutant survived, or the candidate disagreed: refuse.
    UnknownWeakOracle { reason: String },
}

/// A realization of the law: a collection to its first minimum.
pub type Realization = fn(&[Item]) -> Option<Item>;

/// The reference: a stable sort by key, then the first element.
pub fn sort_then_first(items: &[Item]) -> Option<Item> {
    let mut sorted = items.to_vec();
    sorted.sort_by_key(|item| item.key);
    sorted.first().copied()
}

/// The candidate: one scan, first minimum. The loop is deliberate: the
/// code-prose reader refuses it rather than re-emitting a different chain, so
/// the workspace explanation gate sees a named refusal, not a wrong.
pub fn argmin(items: &[Item]) -> Option<Item> {
    let mut best: Option<Item> = None;
    for item in items {
        if best.is_none_or(|current| item.key < current.key) {
            best = Some(*item);
        }
    }
    best
}

/// Every list of length 0..=4 over keys {0, 1, 2}; the tag is the index.
pub fn grid() -> Vec<Vec<Item>> {
    let mut out = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..4 {
        let mut next = Vec::new();
        for prefix in &frontier {
            for key in 0..3 {
                let mut list = prefix.clone();
                list.push(Item {
                    key,
                    tag: list.len(),
                });
                next.push(list);
            }
        }
        out.extend(next.iter().cloned());
        frontier = next;
    }
    out
}

/// The oracle: `Live` iff the candidate agrees with the reference on every
/// grid case; otherwise the first disagreement is the named weakness.
pub fn oracle(candidate: Realization) -> OracleVerdict {
    let grid = grid();
    for case in &grid {
        let want = sort_then_first(case);
        let got = candidate(case);
        if want != got {
            return OracleVerdict::UnknownWeakOracle {
                reason: format!("a case differs: {case:?} wants {want:?}, got {got:?}"),
            };
        }
    }
    OracleVerdict::Live {
        checked: grid.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last_tie(items: &[Item]) -> Option<Item> {
        items.iter().rev().min_by_key(|item| item.key).copied()
    }

    fn max(items: &[Item]) -> Option<Item> {
        items.iter().max_by_key(|item| item.key).copied()
    }

    fn empty_sentinel(items: &[Item]) -> Option<Item> {
        if items.is_empty() {
            Some(Item { key: 0, tag: 0 })
        } else {
            argmin(items)
        }
    }

    fn reverse_stable(items: &[Item]) -> Option<Item> {
        let mut sorted = items.to_vec();
        sorted.sort_by_key(|item| item.key);
        sorted.last().copied()
    }

    #[test]
    fn the_argmin_law_is_live() {
        assert_eq!(
            oracle(argmin),
            OracleVerdict::Live {
                checked: grid().len()
            }
        );
    }

    #[test]
    fn every_seeded_mutant_dies() {
        for (name, mutant) in [
            ("last_tie", last_tie as Realization),
            ("max", max as Realization),
            ("empty_sentinel", empty_sentinel as Realization),
            ("reverse_stable", reverse_stable as Realization),
        ] {
            let verdict = oracle(mutant);
            assert!(
                matches!(verdict, OracleVerdict::UnknownWeakOracle { .. }),
                "{name} survived: {verdict:?}"
            );
        }
    }

    #[test]
    fn a_weak_oracle_names_its_first_difference() {
        let verdict = oracle(max);
        let OracleVerdict::UnknownWeakOracle { reason } = verdict else {
            panic!("a max is not the minimum");
        };
        assert!(reason.contains("wants"), "{reason}");
        assert!(reason.contains("got"), "{reason}");
    }

    #[test]
    fn the_grid_holds_the_empty_and_duplicate_cases() {
        let grid = grid();
        assert!(grid.iter().any(Vec::is_empty));
        assert!(
            grid.iter()
                .any(|case| { case.len() >= 2 && case[0].key == case[1].key })
        );
        assert_eq!(grid.len(), 121);
    }
}
