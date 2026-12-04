//! A group-by is one fold into buckets, and the prose sentence and the real
//! TypeScript body share its key.

use rheo_reason::adapter::{body_from_spec, project_prose};

fn rank_source() -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/daily-ts2-opt/src/rank.ts");
    std::fs::read_to_string(path).expect("rank.ts")
}

#[test]
fn the_ast_reads_the_real_group_by() {
    let source = rank_source();
    let body = rheo_ts::code_ts::body_from_ast(&source, "groupBy").expect("group-by");
    assert_eq!(body.operation(), Ok("group_by"), "{body:?}");
    // An expression body is not this shape: the lens refuses by name.
    assert!(
        rheo_ts::code_ts::body_from_ast(&source, "firstTag").is_err(),
        "an expression body is not a group-by"
    );
}

#[test]
fn the_prose_and_the_ast_group_by_share_one_key() {
    let source = rank_source();
    let ast = rheo_ts::code_ts::body_from_ast(&source, "groupBy").expect("ast");
    let prose = project_prose(
        "body",
        "`groupBy` groups each `item` in `items` by `keyOf(item)`.",
    )
    .expect("prose");
    let body = body_from_spec(&prose).expect("body");
    assert_eq!(body.operation(), Ok("group_by"));
    assert_eq!(ast.key(), body.key(), "one group-by, two projections");
}
