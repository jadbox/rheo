//! S0.3 pilot: the AST reads an accumulator loop the string reader loses.
//!
//! `totalScore` writes `total = total + entry.score`; the sentence reader
//! sees a loop. The adapter's tree sees the reduction. The two projections
//! must be one `CoreIR`.

use std::path::PathBuf;

use rheo_reason::adapter::project_prose;
use rheo_reason::synth_body::body_from_spec;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_ast_reads_the_accumulator_the_sentence_loses() {
    let source =
        std::fs::read_to_string(repo().join("tmpagent/inbox/src/inbox.ts")).expect("inbox corpus");
    let ast = rheo_ts::code_ts::core_ir(&source, "totalScore").expect("an accumulator loop");
    let prose = body_from_spec(
        &project_prose(
            "body",
            "maps each `entry` in `entries` to `entry.score` and returns the sum of them",
        )
        .expect("prose"),
    )
    .expect("body")
    .lower();
    assert_eq!(ast.key(), prose.key(), "one operation, two projections");
    assert!(ast.key().contains("sum"), "{}", ast.key());
}

/// The measured lift: the sentence reader still says `loop`; the AST lens says
/// `reduce`. One body on the 26-function TS sample.
#[test]
fn the_lens_reads_a_loop_the_sentence_loses() {
    let source =
        std::fs::read_to_string(repo().join("tmpagent/inbox/src/inbox.ts")).expect("inbox corpus");
    let sentence = rheo_ts::code_ts::explain_function(&source, "totalScore").expect("sentence");
    let body = body_from_spec(&project_prose("body", &sentence).expect("prose")).expect("body");
    assert_eq!(
        body.operation(),
        Err("loop"),
        "the sentence projection loses it"
    );
    assert!(
        rheo_ts::code_ts::core_ir(&source, "totalScore")
            .expect("ast")
            .key()
            .contains("sum"),
        "the AST lens sees the sum"
    );
}

#[test]
fn a_non_accumulator_body_is_refused() {
    let source = "export function f(x: number): number {\n  return x + 1;\n}\n";
    assert!(rheo_ts::code_ts::core_ir(source, "f").is_err());
}
