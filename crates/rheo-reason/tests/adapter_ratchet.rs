//! The crate split's precondition, as a ratchet.
//!
//! `spec.rs` is the projector; the crate split needs it to name no adapter.
//! It names none in production code now — the emitter lives in `spec_rust`, and
//! the verbs that spell a body live there with it. The one remaining mention is
//! the test module's import: a test of the projector may compose through the
//! emitter, because the split is about the projection path, not about what a
//! test is allowed to ask.
//!
//! The bound stays as a guard: it may never rise.

#[test]
fn the_projector_never_names_an_adapter_in_production() {
    let spec = include_str!("../src/spec.rs");
    let production = spec.split("\nmod tests {").next().unwrap_or(spec);
    let count = production.matches("crate::spec_rust::").count()
        + production.matches("crate::code_ts::").count()
        + production.matches("crate::code_prose::").count()
        + production.matches("crate::code_py::").count();
    assert_eq!(
        count, 0,
        "spec.rs names {count} adapters in production code"
    );
}
