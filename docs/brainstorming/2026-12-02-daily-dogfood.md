# 2026-12-02 — Daily dogfood: prose to code, and the optimizer on agent-written code

## What was run

Two non-overlapping requests in `tmpagent/`, one per language, plus the
optimizer on the artifacts and on an agent-written file.

| # | request | result |
| --- | --- | --- |
| R1 | `Make a rust function named list_tags that returns a string containing an html ul list with items rust, typescript, python in src/list_tags.rs` | written by the agent, `cargo check: ok`; crate test `a_constructed_list_renders_its_items` **passes** |
| R1' | `Code a rust function named parse_tags … that returns a string that contains the tags joined by commas` | **refused**: `no function contains \`the tags joined by commas\`` — the function grammar is a literal-template seed, not synthesis |
| T1 | `add a function named doubled that maps each value in values to value * 2 to ts/double.ts` | appended; `tsc --noEmit --strict` **exit 0**; body `values.map((value) => value * 2)` |
| T1' | the same request phrased `… in ts/double.ts` | destination not split: `split_destination` accepts `.rs/.html/.md/.json/.txt`, not `.ts` |
| O1 | `optimize src/lib.rs and overwrite` on an agent-written probe | **1 rewritten, 1 unchanged, 0 refused**; loop → `items.iter().copied().sum()`, backup written, covering test found, `cargo test` green |
| O2 | `optimize crates/rheo-rust/src/spec_rust.rs` | 1 proposed, **5 refused**, every one `the rewrite erases the binding \`X\`` |
| O3 | re-optimize O1's rewritten file | **refused** before the fix: `total refused: the signature returns \`i32\`, not \`i64\``; after the fix: `already canonical` |

## Findings

**F1 — a reduction's integer type is the declaration.** The emitter assumed
`i64` for a sum/product and refused `-> i32`, so its own rewrite was not
idempotent (O3). Fixed in `spec_rust`: an annotated integer return is the
reduction's type; `i64` is only the unannotated default. This is one law across
languages — the earlier TypeScript fix made an unannotated return the
declaration's own unknown; this one makes an annotated integer the emitter's
type. Gate: `an_integer_reduction_takes_the_declared_type`.

**F2 — the destination surface is a language table, not a list.** The construct
path splits `in <file>` only for a fixed extension list; `.ts`, `.go`, `.py`
are omitted, so a real prose request cannot name its file. The fix is the
adapter's extension set (one table), not four more string literals.

**F3 — the binding guard is name-presence, not use-coverage.** `erased_binding`
refuses whenever a declared name disappears from the rewrite. The common
proposal is a **single-read substitution**: `let x = e;` immediately followed by
the one statement that reads `x`; inlining `e` at that read removes the name
because every use did, and the evaluation point and count are unchanged. The
guard must accept that proof, and only that proof.

## Law — a single-read local is its value

`let x = e;` immediately followed by the statement that reads `x` exactly once
may be replaced by that statement with `e` at the read. The name disappears
because every use did; the value is evaluated once at the same point in the
sequence. A second read, an intervening statement between the declaration and
the use, a use inside a closure that may run later, or a non-adjacent use keeps
the binding. A rewrite that removes the name without substituting its
initializer at the covered use is still an erasure and still refuses. The
covering test remains the oracle; this law changes which rewrites may be
*proposed*, never which are *applied* without one.

## Named targets (tasks.md)

1. **Done.** `in <file>` is path-shaped (one token with an extension), not a
   language list; `.ts` splits. Test: `a_destination_is_a_path_shaped_tail`.
2. **Done.** Use-coverage in `erased_binding`: a single adjacent read whose
   covered line the rewrite carries with the initializer is a substitution.
   Measured: `rheo-rust/src` **15 refused → 4** (1 → 12 proposed, the rest `no
   test`); `spec_rust.rs` 5 → 1. The law accepts only the exact line
   substitution; a reorder, a duplicate, a guard, a closure, a destructuring
   pattern, or a prefix token refuses. End-to-end `first_word` rewrite applied
   with its covering test.
3. **Open.** General function synthesis beyond literal templates (R1'); a
   `Code a typescript function … in x.ts` prompt is claimed by a similarly
   named book before the builder.