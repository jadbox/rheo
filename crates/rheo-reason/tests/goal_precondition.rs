//! Task 11.7 (decision 0203): pragmatic goal-precondition planning over a
//! closed `DomainPack` — the car-wash falsifier.
//!
//! One domain-neutral rule:
//!   `admissible(?a, ?g) :- action(?a), goal(?g), requires(?g, ?c), effect(?a, ?c)`
//!
//! No engine branch names cars, distances, or coffee shops. Every fact is pack
//! data with a span; an unstated precondition or unmodeled goal abstains.

use rheo_reason::domain_pack::{DomainPack, Fact, PackParts, Relation, RuleDecl};

const ADMISSIBLE_RULE: &str =
    "admissible(?a, ?g) :- action(?a), goal(?g), requires(?g, ?c), effect(?a, ?c).";

fn relations() -> Vec<Relation> {
    vec![
        Relation {
            name: "goal".into(),
            arity: 1,
            span: "pack:1".into(),
        },
        Relation {
            name: "action".into(),
            arity: 1,
            span: "pack:2".into(),
        },
        Relation {
            name: "requires".into(),
            arity: 2,
            span: "pack:3".into(),
        },
        Relation {
            name: "effect".into(),
            arity: 2,
            span: "pack:4".into(),
        },
        Relation {
            name: "admissible".into(),
            arity: 2,
            span: "pack:5".into(),
        },
        Relation {
            name: "distance".into(),
            arity: 2,
            span: "pack:6".into(),
        },
    ]
}

fn rule() -> Vec<RuleDecl> {
    vec![RuleDecl {
        text: ADMISSIBLE_RULE.into(),
        span: "decision:0203".into(),
        premise: String::new(),
        conclusion: String::new(),
    }]
}

fn fact(pred: &str, args: &[&str], span: &str) -> Fact {
    Fact {
        pred: pred.into(),
        args: args.iter().map(|arg| (*arg).into()).collect(),
        span: span.into(),
    }
}

fn compile(name: &str, facts: &[Fact]) -> DomainPack {
    let rels = relations();
    let rules = rule();
    DomainPack::compile_parts(
        name,
        &PackParts {
            relations: &rels,
            facts,
            rules: &rules,
            ..PackParts::default()
        },
    )
    .expect("compile pack")
}

#[test]
fn car_wash_derives_drive_and_refuses_walk() {
    let facts = vec![
        fact("goal", &["wash_car"], "carwash:1"),
        fact("requires", &["wash_car", "car_at_wash"], "carwash:2"),
        fact("action", &["walk"], "carwash:3"),
        fact("effect", &["walk", "agent_at_wash"], "carwash:4"),
        fact("action", &["drive"], "carwash:5"),
        fact("effect", &["drive", "car_at_wash"], "carwash:6"),
        fact("distance", &["car_wash", "m50"], "carwash:7"),
    ];
    let pack = compile("car-wash", &facts);
    assert!(pack.derives("admissible", &["drive", "wash_car"]));
    assert!(
        !pack.derives("admissible", &["walk", "wash_car"]),
        "walking does not bring the car to the wash"
    );
}

#[test]
fn coffee_shop_transfer_abstains() {
    let facts = vec![
        fact("goal", &["wash_car"], "carwash:1"),
        fact("requires", &["wash_car", "car_at_wash"], "carwash:2"),
        fact("action", &["walk"], "carwash:3"),
        fact("effect", &["walk", "agent_at_wash"], "carwash:4"),
        fact("action", &["drive"], "carwash:5"),
        fact("effect", &["drive", "car_at_wash"], "carwash:6"),
        fact("goal", &["buy_coffee"], "coffee:1"),
        fact("distance", &["cafe", "m50"], "coffee:2"),
    ];
    let pack = compile("car-wash-coffee", &facts);
    assert!(!pack.derives("admissible", &["drive", "buy_coffee"]));
    assert!(!pack.derives("admissible", &["walk", "buy_coffee"]));
}

#[test]
fn missing_precondition_abstains() {
    let facts = vec![
        fact("goal", &["wash_car"], "carwash:1"),
        fact("action", &["drive"], "carwash:5"),
        fact("effect", &["drive", "car_at_wash"], "carwash:6"),
    ];
    let pack = compile("no-precondition", &facts);
    assert!(!pack.derives("admissible", &["drive", "wash_car"]));
}

#[test]
fn distance_only_abstains() {
    let facts = vec![
        fact("goal", &["wash_car"], "carwash:1"),
        fact("action", &["walk"], "carwash:3"),
        fact("distance", &["car_wash", "m50"], "carwash:7"),
    ];
    let pack = compile("distance-only", &facts);
    assert!(!pack.derives("admissible", &["walk", "wash_car"]));
}

#[test]
fn second_domain_uses_the_same_law_without_engine_edits() {
    let facts = vec![
        fact("goal", &["deploy_service"], "ops:1"),
        fact("requires", &["deploy_service", "tests_green"], "ops:2"),
        fact("action", &["merge_blind"], "ops:3"),
        fact("effect", &["merge_blind", "code_changed"], "ops:4"),
        fact("action", &["run_gate"], "ops:5"),
        fact("effect", &["run_gate", "tests_green"], "ops:6"),
    ];
    let pack = compile("deploy-gate", &facts);
    assert!(pack.derives("admissible", &["run_gate", "deploy_service"]));
    assert!(!pack.derives("admissible", &["merge_blind", "deploy_service"]));
}
