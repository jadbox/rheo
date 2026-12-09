//! Closure is idempotent: closing an already-closed set adds no distinction.
//!
//! The twelfth-law draft held *observation is idempotent* as a thirteenth
//! candidate, asking whether it is a corollary of closure rather than a law of
//! its own. A closure that is the least fixpoint of its rules answers yes: every
//! atom the rules can derive is already in the complex, so feeding the closure
//! back through the same rules derives nothing new. This test closes a chain,
//! re-states **every** closed atom as a fact, closes again, and requires the
//! atom set to be unchanged — the corollary, measured.

use rheo_reason::{evaluate, parse_program};
use std::collections::BTreeSet;

/// A three-level chain: the rule composes `is_a` transitively, so the closure
/// holds the stated edges plus the derived shortcuts.
const CHAIN: &str = r#"
    sort entity.
    pred is_a(entity, entity).
    pred alive(entity).
    fact @src("a") is_a(dog, mammal).
    fact @src("b") is_a(mammal, animal).
    fact @src("c") is_a(animal, organism).
    fact @src("d") alive(dog).
    rule @src("r") is_a(?x, ?z) :- is_a(?x, ?y), is_a(?y, ?z).
"#;

fn closed_keys(text: &str) -> BTreeSet<String> {
    let knowledge = evaluate(&parse_program(text).expect("program parses")).expect("evaluates");
    knowledge.complex.iter().map(|(atom, _)| atom.key()).collect()
}

#[test]
fn re_closing_a_closed_set_adds_no_distinction() {
    let once = closed_keys(CHAIN);
    // The stated chain is four atoms; the closure adds the two shortcuts.
    assert!(once.len() > 4, "the rule derived no shortcut: {once:?}");
    assert!(once.contains("is_a(dog,animal)"));
    assert!(once.contains("is_a(dog,organism)"));

    // Every closed atom becomes a fact; the same rule re-derives nothing new.
    let mut restated = String::from(
        "sort entity.\n\
         pred is_a(entity, entity).\n\
         pred alive(entity).\n\
         rule @src(\"r\") is_a(?x, ?z) :- is_a(?x, ?y), is_a(?y, ?z).\n",
    );
    for key in &once {
        restated.push_str(&format!("fact @src(\"closed\") {key}.\n"));
    }
    let twice = closed_keys(&restated);

    assert_eq!(
        once, twice,
        "closure is not idempotent: the second close changed the atom set"
    );
}
