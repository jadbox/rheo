use rheo_llm::{Answer, GroundAtom, Tier, evaluate, parse_atom, parse_program};

const PROGRAM: &str = r#"
    sort agent.
    pred edge(agent, agent).
    pred two_hop(agent, agent).
    fact @src("a") edge(a, b).
    fact @src("b") edge(b, c).
    fact @src("c") edge(c, d).
    fact @src("n") !edge(a, d).
    rule @src("r") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).
"#;

#[test]
fn open_query_uses_the_materialized_table() {
    let knowledge = evaluate(&parse_program(PROGRAM).unwrap()).unwrap();

    let two_hop = parse_atom("two_hop(?x, ?z)").unwrap();
    let matches = knowledge.query(&two_hop).unwrap();
    assert_eq!(matches.len(), 2);
    assert!(matches.iter().all(|matched| matched.tier == Tier::Inferred));
    assert!(matches.iter().any(|matched| {
        matched.binding.get("x").map(String::as_str) == Some("a")
            && matched.binding.get("z").map(String::as_str) == Some("c")
    }));
    assert!(matches.iter().any(|matched| {
        matched.binding.get("x").map(String::as_str) == Some("b")
            && matched.binding.get("z").map(String::as_str) == Some("d")
    }));

    let bound = parse_atom("edge(b, ?y)").unwrap();
    let matches = knowledge.query(&bound).unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].binding.get("y").map(String::as_str), Some("c"));
    assert_eq!(matches[0].tier, Tier::Observed);

    let negated = parse_atom("!edge(a, d)").unwrap();
    let matches = knowledge.query(&negated).unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].atom.key(), "!edge(a,d)");

    let only_one = parse_atom("two_hop(a, ?z)").unwrap();
    let matches = knowledge.query(&only_one).unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].binding.get("z").map(String::as_str), Some("c"));

    assert!(matches!(
        knowledge.answer(&GroundAtom::new(
            "two_hop",
            vec!["a".to_string(), "c".to_string()]
        )),
        Answer::Proven { .. }
    ));
}
