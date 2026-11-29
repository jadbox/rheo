# 0158 — The front-end seam: tables, not adapters

**Status:** accepted; first cut landed. 2026-11-29.

## Question

How much of a language adapter is irreducible, so that the fiftieth language
costs data rather than a copy of `code_ts.rs`?

## Evidence (three inventories)

```text
TypeScript   the statement path is still a text scanner; tree-sitter resolves
             only names, ranges and bodies. 13 statement productions, 12
             emission templates, 9 two-way-identical checks. Two emitters
             (`Stmt::Mutate` and `Body::State`) were textually the same table.
Python       240 of 861 lines are the TypeScript laws with the delimiter
             swapped; `state_body`, `guard_chain`, `guard`, `loop_tail`, the
             arithmetic arm and `simple()` are line-for-line copies. It already
             drifted: leading bindings were dropped from the guard laws, so
             `def f(): total = 0; if x > 1: return total; return x` read as a
             sentence that was false.
spec.rs      76 shared projector functions, 34 Rust-emitter functions, 12 Rust
             reader/surgery, 4 prose emitter. Rust is the only emitter still
             living inside the projector file.
```

## Decision

Three tables and two verbs per language:

```text
patterns   node kind + fields → neutral op        data, 20-40 rows
templates  neutral op → text with holes           data, 15-25 rows
predicates is_push / is_range / borrows           a small named module
```

Everything between them is shared: the clause grammar, the projector, the
mutability scan, indentation, and the laws. A shape a table cannot name is
restated if it is a statement, refused if it is not.

## Order (revised by the evidence)

1. **TypeScript** — extract the tables from a real parse tree. Falsifier: the
   274-function scan does not move.
2. **Rust** — the semantic second point: borrows, `?`, `match`, `self.field[i]`
   as a mutation target, `Result`. Python reaches 6 of 10 `Stmt` variants; Rust
   reaches the rest, so it is the language that can falsify the seam.
3. **Python** — last: it proves only that syntax plugs in.

## First cut (this change)

`spec.rs` 6957 → 5777 lines; `spec_rust.rs` 1147. The whole `Body` → Rust
emitter and its derived tests moved verbatim; `compound_update` and
`block_statement` moved to `block.rs`, where their three consumers already are.

```text
Rust corpus   3402 -> 3403 full · 3398 fast · wrong 0
TS/JS scan    274 functions · 100 exact · 36 refused (unchanged)
lib           335 tests green · gate 46 s
```

## Interface the next cut needs

```rust
// shared (spec.rs)
pub fn project_prose(label: &str, text: &str) -> Result<Spec, String>;
// shared plan (synth_body.rs)
pub fn plan(spec: &Spec, declared: Option<&Signature>) -> Result<(Signature, Body), String>;
// per language
pub fn emit(sig: &Signature, body: &Body) -> Result<Generated, String>;
```

Six laws `synth_inner` still emits inline need `Body` variants before a second
emitter can exist: render, dispatch, fold, predicate, value return, mutation.

## Falsifier

Adding one statement kind to a second language must touch only its tables. If
the clause grammar or `spec.rs` must change, the seam leaked — and that is
cheaper to learn at language two than at language twenty.
