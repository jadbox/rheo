//! P11.6 witness leg: a callback bound at a labelled call is callable.

#[test]
fn a_labelled_call_binds_its_callback_and_a_declaration_does_not() {
    let source = "test(\"adds two numbers\", () => { expect(add(1, 2)).toBe(3); });\nfunction add(a: number, b: number) { return a + b; }\n";
    // `call_site(source, name).is_some()` — the call binds `test("…")`.
    assert!(rheo_ts::code_ts::is_callable(source, "test(\"adds two numbers\")"));
    assert!(!rheo_ts::code_ts::is_callable(source, "add"));
    assert!(!rheo_ts::code_ts::is_callable(source, "adds two numbers"));
}
