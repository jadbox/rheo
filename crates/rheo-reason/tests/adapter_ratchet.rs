//! The crate split's precondition, as a ratchet.
//!
//! `spec.rs` is the projector, and the crate split needs it to name no
//! adapter. It names twelve today, and the number may only go down: a ratchet
//! is what stops a refactor from being undone by the next feature.
//!
//! The count stops at the test module: a test may explain a body through any
//! adapter, because a test is not the projector.

#[test]
fn the_projector_never_names_more_adapters_than_it_does_today() {
    let spec = include_str!("../src/spec.rs");
    let production = spec.split("\nmod tests {").next().unwrap_or(spec);
    let count = production.matches("crate::spec_rust::").count()
        + production.matches("crate::code_ts::").count()
        + production.matches("crate::code_prose::").count()
        + production.matches("crate::code_py::").count();
    assert!(
        count <= 12,
        "spec.rs names {count} adapter calls; the ratchet is 12"
    );
}
