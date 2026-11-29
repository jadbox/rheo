use rheo_reason::code_prose::explain_function;
use rheo_reason::spec::project_prose;
use rheo_reason::spec_rust::synth_with;

#[test]
fn a_raw_string_is_one_literal_and_round_trips() {
    let source = r##"fn doc() -> String {
    let text = r#"a; b // c { d }"#;
    text
}
"##;
    let explanation = explain_function(source).expect("explain");
    assert!(explanation.contains("a; b // c { d }"), "{explanation}");
    let spec = project_prose("body", &explanation).expect("project");
    let made = synth_with(&spec, Some("fn doc() -> String")).expect("synth");
    assert!(made.body.contains("a; b // c { d }"), "{}", made.body);
}
