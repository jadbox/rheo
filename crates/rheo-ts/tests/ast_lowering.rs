//! S0.3 pilot: the AST reads an accumulator loop the string reader loses.
//!
//! `totalScore` writes `total = total + entry.score`; the sentence reader
//! sees a loop. The adapter's tree sees the reduction. The two projections
//! must be one `CoreIR`.

use rheo_reason::adapter::project_prose;
use rheo_reason::synth_body::body_from_spec;

/// The real `tmpagent/inbox/src/inbox.ts` witness, inlined so the clean
/// checkout runs the same test.
const TOTAL_SCORE: &str = "import { Entry } from \"./model\";\n\nexport function totalScore(entries: Entry[]): number {\n  let total = 0;\n  for (const entry of entries) {\n    total = total + entry.score;\n  }\n  return total;\n}\n";

#[test]
fn the_ast_reads_the_accumulator_the_sentence_loses() {
    let ast = rheo_ts::code_ts::core_ir(TOTAL_SCORE, "totalScore").expect("an accumulator loop");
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
    let sentence = rheo_ts::code_ts::explain_function(TOTAL_SCORE, "totalScore").expect("sentence");
    let body = body_from_spec(&project_prose("body", &sentence).expect("prose")).expect("body");
    assert_eq!(
        body.operation(),
        Err("loop"),
        "the sentence projection loses it"
    );
    assert!(
        rheo_ts::code_ts::core_ir(TOTAL_SCORE, "totalScore")
            .expect("ast")
            .key()
            .contains("sum"),
        "the AST lens sees the sum"
    );
}

const SUBJECTS: &str = "export function subjects(entries: Entry[]): string[] {\n  const out: string[] = [];\n  for (const entry of entries) {\n    out.push(entry.subject);\n  }\n  return out;\n}\n";

const UNREAD: &str = "export function unreadEntries(entries: Entry[]): Entry[] {\n  const kept: Entry[] = [];\n  for (const entry of entries) {\n    if (entry.unread) {\n      kept.push(entry);\n    }\n  }\n  return kept;\n}\n";

#[test]
fn the_ast_reads_build_and_filter_loops() {
    for (source, name, sentence) in [
        (
            SUBJECTS,
            "subjects",
            "maps each `entry` in `entries` to `entry.subject`",
        ),
        (
            UNREAD,
            "unreadEntries",
            "keeps each `entry` in `entries` when `entry.unread`",
        ),
    ] {
        let ast = rheo_ts::code_ts::core_ir(source, name).expect("an AST transform");
        let prose = body_from_spec(&project_prose("body", sentence).expect("prose"))
            .expect("body")
            .lower();
        assert_eq!(ast.key(), prose.key(), "{name}: one operation");
        let sentence = rheo_ts::code_ts::explain_function(source, name).expect("sentence");
        let body = body_from_spec(&project_prose("body", &sentence).expect("prose")).expect("body");
        assert_eq!(
            body.operation(),
            Err("loop"),
            "{name}: the sentence loses it"
        );
    }
}

#[test]
fn a_non_accumulator_body_is_refused() {
    let source = "export function f(x: number): number {\n  return x + 1;\n}\n";
    assert!(rheo_ts::code_ts::core_ir(source, "f").is_err());
}
