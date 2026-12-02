//! The TypeScript request door: a natural phrase becomes a function only when
//! the emitted body reads back to the same mechanism.

const BUILT: &[&str] = &[
    "add a function named is_empty(text: string): boolean that returns whether text is empty",
    "add a function named positives that keeps only the positive values",
    "add a function named doubled that doubles every value",
    "add a function named total that adds up the values",
    "add a function named first_negative(values: number[]): number | undefined that returns the first `value` in `values` when `value < 0`, or `None` when there is none",
    "add a function named first_negative_index(values: number[]): number that returns the index of the first `value` in `values` when `value < 0`, or `-1` when there is none",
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
        made.source
            .contains("export function is_empty(text: string): boolean"),
        "{}",
        made.source
    );
}

#[test]
fn the_first_match_row_is_one_clause_in_both_languages() {
    let (made, _, _) = rheo_ts::request_loop(
        "add a function named first_negative(values: number[]): number | undefined that returns the first `value` in `values` when `value < 0`, or `None` when there is none",
    )
    .expect("the neutral first-match clause");
    assert!(
        made.source.contains("values.find((value) => value < 0)"),
        "{}",
        made.source
    );
}
