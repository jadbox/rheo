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
    let source = "fn flip(x: i32, y: i32) -> i32 { g(y, x) }\nfn g(a: i32, b: i32) -> i32 { a }\n";
    assert!(forwarder(source, "flip").is_none());
}

#[test]
fn a_statement_call_is_a_step_not_a_wrapper() {
    let source = "fn log(x: i32) { emit(x); }\nfn emit(x: i32) { let _ = x; }\n";
    assert!(forwarder(source, "log").is_none());
}

#[test]
fn a_method_is_not_a_free_forwarder() {
    let source = "impl S {\n    fn get(&self) -> i32 { self.value }\n}\n";
    assert!(forwarder(source, "S.get").is_none());
}

#[test]
fn a_forwarder_used_as_a_value_is_kept() {
    let source = "\
fn g(x: i32) -> i32 { x }

fn f(x: i32) -> i32 { g(x) }

pub fn run() -> i32 {
    let pointer = f;
    pointer(1)
}
";
    let (reduced, removed) = reduce_forwarders(source);
    // The identity `g` is unreferenced and may be elided; the wrapper `f` is
    // used as a value, so its definition stays and the pointer still resolves.
    assert_eq!(removed, vec!["g"], "{removed:?}\n{reduced}");
    assert!(reduced.contains("fn f(x: i32) -> i32"), "{reduced}");
    assert!(reduced.contains("let pointer = f;"), "{reduced}");
}

#[test]
fn a_mutual_wrapper_cycle_is_refused() {
    let source = "fn a(x: i32) -> i32 { b(x) }\n\nfn b(x: i32) -> i32 { a(x) }\n\npub fn run(x: i32) -> i32 { a(x) }\n";
    let (reduced, removed) = reduce_forwarders(source);
    assert!(removed.is_empty(), "{removed:?}\n{reduced}");
    assert!(
        reduced.contains("fn a(x: i32) -> i32 { b(x) }"),
        "{reduced}"
    );
}

#[test]
fn a_documented_wrapper_is_refused() {
    let source =
        "/// The public name.\nfn f(x: i32) -> i32 { g(x) }\n\nfn g(x: i32) -> i32 { x }\n";
    assert!(forwarder(source, "f").is_none());
}

#[test]
fn a_crate_visible_wrapper_is_refused() {
    let source = "pub(crate) fn f(x: i32) -> i32 { g(x) }\n\nfn g(x: i32) -> i32 { x }\n";
    assert!(forwarder(source, "f").is_none());
}
