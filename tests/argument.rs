//! Argument seed corpus: claim, reason, scope, omission, and refutation.
//!
//! This is the engine oracle first. The translator gold over the same argument
//! is a separate record set; the engine is measured on clauses, not on the
//! translator's surface text.

use rheo_reason::{Answer, GroundAtom, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug)]
enum Expect {
    Proven(Tier),
    Unknown(String),
    Contradiction,
}

fn load_expected(path: &Path) -> Vec<(GroundAtom, Expect)> {
    let text = std::fs::read_to_string(path).expect("argument expected file reads");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() >= 2, "{}: {line}", path.display());
            let query = ground(
                &parse_atom(fields[0]).expect("expected query parses"),
                &BTreeMap::new(),
            )
            .expect("expected query is ground");
            let expectation = match fields[1] {
                "proven" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Proven(
                        Tier::from_label(fields[2])
                            .unwrap_or_else(|| panic!("{}: bad tier `{line}`", path.display())),
                    )
                }
                "unknown" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Unknown(fields[2].to_string())
                }
                "contradiction" => Expect::Contradiction,
                other => panic!("{}: bad status `{other}`", path.display()),
            };
            (query, expectation)
        })
        .collect()
}

fn atom(text: &str) -> GroundAtom {
    ground(&parse_atom(text).expect("atom parses"), &BTreeMap::new()).expect("atom is ground")
}

#[test]
fn argument_seed_covers_claim_reason_scope_omission_and_refutation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join("tests/gold/argument.rhl"))
        .expect("argument corpus reads");
    let program = parse_program(&source).expect("argument corpus parses");
    let knowledge = evaluate(&program).expect("argument corpus evaluates");

    assert_eq!(program.facts.len(), 31, "argument fact records");
    assert_eq!(program.rules.len(), 3, "argument rules");
    assert_eq!(program.queries.len(), 21, "argument queries");
    assert_eq!(program.assumptions.len(), 0);
    assert_eq!(program.aliases.len(), 0);

    let mut span_ok = 0usize;
    for fact in &program.facts {
        assert!(
            fact.span.source.starts_with("arg:s"),
            "fact span {}",
            fact.span.source
        );
        span_ok += 1;
    }
    for rule in &program.rules {
        assert!(
            rule.span.source.starts_with("arg:s"),
            "rule span {}",
            rule.span.source
        );
        span_ok += 1;
    }
    assert_eq!(span_ok, 34, "every fact/rule record cites a section span");

    let expected = load_expected(&root.join("tests/gold/argument.expected"));
    let actual_queries: Vec<GroundAtom> = program
        .queries
        .iter()
        .map(|query| ground(query, &BTreeMap::new()).expect("query is ground"))
        .collect();
    assert_eq!(actual_queries.len(), expected.len(), "query count");
    for (query, (expected_query, _)) in actual_queries.iter().zip(&expected) {
        assert_eq!(query.key(), expected_query.key(), "query order");
    }

    let (mut observed, mut inferred, mut unknown) = (0usize, 0usize, 0usize);
    for (query, (_, expectation)) in actual_queries.iter().zip(expected) {
        match (expectation, knowledge.answer(query)) {
            (Expect::Proven(expected), Answer::Proven { tier, .. }) => {
                assert_eq!(tier, expected, "{}", query.key());
                match tier {
                    Tier::Observed => observed += 1,
                    Tier::Inferred => inferred += 1,
                    other => panic!("unexpected tier {other:?} for {}", query.key()),
                }
            }
            (Expect::Unknown(missing), Answer::Unknown { missing: actual }) => {
                assert_eq!(actual.key(), missing, "{} missing atom", query.key());
                unknown += 1;
            }
            (Expect::Contradiction, Answer::Contradiction { .. }) => {
                panic!(
                    "argument seed must not contain a contradiction: {}",
                    query.key()
                )
            }
            (expectation, answer) => {
                panic!("{} expected {expectation:?}, got {answer:?}", query.key())
            }
        }
    }

    assert_eq!((observed, inferred, unknown), (8, 5, 8));

    // Scope is an argument, not a global mode: the same claim can be
    // provisional without becoming definitive.
    assert!(matches!(
        knowledge.answer(&atom("holds(s_provisional, c_always_answer_untrusted)")),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("holds(s_definitive, c_always_answer_untrusted)")),
        Answer::Unknown { .. }
    ));

    // Omission is not denial: neither the positive nor the negative atom is
    // observed, and no NAF rule turns the silence into a fact.
    assert!(matches!(
        knowledge.answer(&atom("empty(room)")),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("!empty(room)")),
        Answer::Unknown { .. }
    ));

    // Refutation is explicit: prasanga names the thesis, it does not assert
    // the contradictory claim.
    assert!(matches!(
        knowledge.answer(&atom("refutes(a_prasanga, t_always_answer)")),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("refuted_claim(a_prasanga, c_always_answer)")),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("!asserts(a_prasanga, c_always_answer)")),
        Answer::Unknown { .. }
    ));

    // Retracting one reason edge removes only the claim that depends on it.
    let mut retracted = knowledge.clone();
    retracted
        .retract_atom(&atom("refutes(a_prasanga, t_always_answer)"))
        .expect("refutation edge retracts");
    assert!(matches!(
        retracted.answer(&atom("refuted_claim(a_prasanga, c_always_answer)")),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        retracted.answer(&atom("refuted_claim(a_prasanga, c_room_empty)")),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        retracted.answer(&atom("holds(s_provisional, c_always_answer_untrusted)")),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));

    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no contradiction"
    );
    println!(
        "argument seed: facts={} rules={} queries={} observed={observed} \
         inferred={inferred} unknown={unknown} contradictions=0 spans={span_ok}/34",
        program.facts.len(),
        program.rules.len(),
        program.queries.len()
    );
}
