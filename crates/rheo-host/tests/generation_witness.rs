//! P11.6 witness leg: the generation form (retrieval cue ∧ style frame).

use rheo_host::form::is_generation;

#[test]
fn a_generation_request_wears_a_retrieval_cue_and_a_style_frame() {
    // `CUES.iter().any(|cue| lower.starts_with(cue))` ∧ `GENERATION` contains a frame.
    assert!(is_generation("write a poem in the style of Rumi"));
    assert!(is_generation("give me a scene inspired by the field"));
    assert!(!is_generation("write a report about the basis"));
    assert!(!is_generation("in the style of Rumi, what is the basis?"));
}
