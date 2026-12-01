//! The sentence grammar's conformance table: sentence to projected body.
//! Rows the current parser cannot read are named, not ignored.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;
use rheo_ts::synthesize_spec as synth_ts;

struct Row {
    label: &'static str,
    sentence: &'static str,
    signature: &'static str,
    fragment: &'static str,
    ts: bool,
}

fn body(row: &Row) -> Option<String> {
    let spec = project_prose("t", row.sentence).ok()?;
    if row.ts {
        synth_ts(&spec, row.signature).ok().map(|made| made.body)
    } else {
        synth_with(&spec, Some(row.signature))
            .ok()
            .map(|made| made.body)
    }
}

fn conforms(row: &Row) -> bool {
    body(row).is_some_and(|body| body.contains(row.fragment))
}

#[test]
fn the_sentence_grammar_conforms_except_the_named_rows() {
    let rows = [
        Row {
            label: "value_semicolon",
            sentence: r#"`sign` returns `-1` when `x < 0`; otherwise `1`."#,
            signature: "fn sign(x: i64) -> i64",
            fragment: "if x < 0",
            ts: false,
        },
        Row {
            label: "value_comma",
            sentence: r#"`sign` returns `-1` when `x < 0`, otherwise `1`."#,
            signature: "fn sign(x: i64) -> i64",
            fragment: "if x < 0",
            ts: false,
        },
        Row {
            label: "chain_semicolon",
            sentence: r#"`wrap` returns `-1` when `value < 0`; returns `9` when `value > 9`; otherwise `value`."#,
            signature: "fn wrap(value: i64) -> i64",
            fragment: "else if",
            ts: false,
        },
        Row {
            label: "chain_comma",
            sentence: r#"`wrap` returns `-1` when `value < 0`, `9` when `value > 9`, otherwise `value`."#,
            signature: "fn wrap(value: i64) -> i64",
            fragment: "else if",
            ts: false,
        },
        Row {
            label: "binding",
            sentence: r#"`f` binds `x` to `0`; returns `x`."#,
            signature: "fn f() -> i64",
            fragment: "let x = 0",
            ts: false,
        },
        Row {
            label: "reduction",
            sentence: r#"`count_words` returns the count of `text.split_whitespace()`."#,
            signature: "fn count_words(text: &str) -> usize",
            fragment: ".count()",
            ts: false,
        },
        Row {
            label: "dispatch",
            sentence: r#"`rank` returns `1` when `n` is `1`; otherwise `2`."#,
            signature: "fn rank(n: i64) -> i64",
            fragment: "match n",
            ts: false,
        },
        Row {
            label: "render",
            sentence: r#"`rules` maps each (`c`, `i`) in `m` to `` `x${i}${c}` ``, then joins the results with `'\n'`."#,
            signature: "function rules(m: readonly string[]): string",
            fragment: ".join('\\n')",
            ts: true,
        },
        Row {
            label: "statement_branch",
            sentence: r#"`f` when `x < 0`, then `sets x to 1`; otherwise `sets x to 2`."#,
            signature: "fn f(mut x: i64)",
            fragment: "else",
            ts: false,
        },
        Row {
            label: "branch_tail",
            sentence: r#"`f` when `x < 0`, then `sets x to 1`; otherwise `sets x to 2`; returns `x`."#,
            signature: "fn f(mut x: i64) -> i64",
            fragment: "if x < 0",
            ts: false,
        },
        Row {
            label: "guarded_loop_fold",
            sentence: r#"`stats` binds `mut sum` to `0`; binds `mut max` to `0`; binds `mut count` to `0`; for each x in `xs` [when `*x < 0`, then `return Err("negative".to_string())`; sets `sum` to `sum + *x`; when `*x > max`, then sets `max` to `*x`; sets `count` to `count + 1`]; returns `Ok(Stats { sum, max, count })`."#,
            signature: "pub fn stats(xs: &[i64]) -> Result<Stats, String>",
            fragment: "for x in xs",
            ts: false,
        },
        Row {
            label: "while_rust",
            sentence: r#"`skip` binds `mut index` to `0`; while `index < text.len()` [sets `index` to `index + 1`]; returns `index`."#,
            signature: "fn skip(text: &str) -> usize",
            fragment: "while index < text.len()",
            ts: false,
        },
        Row {
            label: "while_ts",
            sentence: r#"`skip` binds `mut index` to `0`; while `index < text.length` [sets `index` to `index + 1`]; returns `index`."#,
            signature: "function skip(text: string): number",
            fragment: "while (index < text.length)",
            ts: true,
        },
        Row {
            label: "render_rust",
            // The reader fences the value once; a second layer would make the
            // template-literal case (a value whose own text starts with a
            // backtick) indistinguishable from a code span.
            sentence: r#"`join_names` maps each `name` in `names` to `name.clone()`, then joins the results with `", "`."#,
            signature: "pub fn join_names(names: &[String]) -> String",
            fragment: ".join(\", \")",
            ts: false,
        },
    ];
    let failing: Vec<&str> = rows
        .iter()
        .filter(|row| !conforms(row))
        .map(|row| row.label)
        .collect();
    // debug
    #[allow(dead_code)]
    fn _unused() {}

    // The ratchet: the named rows are the work queue. A new failure, or a row
    // that starts passing, fails this test until the list is updated.
    let known: [&str; 0] = [];
    assert_eq!(failing, known, "the conformance table changed");
}
