//! A backtick inside a string or char literal is data, at any nesting depth —
//! including a multi-line macro argument. A backtick that survives the mask is
//! a prose sentence that leaked into the body, and still refuses.

use rheo_reason::spec::{Effect, Span, Spec, project_prose};
use rheo_rust::code_prose::explain_function;
use rheo_rust::synth_with;

#[test]
fn a_string_backtick_inside_a_macro_argument_emits() {
    let source = r#"fn refuse_code_query(target: &str, json: bool) -> ExitCode {
    let message = format!("refused: `{target}`; retry");
    if json {
        println!(
            "{}",
            serde_json::json!({"message": message})
        );
    } else {
        println!("{message}");
    }
    ExitCode::from(1)
}
"#;
    let prose = explain_function(source).expect("explain");
    let spec = project_prose("rebuild", &prose).expect("project");
    let made = synth_with(
        &spec,
        Some("fn refuse_code_query(target: &str, json: bool) -> ExitCode"),
    )
    .expect("synth");
    // The backtick pair stays inside the literal; neither is a sentence.
    assert!(
        made.body.contains("\"refused: `{target}`; retry\""),
        "{}",
        made.body
    );
    assert!(made.body.contains("if json {"), "{}", made.body);
}

#[test]
fn a_char_literal_backtick_in_a_returned_value_emits() {
    let source = r#"fn owner_only(head: &str) -> bool {
    let head = head.trim();
    if let Some(inner) = head.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')) {
        return !inner.is_empty() && !inner.contains('`');
    }
    !head.is_empty() && head.chars().all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '$')
}
"#;
    let prose = explain_function(source).expect("explain");
    let spec = project_prose("rebuild", &prose).expect("project");
    let made = synth_with(&spec, Some("fn owner_only(head: &str) -> bool")).expect("synth");
    // The `return` value is a code span that contains `'`'`; its fence must
    // widen, or the projection splits it at the literal backtick.
    assert!(made.body.contains("contains('`')"), "{}", made.body);
}

#[test]
fn a_backtick_outside_every_string_still_refuses() {
    let spec = Spec {
        claim: "a leaked sentence".to_string(),
        effects: vec![Effect {
            kind: "bind",
            subject: "x".to_string(),
            // Not one whole span: a fence among code is a leaked sentence.
            relation: "`x` + y".to_string(),
            object: "let".to_string(),
            declaration: String::new(),
            form: String::new(),
            binders: String::new(),
            span: Span {
                source: "leak".to_string(),
                line: 1,
            },
        }],
    };
    let err = synth_with(&spec, Some("fn f() -> i64")).expect_err("a leak must refuse");
    assert!(err.contains("a sentence, not code"), "{err}");
}
