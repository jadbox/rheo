# Line-law syntax seam — Neon review note (2026-12-03)

## What landed

4.14 made `inline_returns` one law across Rust, TypeScript, and Python through
a syntax row:

```rust
pub struct LineSyntax {
    pub bare_binding: bool,              // Python `name = value` vs `let/const`
    pub tail: bool,                      // a bare tail is a return (Rust only)
    pub return_terminators: &'static [&'static str], // `;`, ASI, none
    pub comment: &'static str,           // `//` or `#`
    pub mask: fn(&str) -> Vec<bool>,     // code vs quoted data
}
pub const RUST_LINE / TS_LINE / PY_LINE;
pub fn inline_returns_with_syntax(text, locals, syntax) -> (String, usize)
```

The Python mask (`code_mask_py`) treats an f-string `{…}` as code and a plain
`"name"` as data; the TypeScript template `${…}` is already code; a Rust
`format!("{name}")` string is data. The law substitutes a one-use binding into
the explicit return (`return f"Hello {name}"` → `return f"Hello {user.name}"`).

Measured: Python `double`/`area`/`greet` rewrite, `check` 7/7 exact (5 byte),
`unittest` 3/3; `report.py` 1 rewrite, `account.py` canonical; Rust/TS suites
and workspace round-trip (exact=4518, lossy=15, wrong=0) green. Gate 502.

## The next rows

`fold_return_locals` (a run of pure locals folded into the return) and
`inline_call_argument` are meant to reuse the same row. The current line laws
match source lines with string operations; the mask is a lexical function.

## Questions

1. Is the `LineSyntax` row the right seam, or should the line laws read a token
   stream with adapter-supplied token kinds? Which is more general for a fourth
   language, and what is the smallest test that distinguishes the two?
2. Is a shared `mask: fn(&str) -> Vec<bool>` the right place for interpolation
   (f-string/template), or should interpolation be a token kind? What failure
   would force the change?
3. Is a run of pure locals folded into the return one law across Rust, TS, and
   Python, or is the proof inherently language-specific? Name the falsifier.