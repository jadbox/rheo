//! S2.4: abduction finds one missing premise in a branch, never mutating the
//! base and never admitting the assumption.

use rheo_reason::{Abduction, Answer, GroundAtom, Tier, abduce, evaluate, parse_program};

const BASE: &str = r#"
sort agent.
pred p(agent).
pred q(agent).
pred h(agent).
rule @src("r") h(?x) :- q(?x).
fact @src("p") p(a).
"#;

fn atom(pred: &str, arg: &str) -> GroundAtom {
    GroundAtom::new(pred, vec![arg.to_string()])
}

fn base(source: &str) -> rheo_reason::Knowledge {
    evaluate(&parse_program(source).expect("program")).expect("evaluate")
}

#[test]
fn an_unknown_query_finds_the_missing_premise_without_mutating_the_base() {
    let knowledge = base(BASE);
    let before = knowledge.state_hash();
    let query = atom("h", "a");
    assert!(matches!(knowledge.answer(&query), Answer::Unknown { .. }));

    let result = abduce(&knowledge, &query, &[atom("q", "b"), atom("q", "a")]).expect("inquiry");
    match result {
        Abduction::Found {
            missing,
            consequence,
            shared,
        } => {
            assert_eq!(missing, atom("q", "a"));
            assert_eq!(consequence, Tier::Hypothetical);
            assert!(shared, "a positive assumption is a shared overlay");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(knowledge.state_hash(), before, "the base is immutable");
    assert!(
        matches!(knowledge.answer(&query), Answer::Unknown { .. }),
        "the assumption is never admitted"
    );
}

#[test]
fn a_proven_query_is_not_inquired() {
    let knowledge = base(BASE);
    assert_eq!(
        abduce(&knowledge, &atom("p", "a"), &[atom("q", "a")]).expect("inquiry"),
        Abduction::AlreadyProven {
            tier: Tier::Observed
        }
    );
}

#[test]
fn a_contradicting_premise_is_skipped() {
    let source = BASE.replace(
        "fact @src(\"p\") p(a).",
        "fact @src(\"p\") p(a).\nfact @src(\"nq\") !q(a).",
    );
    let knowledge = base(&source);
    assert_eq!(
        abduce(&knowledge, &atom("h", "a"), &[atom("q", "a"), atom("q", "b")]).expect("inquiry"),
        Abduction::NoSinglePremise { tried: 2 }
    );
}

#[test]
fn a_query_that_is_already_a_contradiction_refuses() {
    let source = BASE.replace(
        "fact @src(\"p\") p(a).",
        "fact @src(\"p\") p(a).\nfact @src(\"q\") q(a).\nfact @src(\"nq\") !q(a).",
    );
    let knowledge = base(&source);
    let result = abduce(&knowledge, &atom("q", "a"), &[atom("q", "b")]).expect("inquiry");
    assert!(matches!(result, Abduction::Refused { .. }), "{result:?}");
}

#[test]
fn the_inquiry_is_shared_and_fast() {
    let knowledge = base(BASE);
    let query = atom("h", "a");
    let candidates = [atom("q", "a")];
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        let _ = abduce(&knowledge, &query, &candidates).expect("inquiry");
    }
    let elapsed = start.elapsed();
    println!("ABDUCE 1000 in {elapsed:?} ({:?} each)", elapsed / 1000);
}
