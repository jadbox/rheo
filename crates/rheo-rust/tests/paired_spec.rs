//! C7.1 — the paired spec gate: a prose sentence and the adapter's reading of a
//! real body project to the same `Body::key()`.
//!
//! The test lives in the adapter crate, not `rheo-reason`: the engine may not
//! depend on an adapter. The prose sentence is authored independently of the
//! source; the code side is the adapter's body projection (`explain_function`,
//! or `explain_function_with_render` for a render shape the writer emitted).
//!
//! A mismatch is a named gap, not a skip: `Gap` rows are pinned, so a new
//! mismatch fails and a closed gap fails until the pin is removed and the law
//! is recorded. The goal is an empty gap table, not a green test with no
//! coverage.

use rheo_reason::adapter::project_prose;
use rheo_reason::synth_body::body_from_spec;

#[derive(Clone, Copy)]
enum Expect {
    Same,
    /// The two projections differ for this named reason. A closed gap must be
    /// removed from the table; a new mismatch is a new law to write.
    Gap(&'static str),
}

struct Row {
    name: &'static str,
    sentence: &'static str,
    source: &'static str,
    expect: Expect,
    /// The writer emitted a render shape (`.join`, a call-chain receiver), so
    /// the adapter's certificate reader is the right code projection.
    render: bool,
}

const FILTER_SOURCE: &str = "pub fn join_positives(xs: &[&str]) -> String {\n    xs.iter().filter(|x| x.len() > 0).cloned().collect::<Vec<_>>().join(\", \")\n}\n";

static ROWS: &[Row] = &[
    Row {
        name: "argmin_index",
        sentence: "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`",
        source: "pub fn at(times: &[f64], time: f64) -> i64 {\n    times.iter().enumerate().map(|(index, sample)| (index, (sample - time).abs())).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index as i64).unwrap_or(0)\n}\n",
        expect: Expect::Same,
        render: false,
    },
    Row {
        name: "argmin_element",
        sentence: "returns the `event` in `events` with the smallest `event.page` or `None`",
        source: "pub fn earliest(events: &[Event]) -> Option<Event> {\n    events.iter().min_by_key(|event| event.page).copied()\n}\n",
        expect: Expect::Same,
        render: false,
    },
    Row {
        name: "filter_map_join",
        sentence: "`join_positives` keeps each `x` in `xs` when `x.len() > 0`, then joins the results with `comma`.",
        source: FILTER_SOURCE,
        expect: Expect::Gap(
            "the prose separator is the metavariable `comma`; the emitted separator is the literal \", \". No shared value table.",
        ),
        render: false,
    },
    Row {
        name: "filter_map_join_literal",
        sentence: "`join_positives` keeps each `x` in `xs` when `x.len() > 0`, then joins the results with `\", \"`.",
        source: FILTER_SOURCE,
        expect: Expect::Same,
        render: false,
    },
    Row {
        name: "quantify_any",
        sentence: "`has_positive` returns whether any `x` in `xs` satisfies `*x > 0`.",
        source: "pub fn has_positive(xs: &[i64]) -> bool {\n    xs.iter().any(|x| *x > 0)\n}\n",
        expect: Expect::Same,
        render: false,
    },
    Row {
        name: "fallback",
        sentence: "`pick` returns `\"dev\"` when `value % 2 == 0`; otherwise `\"heldout\"`.",
        source: "pub fn pick(value: usize) -> &'static str {\n    if value % 2 == 0 { \"dev\" } else { \"heldout\" }\n}\n",
        expect: Expect::Same,
        render: false,
    },
    Row {
        name: "count_digits",
        sentence: "returns how many digits `n` has",
        source: "pub fn digits(n: i64) -> i64 {\n    n.unsigned_abs().checked_ilog10().unwrap_or(0) as i64 + 1\n}\n",
        expect: Expect::Gap(
            "the digit-count body is a `Quote`; no structured count row reads the sentence",
        ),
        render: false,
    },
    Row {
        name: "list_join",
        sentence: "`join` returns the `parts` joined by `comma`.",
        source: "pub fn join(parts: &[&str]) -> String {\n    parts.join(\", \")\n}\n",
        expect: Expect::Gap(
            "the default reader keeps `.join` uninterpreted (`Path::join` vs a slice join); the metavariable is the second cause",
        ),
        render: false,
    },
    Row {
        name: "list_join_literal",
        sentence: "`join` returns the `parts` joined by `\", \"`.",
        source: "pub fn join(parts: &[&str]) -> String {\n    parts.join(\", \")\n}\n",
        expect: Expect::Same,
        render: true,
    },
    Row {
        name: "divmod",
        sentence: "returns the quotient and remainder of value divided by 100",
        source: "pub fn divmod100(value: i64) -> (i64, i64) {\n    (value / 100, value % 100)\n}\n",
        expect: Expect::Gap(
            "no structured value-product row; both sides are `Quote`, and the keys differ in parentheses",
        ),
        render: false,
    },
    Row {
        name: "guard_chain",
        sentence: "returns the sign plus two digits when k is at least 10; otherwise the sign plus one digit",
        source: "pub fn write_exponent2(k: i64, sign: i64) -> i64 {\n    if k >= 10 { 2 + sign } else { 1 + sign }\n}\n",
        expect: Expect::Gap(
            "addition is not normalized; `sign + 2` and `2 + sign` are different spellings, and a general commutative law is unsound",
        ),
        render: false,
    },
];

fn body_key(sentence: &str) -> Result<String, String> {
    let spec = project_prose("body", sentence)?;
    let body = body_from_spec(&spec)?;
    Ok(body.key())
}

#[test]
fn a_paired_sentence_and_body_share_one_key() {
    let mut passed = 0usize;
    let mut gaps = 0usize;
    for row in ROWS {
        let prose = body_key(row.sentence);
        let explained = if row.render {
            rheo_rust::code_prose::explain_function_with_render(row.source)
        } else {
            rheo_rust::code_prose::explain_function(row.source)
        };
        let code = explained
            .as_ref()
            .map_err(|e| e.clone())
            .and_then(|text| body_key(text));
        match (row.expect, &prose, &code) {
            (Expect::Same, Ok(a), Ok(b)) if a == b => passed += 1,
            (Expect::Gap(reason), Ok(a), Ok(b)) if a == b => {
                panic!(
                    "{}: the pinned gap closed; remove it from the table and record the law\n  reason was: {reason}",
                    row.name
                );
            }
            (Expect::Gap(reason), _, _) => {
                gaps += 1;
                eprintln!("gap {}: {reason}", row.name);
            }
            (Expect::Same, prose, code) => panic!(
                "{}: one operation, two projections differ\n  prose: {prose:?}\n  code:  {code:?}\n  explained: {explained:?}",
                row.name
            ),
        }
    }
    eprintln!("paired spec: {passed} equal, {gaps} named gaps");
}
