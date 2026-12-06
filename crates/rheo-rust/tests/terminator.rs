//! P3: a `let` with a braced struct-literal value keeps its `;`, and the next
//! statement stays separate. The binding is a statement, not the tail value:
//! `Page { parts }` is a value and a method chain, but the binding that carries
//! it ends at its own terminator.

fn round_trip(source: &str, name: &str, signature: &str) -> String {
    let slice = rheo_reason::code_source::function_slice(source, name).expect("slice");
    let explanation = rheo_rust::code_prose::explain_function(slice).expect("explain");
    let spec = rheo_reason::spec::project_prose("body", &explanation).expect("project");
    rheo_rust::synth_with(&spec, Some(signature))
        .expect("synth")
        .body
}

#[test]
fn a_braced_binding_keeps_its_terminator() {
    let shapes = [
        // The binding is followed by the tail value.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    page\n}\n",
        // The binding is followed by another statement.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    page.save();\n    page\n}\n",
        // The binding is followed by another binding.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    let other = page.clone();\n    other\n}\n",
    ];
    for source in shapes {
        let body = round_trip(source, "make", "fn make(parts: Vec<u8>) -> Page");
        assert!(
            body.contains("Page { parts };"),
            "the binding keeps its `;`: {body}"
        );
        let after = body
            .split_once("Page { parts };")
            .map(|(_, after)| after)
            .unwrap_or("");
        assert!(
            after.contains('\n'),
            "the next statement stays separate: {body}"
        );
    }
}

/// A `let` inside a loop body is a binding, not a `sets` of a place: the
/// binding keeps its `;` and the composed reader owns it.
#[test]
fn a_loop_binding_is_a_binding_not_a_set() {
    let source = "fn f(xs: &[u8]) -> u8 {\n    let mut n = 0;\n    for x in xs {\n        let y = *x;\n    }\n    n\n}\n";
    let body = round_trip(source, "f", "fn f(xs: &[u8]) -> u8");
    assert!(
        body.contains("let y = *x;"),
        "the loop binding keeps its `;`: {body}"
    );
}

/// The terminator is the statement's: a terminated call is a step, an
/// unterminated call is the body's value.
#[test]
fn a_terminated_call_is_a_step_and_an_unterminated_call_is_the_value() {
    let step = round_trip(
        "fn f(xs: &[i32]) {\n    g(xs);\n}\n",
        "f",
        "fn f(xs: &[i32])",
    );
    assert!(
        step.contains("g(xs);"),
        "a terminated call is a step: {step}"
    );
    let value = round_trip(
        "fn f(xs: &[i32]) -> i32 {\n    g(xs)\n}\n",
        "f",
        "fn f(xs: &[i32]) -> i32",
    );
    assert!(
        value.trim_end().ends_with("g(xs)"),
        "an unterminated call is the value: {value}"
    );
    assert!(!value.contains("g(xs);"), "the value has no `;`: {value}");
}
