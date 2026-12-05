//! The join theory's real witness: the nested equi-join from
//! `dzogchen_composition.rs:146-153`, extracted into a pure helper with a
//! covering test. The engine's `cegis::join_site` carries the plan and the six
//! obligations; `rheo-rust/tests/text_oracle.rs` carries the compiled grid.

use std::collections::BTreeSet;

/// The original test body, unchanged in shape: a held claim is orphaned when
/// no scope licenses the (argument, scope) pair that asserts it.
fn count_orphaned_holds(
    holds: &[(String, String)],
    asserts: &[(String, String)],
    scopes: &BTreeSet<(String, String)>,
) -> usize {
    let mut orphaned = 0;
    for (scope, claim) in holds {
        for (argument, asserted_claim) in asserts {
            if asserted_claim == claim && !scopes.contains(&(argument.clone(), scope.clone())) {
                orphaned += 1;
            }
        }
    }
    orphaned
}

#[test]
fn count_orphaned_holds_counts_only_unlicensed_pairs() {
    let holds = vec![
        ("s1".to_string(), "c1".to_string()),
        ("s2".to_string(), "c2".to_string()),
    ];
    let asserts = vec![
        ("a1".to_string(), "c1".to_string()),
        ("a2".to_string(), "c2".to_string()),
        ("a3".to_string(), "c3".to_string()),
    ];
    let mut scopes = BTreeSet::new();
    // Neither hold is licensed: (a1,s1) and (a2,s2) are both orphans.
    assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 2);
    scopes.insert(("a1".to_string(), "s1".to_string()));
    assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 1);
    scopes.insert(("a2".to_string(), "s2".to_string()));
    assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 0);
}
