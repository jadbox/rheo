# 0163 — One adaptation fold: shapes in the core, surfaces in the table

**Status:** accepted 2026-12-01. Review rule; no code in this paper.

## Question

The adapters keep growing. Which decisions belong to a language adapter, and
which belong to the shared core?

## Test

Ask of every branch: **does it name a mechanism or a spelling?**

- A **spelling** belongs to the adapter: `if`, `except`, `match`, `|&x|`,
  `::<>`, `=>`, type annotations, the tail of a chain.
- A **shape/mechanism** belongs to the core: “this is a guard chain”, “this is
  a loop with a tail”, “this is a transform that yields a collection, an
  optional, a fallible collection, or a lazy sequence”, “this is an append”.

An adapter is a lexer, a block splitter, and data tables:

1. a surface clause/statement table (syntax → shared clause),
2. an operator surface table (surface → relation),
3. a tail table (shared result shape → spelling),
4. a `place` predicate shared by every language.

## Evidence

The 2026-12-01 streams, classified by the test:

| change | layer |
| --- | --- |
| comparison surfaces `===`/`!==`/`>=`/`<=` | shared `condition` table; the emitted symbol is per-language |
| TS `this.items.push(item)` | shared `place` + append clause; the old local receiver predicate was the leak |
| Python yield-tail (`one_loop_with_a_return`) | Python-local, but **not the same shape** as Rust `reader_seq::lone_loop` (no tail) or TS `loop_tail` (accumulator); only the clause vocabulary is shared |
| Rust `ret_kind` | tail spelling is adapter; the shape has one consumer today |
| `run_test` tail; audit contract | core: one tail law; `mechanism_summary` moved from CLI to `rheo-code` |

## Decision

1. **Spelling in the adapter, shape in the core.** A branch that reads an
   idiom as a mechanism is a misplaced law: move the sentence to the shared
   grammar, or make it a syntax-table row.
2. **Do not abstract a shape with one consumer.** `RetKind` stays in the Rust
   adapter until a second language emits optional/fallible/lazy tails; then a
   shared `RetShape` replaces both.
3. **A shape moves up only when the predicates are measurably the same.**
   Three loop readers are not one shape: Python's “loop + returned tail”,
   Rust's “one loop and nothing else”, and TS's accumulator tail answer
   different questions. The shared layer is the **clause vocabulary**
   (`sequence`); the block splitter is syntax. Do not fold distinct
   predicates into one abstraction to win a line count.
4. **Every adapter change names the shared law it calls.** A new adapter
   branch without a shared law is a review failure unless it is a spelling
   row.
5. **`adapter_ratchet` stays the mechanical gate.** The API-reach test is
   real; this paper is the review test the API test cannot express.

## Limit

This is not a line-count target. A large adapter with tables and lexing is
thin in the sense that matters; a small adapter that decides mechanisms is
not. The mechanical ratchet cannot see a misplaced shape, so the review rule
is stated here rather than encoded as a brittle text scan.
