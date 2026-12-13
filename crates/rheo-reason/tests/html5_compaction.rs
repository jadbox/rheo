//! Real-text HTML5 paraphrase corpus for canonical compaction.
//!
//! The corpus restates the `<a>` entry's fields and rules with body-order
//! variants, alpha-renaming, duplicate literals/facts, and specific rules that
//! the general rule subsumes. Every clause cites pages 14–16.
#![cfg(feature = "derived-gold")]

use rheo_reason::{Answer, Compaction, GroundAtom, evaluate_with, parse_program};

const BASE: &str = include_str!("gold/html5-a.rhl");
const PARAPHRASE: &str = include_str!("gold/html5-paraphrase.rhl");

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

#[test]
fn html5_paraphrase_compaction_preserves_closure_and_pointwise() {
    let paraphrase = parse_program(PARAPHRASE).expect("paraphrase corpus parses");
    let compact = evaluate_with(&paraphrase, Compaction::On).expect("compacted evaluates");
    let raw = evaluate_with(&paraphrase, Compaction::Off).expect("raw evaluates");
    let base = evaluate_with(&parse_program(BASE).expect("base parses"), Compaction::On)
        .expect("base evaluates");

    // The gate: closure and pointwise truth are independent of compaction and
    // of the paraphrase variants.
    assert_eq!(compact.state_hash(), raw.state_hash());
    assert_eq!(compact.pointwise_hash(), raw.pointwise_hash());
    assert_eq!(compact.state_hash(), base.state_hash());
    assert_eq!(compact.pointwise_hash(), base.pointwise_hash());

    assert_eq!(compact.stats.raw_rules, 8);
    assert_eq!(compact.stats.rules, 3);
    assert_eq!(compact.stats.subsumed_rules, 2);
    assert_eq!(compact.stats.raw_body_literals, 22);
    assert_eq!(compact.stats.canonical_body_literals, 8);
    assert!(compact.stats.rule_reduction() >= 2.0);
    assert!(compact.stats.body_reduction() >= 2.0);

    assert!(matches!(
        compact.answer(&atom("link_element", &["a"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        compact.answer(&atom("interactive_element", &["a"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        compact.answer(&atom("violates", &["a", "a"])),
        Answer::Unknown { .. }
    ));

    println!(
        "html5 paraphrase compaction: fact {:.2}x, rule {:.2}x, body {:.2}x, clause {:.2}x; \
         subsumed {}; state/pointwise equal",
        compact.stats.fact_reduction(),
        compact.stats.rule_reduction(),
        compact.stats.body_reduction(),
        compact.stats.clause_reduction(),
        compact.stats.subsumed_rules,
    );
}
