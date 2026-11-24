# 0127 — Query scope

**Status:** Accepted (2026-11-24).
**Context:** A question can span several documents: “Does any of the Dune books
talk about gold?”, “Do all algebra source books mention multiplication?”. The
construction scope law (`0126`) binds one artifact to one document. A query over
a set is a different capability: it folds typed per-document answers and must
not invent a global truth.

## Law

1. **Exactly one scope binds.** A scope is a singleton document or a named set:
   an explicit list, a path or directory, a glob, or a library entry. The
   selector is deterministic; no recency, no similarity.
2. **Membership is recorded.** The answer names the scope, its members, and its
   coverage (`n of m indexed`).
3. **A quantifier is a result shape, not a verb.** `any` yields
   `Exists { witnesses }`; `all` yields `Forall { counterexamples }`. Every
   witness carries a document id, a page, a quote, and a tier.
4. **Empty scope is `Unknown`.** Not `false` for `any`, not vacuous `true` for
   `all`.
5. **Missing coverage is `Unknown`.** An unindexed member, a read failure, or a
   malformed question for a member makes the fold `Unknown`, not `no`.
6. **The fold is host-level.** The Datalog fragment stays function-free and
   aggregate-free. Per-document answers are combined outside the logic.

A missing entity in one document is a negative *for that document*, not a
malformed question; the single-document reader's cross-document guard is
classified as `NoWitness` in the fold.

## Measurement

| check | result |
|---|---|
| `rheo-read/tests/scope.rs` | `any` with a witness; `all` with a counterexample; empty and unindexed scopes `Unknown`; a clean negative over every member is `no`, not `Unknown` |
| `rheo-cli/tests/scope.rs` | `ask <folder> --any/--all`; empty folder; library entry (`--scope-tag`); path glob |
| diagnostic | `any` over two documents: 1 witness, coverage 2/2; `all`: 1 counterexample with a `p1–pN` coverage span |
| workspace | 134 suites, strict gate, clippy clean |

## Boundaries

- The quantifier is an explicit flag (`--any` / `--all`), not a natural-language
  prefix. A surface rewrite for “does any of …” is later, and only with a gold.
- “Talk about” and “mention” must be typed as an attested term or relation. A
  topic-similarity search is not a query; without a mapping the answer is
  `Unknown`.
- Counterfactual composition (`scope set × branch`) is `P1.36`, not this law.
- Construction remains singleton-sourced (`0126`).

**Falsifiers:** a scope member is chosen by recency or similarity; `all` over an
empty set returns `true`; an unindexed member turns into `no`; a witness has no
span; a per-member answer is upgraded to `Observed` without a source row.
