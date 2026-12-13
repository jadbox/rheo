#![cfg(feature = "derived-gold")]
use rheo_reason::{
    Answer, Compaction, GroundAtom, Tier, evaluate, evaluate_with, ground, parse_atom,
    parse_program,
};
use std::collections::BTreeMap;

const HTML5_A: &str = include_str!("gold/html5-a.rhl");

fn query(input: &str) -> GroundAtom {
    let atom = parse_atom(input).unwrap();
    ground(&atom, &BTreeMap::new()).unwrap()
}

#[test]
fn html5_anchor_fragment() {
    let program = parse_program(HTML5_A).unwrap();
    let knowledge = evaluate(&program).unwrap();
    let raw = evaluate_with(&program, Compaction::Off).unwrap();
    assert_eq!(knowledge.state_hash(), raw.state_hash());
    assert_eq!(knowledge.pointwise_hash(), raw.pointwise_hash());
    assert_eq!(knowledge.stats.observed, 8);
    assert_eq!(knowledge.stats.inferred, 2);

    for (input, expected) in [
        ("link_element(a)", Tier::Inferred),
        ("interactive_element(a)", Tier::Inferred),
        ("attr(a, href)", Tier::Observed),
    ] {
        match knowledge.answer(&query(input)) {
            Answer::Proven { tier, .. } => assert_eq!(tier, expected, "{input}"),
            other => panic!("expected `{input}` to be proven, got {other:?}"),
        }
    }

    assert!(matches!(
        knowledge.answer(&query("link_element(abbr)")),
        Answer::Unknown { .. }
    ));
}
