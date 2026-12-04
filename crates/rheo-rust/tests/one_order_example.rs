//! One order: a doc-comment example is shown, not asserted. The prose analogue
//! is an example paragraph that is a candidate, not a factual premise.

use rheo_rust::code_prose::explain_function;

#[test]
fn a_doc_example_is_not_the_contract() {
    let bare = "fn f(x: i32) -> i32 { if x > 0 { 1 } else { 0 } }";
    let with_example = "/// # Examples\n/// ```rust\n/// f(1);\n/// ```\nfn f(x: i32) -> i32 { if x > 0 { 1 } else { 0 } }";
    let bare = explain_function(bare).expect("bare function");
    let example = explain_function(with_example).expect("function with doc example");
    assert_eq!(bare, example, "a doc example is not the contract");
}
