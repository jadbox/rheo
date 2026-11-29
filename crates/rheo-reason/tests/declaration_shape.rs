//! The declaration shape, pinned before the reader changes: a `mut` binding
//! keeps its keyword in the sentence, in the same slot as the name, and the
//! emitter writes `let mut`. A change that moves the keyword must fail here
//! first, not in the corpus.

use rheo_reason::code_prose::explain_function;
use rheo_reason::spec::project_prose;
use rheo_reason::spec_rust::synth_with;

#[test]
fn a_mut_binding_keeps_its_keyword_in_the_sentence() {
    let source =
        "pub fn total(v: &[u8]) -> usize {\n    let mut n = 0;\n    n += v.len();\n    n\n}\n";
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains("binds `mut n` to"),
        "the declaration is the subject: {sentence}"
    );
}

#[test]
fn a_mut_binding_emits_its_keyword() {
    let sentence = "`total` binds `mut n` to `0`; sets `n` to `n + v.len()`; returns `n`.";
    let spec = project_prose("t", sentence).expect("project");
    let made = synth_with(&spec, Some("pub fn total(v: &[u8]) -> usize")).expect("emit");
    assert!(made.body.contains("let mut n = 0"), "{}", made.body);
}

#[test]
fn a_plain_binding_has_no_keyword_in_the_sentence() {
    let source = "pub fn k(a: i64) -> i64 {\n    let x = a;\n    x + 1\n}\n";
    let sentence = explain_function(source).expect("explain");
    assert!(!sentence.contains("binds `let"), "{sentence}");
    assert!(sentence.contains("binds x to"), "{sentence}");
}
