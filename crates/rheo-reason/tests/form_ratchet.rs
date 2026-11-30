//! The form layer's ratchet: one carrier, and it stays one.
//!
//! Four carriers answered one question (`braced`, `object: "flat"`, the
//! `else`/`otherwise` relation, `declaration`) and each cost attempts to
//! reconcile. `Effect.form` is the one field now; this test fails if a fifth
//! spelling of the same fact reappears.

#[test]
fn the_source_shape_has_one_carrier() {
    let sources = [
        ("sequence.rs", include_str!("../src/sequence.rs")),
        ("spec.rs", include_str!("../src/spec.rs")),
        ("synth_body.rs", include_str!("../src/synth_body.rs")),
        // The TypeScript adapter moved to its own crate; the ratchet reads it
        // from there rather than pinning the file to the engine.
        (
            "code_ts.rs",
            Box::leak(
                std::fs::read_to_string(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../rheo-ts/src/code_ts.rs"),
                )
                .expect("the adapter source")
                .into_boxed_str(),
            ),
        ),
    ];
    for (name, text) in sources {
        // The retired spellings. Each one was a carrier for the same fact.
        for retired in [
            "object: \"flat\"",
            "object != \"flat\"",
            "relation == \"else\"",
        ] {
            assert!(
                !text.contains(retired),
                "{name} carries the source shape twice: {retired}"
            );
        }
    }
    // And the field is used where the fact is stated and read.
    let synth = include_str!("../src/synth_body.rs");
    assert!(synth.contains("effect.form"), "the guard reads `form`");
}
