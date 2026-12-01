//! A scope is a general clause; TypeScript has no spelling for it, so the
//! emitter refuses it by name rather than inventing one.

#[test]
fn a_with_scope_is_refused_by_name_for_typescript() {
    let sentence = "`f` with `open(path)` as `handle` [returns `read(handle)`].";
    let spec = rheo_reason::spec::project_prose("body", sentence).expect("spec");
    let reason = rheo_ts::synthesize_spec(&spec, "function f(path: string): string")
        .expect_err("TypeScript has no with spelling");
    assert!(
        reason.contains("a with scope is not declared for TypeScript"),
        "{reason}"
    );
}
