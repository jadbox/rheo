//! A condition the simple-comparison law cannot name is carried verbatim.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;

#[test]
fn a_compound_condition_is_carried_verbatim() {
    let sentence = r#"`number` returns `format!("{}", value.round() as i64)` when `(value - value.round()).abs() < 1e-9`; otherwise `format!("{value:.3}").trim_end_matches('0').trim_end_matches('.').to_string()`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn number(value: f64) -> String")).expect("synth");
    assert!(
        made.body
            .contains("(value - value.round()).abs() < 1e-9"),
        "the compound condition is verbatim:\n{}",
        made.body
    );
}
