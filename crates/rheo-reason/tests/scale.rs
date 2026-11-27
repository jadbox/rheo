use rheo_reason::{Answer, GroundAtom, evaluate, parse_program};
use std::time::Instant;

#[test]
fn ten_thousand_clauses_ingest_and_answer() {
    let mut input = String::from("pred edge(agent, agent).\npred summary(agent).\n");
    for i in 0..10_000 {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("fact @src(\"hub\") edge(n5000, hub).\n");
    input.push_str("rule @src(\"r\") summary(?x) :- edge(?x, hub).\n");

    let parse_started = Instant::now();
    let program = parse_program(&input).unwrap();
    let parse_ms = parse_started.elapsed().as_secs_f64() * 1000.0;

    let knowledge = evaluate(&program).unwrap();
    assert_eq!(knowledge.stats.facts, 10_002);
    assert_eq!(knowledge.stats.observed, 10_001);
    assert_eq!(knowledge.stats.inferred, 1);

    let query = GroundAtom::new("summary", vec!["n5000".to_string()]);
    assert!(matches!(knowledge.answer(&query), Answer::Proven { .. }));

    let mut samples = Vec::with_capacity(1_000);
    for _ in 0..1_000 {
        let started = Instant::now();
        let _ = knowledge.answer(&query);
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    let p95 = samples[950];

    println!(
        "10k: parse {parse_ms:.2} ms, closure {:.2} ms, facts {}, proof nodes {}, query p95 {:?}",
        knowledge.stats.elapsed_ms,
        knowledge.stats.facts,
        knowledge.proofs.len(),
        p95
    );

    assert!(
        parse_ms + knowledge.stats.elapsed_ms < 1_000.0,
        "10k ingest exceeded 1 s: parse {parse_ms:.2} ms + closure {:.2} ms",
        knowledge.stats.elapsed_ms
    );
    assert!(p95.as_millis() < 10, "query p95 exceeded 10 ms: {p95:?}");
}

#[test]
fn ten_thousand_two_body_join() {
    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..10_000 {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");

    let program = parse_program(&input).unwrap();
    let knowledge = evaluate(&program).unwrap();
    assert_eq!(knowledge.stats.observed, 10_000);
    assert_eq!(knowledge.stats.inferred, 9_999);
    assert_eq!(knowledge.stats.facts, 19_999);
    assert!(matches!(
        knowledge.answer(&GroundAtom::new(
            "two_hop",
            vec!["n0".to_string(), "n2".to_string()]
        )),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&GroundAtom::new(
            "two_hop",
            vec!["n0".to_string(), "n1".to_string()]
        )),
        Answer::Unknown { .. }
    ));

    let query = rheo_reason::parse_atom("two_hop(n5000, ?z)").unwrap();
    let mut samples = Vec::with_capacity(1_000);
    for _ in 0..1_000 {
        let started = Instant::now();
        let matches = knowledge.query(&query).unwrap();
        assert_eq!(matches.len(), 1);
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    let query_p95 = samples[950];
    println!(
        "10k join: closure {:.2} ms, facts {}, proof nodes {}, open-query p95 {:?}",
        knowledge.stats.elapsed_ms,
        knowledge.stats.facts,
        knowledge.proofs.len(),
        query_p95
    );
}

#[test]
fn two_body_join_is_semi_naive() {
    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..1_000 {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");

    let program = parse_program(&input).unwrap();
    let knowledge = evaluate(&program).unwrap();
    assert_eq!(knowledge.stats.observed, 1_000);
    assert_eq!(knowledge.stats.inferred, 999);
    assert_eq!(knowledge.stats.facts, 1_999);

    assert!(matches!(
        knowledge.answer(&GroundAtom::new(
            "two_hop",
            vec!["n0".to_string(), "n2".to_string()]
        )),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&GroundAtom::new(
            "two_hop",
            vec!["n0".to_string(), "n1".to_string()]
        )),
        Answer::Unknown { .. }
    ));
    println!(
        "1k join: closure {:.2} ms, facts {}, proof nodes {}",
        knowledge.stats.elapsed_ms,
        knowledge.stats.facts,
        knowledge.proofs.len()
    );
}
