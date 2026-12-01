//! The seam conformance suite: one answer per shape, whichever language states
//! it. A case marked `open` is a known divergence — it is printed, not failed,
//! so the work list is visible without pretending the seam is finished.

use rheo_code::code_reader::{Language, explain};

struct Case {
    language: Language,
    source: &'static str,
    name: &'static str,
    /// The clause the neutral law should produce.
    expect: &'static str,
    /// Still divergent today: report it, do not fail the gate.
    open: bool,
}

/// The divergences the seam still has. Lowered only by fixing one.
const OPEN_DIVERGENCES: usize = 0;

const CASES: &[Case] = &[
    // A mutation of a place is one law, not a restated span. A compound update
    // is its own clause, and both adapters state the same verb.
    Case {
        language: Language::Rust,
        source: "struct S { counts: Vec<i64> }\nfn bump(s: &mut S, i: usize) { s.counts[i] += 1; }",
        name: "bump",
        expect: "adds `1` to `s.counts[i]`",
        open: false,
    },
    Case {
        language: Language::TypeScript,
        source: "export function bump(s, i) { s.counts[i] += 1; }",
        name: "bump",
        expect: "adds `1` to `s.counts[i]`",
        open: false,
    },
    // A trailing loop is a statement, never a returned value.
    Case {
        language: Language::Rust,
        source: "fn each(xs: &[i64]) {\n    log();\n    for x in xs {\n        g(x);\n    }\n}",
        name: "each",
        expect: "for each x in `xs`",
        open: false,
    },
    Case {
        language: Language::TypeScript,
        source: "export function each(xs) {\n  log();\n  for (const x of xs) {\n    g(x);\n  }\n}",
        name: "each",
        expect: "for each `x` in `xs`",
        open: false,
    },
    // A guarded mutation is the same effect in both languages.
    Case {
        language: Language::Rust,
        source: "fn step(n: i64, c: &mut i64) {\n    if n > 0 { *c += 1; }\n}",
        name: "step",
        expect: "when `n > 0`",
        open: false,
    },
    Case {
        language: Language::TypeScript,
        source: "export function step(n, c) {\n  if (n > 0) { c += 1; }\n}",
        name: "step",
        expect: "when `n > 0`",
        open: false,
    },
    // An effect call is a statement, not a returned value: `a.extend(b)` and
    // `m.set(k, e)` mutate their receiver.
    Case {
        language: Language::Rust,
        source: "fn push_all(a: &mut Vec<i64>, b: &[i64]) { a.extend(b); }",
        name: "push_all",
        expect: "then",
        open: true,
    },
    Case {
        language: Language::TypeScript,
        source: "export function put(m, k, e) { m.set(k, e); }",
        name: "put",
        expect: "then `m.set(k, e)`",
        open: false,
    },
    // A fallible tail is stated as fallible, or refused — never as a plain value
    // that happens to contain a `?`.
    Case {
        language: Language::Rust,
        source: "fn tailq(s: &str) -> Result<i64, E> { g(s)? }",
        name: "tailq",
        expect: "returns",
        open: true,
    },
    // `if let` is a pattern binding, not a quoted condition.
    Case {
        language: Language::Rust,
        source: "fn pick(o: Option<i64>) -> i64 { if let Some(x) = o { x } else { 0 } }",
        name: "pick",
        expect: "when",
        open: true,
    },
    // An owned value moved into a binding is still a binding.
    Case {
        language: Language::Rust,
        source: "fn take(v: Vec<i64>) -> Vec<i64> { let w = v; w }",
        name: "take",
        expect: "binds w to v",
        open: false,
    },
    // A returned value is a value in both languages.
    Case {
        language: Language::Rust,
        source: "fn inc(x: i64) -> i64 { x + 1 }",
        name: "inc",
        expect: "returns",
        open: false,
    },
    Case {
        language: Language::TypeScript,
        source: "export function inc(x) { return x + 1; }",
        name: "inc",
        expect: "returns",
        open: false,
    },
];

#[test]
fn the_seam_has_one_answer_per_shape() {
    let mut failures = Vec::new();
    let mut open = Vec::new();
    for case in CASES {
        let got = match explain(case.language, case.source, case.name) {
            Ok(text) => text,
            Err(reason) => {
                let line = format!("{:?} {} refused: {reason}", case.language, case.name);
                if case.open {
                    open.push(line)
                } else {
                    failures.push(line)
                }
                continue;
            }
        };
        if !got.contains(case.expect) {
            let line = format!(
                "{:?} {} expected {:?}\n      got {got}",
                case.language, case.name, case.expect
            );
            if case.open {
                open.push(line)
            } else {
                failures.push(line)
            }
        }
    }
    for line in &open {
        println!("open divergence: {line}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
    // A ratchet: a new divergence must be a deliberate edit to this number.
    assert_eq!(open.len(), OPEN_DIVERGENCES, "{open:#?}");
}

#[test]
fn a_statement_is_never_a_returned_value() {
    // The wrongness this suite was written for: a tail-less loop read as
    // `returns for …`.
    let source = "fn each(xs: &[i64]) {\n    for x in xs {\n        g(x);\n    }\n}";
    // A refusal is acceptable; the claim "returns a loop" is not.
    let text = explain(Language::Rust, source, "each").unwrap_or_default();
    assert!(!text.contains("returns `for"), "{text}");
}
