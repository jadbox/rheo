use rheo_reason::{
    Answer, Atom, GroundAtom, Knowledge, Term, Tier, evaluate, parse_atom, parse_program,
};
use std::collections::{BTreeMap, BTreeSet};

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

fn brute_force(knowledge: &Knowledge, atom: &Atom) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (fact, _) in knowledge.complex.iter() {
        if fact.negated != atom.negated
            || fact.pred != atom.pred
            || fact.args.len() != atom.args.len()
        {
            continue;
        }
        let mut binding: BTreeMap<String, String> = BTreeMap::new();
        let mut matches = true;
        for (term, value) in atom.args.iter().zip(&fact.args) {
            match term {
                Term::Const(name) => {
                    if name != value {
                        matches = false;
                        break;
                    }
                }
                Term::Var(name) => match binding.get(name) {
                    Some(existing) if existing != value => {
                        matches = false;
                        break;
                    }
                    Some(_) => {}
                    None => {
                        binding.insert(name.clone(), value.clone());
                    }
                },
            }
        }
        if matches {
            out.insert(fact.key());
        }
    }
    out
}

#[test]
fn indexed_query_matches_a_brute_force_scan() {
    let knowledge = evaluate(&parse_program(PROGRAM).unwrap()).unwrap();
    for input in [
        "two_hop(?x, ?z)",
        "two_hop(a, ?z)",
        "edge(?x, ?z)",
        "edge(?x, c)",
        "!edge(a, d)",
    ] {
        let atom = parse_atom(input).unwrap();
        let indexed = knowledge
            .query(&atom)
            .unwrap()
            .into_iter()
            .map(|matched| matched.atom.key())
            .collect::<BTreeSet<_>>();
        assert_eq!(indexed, brute_force(&knowledge, &atom), "{input}");
    }
}
