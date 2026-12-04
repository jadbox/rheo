//! A group-by is one fold into buckets, and the prose sentence and the real
//! TypeScript body share its key.
//!
//! The source is the verbatim body of
//! `tmpagent/daily-ts2-opt/src/rank.ts:groupBy` (an untracked scratch corpus),
//! so the test is a clean-checkout gate: an inline fixture, not a path.

use rheo_reason::adapter::{body_from_spec, project_prose};

const GROUP_BY: &str = "export function groupBy<T, K extends string>(\n  items: readonly T[],\n  keyOf: (item: T) => K,\n): Record<K, T[]> {\n  const groups = {} as Record<K, T[]>;\n  for (const item of items) {\n    const key = keyOf(item);\n    const bucket = groups[key];\n    if (bucket) {\n      bucket.push(item);\n    } else {\n      groups[key] = [item];\n    }\n  }\n  return groups;\n}\n";

#[test]
fn the_ast_reads_the_real_group_by() {
    let body = rheo_ts::code_ts::body_from_ast(GROUP_BY, "groupBy").expect("group-by");
    assert_eq!(body.operation(), Ok("group_by"), "{body:?}");
    // An expression body is not this shape: the lens refuses by name.
    let expression = "export function firstTag(task: Task): string {\n  return task.tags[0] ?? \"untagged\";\n}\n";
    assert!(
        rheo_ts::code_ts::body_from_ast(expression, "firstTag").is_err(),
        "an expression body is not a group-by"
    );
}

#[test]
fn the_prose_and_the_ast_group_by_share_one_key() {
    let ast = rheo_ts::code_ts::body_from_ast(GROUP_BY, "groupBy").expect("ast");
    let prose = project_prose(
        "body",
        "`groupBy` groups each `item` in `items` by `keyOf(item)`.",
    )
    .expect("prose");
    let body = body_from_spec(&prose).expect("body");
    assert_eq!(body.operation(), Ok("group_by"));
    assert_eq!(ast.key(), body.key(), "one group-by, two projections");
}
