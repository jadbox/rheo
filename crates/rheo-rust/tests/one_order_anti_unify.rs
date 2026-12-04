//! S2.1: two real bodies generalize to one law and specialize back.
//!
//! The test lives in the adapter crate: the engine owns the LGG, the adapter
//! owns the prose→body projection it runs on.

use rheo_reason::adapter::project_prose;
use rheo_reason::anti_unify::{apply, generalize};
use rheo_reason::core_ir::CoreIR;
use rheo_reason::synth_body::body_from_spec;

fn body(sentence: &str) -> CoreIR {
    let spec = project_prose("body", sentence).expect("prose");
    body_from_spec(&spec).expect("body").lower()
}

#[test]
fn two_real_sums_share_one_law() {
    let plain = body("returns the sum of `values`");
    let mapped = body("maps each `item` in `items` to `item.cents` and returns the sum of them");
    let generalization = generalize(&plain, &mapped).expect("one sum");
    assert_eq!(
        apply(&generalization.term, &generalization.left).key(),
        plain.key(),
        "the left specialization is the original"
    );
    assert_eq!(
        apply(&generalization.term, &generalization.right).key(),
        mapped.key(),
        "the right specialization is the original"
    );
    let key = generalization.term.key();
    assert!(key.contains("sum"), "the shared step is the sum: {key}");
    assert!(
        !key.starts_with("?0"),
        "a bare variable is not a shared law: {key}"
    );
    eprintln!("lgg: {key}");
    eprintln!(
        "distinctions: {} metavariables",
        generalization.left.0.len()
    );
}

#[test]
fn unrelated_bodies_are_refused() {
    let sum = body("returns the sum of `values`");
    let quote = body("returns the quotient and remainder of value divided by 100");
    assert!(
        generalize(&sum, &quote).is_none(),
        "a sum and a quotient are not one law"
    );
}
