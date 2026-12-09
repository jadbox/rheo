//! The pre-registered 2×2 ablation for the Understand faculty.
//!
//! Four cells, one labelled gold (`tests/gold/doc-scoped-laws.tsv`, 14 rows:
//! predicate + rule), one comparator family (lemma bag-of-words with a name
//! match on the doc's value):
//!
//! - **C0** local body, no vocabulary
//! - **C1** local body + type-scoped field/variant doc vocabulary
//! - **C2** 1-hop callee-unfolded body, no vocabulary
//! - **C3** unfolded body + vocabulary
//!
//! The mutant is a **body swap**: the same doc judged against the next
//! function's body. A matcher that still agrees has not read the body, so its
//! agreement carries no evidence.
//!
//! Pre-registered decision: the faculty passes only at **≥9 of 11 true
//! positives, zero false agreements, zero mutant survivors**. Below that it is
//! a named refusal, and the denominator is the gold.

use std::collections::BTreeMap;

/// Hand labels: does the doc's condition actually hold of the body?
/// Eleven true (the doc describes the body's condition, possibly through a
/// callee), three false (`reply_scoped` states a scope-agreement rule,
/// `claim_function`'s "identifier" is not in the body, `bridge_relation`
/// states rationale).
const EXPECTED: &[(&str, bool)] = &[
    ("query_ranked", true),
    ("apply_followup", true),
    ("check_file_lines", true),
    ("ledger_dir", true),
    ("is_lossless", true),
    ("optimized", true),
    ("calculated", true),
    ("typed_action", true),
    ("reply_scoped", false),
    ("parse", true),
    ("claim_function", false),
    ("has_judgeable_return_predicate", true),
    ("bridge_relation", false),
    ("accepted", true),
];

const STOP: &[&str] = &[
    "the", "a", "an", "of", "to", "in", "on", "is", "are", "was", "be", "by", "for", "with",
    "and", "or", "when", "if", "its", "it", "this", "that", "which", "as", "from", "not", "no",
    "one", "only", "every", "any", "into", "than", "then", "there",
];

fn lemma(word: &str) -> String {
    for (suffix, replace) in [
        ("ations", "ate"),
        ("ation", "ate"),
        ("ions", ""),
        ("ion", ""),
        ("ings", ""),
        ("ing", ""),
        ("ies", "y"),
        ("ied", "y"),
        ("es", ""),
        ("ed", ""),
        ("s", ""),
    ] {
        if word.ends_with(suffix) && word.len() - suffix.len() >= 3 {
            return format!("{}{replace}", &word[..word.len() - suffix.len()]);
        }
    }
    word.to_string()
}

fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            current.push(ch);
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out.into_iter()
        .map(|word| lemma(&word.to_lowercase()))
        .filter(|word| !STOP.contains(&word.as_str()))
        .collect()
}

/// `value when condition` (or `… if …`); no cue means the whole sentence is
/// the value and the condition is empty.
fn split_law(doc: &str) -> (String, String) {
    let doc = doc.trim().trim_end_matches('.');
    for cue in [" when ", " if "] {
        if let Some((value, condition)) = doc.split_once(cue) {
            return (value.trim().to_string(), condition.trim().to_string());
        }
    }
    (doc.to_string(), String::new())
}

/// The body of `fn name` at or after line `from`, by brace matching. A name
/// may occur in several impls; the documented definition is the one after the
/// doc block, which is the reader's own rule.
fn body_of_from(lines: &[&str], name: &str, from: usize) -> Option<(String, usize)> {
    let needle = format!("fn {name}");
    for (at, line) in lines.iter().enumerate().skip(from) {
        let Some(_) = line.find(&needle) else {
            continue;
        };
        let mut depth = 0i32;
        let mut started = false;
        let mut end = at;
        for (offset, body_line) in lines.iter().enumerate().skip(at) {
            depth += body_line.matches('{').count() as i32;
            depth -= body_line.matches('}').count() as i32;
            started |= body_line.contains('{');
            end = offset;
            if started && depth <= 0 {
                break;
            }
        }
        return Some((lines[at..=end].join("\n"), at));
    }
    None
}

/// The first definition of `name` anywhere (a callee may precede its caller).
fn body_of(lines: &[&str], name: &str) -> Option<(String, usize)> {
    body_of_from(lines, name, 0)
}

/// Type-scoped vocabulary: a field's or variant's doc sentence defines the
/// field's name in the doc's words. No induction, no review: the source states
/// its own vocabulary, with a span.
fn type_vocabulary(lines: &[&str]) -> BTreeMap<String, String> {
    let mut vocab = BTreeMap::new();
    let mut at = 0usize;
    while at < lines.len() {
        let trimmed = lines[at].trim_start();
        let is_type = (trimmed.starts_with("struct ") || trimmed.starts_with("enum ")
            || trimmed.starts_with("pub struct ")
            || trimmed.starts_with("pub enum "))
            && trimmed.contains('{');
        if !is_type {
            at += 1;
            continue;
        }
        let mut depth = lines[at].matches('{').count() as i32 - lines[at].matches('}').count() as i32;
        let mut cursor = at + 1;
        while cursor < lines.len() && depth > 0 {
            depth += lines[cursor].matches('{').count() as i32;
            depth -= lines[cursor].matches('}').count() as i32;
            let field = lines[cursor].trim();
            let name_end = field.find([':', ',']).unwrap_or(0);
            let candidate = field[..name_end].trim_start_matches("pub ").trim();
            let named = !candidate.is_empty()
                && candidate
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                && !field.starts_with("//");
            if named {
                let mut above = cursor;
                let mut doc = Vec::new();
                while above > at {
                    let line = lines[above - 1].trim_start();
                    let Some(text) = line.strip_prefix("//") else {
                        break;
                    };
                    doc.push(text.trim().to_string());
                    above -= 1;
                }
                for word in words(&doc.join(" ")) {
                    vocab.entry(word).or_insert_with(|| candidate.to_string());
                }
            }
            cursor += 1;
        }
        at = cursor;
    }
    vocab
}

/// The first same-file callee of a body, by name.
fn first_callee(lines: &[&str], body: &str, name: &str) -> Option<String> {
    for (at, _) in body.match_indices('(') {
        let prefix = &body[..at];
        let start = prefix
            .rfind(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == ':'))
            .map_or(0, |index| index + 1);
        let head = &prefix[start..];
        let callee = head.rsplit("::").next().unwrap_or(head);
        if callee.is_empty() || callee == name {
            continue;
        }
        if lines.iter().any(|line| line.contains(&format!("fn {callee}"))) {
            return Some(callee.to_string());
        }
    }
    None
}

fn name_matches(value: &str, function: &str) -> bool {
    let value_words: Vec<String> = words(value);
    let function_words: Vec<String> = function
        .split(['_', '-'])
        .filter(|part| !part.is_empty() && *part != "is")
        .map(|part| lemma(&part.to_lowercase()))
        .collect();
    value_words.iter().any(|word| {
        function_words
            .iter()
            .any(|part| part == word || part.trim_end_matches('s') == word.trim_end_matches('s'))
    })
}

/// A doc value that names a returned literal rather than the function's own
/// predicate: `Returns true if …`, `Returns None when …`. The name check does
/// not apply; the body must produce the literal where one is named.
fn literal_value(doc_value: &str) -> Option<&'static str> {
    let words = words(doc_value);
    for literal in ["true", "false", "none", "some", "err", "ok"] {
        if words.iter().any(|word| word == literal) {
            return Some(literal);
        }
    }
    None
}

/// One cell: does the doc agree with this body under this vocabulary?
fn agrees(doc: &str, body: &str, function: &str, vocab: &BTreeMap<String, String>) -> bool {
    let (value, condition) = split_law(doc);
    match literal_value(&value) {
        // `true`/`false` are the condition's own result; the other literals must
        // appear in the body.
        Some("true" | "false") => {}
        Some(literal) => {
            let lower = body.to_lowercase();
            if !lower.contains(literal) {
                return false;
            }
        }
        None => {
            if !name_matches(&value, function) {
                return false;
            }
        }
    }
    if condition.is_empty() {
        return true;
    }
    let mapped: Vec<String> = words(&condition)
        .into_iter()
        .map(|word| lemma(vocab.get(&word).map_or(word.as_str(), String::as_str)))
        .collect();
    if mapped.is_empty() {
        return true;
    }
    let hits = mapped.iter().filter(|word| body.contains(word.as_str())).count();
    hits * 2 >= mapped.len()
}

struct Cell {
    name: &'static str,
    true_positives: usize,
    false_agreements: usize,
    survivors: usize,
}

/// Resolve a gold cite: `crates/...` is workspace-relative; `registry/<crate>/<path>`
/// is the pinned local registry (version in the crate name); anything else is a
/// path as written.
fn resolve(cite: &str) -> Option<std::path::PathBuf> {
    let cited = cite.rsplit_once(':')?.0;
    if let Some(rest) = cited.strip_prefix("registry/") {
        let (crate_name, rel) = rest.split_once('/')?;
        let home = std::env::var("HOME").ok()?;
        let base = std::path::Path::new(&home).join(".cargo/registry/src");
        for entry in std::fs::read_dir(base).ok()? {
            let candidate = entry.ok()?.path().join(crate_name).join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        return None;
    }
    if cited.starts_with("crates/") {
        return Some(std::path::PathBuf::from(format!("../../{cited}")));
    }
    Some(std::path::PathBuf::from(cited))
}

fn run(rows: &[(String, String, String, String)], expected: &[(&str, bool)]) -> Vec<Cell> {
    let mut cells = vec![
        Cell { name: "C0 local", true_positives: 0, false_agreements: 0, survivors: 0 },
        Cell { name: "C1 local+vocab", true_positives: 0, false_agreements: 0, survivors: 0 },
        Cell { name: "C2 unfold", true_positives: 0, false_agreements: 0, survivors: 0 },
        Cell { name: "C3 unfold+vocab", true_positives: 0, false_agreements: 0, survivors: 0 },
        Cell { name: "C4 engine compare", true_positives: 0, false_agreements: 0, survivors: 0 },
        Cell { name: "C5 bidirectional", true_positives: 0, false_agreements: 0, survivors: 0 },
    ];
    for (cite, function, doc, _class) in rows {
        let Some(path) = resolve(cite) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let doc_line = cite
            .rsplit_once(':')
            .and_then(|(_, line)| line.parse::<usize>().ok())
            .unwrap_or(1)
            .saturating_sub(1);
        let Some((local, at)) = body_of_from(&lines, function, doc_line) else {
            continue;
        };
        let callee = first_callee(&lines, &local, function);
        let unfolded = callee
            .as_deref()
            .and_then(|callee| body_of(&lines, callee))
            .map(|(body, _)| format!("{local}\n{body}"))
            .unwrap_or_else(|| local.clone());
        // The mutant: the next function's body after this one.
        let next = lines
            .iter()
            .enumerate()
            .skip(at + 1)
            .find(|(_, line)| line.contains("fn "))
            .and_then(|(index, _)| {
                let rest = &lines[index..];
                let name = rest[0].split("fn ").nth(1)?.split(['(', '<', ' ']).next()?;
                body_of(&lines, name)
            })
            .map(|(body, _)| body)
            .unwrap_or_default();
        let plain = BTreeMap::new();
        let vocab = type_vocabulary(&lines);
        let bodies = [
            (&local, &plain),
            (&local, &vocab),
            (&unfolded, &plain),
            (&unfolded, &vocab),
        ];
        let agree_expected = expected
            .iter()
            .find(|(name, _)| name == function)
            .map(|(_, expected)| *expected)
            .unwrap_or(false);
        for (cell, (body, terms)) in cells.iter_mut().zip(bodies) {
            if agrees(doc, body, function, terms) {
                if agree_expected {
                    cell.true_positives += 1;
                } else {
                    cell.false_agreements += 1;
                }
                if !next.is_empty() && agrees(doc, &next, function, terms) {
                    cell.survivors += 1;
                }
            }
        }
        // C4: the engine's own comparison law, on the unfolded body. A prose
        // condition parses to no predicate, so `Incomparable` is the expected
        // outcome for it — the cell measures the law, not a strawman.
        let (value, condition) = split_law(doc);
        let doc_expr = if condition.is_empty() { value.clone() } else { condition.clone() };
        let mut c4 = false;
        let mut c4_survives = false;
        if let Some(body_expr) = body_predicate(&local) {
            let verdict = rheo_reason::contract::compare_predicates(&doc_expr, &body_expr, &|_| false);
            if std::env::var("RHEO_DEBUG_C4").is_ok() {
                eprintln!("C4ROW {function}: doc={doc_expr:?} body={body_expr:?} => {verdict:?}");
            }
            c4 = matches!(verdict, rheo_reason::contract::PredicateComparison::Agree);
            if c4 {
                if let Some(next_expr) = body_predicate(&next) {
                    c4_survives = matches!(
                        rheo_reason::contract::compare_predicates(&doc_expr, &next_expr, &|_| false),
                        rheo_reason::contract::PredicateComparison::Agree
                    );
                }
            }
        }
        let c4_index = cells.len() - 2;
        let cell = &mut cells[c4_index];
        if c4 {
            if agree_expected {
                cell.true_positives += 1;
            } else {
                cell.false_agreements += 1;
            }
            if c4_survives {
                cell.survivors += 1;
            }
        }
        // C5: the bidirectional condition facts. An `Err`-valued doc is judged
        // against the body's `return Err` guard, not its tail.
        let wants_err = value.to_lowercase().contains("err");
        let c5_doc = if condition.is_empty() { value.clone() } else { condition.clone() };
        let body_cond = body_condition(&local, wants_err);
        let c5 = body_cond
            .as_deref()
            .is_some_and(|body_cond| agree_c5(&c5_doc, body_cond));
        let mut c5_survives = false;
        if c5 {
            let next_cond = body_condition(&next, wants_err);
            c5_survives = next_cond
                .as_deref()
                .is_some_and(|body_cond| agree_c5(&c5_doc, body_cond));
        }
        let cell = cells.last_mut().expect("C5 cell");
        if c5 {
            if agree_expected {
                cell.true_positives += 1;
            } else {
                cell.false_agreements += 1;
            }
            if c5_survives {
                cell.survivors += 1;
            }
        }
    }
    cells
}

/// The body's condition: the `return Err` guard for an `Err`-valued doc, else
/// the returned expression.
fn body_condition(body: &str, wants_err: bool) -> Option<String> {
    if wants_err {
        let lines: Vec<&str> = body.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("if ")
                && lines[at..].iter().take(6).any(|line| line.contains("return Err"))
            {
                return Some(rest.trim_end_matches('{').trim().to_string());
            }
        }
    }
    body_predicate(body)
}

/// The body's returned expression: the last line before the closing brace.
fn body_predicate(body: &str) -> Option<String> {
    let mut lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "}")
        .collect();
    let last = lines.pop()?;
    let last = last.strip_prefix("return ").unwrap_or(last);
    let last = last.trim_end_matches(';').trim();
    (!last.is_empty()).then(|| last.to_string())
}

fn gold_from(text: &str, classes: &[&str]) -> Vec<(String, String, String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 || fields[0] == "cite" || !classes.contains(&fields[1]) {
            continue;
        }
        out.push((
            fields[0].to_string(),
            fields[2].to_string(),
            fields[3].to_string(),
            fields[1].to_string(),
        ));
    }
    out
}

fn report(label: &str, cells: &[Cell], expected_true: usize) -> bool {
    for cell in cells {
        let precision = if cell.true_positives + cell.false_agreements == 0 {
            0.0
        } else {
            cell.true_positives as f64
                / (cell.true_positives + cell.false_agreements) as f64
        };
        eprintln!(
            "UNDERSTAND-{label} {}: tp={} fp={} precision={:.2} recall={:.2} mutant_survivors={}",
            cell.name,
            cell.true_positives,
            cell.false_agreements,
            precision,
            cell.true_positives as f64 / expected_true as f64,
            cell.survivors
        );
    }
    let best = cells
        .iter()
        .max_by_key(|cell| cell.true_positives)
        .expect("a cell");
    let required = 9.min(expected_true);
    let passes = best.true_positives >= required
        && best.false_agreements == 0
        && best.survivors == 0;
    eprintln!(
        "UNDERSTAND-{label} decision: {} — best cell {} at {}/{} true positives",
        if passes { "PASS" } else { "REFUSED" },
        best.name,
        best.true_positives,
        expected_true
    );
    passes
}

/// The scoped prose corpus: the refusal is pinned. An improvement fails this
/// test until the decision is re-opened.
#[test]
fn the_scoped_prose_ablation_is_a_pinned_refusal() {
    let rows = gold_from(
        include_str!("gold/doc-scoped-laws.tsv"),
        &["predicate", "rule"],
    );
    assert_eq!(rows.len(), 14, "the labelled gold is 14 predicate/rule rows");
    let expected_true = EXPECTED.iter().filter(|(_, expected)| *expected).count();
    assert_eq!(expected_true, 11);
    let cells = run(&rows, EXPECTED);
    let passes = report("SCOPED", &cells, expected_true);
    assert!(!passes, "the scoped ablation passed; re-open the decision");
}

/// The rustdoc corpus: docs that state a returned value under a condition.
/// `RUSTDOC_PASSES` is the recorded decision; the test fails if the measurement
/// and the record disagree.
const RUSTDOC_PASSES: bool = false;

const EXPECTED_RUSTDOC: &[(&str, bool)] = &[
    ("is_empty", true),
    ("is_unique", false),
    ("has_remaining", true),
    ("try_copy_to_slice", true),
    ("try_get_u8", true),
    ("try_get_u32", false),
    ("checked_add", true),
    ("is_nan", true),
    ("is_finite", true),
    ("is_normalized", true),
    ("try_normalize", true),
    ("abs_diff_eq", true),
    ("is_negative_bitmask", false),
];

#[test]
fn the_rustdoc_ablation_records_its_decision() {
    let rows = gold_from(include_str!("gold/doc-rustdoc-laws.tsv"), &["return"]);
    assert_eq!(rows.len(), 13, "the rustdoc gold is 13 rows");
    let expected_true = EXPECTED_RUSTDOC
        .iter()
        .filter(|(_, expected)| *expected)
        .count();
    assert_eq!(expected_true, 10);
    let cells = run(&rows, EXPECTED_RUSTDOC);
    let passes = report("RUSTDOC", &cells, expected_true);
    assert_eq!(
        passes, RUSTDOC_PASSES,
        "the rustdoc decision changed; record it in RUSTDOC_PASSES and tasks.md"
    );
}

// ---------------------------------------------------------------------------
// C5: the bidirectional doc-condition parser.
//
// The doc's condition is prose; the body's is code. Each side is normalized to
// the same four facts — quantifier, predicate methods, comparison, bound — and
// the two fact sets are compared. This is the organ the C4 matrix isolated:
// `any elements are NaN` and `x.is_nan() || y.is_nan()` are one fact
// (Any, {is_nan}, -, -); `all elements are finite` and
// `x.is_finite() && y.is_finite()` are (All, {is_finite}, -, -);
// `less than or equal to max_abs_diff` and `…cmple(max_abs_diff).all()` are
// (-, -, <=, max_abs_diff).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quant {
    Plain,
    Any,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Condition {
    quant: Quant,
    methods: std::collections::BTreeSet<String>,
    compare: Option<(&'static str, String)>,
}

fn identifier(token: &str) -> String {
    token
        .chars()
        .filter(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect()
}

/// The doc side: a prose condition to (quantifier, methods, comparison).
fn doc_facts(text: &str) -> Condition {
    let lower = text.to_lowercase().replace('`', "");
    let words: Vec<&str> = lower.split_whitespace().collect();
    let quant = if words.iter().any(|word| *word == "any" || *word == "some") {
        Quant::Any
    } else if words.iter().any(|word| *word == "all" || *word == "every") {
        Quant::All
    } else {
        Quant::Plain
    };
    // `any/all elements are X` names the predicate `is_X`.
    let mut methods = std::collections::BTreeSet::new();
    if let Some(rest) = lower.split("elements are ").nth(1) {
        let adjective = identifier(rest.split_whitespace().next().unwrap_or(""));
        if !adjective.is_empty() {
            methods.insert(format!("is_{adjective}"));
        }
    }
    // A comparison phrase is the operator; the last identifier is the bound.
    let compare = [
        ("less than or equal to", "<="),
        ("greater than or equal to", ">="),
        ("not equal to", "!="),
        ("less than", "<"),
        ("greater than", ">"),
        ("equal to", "=="),
        ("of ", "=="),
    ]
    .iter()
    .find_map(|(phrase, op)| {
        lower.split_once(phrase).map(|(_, rest)| {
            let bound = rest
                .split_whitespace()
                .map(identifier)
                .filter(|word| !word.is_empty())
                .next_back()
                .unwrap_or_default();
            (*op, bound)
        })
    });
    Condition { quant, methods, compare }
}

/// Method comparisons (`cmple`) are the operator they spell.
fn op_of_call(name: &str) -> Option<&'static str> {
    match name {
        "cmple" => Some("<="),
        "cmpge" => Some(">="),
        "cmplt" => Some("<"),
        "cmpgt" => Some(">"),
        "cmpeq" => Some("=="),
        "cmpne" => Some("!="),
        _ => None,
    }
}

/// The body side: an expression (or an `Err` guard) to the same facts.
fn body_facts(expr: &str) -> Condition {
    let quant = if expr.contains("||") || expr.contains(".any()") {
        Quant::Any
    } else if expr.contains("&&") || expr.contains(".all()") {
        Quant::All
    } else {
        Quant::Plain
    };
    let mut methods = std::collections::BTreeSet::new();
    let mut compare = None;
    let bytes = expr.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let name = &expr[start..index];
            if expr.as_bytes().get(index) == Some(&b'(') {
                if let Some(op) = op_of_call(name) {
                    // `cmple(bound)` -> (op, bound).
                    let close = expr[index..].find(')').map(|at| index + at);
                    if let Some(close) = close {
                        let argument = expr[index + 1..close].trim();
                        let bound = argument
                            .rsplit(['(', ':', ' '])
                            .next()
                            .map(identifier)
                            .unwrap_or_default();
                        compare = Some((op, bound));
                    }
                } else if name.starts_with("is_") {
                    methods.insert(name.to_string());
                }
            }
            continue;
        }
        // A literal comparison in the body: `a <= b`.
        let rest = &expr[index..];
        for (symbol, op) in [("<=", "<="), (">=", ">="), ("==", "=="), ("!=", "!="), ("<", "<"), (">", ">")] {
            if rest.starts_with(symbol) {
                let tail = &rest[symbol.len()..];
                let bound = tail
                    .trim_start_matches(|ch: char| ch.is_whitespace() || ch == '&')
                    .split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '.'))
                    .next()
                    .map(|word| word.rsplit('.').next().unwrap_or(word))
                    .map(identifier)
                    .unwrap_or_default();
                compare = Some((op, bound));
                index += symbol.len();
                break;
            }
        }
        index += 1;
    }
    Condition { quant, methods, compare }
}

/// The facts agree: the quantifier matches (a plain doc accepts either), the
/// doc's methods are the body's, and a stated comparison matches.
fn agree_c5(doc: &str, body: &str) -> bool {
    let doc = doc_facts(doc);
    let body = body_facts(body);
    if doc.quant != Quant::Plain && doc.quant != body.quant {
        return false;
    }
    if !doc.methods.is_empty() && !doc.methods.is_subset(&body.methods) {
        return false;
    }
    match (&doc.compare, &body.compare) {
        (Some((doc_op, doc_bound)), Some((body_op, body_bound))) => {
            doc_op == body_op && (doc_bound == body_bound || body_bound.contains(doc_bound))
        }
        (Some(_), None) => false,
        (None, _) => !doc.methods.is_empty() || doc.quant != Quant::Plain,
    }
}
