//! The AST lens reads the emitted argmin spelling into the engine contract.

use rheo_reason::adapter::{ArgTarget, Body, KeyOrder, NoWinner, Tie};

const PICK: &str = "fn pick(candidates: Vec<Item>) -> Option<Item> { \
                    candidates.into_iter().min_by_key(|x| x.score) }";

#[test]
fn the_ast_lens_reads_argmin_with_the_min_by_key_contract() {
    let body = rheo_rust::core_ast::body_from_ast(PICK, "pick").expect("argmin");
    match &body {
        Body::ArgMin {
            transform,
            key,
            target,
            tie,
            order,
            no_winner,
        } => {
            assert_eq!(transform.collection, "candidates");
            assert_eq!(key, &("x".to_string(), "x.score".to_string()));
            assert_eq!(*target, ArgTarget::Element);
            assert_eq!(*tie, Tie::First);
            assert_eq!(*order, KeyOrder::Total);
            assert_eq!(*no_winner, NoWinner::Partial);
        }
        other => panic!("not an argmin: {other:?}"),
    }
    let again = rheo_rust::core_ast::body_from_ast(PICK, "pick").expect("argmin");
    assert_eq!(body.key(), again.key());
}

#[test]
fn a_non_argmin_key_call_is_refused_by_name() {
    let source = "fn pick(candidates: Vec<Item>) -> Option<Item> { \
                  candidates.into_iter().max_by_key(|x| x.score) }";
    let error = rheo_rust::core_ast::body_from_ast(source, "pick").unwrap_err();
    assert_eq!(error, "not an accumulator or build loop");
}
