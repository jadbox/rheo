use rheo_reason::{Answer, Compaction, GroundAtom, evaluate_with, parse_program};

#[test]
fn paraphrase_compaction_preserves_closure_and_reduces_nodes() {
    let mut input =
        String::from("pred edge(agent, agent).\npred summary(agent).\npred two(agent, agent).\n");

    // 100 hub facts, each restated four times with different spans.
    for i in 0..100 {
        for variant in 0..4 {
            input.push_str(&format!(
                "fact @src(\"hub-{i}-{variant}\") edge(n{i}, hub).\n"
            ));
        }
    }
    // 100 chain facts for the two-hop join.
    for i in 0..100 {
        input.push_str(&format!(
            "fact @src(\"chain-{i}\") edge(n{i}, n{}).\n",
            i + 1
        ));
    }

    // Three alpha/body variants of the same summary rule.
    input.push_str("rule @src(\"s1\") summary(?x) :- edge(?x, hub).\n");
    input.push_str("rule @src(\"s2\") summary(?y) :- edge(?y, hub).\n");
    input.push_str("rule @src(\"s3\") summary(?z) :- edge(?z, hub).\n");

    // Three variants of the same two-hop rule: body order, alpha, duplicate body.
    input.push_str("rule @src(\"t1\") two(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    input.push_str("rule @src(\"t2\") two(?a, ?c) :- edge(?b, ?c), edge(?a, ?b).\n");
    input.push_str("rule @src(\"t3\") two(?p, ?r) :- edge(?p, ?q), edge(?q, ?r), edge(?p, ?q).\n");

    let program = parse_program(&input).unwrap();
    let compact = evaluate_with(&program, Compaction::On).unwrap();
    let raw = evaluate_with(&program, Compaction::Off).unwrap();

    // The closure is the gate; the proof may choose a different certificate.
    assert_eq!(compact.state_hash(), raw.state_hash());
    assert_eq!(compact.pointwise_hash(), raw.pointwise_hash());
    assert_eq!(compact.stats.subsumed_rules, 0);
    assert_eq!(compact.stats.facts, 498);
    assert_eq!(compact.stats.observed, 200);
    assert_eq!(compact.stats.inferred, 298);

    assert_eq!(compact.stats.raw_rules, 6);
    assert_eq!(compact.stats.rules, 2);
    assert_eq!(compact.stats.raw_body_literals, 10);
    assert_eq!(compact.stats.canonical_body_literals, 3);
    assert_eq!(compact.stats.declared_facts, 500);
    assert_eq!(compact.stats.observed_atoms, 200);

    let clause = compact.stats.clause_reduction();
    let fact = compact.stats.fact_reduction();
    let rule = compact.stats.rule_reduction();
    let body = compact.stats.body_reduction();
    println!("compaction: fact {fact:.2}x, rule {rule:.2}x, body {body:.2}x, clause {clause:.2}x");
    assert!(fact >= 2.0, "fact reduction {fact:.2}x");
    assert!(rule >= 2.0, "rule reduction {rule:.2}x");
    assert!(body >= 2.0, "body reduction {body:.2}x");
    assert!(clause >= 2.0, "clause reduction {clause:.2}x");

    assert!(matches!(
        compact.answer(&GroundAtom::new("summary", vec!["n0".to_string()])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        compact.answer(&GroundAtom::new(
            "two",
            vec!["n0".to_string(), "n2".to_string()]
        )),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        compact.answer(&GroundAtom::new(
            "two",
            vec!["n0".to_string(), "n1".to_string()]
        )),
        Answer::Unknown { .. }
    ));
}
