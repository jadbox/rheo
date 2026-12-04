//! The same prose sentence through the TypeScript emitter.

use rheo_reason::adapter::project_prose;

const SENTENCE: &str = "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";

#[test]
fn an_argmin_sentence_synthesizes_a_null_safe_reduce() {
    let spec = project_prose("at", SENTENCE).expect("spec");
    let made = rheo_ts::synthesize_spec(
        &spec,
        "export function at(times: number[], time: number): number",
    )
    .expect("emit");
    assert!(
        made.body
            .contains("reduce<{ index: number; d: number } | null>"),
        "{}",
        made.body
    );
    assert!(made.body.contains("d < Infinity"), "{}", made.body);
    assert!(made.body.contains(")?.index ?? 0"), "{}", made.body);
}
