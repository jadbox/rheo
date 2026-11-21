//! R2 unit propagation: lift ground observed body literals out of the join.
//!
//! The gate is measured on a rule-heavy fixture:
//!
//! - closure pointwise hash unchanged;
//! - a proof step for every propagated fact, with the guard premises present;
//! - no tier upgrade: a ground *inferred* literal is not lifted;
//! - at least a 2x reduction in materialized join nodes.

use rheo_reason::rheom::verify_certificate;
use rheo_reason::{
    Answer, Compaction, Knowledge, Propagation, Support, Tier, evaluate_with_plan, ground,
    parse_atom, parse_program,
};
use std::collections::{BTreeMap, BTreeSet};

const SEEDS: usize = 64;
const GATES: usize = 8;
const OPEN_RULES: usize = 32;

fn atom(query: &str) -> rheo_reason::GroundAtom {
    ground(&parse_atom(query).expect("query parses"), &BTreeMap::new()).expect("query is ground")
}

fn program() -> String {
    let mut program = String::from(
        "sort node.\n\
         sort gate.\n\
         pred seed(node).\n\
         pred gate(gate).\n\
         pred open(node).\n\
         pred unit_flag(node).\n\
         pred base(node).\n\
         pred probe(node).\n",
    );
    for seed in 0..SEEDS {
        program.push_str(&format!(
            "fact @src(\"r2:seed{seed:03}\") seed(n{seed:03}).\n"
        ));
    }
    for gate in 0..GATES {
        program.push_str(&format!("fact @src(\"r2:gate{gate}\") gate(g{gate}).\n"));
    }
    // Rule-heavy: each rule joins one variable literal and carries four
    // distinct ground observed guards. Use distinct 4-of-8 gate subsets so no
    // two rules canonicalize to the same body.
    let mut combinations = Vec::new();
    for mask in 0u32..(1 << GATES) {
        if mask.count_ones() == 4 {
            combinations.push(mask);
        }
    }
    assert!(combinations.len() >= OPEN_RULES);
    for (rule, combination) in combinations.iter().enumerate().take(OPEN_RULES) {
        let guards: Vec<String> = (0..GATES)
            .filter(|gate| combination & (1 << gate) != 0)
            .map(|gate| format!("gate(g{gate})"))
            .collect();
        program.push_str(&format!(
            "rule @src(\"r2:open{rule:02}\") open(?x) :- seed(?x), {}.\n",
            guards.join(", ")
        ));
    }
    // A fully ground rule: one proof instance, not one per delta position.
    program.push_str("rule @src(\"r2:unit\") unit_flag(n000) :- gate(g0), gate(g1).\n");
    // A ground conclusion from an observed guard.
    program.push_str("rule @src(\"r2:base\") base(n063) :- seed(n063).\n");
    // `base(n063)` is inferred at plan time, so it must stay in the join while
    // the observed `seed(n000)` is lifted.
    program.push_str("rule @src(\"r2:probe\") probe(n000) :- seed(n000), base(n063).\n");
    program
}

fn evaluate(propagation: Propagation) -> Knowledge {
    let program = program();
    evaluate_with_plan(
        &parse_program(&program).expect("R2 fixture parses"),
        Compaction::On,
        propagation,
    )
    .expect("R2 fixture evaluates")
}

fn premise_keys(knowledge: &Knowledge, premises: &[usize]) -> BTreeSet<String> {
    premises
        .iter()
        .map(|&premise| {
            knowledge
                .proofs
                .get(premise)
                .expect("premise exists")
                .atom
                .key()
        })
        .collect()
}

fn rule_premises<'a>(knowledge: &'a Knowledge, query: &str) -> (&'a [usize], Tier) {
    match knowledge.answer(&atom(query)) {
        Answer::Proven { tier, root } => {
            let node = knowledge.proofs.get(root).expect("proof root exists");
            match &node.support {
                Support::Rule { premises, .. } => (premises, tier),
                Support::Fact(_) => panic!("{query} was not derived by a rule"),
            }
        }
        other => panic!("{query} is not proven: {other:?}"),
    }
}

#[test]
fn unit_propagation_is_pointwise_exact_and_reduces_join_nodes() {
    let reference = evaluate(Propagation::Off);
    let unit = evaluate(Propagation::On);

    // The closure is the same complex; only the join plan differs.
    assert_eq!(reference.pointwise_hash(), unit.pointwise_hash());
    assert_eq!(reference.state_hash(), unit.state_hash());
    assert_eq!(reference.stats.facts, unit.stats.facts);
    assert_eq!(reference.stats.inferred, unit.stats.inferred);

    // A ground observed literal is lifted; the inferred ground literal is not.
    assert_eq!(reference.stats.propagated_guards, 0);
    // 4 per open rule, 2 in `unit_flag`, 1 each in `base` and `probe`.
    assert_eq!(unit.stats.propagated_guards, OPEN_RULES * 4 + 4);
    assert_eq!(unit.stats.join_body_literals, OPEN_RULES + 1);
    assert!(
        reference.stats.join_nodes >= 2 * unit.stats.join_nodes,
        "expected >=2x node reduction, off={} on={}",
        reference.stats.join_nodes,
        unit.stats.join_nodes
    );
    let reduction = reference.stats.join_nodes as f64 / unit.stats.join_nodes as f64;
    println!(
        "R2 unit: guards={} join_literals={}->{} nodes={}->{} reduction={reduction:.2}x \
         pointwise={:016x} state={:016x} proof_equal={}",
        unit.stats.propagated_guards,
        unit.stats.canonical_body_literals,
        unit.stats.join_body_literals,
        reference.stats.join_nodes,
        unit.stats.join_nodes,
        unit.pointwise_hash(),
        unit.state_hash(),
        reference.proof_hash() == unit.proof_hash(),
    );

    // Every propagated fact has a proof step whose premises are its guards.
    let mut checked = 0usize;
    for seed in 0..SEEDS {
        let query = format!("open(n{seed:03})");
        let (premises, tier) = rule_premises(&unit, &query);
        assert_eq!(tier, Tier::Inferred, "{query} must not upgrade to observed");
        assert_eq!(premises.len(), 5, "{query} proof must cite seed + 4 guards");
        for &premise in premises {
            let node = unit.proofs.get(premise).expect("premise exists");
            assert_eq!(
                node.tier,
                Tier::Observed,
                "guard premise of {query} is not observed"
            );
        }
        let keys = premise_keys(&unit, premises);
        assert!(keys.contains(&format!("seed(n{seed:03})")));
        assert_eq!(
            keys.iter().filter(|key| key.starts_with("gate(g")).count(),
            4,
            "{query} must cite four distinct gates"
        );
        checked += 1;
    }
    let (premises, tier) = rule_premises(&unit, "unit_flag(n000)");
    assert_eq!(tier, Tier::Inferred);
    assert_eq!(premises.len(), 2, "both ground guards must be premises");
    assert_eq!(
        premise_keys(&unit, premises),
        BTreeSet::from(["gate(g0)".to_string(), "gate(g1)".to_string()])
    );
    let (premises, tier) = rule_premises(&unit, "base(n063)");
    assert_eq!(tier, Tier::Inferred);
    assert_eq!(premises.len(), 1);
    let (premises, tier) = rule_premises(&unit, "probe(n000)");
    assert_eq!(tier, Tier::Inferred);
    assert_eq!(premises.len(), 2, "observed guard + inferred join premise");
    assert_eq!(
        premise_keys(&unit, premises),
        BTreeSet::from(["seed(n000)".to_string(), "base(n063)".to_string()])
    );
    checked += 3;

    // The observed seed stays observed; derivation never upgrades it.
    match unit.answer(&atom("seed(n000)")) {
        Answer::Proven {
            tier: Tier::Observed,
            ..
        } => {}
        other => panic!("seed tier changed: {other:?}"),
    }
    println!(
        "R2 proof steps: {checked}/{} derived facts checked",
        SEEDS + 3
    );
    assert_eq!(unit.stats.inferred, SEEDS + 3);

    // The guard proofs are certificates, not just in-memory nodes.
    let encoded = unit.to_rheom().expect("serialize unit knowledge");
    let decoded = Knowledge::from_rheom(&encoded).expect("unit certificate parses and verifies");
    verify_certificate(&decoded).expect("independent certificate check");
    assert_eq!(
        decoded.to_rheom().expect("reserialize unit knowledge"),
        encoded,
        "R2 certificate round-trip is byte-identical"
    );
    assert_eq!(decoded.state_hash(), unit.state_hash());
    assert_eq!(decoded.pointwise_hash(), unit.pointwise_hash());
    assert_eq!(decoded.proof_hash(), unit.proof_hash());
    println!(
        "R2 certificate: {} bytes, independent check ok",
        encoded.len()
    );
}
