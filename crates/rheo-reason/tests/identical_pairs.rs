//! The duplicate-group edit the census reports, as an engine function.

use rheo_reason::code_source::identical_pairs;

#[test]
fn a_same_file_free_function_copy_is_a_pair() {
    let source = r#"
fn first(a: u64) -> u64 {
    a.wrapping_mul(3)
}

fn second(a: u64) -> u64 {
    a.wrapping_mul(3)
}

fn different(a: u64) -> u64 {
    a.wrapping_add(3)
}
"#;
    let pairs = identical_pairs(source);
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert_eq!(pairs[0].kept, "first");
    assert_eq!(pairs[0].copy, "second");
    let copy = &source[pairs[0].start..pairs[0].end];
    assert!(copy.contains("fn second"), "{copy}");
}

#[test]
fn a_method_in_another_impl_is_not_a_pair() {
    let source = r#"
impl A {
    pub fn wake(&mut self, key: u8) -> u8 { self.activate(key, 0) }
}
impl B {
    pub fn wake(&mut self, key: u8) -> u8 { self.activate(key, 0) }
}
"#;
    assert!(identical_pairs(source).is_empty(), "self binds different types");
}

#[test]
fn a_body_difference_is_not_a_pair() {
    let source = r#"
fn a(x: i32) -> i32 { x + 1 }
fn b(x: i32) -> i32 { x + 2 }
"#;
    assert!(identical_pairs(source).is_empty());
}

#[test]
fn a_public_name_is_api_and_is_not_renamed() {
    // The dzog3d `theme.rs` pair: both `pub fn`, identical bodies. The cut was
    // −4 lines and renamed a public function used by tests and `main.rs`, so it
    // is a contract change, not a duplicate.
    let source = r#"
pub fn bundle_camera(scene: &str) -> Option<i32> {
    parse(scene)
}

pub fn parse_camera_public(scene: &str) -> Option<i32> {
    parse(scene)
}
"#;
    assert!(
        identical_pairs(source).is_empty(),
        "an external `pub` name is API"
    );
}

#[test]
fn an_underscore_name_is_extracted_whole() {
    // Differential witness (mutation m10): a name truncated at `_` is a
    // different name, and the pair must still be found under its whole names.
    let source = r#"
fn bundle_camera(a: u64) -> u64 {
    a.wrapping_mul(3)
}

fn parse_camera(a: u64) -> u64 {
    a.wrapping_mul(3)
}
"#;
    let pairs = identical_pairs(source);
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert_eq!(pairs[0].kept, "bundle_camera");
    assert_eq!(pairs[0].copy, "parse_camera");
}

#[test]
fn a_pub_crate_name_is_still_a_cut() {
    // Differential witness (trap t01): `pub(crate)` is crate-internal, so the
    // pair is cut; only a bare `pub` is refused.
    let source = r#"
pub(crate) fn first(a: u64) -> u64 {
    a.wrapping_mul(3)
}

pub(crate) fn second(a: u64) -> u64 {
    a.wrapping_mul(3)
}
"#;
    let pairs = identical_pairs(source);
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert_eq!(pairs[0].kept, "first");
    assert_eq!(pairs[0].copy, "second");
}

#[test]
fn a_private_method_in_another_impl_is_not_a_pair() {
    // Differential witness (mutation n05): the `self` guard is what refuses a
    // private method pair; the public pair above is already refused by the
    // visibility guard, so it cannot see a broken `self` check.
    let source = r#"
impl A {
    fn wake(&mut self, key: u8) -> u8 { self.activate(key, 0) }
}
impl B {
    fn wake(&mut self, key: u8) -> u8 { self.activate(key, 0) }
}
"#;
    assert!(identical_pairs(source).is_empty(), "self binds different types");
}
