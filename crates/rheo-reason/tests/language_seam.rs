//! The seam conformance suite: one answer per shape, whichever language states
//! it. A case marked `open` is a known divergence — it is printed, not failed,
//! so the work list is visible without pretending the seam is finished.

use rheo_reason::code_reader::{Language, explain};

struct Case {
    language: Language,
    source: &'static str,
    name: &'static str,
    /// The clause the neutral law should produce.
    expect: &'static str,
    /// Still divergent today: report it, do not fail the gate.
    open: bool,
}

const CASES: &[Case] = &[
    // A mutation of a place is one law, not a restated span.
    Case {
        language: Language::Rust,
        source: "struct S { counts: Vec<i64> }\nfn bump(s: &mut S, i: usize) { s.counts[i] += 1; }",
        name: "bump",
        expect: "sets `s.counts[i]`",
        open: true,
    },
    Case {
        language: Language::TypeScript,
        source: "export function bump(s, i) { s.counts[i] += 1; }",
        name: "bump",
        expect: "sets `s.counts[i]`",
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
