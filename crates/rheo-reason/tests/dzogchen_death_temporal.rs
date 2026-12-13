//! P3: the death process as a state change over the discourse clock.
//! Before the boundary the yogi is alive; at the boundary the body dissolves
//! and liberation begins. The interval boundary is not a contradiction.
#![cfg(feature = "derived-gold")]

mod common;

use common::gold::atom;
use rheo_reason::{Answer, Tier, evaluate, parse_program};

const SOURCE: &str = include_str!("gold/dzogchen-death-temporal.rhl");

#[test]
fn death_is_a_boundary_not_a_contradiction() {
    let program = parse_program(SOURCE).expect("temporal death fixture parses");
    let knowledge = evaluate(&program).expect("temporal death fixture evaluates");
    let before = program.span_order("dz:p53").expect("p53 order");
    let boundary = program.span_order("dz:p54").expect("p54 order");
    let after = program.span_order("dz:p55").expect("p55 order");

    let alive = atom("alive(yogi)");
    let body = atom("mortal_body(yogi)");
    let dissolves = atom("dissolves(yogi)");
    let liberated = atom("liberated(yogi)");
    let intermediate = atom("intermediate(yogi)");
    let freed = atom("freed(yogi)");

    for query in [&alive, &body] {
        assert!(matches!(
            knowledge.answer_at(query, before),
            Answer::Proven {
                tier: Tier::Observed,
                ..
            }
        ));
        assert!(matches!(
            knowledge.answer_at(query, boundary),
            Answer::Unknown { .. }
        ));
    }
    for query in [&dissolves, &liberated, &intermediate] {
        assert!(matches!(
            knowledge.answer_at(query, before),
            Answer::Unknown { .. }
        ));
        assert!(matches!(
            knowledge.answer_at(query, boundary),
            Answer::Proven {
                tier: Tier::Observed,
                ..
            }
        ));
    }
    assert!(matches!(
        knowledge.answer_at(&freed, before),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer_at(&freed, boundary),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer_at(&liberated, after),
        Answer::Unknown { .. }
    ));

    let interval = knowledge
        .complex
        .interval_at(&freed, boundary)
        .expect("freed interval");
    assert_eq!(interval.start_order(), boundary);
    assert_eq!(interval.end_order(), after);
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "state change is not a contradiction"
    );
    println!(
        "dzogchen death temporal: before=alive+boundary=dissolves+liberated+intermediate \
         freed@boundary=inferred contradictions=0"
    );
}

#[test]
fn certificate_carries_the_interval() {
    let program = parse_program(SOURCE).expect("temporal death fixture parses");
    let knowledge = evaluate(&program).expect("temporal death fixture evaluates");
    let encoded = rheo_reason::rheom::write_rheom(&knowledge).expect("certificate writes");
    let decoded = rheo_reason::rheom::parse_rheom(&encoded).expect("certificate parses");
    decoded.verify().expect("certificate verifies");
    let freed = atom("freed(yogi)");
    let boundary = program.span_order("dz:p54").expect("p54 order");
    let interval = decoded
        .knowledge
        .complex
        .interval_at(&freed, boundary)
        .expect("freed interval survives the certificate");
    assert_eq!(interval.start_order(), boundary);
    println!(
        "dzogchen death temporal certificate: facts={} proof_nodes={} verify=ok",
        decoded.knowledge.stats.facts,
        decoded.knowledge.proofs.len()
    );
}
