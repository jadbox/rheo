//! The TypeScript request door: a natural phrase becomes a function only when
//! the emitted body reads back to the same mechanism.

const BUILT: &[&str] = &[
    "add a function named is_empty(text: string): boolean that returns whether text is empty",
    "add a function named positives that keeps only the positive values",
    "add a function named doubled that doubles every value",
    "add a function named total that adds up the values",
];

#[test]
fn a_ts_request_builds_only_when_its_body_re_projects() {
    let mut built = 0usize;
    for request in BUILT {
        match rheo_ts::request_loop(request) {
            Ok((made, spec, explanation)) => {
                built += 1;
                assert!(made.source.contains("export function "), "{request}");
                assert!(!spec.effects.is_empty(), "{request}");
                assert!(!explanation.trim().is_empty(), "{request}");
            }
            Err(reason) => panic!("{request}: refused: {reason}"),
        }
    }
    assert_eq!(built, BUILT.len(), "the TS request door lost a row");
}

#[test]
fn a_declared_ts_signature_types_the_body() {
    let (made, _, _) = rheo_ts::request_loop(
        "add a function named is_empty(text: string): boolean that returns whether text is empty",
    )
    .expect("declared signature");
    assert!(
        made.source.contains("export function is_empty(text: string): boolean"),
        "{}",
        made.source
    );
}

#[test]
fn the_rust_idiom_row_refuses_by_name() {
    let reason = rheo_ts::request_loop(
        "add a function named first_negative that returns the first negative value in values, or None when there is none",
    )
    .expect_err("a Rust-only clause is not TypeScript");
    assert!(reason.contains("does not read back"), "{reason}");
}
