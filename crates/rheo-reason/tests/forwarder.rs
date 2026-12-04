//! The code projection of the prose transitive reduction: a private forwarding
//! wrapper is a stated edge implied by its callee, and an identity is a stated
//! edge implied by its argument. The law elides both and substitutes calls.

use rheo_reason::code_source::{forwarder, identity, library_function_names, reduce_forwarders};

const DENSE: &str = "\
fn f5(x: i32) -> i32 {
    x
}

fn f4(x: i32) -> i32 {
    f5(x)
}

fn f3(x: i32) -> i32 {
    f4(x)
}

fn f2(x: i32) -> i32 {
    f3(x)
}

fn f1(x: i32) -> i32 {
    f2(x)
}

fn f0(x: i32) -> i32 {
    f1(x)
}

pub fn total(x: i32) -> i32 {
    f0(x)
}
";

const VALUE: &str = "\
fn base(x: i32) -> i32 {
    x
}

fn forward(x: i32) -> i32 {
    base(x)
}

pub fn run() -> i32 {
    let pointer = forward;
    pointer(1)
}
";

#[test]
fn a_forwarder_is_a_private_alias_of_its_callee() {
    let found = forwarder(DENSE, "f0").expect("f0 forwards to f1");
    assert_eq!(found.callee, "f1");
    assert!(
        forwarder(DENSE, "total").is_none(),
        "a public fn is not a wrapper"
    );
}

#[test]
fn an_identity_is_its_sole_parameter() {
    assert!(identity(DENSE, "f5").is_some());
    assert!(identity(DENSE, "f4").is_none());
}

#[test]
fn a_dense_wrapper_chain_collapses_to_the_core() {
    let (reduced, removed) = reduce_forwarders(DENSE);
    assert_eq!(
        removed,
        vec!["f0", "f1", "f2", "f3", "f4", "f5"],
        "{reduced}"
    );
    assert_eq!(library_function_names(&reduced), vec!["total"], "{reduced}");
    assert!(
        reduced.contains("pub fn total(x: i32) -> i32 {\n    x\n}"),
        "{reduced}"
    );
    assert!(
        reduced.lines().count() < DENSE.lines().count() / 2,
        "{reduced}"
    );
}

#[test]
fn a_forwarder_with_reordered_arguments_is_refused() {
    let source =
        "fn shuffle(x: i32, y: i32) -> i32 { base(y, x) }\nfn base(a: i32, b: i32) -> i32 { a }\n";
    assert!(forwarder(source, "shuffle").is_none());
}

#[test]
fn a_statement_call_is_a_step_not_a_wrapper() {
    let source = "fn record(x: i32) { emit_fn(x); }\nfn emit_fn(x: i32) { let _ = x; }\n";
    assert!(forwarder(source, "record").is_none());
}

#[test]
fn a_method_is_not_a_free_forwarder() {
    let source = "impl S {\n    fn get(&self) -> i32 { self.value }\n}\n";
    assert!(forwarder(source, "S.get").is_none());
}

#[test]
fn a_forwarder_used_as_a_value_is_kept() {
    let (reduced, removed) = reduce_forwarders(VALUE);
    // The identity `base` is unreferenced and may be elided; the wrapper
    // `forward` is used as a value, so its definition stays and the pointer
    // still resolves.
    assert_eq!(removed, vec!["base"], "{removed:?}\n{reduced}");
    assert!(reduced.contains("fn forward(x: i32) -> i32"), "{reduced}");
    assert!(reduced.contains("let pointer = forward;"), "{reduced}");
}

#[test]
fn a_mutual_wrapper_cycle_is_refused() {
    let source = "fn alpha(x: i32) -> i32 { beta(x) }\n\nfn beta(x: i32) -> i32 { alpha(x) }\n\npub fn run(x: i32) -> i32 { alpha(x) }\n";
    let (reduced, removed) = reduce_forwarders(source);
    assert!(removed.is_empty(), "{removed:?}\n{reduced}");
    assert!(
        reduced.contains("fn alpha(x: i32) -> i32 { beta(x) }"),
        "{reduced}"
    );
}

#[test]
fn a_documented_wrapper_is_refused() {
    let source = "/// The public name.\nfn forward(x: i32) -> i32 { base(x) }\n\nfn base(x: i32) -> i32 { x }\n";
    assert!(forwarder(source, "forward").is_none());
}

#[test]
fn a_crate_visible_wrapper_is_refused() {
    let source =
        "pub(crate) fn forward(x: i32) -> i32 { base(x) }\n\nfn base(x: i32) -> i32 { x }\n";
    assert!(forwarder(source, "forward").is_none());
}

#[test]
fn the_entry_point_is_never_a_wrapper() {
    let source = "fn run() { let _ = 1; }\n\nfn main() {\n    run()\n}\n";
    assert!(forwarder(source, "main").is_none());
    assert!(identity(source, "main").is_none());
    let (reduced, removed) = reduce_forwarders(source);
    assert!(reduced.contains("fn main()"), "{removed:?}\n{reduced}");
}
