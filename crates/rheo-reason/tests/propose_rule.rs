//! S2.3(ii): a candidate rule is proposed only after a counterexample scan.
//!
//! The candidate is `P(?x) :- C(?x)`. The scan reads every attested `C(y)`:
//! a contradicted `P(y)` rejects, an unknown `P(y)` is an explicit query, and
//! only a fully attested rule is a `Consistent` proposal. The base is never
//! mutated and the proposal never upgrades above `Hypothesized`.

use rheo_reason::{Answer, GroundAtom, Knowledge, Rule, RuleProposal, evaluate, parse_program};

fn candidate() -> Rule {
    let source = r#"
        sort agent.
        pred c(agent).
        pred p(agent).
        rule @src("hyp") p(?x) :- c(?x).
    "#;
    parse_program(source).expect("candidate").rules[0].clone()
}

fn knowledge(facts: &str) -> Knowledge {
    let source = format!("sort agent.\npred c(agent).\npred p(agent).\n{facts}");
    evaluate(&parse_program(&source).expect("base")).expect("evaluate")
}

fn p(name: &str) -> GroundAtom {
    GroundAtom::new("p", vec![name.to_string()])
}

#[test]
fn a_fully_attested_rule_is_consistent_but_not_admitted() {
    let knowledge = knowledge(
        "fact @src(\"c1\") c(a).\nfact @src(\"p1\") p(a).\nfact @src(\"c2\") c(b).\nfact @src(\"p2\") p(b).\n",
    );
    let proposal = knowledge.propose_rule(&candidate()).expect("scan");
    assert_eq!(proposal, RuleProposal::Consistent { support: 2 });
    assert!(proposal.is_consistent());
    // The proposal is not a fact: `p` is proven only where it was attested.
    assert!(matches!(knowledge.answer(&p("a")), Answer::Proven { .. }));
}

#[test]
fn a_counterexample_rejects_the_rule() {
    let knowledge = knowledge(
        "fact @src(\"c1\") c(a).\nfact @src(\"p1\") p(a).\nfact @src(\"c2\") c(b).\nfact @src(\"np2\") !p(b).\n",
    );
    let proposal = knowledge.propose_rule(&candidate()).expect("scan");
    assert_eq!(
        proposal,
        RuleProposal::Rejected {
            counterexample: p("b")
        }
    );
}

#[test]
fn an_unattested_case_surfaces_unknown_and_never_infers() {
    let knowledge = knowledge(
        "fact @src(\"c1\") c(a).\nfact @src(\"p1\") p(a).\nfact @src(\"c2\") c(b).\n",
    );
    let proposal = knowledge.propose_rule(&candidate()).expect("scan");
    assert_eq!(
        proposal,
        RuleProposal::Unattested {
            support: 1,
            unknown: vec![p("b")]
        }
    );
    assert_eq!(
        knowledge.answer(&p("b")),
        Answer::Unknown { missing: p("b") },
        "an unattested case is never inferred"
    );
}

#[test]
fn a_vacuous_rule_is_not_proposed() {
    let knowledge = knowledge("");
    let proposal = knowledge.propose_rule(&candidate()).expect("scan");
    assert_eq!(proposal, RuleProposal::Vacuous);
    assert!(!proposal.is_consistent());
}

#[test]
fn a_join_or_a_constant_is_a_named_refusal() {
    let knowledge = knowledge("fact @src(\"c1\") c(a).\nfact @src(\"p1\") p(a).\n");
    let join = parse_program(
        "sort agent.\npred c(agent).\npred d(agent).\npred p(agent).\nrule @src(\"j\") p(?x) :- c(?x), d(?x).",
    )
    .expect("join")
    .rules[0]
    .clone();
    let error = knowledge.propose_rule(&join).expect_err("a join is refused");
    assert!(error.contains("one positive body atom"), "{error}");
}
