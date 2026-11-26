# 0139 — Exact compaction: the form that remains

**Status:** Accepted (2026-11-26).
**Context:** `rheo ask` could answer questions but could not reduce an artifact.
A compaction that guesses is worse than none: it can delete a load-bearing
claim or a live function. This paper records the one law and its three
projections.

## Decision

1. **One law.** Given an artifact `A` with an inspectable projection `Π(A)` —
   the pointwise closure for `.rhl`, the compiler/test contract for code, the
   claim/event/numeric ledger for prose — every unit of `A` is exactly one of:
   **load-bearing** (keep), **duplicate/subsumed** (compact, spans retained),
   **dead/scaffolding** (prune, with a witness), or **illogical/unwitnessed**
   (weed or refuse).
2. **Four invariants.**
   - Compaction is not summarization: the essential form is a projection of the
     same artifact.
   - Unparsed is not dead: a sentence outside the extractor's grammar is
     `Unknown`, labelled `unparsed`, and kept.
   - Unwitnessed is not redundant: a zero-firing rule or a `pub` item without
     workspace reachability refuses deletion.
   - Every cut is gated: prose re-extracts a 0-diff ledger, code passes
     `cargo test` and is reversible, logic keeps `pointwise_hash` and verifies
     the proof.
3. **One router.** `TargetKind × AskIntent` is decided before autocorrect and
   before library fallback. A code target never falls through to a book; a
   compaction intent never becomes a query.
4. **Redact, do not regenerate.** The failed first design replaced sentence
   splitting with structural blocks and lost claims (`15 → 13`). The accepted
   design gives every sentence an exact byte range (`reader::sentence_spans`) and
   emits a Markdown page as its original bytes minus the proven
   `scaffolding`/`duplicate` spans. Prose pages keep the reflow emitter.
5. **The hand is reversible.** Code compaction previews machine-applicable
   edits. `and save` writes `<stem>.condensed.rs`; `and overwrite` captures a
   `rheo undo` snapshot, applies, and requires `cargo test` green. A failure
   restores the snapshot.
6. **The logic core is irreducible.** `ProofGraph::minimal` deletes one support
   at a time until fixed point, keeping a deletion only when `verify()` passes
   and `root_signature` is unchanged; `is_irreducible` proves no further cut.

## Measurements

- Prose Markdown: `docs/smartplan.md` keeps every heading, table row, and fence;
  ledger `claims 15→15 (sound)`.
- Prose page slice: 54 sentences, 18 essential, 36 unparsed; ledger 0-diff.
- Code: scratch crate preview, copy, overwrite, `cargo test` rollback, and
  `rheo undo` restore; 4/4.
- Logic: `html5-paraphrase.rhl` 4 duplicate / 1 redundant / 3 unwitnessed;
  minimal core 10 → 3 supports, irreducible.
- Claim extraction: 65% recall / 97% precision on the Go reference gold; 52/53
  on the Rust tutorial gold, recorded as a domain boundary.

**Falsifier:** a cut that changes the ledger, a deleted live `pub` item, a
minimal proof that is not irreducible, or an in-place edit that survives a
failing test.

## Sources

[`docs/whitepaper.md`](../whitepaper.md) "The law of exact compaction" and §9,
[`experiments/compaction/2026-11-26-experiment.md`](../../experiments/compaction/2026-11-26-experiment.md),
[`0138`](./0138-cross-domain-join.md).
