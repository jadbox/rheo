//! The same prose sentence through the Python emitter.

use rheo_reason::adapter::project_prose;

const SENTENCE: &str = "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";

#[test]
fn an_argmin_sentence_synthesizes_a_filtered_generator() {
    let spec = project_prose("at", SENTENCE).expect("spec");
    let made = rheo_py::synthesize_spec("at", "times, time", &spec).expect("emit");
    assert!(
        made.body
            .contains("if (d := (sample - time).abs()) < float(\"inf\")"),
        "{}",
        made.body
    );
    assert!(made.body.contains("default=(0, 0.0)"), "{}", made.body);
}
