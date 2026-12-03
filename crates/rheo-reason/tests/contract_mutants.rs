//! Stage 0a: mutation falsifier for the documented-contract gate.
//!
//! Each row is a crafted body whose relation to its doc contract is known by
//! construction. A *false accept* is a body that breaks the contract but is
//! reported `Satisfied`; a *false reject* is a correct body reported
//! `Violated`. Both must be zero. A refusal where a definite answer exists is
//! counted and reported, not hidden.

use rheo_reason::contract::{Verdict, check, check_in_file};

#[derive(Clone, Copy)]
enum Expect {
    Satisfied,
    Violated(&'static str),
    Refused,
}

struct Case {
    id: &'static str,
    doc: &'static str,
    source: &'static str,
    name: &'static str,
    expect: Expect,
    /// Same-file call resolution is needed for callee cases.
    in_file: bool,
}

const SAFETY: &str = "# Safety\n\n`p` must be valid.";
const PANICS: &str = "# Panics\n\nPanics if `x` is zero.";

fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "safety-unsafe-ok",
            doc: SAFETY,
            source: "pub unsafe fn read(p: *const u8) -> u8 {\n    *p\n}\n",
            name: "read",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "safety-drop-unsafe",
            doc: SAFETY,
            source: "pub fn read(p: *const u8) -> u8 {\n    *p\n}\n",
            name: "read",
            expect: Expect::Violated("safety"),
            in_file: false,
        },
        Case {
            id: "safety-safe-with-panic",
            doc: SAFETY,
            source: "pub fn read(p: *const u8) -> u8 {\n    panic!()\n}\n",
            name: "read",
            expect: Expect::Violated("safety"),
            in_file: false,
        },
        Case {
            id: "panics-assert",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    assert!(x != 0);\n    x / 2\n}\n",
            name: "half",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "panics-panic",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    if x == 0 { panic!() }\n    x / 2\n}\n",
            name: "half",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "panics-unwrap",
            doc: PANICS,
            source: "pub fn first(v: &[u8]) -> u8 {\n    *v.first().unwrap()\n}\n",
            name: "first",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "panics-unwrap-or",
            doc: PANICS,
            source: "pub fn first(v: &[u8]) -> u8 {\n    *v.first().unwrap_or(&0)\n}\n",
            name: "first",
            // `unwrap_or` is not a panic site, but the call itself is opaque,
            // so the honest single-file answer is a refusal.
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "panics-index",
            doc: PANICS,
            source: "pub fn at(&self, i: usize) -> u8 {\n    self.bytes[i]\n}\n",
            name: "at",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "panics-none",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    x\n}\n",
            name: "half",
            expect: Expect::Violated("panics"),
            in_file: false,
        },
        Case {
            id: "panics-comment-only",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    // panic! is mentioned only here\n    x\n}\n",
            name: "half",
            expect: Expect::Violated("panics"),
            in_file: false,
        },
        Case {
            id: "panics-string-only",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    let _ = \"panic! \";\n    x\n}\n",
            name: "half",
            expect: Expect::Violated("panics"),
            in_file: false,
        },
        Case {
            id: "panics-other-macro",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    let _ = vec![x];\n    x\n}\n",
            name: "half",
            // An unread macro may panic; the claim is Unknown, not a violation.
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "no-contract-section",
            doc: "Returns half of the input.",
            source: "pub fn half(x: u32) -> u32 {\n    x / 2\n}\n",
            name: "half",
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "safety-note-is-informational",
            doc: "# Safety Note\n\nThis method by itself is safe.",
            source: "pub fn read(p: *const u8) -> u8 {\n    *p\n}\n",
            name: "read",
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "both-sections-ok",
            doc: "# Safety\n\n`p` must be valid.\n\n# Panics\n\nPanics if empty.",
            source: "pub unsafe fn read(p: *const u8, n: usize) -> u8 {\n    assert!(n > 0);\n    *p\n}\n",
            name: "read",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "both-sections-safety-missing",
            doc: "# Safety\n\n`p` must be valid.\n\n# Panics\n\nPanics if empty.",
            source: "pub fn read(p: *const u8, n: usize) -> u8 {\n    assert!(n > 0);\n    *p\n}\n",
            name: "read",
            expect: Expect::Violated("safety"),
            in_file: false,
        },
        Case {
            id: "panics-callee-panics",
            doc: PANICS,
            source: "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\npub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n",
            name: "half",
            expect: Expect::Satisfied,
            in_file: true,
        },
        Case {
            id: "panics-callee-quiet",
            doc: PANICS,
            source: "fn quiet(x: u32) -> u32 {\n    x\n}\npub fn half(x: u32) -> u32 {\n    quiet(x)\n}\n",
            name: "half",
            expect: Expect::Violated("panics"),
            in_file: true,
        },
        Case {
            id: "panics-callee-ambiguous",
            doc: PANICS,
            source: "fn g(x: u8) -> u8 {\n    panic!()\n}\nfn g(x: u16) -> u16 {\n    x\n}\npub fn half(x: u8) -> u8 {\n    g(x)\n}\n",
            name: "half",
            expect: Expect::Refused,
            in_file: true,
        },
        Case {
            id: "panics-callee-unknown",
            doc: PANICS,
            source: "pub fn half(x: u32) -> u32 {\n    missing(x)\n}\n",
            name: "half",
            expect: Expect::Refused,
            in_file: true,
        },
        Case {
            id: "errors-result-ok",
            doc: "# Errors\n\nReturns an error if empty.",
            source: "pub fn first(v: &[u8]) -> Result<u8, ()> {\n    v.first().copied().ok_or(())\n}\n",
            name: "first",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "errors-non-result",
            doc: "# Errors\n\nReturns an error if empty.",
            source: "pub fn first(v: &[u8]) -> u8 {\n    v[0]\n}\n",
            name: "first",
            expect: Expect::Violated("errors"),
            in_file: false,
        },
        Case {
            id: "errors-option-is-not-result",
            doc: "# Errors\n\nReturns an error if empty.",
            source: "pub fn first(v: &[u8]) -> Option<u8> {\n    v.first().copied()\n}\n",
            name: "first",
            expect: Expect::Violated("errors"),
            in_file: false,
        },
        Case {
            id: "errors-io-result-ok",
            doc: "# Errors\n\nReturns an error on I/O.",
            source: "pub fn run() -> io::Result<()> {\n    Ok(())\n}\n",
            name: "run",
            expect: Expect::Satisfied,
            in_file: false,
        },
        Case {
            id: "errors-unknown-path-refuses",
            doc: "# Errors\n\nReturns an error on I/O.",
            source: "pub fn run() -> crate::Outcome {\n    todo!()\n}\n",
            name: "run",
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "errors-unknown-result-alias-refuses",
            doc: "# Errors\n\nReturns an error on I/O.",
            source: "pub fn run() -> my::Result<()> {\n    Ok(())\n}\n",
            name: "run",
            expect: Expect::Refused,
            in_file: false,
        },
        Case {
            id: "panics-recursive-no-site",
            doc: PANICS,
            source: "pub fn f(n: u32) -> u32 {\n    f(n)\n}\n",
            name: "f",
            expect: Expect::Violated("panics"),
            in_file: true,
        },
    ]
}

#[test]
fn contract_gate_mutants_have_no_false_accepts_or_rejects() {
    let mut false_accepts = 0usize;
    let mut false_rejects = 0usize;
    let mut exact = 0usize;
    let mut failures = Vec::new();
    for case in cases() {
        let verdict = if case.in_file {
            check_in_file(case.doc, case.source, case.name, "doc:1")
        } else {
            check(case.doc, case.source, case.name, "doc:1")
        };
        let (label, ok) = match (&verdict, case.expect) {
            (Verdict::Satisfied, Expect::Satisfied) => ("satisfied", true),
            (Verdict::Violated { law, .. }, Expect::Violated(expected)) => {
                ("violated", *law == expected)
            }
            (Verdict::Refused(_), Expect::Refused) => ("refused", true),
            (Verdict::Satisfied, Expect::Violated(_)) => {
                false_accepts += 1;
                ("FALSE ACCEPT", false)
            }
            (Verdict::Violated { .. }, Expect::Satisfied) => {
                false_rejects += 1;
                ("FALSE REJECT", false)
            }
            (Verdict::Refused(_), Expect::Satisfied) => ("unexpected refusal", false),
            (Verdict::Refused(_), Expect::Violated(_)) => ("unexpected refusal", false),
            (Verdict::Violated { .. }, Expect::Refused) => ("unexpected violation", false),
            (Verdict::Satisfied, Expect::Refused) => ("unexpected satisfaction", false),
        };
        if ok {
            exact += 1;
        } else {
            failures.push(format!(
                "{}: {} expected={} verdict={:?}",
                case.id,
                label,
                match case.expect {
                    Expect::Satisfied => "satisfied",
                    Expect::Violated(law) => law,
                    Expect::Refused => "refused",
                },
                verdict
            ));
        }
    }
    let total = cases().len();
    println!(
        "contract-mutants: cases={total} exact={exact} false_accepts={false_accepts} false_rejects={false_rejects} other={}",
        failures.len()
    );
    for failure in &failures {
        println!("note: {failure}");
    }
    assert_eq!(false_accepts, 0, "false accepts: {failures:#?}");
    assert_eq!(false_rejects, 0, "false rejects: {failures:#?}");
    assert_eq!(exact, total, "mutants not exact: {failures:#?}");
}
