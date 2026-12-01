//! A recovery is a general clause; TypeScript has no spelling for it, so the
//! emitter refuses it by name rather than inventing one.

#[test]
fn a_try_recovery_is_refused_by_name_for_typescript() {
    let sentence = "`parse` try [sets `value` to `int(text)`] except `Error` [sets `value` to `0`]; returns `value`.";
    let spec = rheo_reason::spec::project_prose("body", sentence).expect("spec");
    let reason = rheo_ts::synthesize_spec(&spec, "function parse(text: string): number")
        .expect_err("TypeScript has no try spelling");
    assert!(
        reason.contains("a try recovery is not declared for TypeScript"),
        "{reason}"
    );
}
