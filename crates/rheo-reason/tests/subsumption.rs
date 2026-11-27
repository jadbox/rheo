use rheo_reason::{Answer, Compaction, GroundAtom, evaluate_with, parse_program};

const SUBSUMED: &str = include_str!("../../../examples/subsumption.rhl");

#[test]
fn subsumption_preserves_pointwise_truth_and_drops_the_specific_rule() {
    let program = parse_program(SUBSUMED).unwrap();
    let compact = evaluate_with(&program, Compaction::On).unwrap();
    let raw = evaluate_with(&program, Compaction::Off).unwrap();

    assert_eq!(compact.pointwise_hash(), raw.pointwise_hash());
    // The specific rule's narrower interval is gone on the compact path.
    assert_ne!(compact.state_hash(), raw.state_hash());

    assert_eq!(compact.stats.raw_rules, 2);
    assert_eq!(compact.stats.rules, 1);
    assert_eq!(compact.stats.subsumed_rules, 1);
    assert_eq!(raw.stats.rules, 2);
    assert_eq!(raw.stats.subsumed_rules, 0);

    let h = GroundAtom::new("h", vec!["bob".to_string()]);
    assert!(matches!(compact.answer(&h), Answer::Proven { .. }));
    let support = compact.complex.get(&h).unwrap();
    let spans: Vec<&str> = support
        .spans
        .iter()
        .map(|span| span.source.as_ref())
        .collect();
    assert!(spans.contains(&"r-general"));
    assert!(spans.contains(&"s-specific"));

    let b = program.span_order("b").unwrap();
    assert!(matches!(compact.answer_at(&h, b), Answer::Proven { .. }));

    println!(
        "subsumption: raw {}, canonical {}, subsumed {}, pointwise {:016x}, state on/off {:016x}/{:016x}",
        compact.stats.raw_rules,
        compact.stats.rules,
        compact.stats.subsumed_rules,
        compact.pointwise_hash(),
        compact.state_hash(),
        raw.state_hash()
    );
}

#[test]
fn incomparable_rules_are_not_dropped() {
    let input = r#"
        sort agent.
        pred p(agent).
        pred q(agent).
        pred h(agent).
        fact @src("a") p(bob).
        fact @src("b") q(bob).
        rule @src("r1") h(?x) :- p(?x).
        rule @src("r2") h(?x) :- q(?x).
    "#;
    let program = parse_program(input).unwrap();
    let compact = evaluate_with(&program, Compaction::On).unwrap();
    let raw = evaluate_with(&program, Compaction::Off).unwrap();
    assert_eq!(compact.stats.subsumed_rules, 0);
    assert_eq!(compact.stats.rules, 2);
    assert_eq!(compact.state_hash(), raw.state_hash());
    assert_eq!(compact.pointwise_hash(), raw.pointwise_hash());
}
