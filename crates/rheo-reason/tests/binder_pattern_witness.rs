//! P11.6: a binder pattern is one name or a comma-separated list of names, and
//! the parts are trimmed — "a, b" is a pattern, "a, " is not.

#[test]
fn a_binder_pattern_trims_each_part() {
    assert!(rheo_reason::spec::is_binder_pattern("x"));
    assert!(rheo_reason::spec::is_binder_pattern("a, b"));
    assert!(rheo_reason::spec::is_binder_pattern("old, new, _"));
    assert!(!rheo_reason::spec::is_binder_pattern(""));
    assert!(!rheo_reason::spec::is_binder_pattern("a, "));
    assert!(!rheo_reason::spec::is_binder_pattern("a, b c"));
}
