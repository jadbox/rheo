//! Dzogchen Introduction argument gold over PDF pages 14–17.
//!
//! The OCR text is local and git-ignored. This is the engine oracle: claims,
//! reasons, scope, omission, and refutation over the chapter's explicit
//! sutra/tantra argument.
#![cfg(feature = "derived-gold")]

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
    let text = std::fs::read_to_string(path).expect("dzogchen expected file reads");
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
fn dzogchen_introduction_argument_is_exact() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join("tests/gold/dzogchen-introduction.rhl"))
        .expect("dzogchen corpus reads");
    let program = parse_program(&source).expect("dzogchen corpus parses");
    let knowledge = evaluate(&program).expect("dzogchen corpus evaluates");

    assert_eq!(program.facts.len(), 46, "dzogchen fact records");
    assert_eq!(program.rules.len(), 3, "dzogchen rules");
    assert_eq!(program.queries.len(), 21, "dzogchen queries");

    let mut span_ok = 0usize;
    for fact in &program.facts {
        assert!(
            fact.span.source.starts_with("dz:p"),
            "fact span {}",
            fact.span.source
        );
        span_ok += 1;
    }
    for rule in &program.rules {
        assert!(
            rule.span.source.starts_with("dz:p"),
            "rule span {}",
            rule.span.source
        );
        span_ok += 1;
    }
    assert_eq!(span_ok, 49, "every fact/rule record cites a page span");

    let expected = load_expected(&root.join("tests/gold/dzogchen-introduction.expected"));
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
                panic!("dzogchen argument must not contradict: {}", query.key())
            }
            (expectation, answer) => {
                panic!("{} expected {expectation:?}, got {answer:?}", query.key())
            }
        }
    }
    assert_eq!((observed, inferred, unknown), (10, 6, 5));

    // Emptiness is shared; appearances differ. The absolute scope does not
    // inherit the relative-scope claim.
    assert!(matches!(
        knowledge.answer(&atom("holds(s_absolute, c_emptiness_same)")),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("holds(s_absolute, c_appearance_difference)")),
        Answer::Unknown { .. }
    ));

    // The text refutes the "different goals" and "iron into gold" theses
    // without asserting their negations as observed facts.
    assert!(matches!(
        knowledge.answer(&atom("refuted_claim(a, c_goal_differs)")),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("refuted_claim(a, c_transformation_into_other)")),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("asserts(a, c_goal_differs)")),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("!asserts(a, c_goal_differs)")),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("!asserts(a, c_transformation_into_other)")),
        Answer::Unknown { .. }
    ));

    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no contradiction"
    );
    println!(
        "dzogchen introduction: facts={} rules={} queries={} observed={observed} \
         inferred={inferred} unknown={unknown} contradictions=0 spans={span_ok}/49",
        program.facts.len(),
        program.rules.len(),
        program.queries.len()
    );
}
