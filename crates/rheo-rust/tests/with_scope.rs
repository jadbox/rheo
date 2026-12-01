//! A scope is a general clause; Rust has no spelling for it, so the emitter
//! refuses it by name rather than inventing one.

#[test]
fn a_with_scope_is_refused_by_name_for_rust() {
    let sentence = "`f` with `open(path)` as `handle` [returns `json.load(handle)`].";
    let spec = rheo_reason::spec::project_prose("body", sentence).expect("spec");
    let reason = rheo_rust::synth_with(&spec, Some("pub fn f(path: &str) -> String"))
        .expect_err("Rust has no with spelling");
    assert!(
        reason.contains("a with scope is not declared for Rust"),
        "{reason}"
    );
}
