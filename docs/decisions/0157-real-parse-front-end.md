# 0157 — A real parse front end, not a language server

**Status:** accepted; the JavaScript grammar is in, TypeScript annotations keep
the string fallback. 2026-11-29.

## Question

The TypeScript adapter parsed source by string scanning. Should it read a real
parse instead, and should that parse come from the language server?

## Evidence

Six defects in one session came from the string front end, not the clause law:
`function parse` matching inside `function parseLine`, brace matching through
string literals, semicolon-free code, invisible arrow bindings, `|=` as an
unknown operator, and a statement terminator that assumed `;`.

A measured comparison on the real package (nanoid):

```text
                            cost            coverage of nanoid top-level fns
TypeScript 5.9 parse        0.45 ms/file    4 / 4 / 2 (correct spans)
TypeScript 5.9 typed program  395 ms/file     same syntax, plus types
tree-sitter (this commit)   ~1.4 ms/file    4 / 4 / 2
tsc --lsp --stdio (TS 7)    daemon          the native Go server starts; a
                                            stdio initialize probe returned
                                            nothing within the test window
```

## Decision

The debt is the front end, not the absence of a server. The adapter now reads
a tree-sitter JavaScript tree for names, ranges and bodies; the clause law,
the spans and the refusals are untouched. An expression-bodied arrow becomes
`return <expr>;`, a block body its interior. When the grammar cannot read a
source (TypeScript annotations today), the string reader is kept and the two
name sets are unioned, so a grammar gap cannot hide a function the string
reader could still name.

LSP is rejected as the mechanism: it is a daemon with a lifecycle and a
version, it costs ~400 ms/file for types the clause law does not consult, and
it would make the answer path depend on a second execution model. Types stay
out of the answer path; a type question refuses.

## Measured

```text
TS/JS scan (20 files)   265 -> 274 functions · 97 -> 99 exact · 41 -> 36 refused
per-function diff       3 reclassified, none lost (see below)
nanoid dogfood          0 of 4 -> 1 of 4
Rust corpus             3397 fast / 3402 full · wrong 0
gate                    67 s (28.7 s build: the grammar compiles)
```

The three reclassifications are bindings whose initializer is not a function:
`delimiter = (() => …)()`, `isRoot = cond ? (p) => … : (p) => …`, and
`clientStub` likewise. The string reader counted them as functions; the tree
does not. That is a correctness gain, recorded rather than smoothed over.

## Cost

Two crates (`tree-sitter`, `tree-sitter-javascript`) and a C compile in the
build. The core stays CPU-only and adds no execution model: a parser is a
front end, not an engine.

## Next

The TypeScript grammar (`tree-sitter-typescript`) removes the string fallback
for `.ts`; then `next_statement` and `body_open` can go, which is the real
deletion this decision sets up.
