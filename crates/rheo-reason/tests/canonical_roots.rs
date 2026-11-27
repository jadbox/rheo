//! Canonical proof roots: all supports are kept, and the displayed root is
//! chosen by highest tier, then lowest structural node hash.

use rheo_reason::rheom::verify_certificate;
use rheo_reason::{Answer, GroundAtom, Knowledge, Tier, evaluate, parse_program};

const FORWARD: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("p") p(a).
    fact @src("q") q(a).
    rule @src("rp") h(?x) :- p(?x).
    rule @src("rq") h(?x) :- q(?x).
"#;

// Rule order is independent of discourse order; facts stay in source order so
// the pointwise truth sequence is unchanged. Fact order is the clock, not a
// commutative clause list.
const REVERSE: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("p") p(a).
    fact @src("q") q(a).
    rule @src("rq") h(?x) :- q(?x).
    rule @src("rp") h(?x) :- p(?x).
"#;

const TIERED: &str = r#"
    sort agent.
    pred p(agent).
    pred h(agent).
    fact @src("p") p(a).
    fact @src("p") h(a).
    rule @src("r") h(?x) :- p(?x).
"#;

fn atom(pred: &str, arg: &str) -> GroundAtom {
    GroundAtom::new(pred, vec![arg.to_string()])
}

fn root(knowledge: &Knowledge, query: &GroundAtom) -> (Tier, usize, u64, String) {
    match knowledge.answer(query) {
        Answer::Proven { tier, root } => {
            let signature = knowledge
                .proofs
                .root_signature(root)
                .expect("root signature");
            let rendered = knowledge.proofs.render(root);
            (tier, root, signature, rendered)
        }
        other => panic!("{}: {other:?}", query.key()),
    }
}

#[test]
fn reversing_rules_keeps_hashes_and_the_canonical_root() {
    let forward = evaluate(&parse_program(FORWARD).unwrap()).unwrap();
    let reverse = evaluate(&parse_program(REVERSE).unwrap()).unwrap();

    assert_eq!(forward.state_hash(), reverse.state_hash());
    assert_eq!(forward.pointwise_hash(), reverse.pointwise_hash());
    assert_eq!(forward.proof_hash(), reverse.proof_hash());
    assert_eq!(forward.proofs.len(), reverse.proofs.len());
    assert_eq!(forward.proofs.len(), 4, "both rule supports are kept");

    let query = atom("h", "a");
    let (forward_tier, _, forward_signature, forward_render) = root(&forward, &query);
    let (reverse_tier, _, reverse_signature, reverse_render) = root(&reverse, &query);
    assert_eq!(forward_tier, Tier::Inferred);
    assert_eq!(reverse_tier, Tier::Inferred);
    assert_eq!(forward_signature, reverse_signature);
    assert_eq!(forward_render, reverse_render);

    let encoded = forward.to_rheom().unwrap();
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
    assert_eq!(decoded.proof_hash(), forward.proof_hash());
    assert_eq!(
        decoded
            .proofs
            .root_signature(match decoded.answer(&query) {
                Answer::Proven { root, .. } => root,
                other => panic!("{other:?}"),
            })
            .unwrap(),
        forward_signature
    );
}

#[test]
fn a_higher_tier_support_wins_the_root() {
    let knowledge = evaluate(&parse_program(TIERED).unwrap()).unwrap();
    let (tier, _, _, rendered) = root(&knowledge, &atom("h", "a"));
    assert_eq!(tier, Tier::Observed);
    assert!(rendered.contains("observed"), "{rendered}");
    assert!(!rendered.contains("by rule"), "{rendered}");
}

#[test]
fn canonical_root_is_stable_across_fact_order() {
    let forward = evaluate(&parse_program(FORWARD).unwrap()).unwrap();
    let reordered = evaluate(
        &parse_program(
            r#"
            sort agent.
            pred p(agent).
            pred q(agent).
            pred h(agent).
            fact @src("q") q(a).
            fact @src("p") p(a).
            rule @src("rp") h(?x) :- p(?x).
            rule @src("rq") h(?x) :- q(?x).
            "#,
        )
        .unwrap(),
    )
    .unwrap();
    let query = atom("h", "a");
    assert_eq!(root(&forward, &query).2, root(&reordered, &query).2);
    assert_eq!(forward.proof_hash(), reordered.proof_hash());
}
