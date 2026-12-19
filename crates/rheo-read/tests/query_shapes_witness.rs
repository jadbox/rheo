//! P11.6 witness leg: discriminating tests for the reader's question shapes.

use rheo_read::query::{asks_definition, is_term_comparison};

#[test]
fn the_question_shapes_keep_their_documented_conditions() {
    // `["what is ", "what are ", "who is ", "who are ", "define "]` prefix.
    assert!(asks_definition("What is a distinction?"));
    assert!(asks_definition("define the implicate order"));
    assert!(!asks_definition("Is the basis empty?"));

    // `comparison_terms(&question.to_lowercase()).is_some()`
    assert!(is_term_comparison(
        "how is a distinction different from a shadow?"
    ));
    assert!(is_term_comparison(
        "what is the difference between an explicate and an implicate order?"
    ));
    assert!(is_term_comparison(
        "how does a liver related to kidney in similarities and differences?"
    ));
    assert!(is_term_comparison(
        "similarities and differences between liver and kidney"
    ));
    assert!(!is_term_comparison("what is a distinction?"));
}
