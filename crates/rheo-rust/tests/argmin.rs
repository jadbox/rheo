//! The prose sentence for an argmin becomes the same domain-filtered body the
//! source law emits. One sentence, one row, three adapters.

use rheo_reason::adapter::project_prose;

const SENTENCE: &str = "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";

#[test]
fn an_argmin_sentence_synthesizes_the_domain_filtered_body() {
    let spec = project_prose("at", SENTENCE).expect("spec");
    let made = rheo_rust::synth_with(&spec, Some("pub fn at(times: &[f64], time: f64) -> i64"))
        .expect("emit");
    assert!(
        made.body.contains(".filter(|(_, d)| *d < f64::INFINITY)"),
        "{}",
        made.body
    );
    assert!(
        made.body
            .contains(".map(|(index, _)| index as i64).unwrap_or(0)"),
        "{}",
        made.body
    );
}

#[test]
fn the_written_argmin_explains_as_its_sentence() {
    let source = "pub fn at(times: &[f64], time: f64) -> i64 {\n    times.iter().enumerate().map(|(index, sample)| (index, (sample - time).abs())).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index as i64).unwrap_or(0)\n}\n";
    let prose = rheo_rust::code_prose::explain_function(source).expect("explain");
    assert!(
        prose.contains("returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`"),
        "{prose}"
    );
}

#[test]
fn the_written_element_argmin_explains_as_its_sentence() {
    let source = "pub fn earliest(events: &[Event]) -> Option<i64> {\n    events.iter().min_by_key(|event| event.page).copied()\n}\n";
    let prose = rheo_rust::code_prose::explain_function(source).expect("explain");
    assert!(
        prose.contains("returns the `event` in `events` with the smallest `event.page` or `None`"),
        "{prose}"
    );
}
