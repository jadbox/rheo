//! Probes of the shared line laws at the Python row (`PY_LINE`).
//!
//! The laws live in `rheo-reason` and are language-neutral; Python supplies
//! only syntax. These probes pin the Python behavior the optimizer must adopt:
//! `inline_returns`, then `fold_return_locals`, then `inline_call_argument`,
//! before the prose pass (the Rust/TS order).
//!
//! The Python optimizer entry (`optimize_py_with`) lives in `rheo-host`, not
//! this crate, so this file measures the laws themselves. The wiring is
//! reported as a blocker: see the reason on
//! `a_python_call_is_not_moved_into_a_deferred_position`.

use rheo_reason::optimize::{
    PY_LINE, fold_return_locals_with_syntax, inline_call_argument_with_syntax,
    inline_returns_with_syntax,
};

/// The shared source-law chain in the Rust/TS order, at the Python row.
fn python_laws(source: &str) -> (String, usize) {
    let (text, inlined) = inline_returns_with_syntax(source, &[""], &PY_LINE);
    let (text, folded) = fold_return_locals_with_syntax(&text, &[""], &PY_LINE);
    let (text, called) = inline_call_argument_with_syntax(&text, &[""], &PY_LINE);
    (text, inlined + folded + called)
}

#[test]
fn two_python_locals_fold_into_a_call() {
    let source = "def pair(a, b):\n    x = a + 1\n    y = b * 2\n    return max(x, y)";
    let (text, laws) = python_laws(source);
    assert_eq!(text, "def pair(a, b):\n    return max(a + 1, b * 2)");
    assert_eq!(laws, 2);
}

#[test]
fn a_python_call_argument_refuses_a_conditional() {
    // The binding is a call; an `if` header is not a call read, so the law
    // keeps the binding and the call runs exactly once, before the branch.
    let source = "def use():\n    n = read()\n    if n:\n        g(n)";
    let (text, laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(text, source);
    assert_eq!(laws, 0);
}

#[test]
fn a_python_call_argument_refuses_a_walrus_store() {
    let source = "def use():\n    n = read()\n    g(x := n)";
    let (text, laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(text, source);
    assert_eq!(laws, 0);
}

#[test]
fn a_python_comprehension_statement_refuses_a_call_argument() {
    // A list-comprehension statement is not a call line, so the binding stays.
    let source = "def use():\n    n = read()\n    vals = [n for _ in xs]";
    let (text, laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(text, source);
    assert_eq!(laws, 0);
}

#[test]
fn a_python_call_is_not_moved_into_a_deferred_position() {
    // §14.6: a substitution may not move an effect across a conditional,
    // comprehension, generator, or deferred body. Today `read()` moves from
    // one evaluation to zero or many in each of these shapes.
    for next in [
        "    g([n for _ in xs])",
        "    g(n for _ in xs)",
        "    g(lambda: n)",
        "    g(x if c else n)",
    ] {
        let source = format!("def use():\n    n = read()\n{next}");
        let (text, laws) = inline_call_argument_with_syntax(&source, &[""], &PY_LINE);
        assert_eq!(text, source, "{next}");
        assert_eq!(laws, 0, "{next}");
    }
}

#[test]
fn a_python_comment_survives_a_fold() {
    // The comment-bearing binding is kept; the other one still folds, and the
    // comment is byte-for-byte in place.
    let source = "def pair(a, b):\n    x = a  # keep\n    y = b\n    return g(x, y)";
    let (text, laws) = fold_return_locals_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(
        text,
        "def pair(a, b):\n    x = a  # keep\n    return g(x, b)"
    );
    assert_eq!(laws, 1);
    assert!(text.contains("# keep"));
}

#[test]
fn a_python_comment_blocks_a_call_argument() {
    let source = "def use():\n    n = 3  # keep\n    g(n)";
    let (text, laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(text, source);
    assert_eq!(laws, 0);
}

#[test]
fn a_python_return_await_is_carried_not_dropped() {
    // The await is the value, not a step to delete: the return carries it.
    let source = "async def load():\n    y = await f()\n    return y";
    let (text, laws) = inline_returns_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(text, "async def load():\n    return await f()");
    assert_eq!(laws, 1);
}

#[test]
fn a_python_await_is_not_folded_or_called() {
    // A call-bearing value is not pure: the fold and the call law keep it.
    let source = "async def load():\n    y = await f()\n    g(y)";
    let (folded, fold_laws) = fold_return_locals_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(folded, source);
    assert_eq!(fold_laws, 0);
    let (called, call_laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
    assert_eq!(called, source);
    assert_eq!(call_laws, 0);
}

#[test]
fn the_python_law_chain_rewrites_the_probe_file() {
    // Before wiring, the optimizer rewrites only `use` (inline_returns on
    // `vals`); the `pair` fold is the missing law. The chain gives both.
    let source = "def pair(a, b):\n    x = a + 1\n    y = b * 2\n    return max(x, y)\n\n\ndef use(xs):\n    n = 3\n    vals = [n for _ in xs]\n    return vals";
    let (text, laws) = python_laws(source);
    assert_eq!(
        text,
        "def pair(a, b):\n    return max(a + 1, b * 2)\n\n\ndef use(xs):\n    return [3 for _ in xs]"
    );
    assert_eq!(laws, 4);
}
