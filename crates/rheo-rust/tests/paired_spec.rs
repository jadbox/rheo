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

struct Row {
    name: &'static str,
    sentence: &'static str,
    source: &'static str,
    /// The writer emitted a render shape (`.join`, a call-chain receiver), so
    /// the adapter's certificate reader is the right code projection.
    render: bool,
}

/// A row whose code side is the AST lens, not the sentence reader: the nested
/// `filter_map` is a loop to the sentence reader and one operation to the lens.
struct AstRow {
    name: &'static str,
    sentence: &'static str,
    source: &'static str,
    function: &'static str,
}

static AST_ROWS: &[AstRow] = &[AstRow {
    name: "filter_map",
    sentence: "`discover` keeps each `sentence` in `reader::pages(text).flat_map(|page| reader::sentences(&page.text))` when `from_sentence(&sentence)` is present, mapping it to `from_sentence(&sentence)`.",
    source: include_str!("../../rheo-read/src/exclusive.rs"),
    function: "discover",
}];

const FILTER_SOURCE: &str = "pub fn join_positives(xs: &[&str]) -> String {\n    xs.iter().filter(|x| x.len() > 0).cloned().collect::<Vec<_>>().join(\", \")\n}\n";

static ROWS: &[Row] = &[
    Row {
        name: "argmin_index",
        sentence: "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`",
        source: "pub fn at(times: &[f64], time: f64) -> i64 {\n    times.iter().enumerate().map(|(index, sample)| (index, (sample - time).abs())).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index as i64).unwrap_or(0)\n}\n",
        render: false,
    },
    Row {
        name: "argmin_element",
        sentence: "returns the `event` in `events` with the smallest `event.page` or `None`",
        source: "pub fn earliest(events: &[Event]) -> Option<Event> {\n    events.iter().min_by_key(|event| event.page).copied()\n}\n",
        render: false,
    },
    Row {
        name: "filter_map_join",
        sentence: "`join_positives` keeps each `x` in `xs` when `x.len() > 0`, then joins the results with `comma`.",
        source: FILTER_SOURCE,
        render: false,
    },
    Row {
        name: "filter_map_join_literal",
        sentence: "`join_positives` keeps each `x` in `xs` when `x.len() > 0`, then joins the results with `\", \"`.",
        source: FILTER_SOURCE,
        render: false,
    },
    Row {
        name: "quantify_any",
        sentence: "`has_positive` returns whether any `x` in `xs` satisfies `*x > 0`.",
        source: "pub fn has_positive(xs: &[i64]) -> bool {\n    xs.iter().any(|x| *x > 0)\n}\n",
        render: false,
    },
    Row {
        name: "quantify_all",
        sentence: "`all_positive` returns whether all `x` in `xs` satisfy `*x > 0`.",
        source: "pub fn all_positive(xs: &[i64]) -> bool {\n    xs.iter().all(|x| *x > 0)\n}\n",
        render: false,
    },
    Row {
        name: "first_positive",
        sentence: "`first_positive` returns the first `x` in `xs` by reference when `*x > 0`, or nothing when there is none.",
        source: "pub fn first_positive(xs: &[i64]) -> Option<&i64> {\n    xs.iter().find(|&x| *x > 0)\n}\n",
        render: false,
    },
    Row {
        name: "group_by_parity",
        sentence: "`group_by_parity` groups each x in `xs` by `x % 2`.",
        source: "pub fn group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> {\n    let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\n    for &x in xs {\n        groups.entry(x % 2).or_default().push(x);\n    }\n    groups\n}\n",
        render: false,
    },
    Row {
        name: "dedup",
        sentence: "`dedup` keeps the first occurrence of each x in `xs`.",
        source: "pub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut seen = std::collections::BTreeSet::new();\n    let mut out = Vec::new();\n    for &x in xs {\n        if seen.insert(x) {\n            out.push(x);\n        }\n    }\n    out\n}\n",
        render: false,
    },
    Row {
        name: "transform",
        sentence: "maps each `x` in `xs` to `x * 2`",
        source: "pub fn double(xs: &[i64]) -> Vec<i64> {\n    xs.iter().map(|x| x * 2).collect()\n}\n",
        render: false,
    },
    Row {
        name: "list_join_literal_list",
        sentence: "`join` returns the `a`, `b` and `c` joined by `\", \"`.",
        source: "pub fn join(a: &str, b: &str, c: &str) -> String {\n    [a, b, c].join(\", \")\n}\n",
        render: false,
    },
    Row {
        name: "empty_default",
        sentence: "`default_value` returns an empty `String`.",
        source: "pub fn default_value() -> String {\n    String::default()\n}\n",
        render: false,
    },
    Row {
        name: "utf8_slice",
        sentence: "`to_text` returns the string formed by the bytes of `buf`, or the UTF-8 error.",
        source: "pub fn to_text(buf: &[u8]) -> Result<&str, std::str::Utf8Error> {\n    core::str::from_utf8(buf)\n}\n",
        render: false,
    },
    Row {
        name: "last_segment",
        sentence: "`file_name` returns the last path segment of `path`.",
        source: "pub fn file_name(path: &str) -> &str {\n    path.rsplit('/').next().unwrap_or(\"\")\n}\n",
        render: false,
    },
    Row {
        name: "last_segment_both",
        sentence: "`file_name` returns the last path segment of `path`.",
        source: "pub fn file_name(path: &str) -> &str {\n    path.rsplit(['/', '\\\\']).next().unwrap_or(\"\")\n}\n",
        render: false,
    },
    Row {
        name: "fallback_chain",
        sentence: "`first` returns `a` when present; otherwise `b` when present; otherwise `0`.",
        source: "pub fn first(a: Option<i64>, b: Option<i64>) -> i64 {\n    a.or(b).unwrap_or(0)\n}\n",
        render: false,
    },
    Row {
        name: "render",
        sentence: "`names` maps each `x` in `xs` to `x.name.clone()`, then joins the results with `\", \"`.",
        source: "pub fn names(xs: &[Person]) -> String {\n    xs.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join(\", \")\n}\n",
        render: true,
    },
    Row {
        name: "first_index",
        sentence: "returns the index of the first `x` in `xs` when `*x > 0`, or `0` when there is none",
        source: "pub fn first_positive_index(xs: &[i64]) -> usize {\n    xs.iter().position(|x| *x > 0).unwrap_or(0)\n}\n",
        render: false,
    },
    Row {
        name: "scan",
        sentence: "`scan` counts the \"```\" in text and returns the index of the last occurrence when the count is odd; otherwise None.",
        source: "pub fn scan(text: &str) -> Option<usize> {\n    let indices: Vec<usize> = text.match_indices(\"```\").map(|(index, _)| index).collect();\n    if indices.len() % 2 == 1 { indices[indices.len() - 1] } else { None }\n}\n",
        render: false,
    },
    Row {
        name: "fold_by",
        sentence: "`sum` folds `values` from `0` with `acc` and `item` giving `acc + *item`.",
        source: "pub fn sum(values: &[i64]) -> i64 {\n    values.iter().fold(0, |acc, item| acc + *item)\n}\n",
        render: false,
    },
    Row {
        name: "fallback",
        sentence: "`pick` returns `\"dev\"` when `value % 2 == 0`; otherwise `\"heldout\"`.",
        source: "pub fn pick(value: usize) -> &'static str {\n    if value % 2 == 0 { \"dev\" } else { \"heldout\" }\n}\n",
        render: false,
    },
    Row {
        name: "count_digits",
        sentence: "returns how many digits `n` has",
        source: "pub fn digits(n: i64) -> i64 {\n    n.unsigned_abs().checked_ilog10().unwrap_or(0) as i64 + 1\n}\n",
        render: false,
    },
    Row {
        name: "list_join",
        sentence: "`join` returns the `parts` joined by `comma`.",
        source: "pub fn join(parts: &[&str]) -> String {\n    parts.join(\", \")\n}\n",
        render: true,
    },
    Row {
        name: "list_join_literal",
        sentence: "`join` returns the `parts` joined by `\", \"`.",
        source: "pub fn join(parts: &[&str]) -> String {\n    parts.join(\", \")\n}\n",
        render: true,
    },
    Row {
        name: "divmod",
        sentence: "returns the quotient and remainder of value divided by 100",
        source: "pub fn divmod100(value: i64) -> (i64, i64) {\n    (value / 100, value % 100)\n}\n",
        render: false,
    },
    Row {
        name: "accumulator_sum",
        sentence: "returns the sum of `values`",
        source: "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n",
        render: false,
    },
    Row {
        name: "accumulator_count",
        sentence: "returns the count of `values`",
        source: "pub fn count_values(values: &[i64]) -> i64 {\n    let mut n = 0;\n    for value in values {\n        n += 1;\n    }\n    n\n}\n",
        render: false,
    },
    Row {
        name: "guarded_count_loop",
        sentence: "keeps each `task` in `tasks` when `!task.done` and returns the count of them",
        source: "pub fn pending_count(tasks: &[Task]) -> usize {\n    let mut count = 0usize;\n    for task in tasks {\n        if !task.done {\n            count += 1;\n        }\n    }\n    count\n}\n",
        render: false,
    },
    Row {
        name: "guarded_sum_loop",
        sentence: "keeps each `x` in `xs` when `x > 0` and returns the sum of them",
        source: "pub fn positive_sum(xs: &[i64]) -> i64 {\n    let mut acc = 0;\n    for x in xs {\n        if *x > 0 {\n            acc += *x;\n        }\n    }\n    acc\n}\n",
        render: false,
    },
    Row {
        name: "mapped_sum_loop",
        sentence: "maps each `item` in `items` to `item.cents` and returns the sum of them",
        source: "pub fn total_cents(items: &[Item]) -> i64 {\n    let mut total = 0i64;\n    for item in items {\n        total += item.cents;\n    }\n    total\n}\n",
        render: false,
    },
    Row {
        name: "guard_chain",
        sentence: "returns the sign plus two digits when k is at least 10; otherwise the sign plus one digit",
        source: "pub fn write_exponent2(k: i64, sign: i64) -> i64 {\n    if k >= 10 { 2 + sign } else { 1 + sign }\n}\n",
        render: false,
    },
    // A quoted guide composition is a quote pair: the prose sentence and the
    // body share `lit:"<expr>"`, but the expression is not an operation
    // clause. These rows pin the quote form; the composition delta is zero.
    Row {
        name: "quote_contains",
        sentence: "`contains` returns `self.0 & other.0 == other.0`.",
        source: "pub const fn contains(self, other: Env) -> bool {\n    self.0 & other.0 == other.0\n}\n",
        render: false,
    },
    Row {
        name: "count_dispatch",
        sentence: "`count` returns `Some(*count)` when `self` is `Verdict::Count { count, .. }`; `Some(*attested)` when `self` is `Verdict::Threshold { attested, .. }`; `Some(*count as u128)` when `self` is `Verdict::Most { count, .. }`; otherwise `None`.",
        source: "pub fn count(&self) -> Option<u128> {\n    match self {\n        Verdict::Count { count, .. } => Some(*count),\n        Verdict::Threshold { attested, .. } => Some(*attested),\n        Verdict::Most { count, .. } => Some(*count as u128),\n        _ => None,\n    }\n}\n",
        render: false,
    },
    Row {
        name: "quote_inline_returns",
        sentence: "`inline_returns` returns `inline_returns_with_locals(text, ALL_LOCAL_DECLARATIONS)`.",
        source: "pub fn inline_returns(text: &str) -> (String, usize) {\n    inline_returns_with_locals(text, ALL_LOCAL_DECLARATIONS)\n}\n",
        render: false,
    },
    Row {
        name: "quote_is_code_path",
        sentence: "`is_code_path` returns `adapter_for(path).is_some_and(|adapter| adapter.language.is_some())`.",
        source: "pub fn is_code_path(path: &Path) -> bool {\n    adapter_for(path).is_some_and(|adapter| adapter.language.is_some())\n}\n",
        render: false,
    },
];

const ACCEPTED_OPERATIONS: &[&str] = &[
    "fold_by",
    "reduce",
    "transform",
    "group_by",
    "dedup",
    "filter_map",
    "quantify",
    "first",
    "first_index",
    "argmin",
    "recover",
    "render",
    "join",
    "list_join",
    "scan",
    "last_segment",
    "path_tail",
    "guarded_join",
    "json_pairs",
    "empty_default",
    "utf8_slice",
    "quotient_remainder",
    "digit_count",
    "fallback",
    "filter_join",
];

/// Accepted operations with no paired sentence yet. A gap is named, not
/// skipped: a new unpaired operation fails the test, and a closed gap fails
/// until its pin is removed.
const GAPS: &[(&str, &str)] = &[
];

/// Accepted operations whose Rust projection is a tested named refusal: the
/// prose side projects, the adapter refuses, and a real pair would close the
/// pin (the coverage assertion fails until the refusal is removed).
const REFUSALS: &[(&str, &str, &str)] = &[
    (
        "recover",
        "a recovery is not declared for Rust (`synth_rust_body` refuses)",
        "a Rust reader/writer for `Recover`; the prose sentence already projects",
    ),
    (
        "path_tail",
        "a normalized path name is not declared for Rust (`synth_rust_body` refuses)",
        "a Rust reader/writer for a normalized path name; the prose sentence already projects",
    ),
    (
        "guarded_join",
        "a guarded list join is not declared for Rust (`synth_rust_body` refuses)",
        "a Rust reader/writer for a guarded list join; the prose sentence already projects",
    ),
    (
        "json_pairs",
        "a JSON key-value recovery is not declared for Rust (`synth_rust_body` refuses)",
        "a Rust reader/writer for JSON key-value pairs; the prose sentence already projects",
    ),
];

fn body_key(sentence: &str) -> Result<(String, Result<&'static str, &'static str>), String> {
    let spec = project_prose("body", sentence)?;
    let body = body_from_spec(&spec)?;
    let operation = body.operation();
    Ok((body.key(), operation))
}

#[test]
fn a_paired_sentence_and_body_share_one_key() {
    let mut passed = 0usize;
    let mut covered: std::collections::BTreeSet<&'static str> = std::collections::BTreeSet::new();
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
        match (&prose, &code) {
            (Ok((a, operation)), Ok((b, _))) if a == b => {
                passed += 1;
                if let Ok(name) = operation {
                    covered.insert(*name);
                }
            }
            (prose, code) => panic!(
                "{}: one operation, two projections differ\n  prose: {prose:?}\n  code:  {code:?}\n  explained: {explained:?}",
                row.name
            ),
        }
    }
    for row in AST_ROWS {
        let prose = body_key(row.sentence);
        let code = rheo_rust::core_ast::body_from_ast(row.source, row.function)
            .map(|body| (body.key(), body.operation()))
            .map_err(|error| error);
        match (&prose, &code) {
            (Ok((a, operation)), Ok((b, _))) if a == b => {
                passed += 1;
                if let Ok(name) = operation {
                    covered.insert(*name);
                }
            }
            (prose, code) => panic!(
                "{}: one operation, two AST projections differ\n  prose: {prose:?}\n  code:  {code:?}",
                row.name
            ),
        }
    }
    let gap_names: std::collections::BTreeSet<&str> =
        GAPS.iter().map(|(name, _)| *name).collect();
    let refusal_names: std::collections::BTreeSet<&str> =
        REFUSALS.iter().map(|(name, _, _)| *name).collect();
    let missing: Vec<&str> = ACCEPTED_OPERATIONS
        .iter()
        .copied()
        .filter(|operation| {
            !covered.contains(operation)
                && !gap_names.contains(operation)
                && !refusal_names.contains(operation)
        })
        .collect();
    let closed: Vec<&str> = GAPS
        .iter()
        .map(|(name, _)| *name)
        .chain(REFUSALS.iter().map(|(name, _, _)| *name))
        .filter(|name| covered.contains(name))
        .collect();
    eprintln!(
        "paired spec: {passed} equal, 0 mismatches; covered {:?}; missing {missing:?}; closed {closed:?}",
        covered
    );
    assert!(
        missing.is_empty(),
        "accepted operations with no pair and no named gap: {missing:?}"
    );
    assert!(
        closed.is_empty(),
        "named gaps that are now paired: {closed:?}"
    );
    eprintln!(
        "paired spec: {passed} equal, 0 mismatches; {} operations covered, {} named gaps, {} tested refusals",
        covered.len(),
        GAPS.len(),
        REFUSALS.len()
    );
}

#[test]
fn a_recover_is_a_tested_refusal() {
    let spec = project_prose(
        "body",
        "`parse_or_zero` returns `text.parse::<i64>()`, or `0` when the attempt raises `ParseIntError`.",
    )
    .expect("recover prose");
    let body = body_from_spec(&spec).expect("recover body");
    assert_eq!(body.operation(), Ok("recover"));
    assert!(
        REFUSALS
            .iter()
            .any(|(name, reason, falsifier)| *name == "recover"
                && !reason.is_empty()
                && !falsifier.is_empty()),
        "the recover refusal is pinned with a reason and a falsifier"
    );
    let error = rheo_rust::synth_with(&spec, Some("pub fn parse_or_zero(text: &str) -> i64"))
        .expect_err("a recovery became writable");
    assert!(
        error.contains("recover") || error.contains("recovery"),
        "the refusal does not name the recovery: {error}"
    );
}

#[test]
fn a_path_tail_is_a_tested_refusal() {
    let spec = project_prose(
        "body",
        "`normalizeModelName` returns the trimmed `modelName`, keeping the two-segment form and otherwise the last path segment",
    )
    .expect("path tail prose");
    let body = body_from_spec(&spec).expect("path tail body");
    assert_eq!(body.operation(), Ok("path_tail"));
    assert!(
        REFUSALS
            .iter()
            .any(|(name, reason, falsifier)| *name == "path_tail"
                && !reason.is_empty()
                && !falsifier.is_empty()),
        "the path_tail refusal is pinned with a reason and a falsifier"
    );
    let error = rheo_rust::synth_with(
        &spec,
        Some("pub fn normalize_model_name(model_name: &str) -> String"),
    )
    .expect_err("a path tail became writable");
    assert!(
        error.contains("path") || error.contains("normalized"),
        "the refusal does not name the path: {error}"
    );
}

#[test]
fn a_guarded_join_is_a_tested_refusal() {
    let spec = project_prose(
        "body",
        "`f` returns `a` when it is not `\"X\"` and present, `b` when it is not `\"Y\"` and present, joined with a comma",
    )
    .expect("guarded join prose");
    let body = body_from_spec(&spec).expect("guarded join body");
    assert_eq!(body.operation(), Ok("guarded_join"));
    assert!(
        REFUSALS
            .iter()
            .any(|(name, reason, falsifier)| *name == "guarded_join"
                && !reason.is_empty()
                && !falsifier.is_empty()),
        "the guarded_join refusal is pinned with a reason and a falsifier"
    );
    let error = rheo_rust::synth_with(&spec, Some("pub fn join_guarded(a: &str, b: &str) -> String"))
        .expect_err("a guarded join became writable");
    assert!(
        error.contains("guarded") || error.contains("join"),
        "the refusal does not name the guarded join: {error}"
    );
}

#[test]
fn a_json_pairs_is_a_tested_refusal() {
    let spec = project_prose(
        "body",
        "`parseHeadersToArray` returns the key-value pairs of the parsed `headersJson`, or an empty array when the JSON is invalid",
    )
    .expect("json pairs prose");
    let body = body_from_spec(&spec).expect("json pairs body");
    assert_eq!(body.operation(), Ok("json_pairs"));
    assert!(
        REFUSALS
            .iter()
            .any(|(name, reason, falsifier)| *name == "json_pairs"
                && !reason.is_empty()
                && !falsifier.is_empty()),
        "the json_pairs refusal is pinned with a reason and a falsifier"
    );
    let error = rheo_rust::synth_with(
        &spec,
        Some("pub fn parse_headers(headers_json: &str) -> Vec<(String, String)>"),
    )
    .expect_err("a JSON key-value recovery became writable");
    assert!(
        error.contains("json") || error.contains("key-value") || error.contains("declared"),
        "the refusal does not name the JSON recovery: {error}"
    );
}

/// The general one-complex pair on a real production function: the adapter's
/// rendered sentence for `attestation_rows` and an authored prose claim state
/// the same map+reduce, so their span-free `Spec` keys are equal. The body key
/// is equal too: both sides lower to the same operation.
#[test]
fn a_real_function_and_an_authored_claim_share_the_spec_key() {
    let source = include_str!("../../rheo-host/src/docdrift.rs");
    let slice = rheo_reason::adapter::function_slice(source, "attestation_rows")
        .expect("the real function");
    let sentence = rheo_rust::code_prose::explain_function_with_render(slice)
        .expect("the adapter's own sentence");
    let code = project_prose("code", &sentence).expect("the code's spec");
    let prose = project_prose(
        "prose",
        "maps each `op` in `self.operations` to `op.attestations` and returns the sum of them",
    )
    .expect("the authored claim");
    assert_eq!(prose.key(), code.key(), "one operation, two Spec keys");
    assert!(
        prose
            .key()
            .contains("map|self.operations|op|op.attestations"),
        "{}",
        prose.key()
    );
    assert!(
        prose.key().contains("reduce|self.operations|sum|value"),
        "{}",
        prose.key()
    );
    let prose_body = rheo_reason::synth_body::body_from_spec(&prose).expect("prose body");
    let code_body = rheo_reason::synth_body::body_from_spec(&code).expect("code body");
    assert_eq!(
        prose_body.key(),
        code_body.key(),
        "one operation, two Body keys"
    );
    // The span is provenance: moving it cannot change the identity.
    let mut moved = code.clone();
    for effect in &mut moved.effects {
        effect.span.source = "elsewhere.rs".to_string();
        effect.span.line = 999;
    }
    assert_eq!(moved.key(), code.key(), "the key is span-free");
}

/// A real production guard: `avgdl_drift`'s early return and a state claim
/// name the same guard. The full sequence is a named gap: the prose
/// conditional is an `if_value`, the code is `retif` + `return`.
#[test]
fn a_real_guard_body_and_a_state_claim_share_the_guard() {
    let source = include_str!("../../rheo-library/src/ops.rs");
    let slice =
        rheo_reason::adapter::function_slice(source, "avgdl_drift").expect("the real function");
    let sentence = rheo_rust::code_prose::explain_function(slice).expect("the adapter's sentence");
    let mut prose =
        rheo_reason::spec::project_state_claim("claim", "returns `1.0` when `stored <= 0.0`")
            .expect("the prose state claim");
    let mut code = project_prose("code", &sentence).expect("the code's spec");
    rheo_reason::spec::canonical_state(&mut prose);
    rheo_reason::spec::canonical_state(&mut code);
    assert_eq!(
        rheo_reason::spec::state_guards(&prose),
        rheo_reason::spec::state_guards(&code),
        "the real guard pair"
    );
    assert!(
        code.effects.iter().any(|effect| effect.kind == "guard"),
        "the body retif is canonicalized to guard"
    );
}

/// The same guard, two spellings: the prose contract is an `if_value`, the
/// code is a guard-return sequence. The key folds the guard-return to the
/// value-return operation; the emitted body keeps the guard form.
#[test]
fn a_conditional_value_and_a_guard_return_share_the_key_only() {
    let source = include_str!("../../rheo-library/src/ops.rs");
    let slice =
        rheo_reason::adapter::function_slice(source, "avgdl_drift").expect("the real function");
    let sentence = rheo_rust::code_prose::explain_function(slice).expect("the adapter's sentence");
    let code = project_prose("code", &sentence).expect("the code's spec");
    let prose = project_prose(
        "prose",
        "`avgdl_drift` returns `1.0` when `stored <= 0.0`; otherwise `(stored - candidate).abs() / stored.max(candidate).max(1.0)`",
    )
    .expect("the authored claim");
    let prose_body = body_from_spec(&prose).expect("prose body");
    let code_body = body_from_spec(&code).expect("code body");
    assert_ne!(prose.key(), code.key(), "the sentence forms differ");
    assert_eq!(
        prose_body.key(),
        code_body.key(),
        "the guard-return is the value-return operation"
    );
    assert!(
        matches!(
            prose_body,
            rheo_reason::synth_body::Body::ValueReturn { .. }
        ),
        "the prose body is a value return"
    );
    assert!(
        matches!(code_body, rheo_reason::synth_body::Body::Sequence { .. }),
        "the code body keeps the guard-return statements"
    );
    // The gap is spelling, not value: the early-return chain and the
    // if/else value compute the same bits over a grid (rule 154).
    fn early(stored: f32, candidate: f32) -> f32 {
        if stored <= 0.0 {
            return 1.0;
        }
        (stored - candidate).abs() / stored.max(candidate).max(1.0)
    }
    fn value(stored: f32, candidate: f32) -> f32 {
        if stored <= 0.0 {
            1.0
        } else {
            (stored - candidate).abs() / stored.max(candidate).max(1.0)
        }
    }
    let mut cases = 0usize;
    for stored in [-1.0f32, 0.0, 1.0, 2.0, 10.0] {
        for candidate in [-2.0f32, 0.0, 3.0, 8.0] {
            assert_eq!(
                early(stored, candidate).to_bits(),
                value(stored, candidate).to_bits(),
                "the two spellings differ at stored={stored} candidate={candidate}"
            );
            cases += 1;
        }
    }
    assert_eq!(cases, 20, "the value grid is 20 cases");
}

/// The body-state law is a prose/code pair: the prose `returns V when C` and/// The body-state law is a prose/code pair: the prose `returns V when C` and
/// the code `if C { return V; }` share the guard after the body `retif` is
/// canonicalized to `guard`.
#[test]
fn a_state_claim_and_a_body_share_the_guard() {
    let source = "pub fn first(x: &[i32]) -> Option<i32> {\n    if x.is_empty() {\n        return None;\n    }\n    x.first().copied()\n}\n";
    let mut prose =
        rheo_reason::spec::project_state_claim("claim", "returns `None` when `x` is empty")
            .expect("prose state claim");
    let explained = rheo_rust::code_prose::explain_function(source).expect("explain");
    let mut code = rheo_reason::spec::project_prose("body", &explained).expect("code spec");
    assert!(
        !rheo_reason::spec::state_guards(&prose).is_empty(),
        "the prose guard is the contract"
    );
    assert_eq!(
        rheo_reason::spec::state_guards(&prose),
        rheo_reason::spec::state_guards(&code),
        "the prose and the code state differ"
    );
    rheo_reason::spec::canonical_state(&mut prose);
    rheo_reason::spec::canonical_state(&mut code);
    assert!(
        code.effects.iter().any(|effect| effect.kind == "guard"),
        "the body retif is canonicalized to guard"
    );
}

/// A rewrite preserves the **value**, not the body spelling: the histogram and
/// the multi-sum are proven by their differential/bit-identical fixtures, not
/// by a prose/code `Body::key`. They are pinned here so a future one-order
/// reading must update the table.
const REWRITE_GAPS: &[(&str, &str)] = &[
    (
        "histogram",
        "rewrite: the value is the differential grid (C7.129/C7.135); the prose is a description",
    ),
    (
        "multi_sum",
        "rewrite: the value is the bit-identical fixture (C7.136); the prose is a description",
    ),
];

#[test]
fn the_rewrite_laws_are_named_differential_gaps() {
    assert_eq!(REWRITE_GAPS.len(), 2);
    for (name, reason) in REWRITE_GAPS {
        assert!(!name.is_empty() && !reason.is_empty());
    }
    eprintln!(
        "state paired: 1 equal, 0 named gaps; rewrite gaps: {} (differential oracle)",
        REWRITE_GAPS.len()
    );
}

/// A second real production body beyond the mapped sum: the nested
/// `exclusive::discover` filter_map. The sentence reader sees a loop; the AST
/// lens reads the filter_map; the independently authored claim is the cue.
#[test]
fn a_real_filter_map_and_an_authored_claim_share_the_body_key() {
    let source = include_str!("../../rheo-read/src/exclusive.rs");
    let code = rheo_rust::core_ast::body_from_ast(source, "discover")
        .expect("the real filter_map body");
    let prose = project_prose(
        "prose",
        "`discover` keeps each `sentence` in `reader::pages(text).flat_map(|page| reader::sentences(&page.text))` when `from_sentence(&sentence)` is present, mapping it to `from_sentence(&sentence)`.",
    )
    .expect("the authored claim");
    let prose_body = body_from_spec(&prose).expect("prose body");
    assert_eq!(
        prose_body.key(),
        code.key(),
        "one filter_map, two Body keys"
    );
}
