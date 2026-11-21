# 2026-11-21 — Engine review: one join, one candidate, one ledger

**Status:** Advisory engineering review; P1 landed, P0/P2/P3/P4 open.
**Method:** Code and tests inspected locally; public profiles retrieved via
Perplexity search. The dialogue is a reconstruction from documented positions,
not a claim about what either person would say.

## Voices

**Carmack.** The engine is small, measured, and dependency-light. The remaining
risk is a second execution path and public mutable provenance state. Every
abstraction must earn its keep. Two join implementations are two bug surfaces.

**Hiley.** The strength is one complex, one ledger. A branch is a projection of
the same complex, not a second law. A candidate is a hypothesis; admission is
its proof obligation. Keep the relation prior to the projection.

## Findings

1. **One join or two (P0, partial).** `reason.rs` and `overlay.rs` carried
   separate matching kernels. `Match`, `Guard`, `extend_match`, and `unify`
   now live in `src/join.rs`; the overlay's duplicate `OverlayMatch`/`extend`
   is gone. The duplicate `match_rule` loop remains. The randomized
   differential test (60 programs, 1,732 answers) is the gate for the next
   slice: a shared loop over base/delta/composite fact indexes.
2. **Candidate vs admitted clause (P1, landed).** `Clause.tier` and
   `Clause.basis` are now private; `Clause::admitted` is the trusted
   constructor; `candidate` is module-private; `admit` is the only path to
   `Observed`. Accessors are read-only.
3. **Errors and invariants (P2).** Evaluation and retraction return
   `Result<_, String>`; several production `expect`s encode invariants. Add a
   small `EngineError` enum and audit production `expect`s.
4. **Tiers vs roles (not scheduled).** `Tier` is a useful total-order query
   projection, but roles are not rungs. Keep the support relation primary; add
   a read-only role projection only with a failing query/test.
5. **Scale (P4).** 10k is 47.7–48.1 MB. Measure 100k/1M before interning
   predicates/constants to ids.
6. **Test/doc duplication (P3).** Gold loaders and scoring are repeated across
   the Dzogchen tests; gate counts are repeated across five documents. Extract
   `tests/common/gold.rs` and keep `tasks.md` as the count ledger.
7. **Translator gate.** The ablation gate proves refusal safety, not recovery.
   The next translator evidence is a withheld-vocabulary split with a
   source-attested Dzogchen gate.

## Do not

- No second algebra, GPU path, or retrieval path in the default engine.
- No five-role bilattice without a consumer.
- No speculative retraction overlay.
- No premature string interning before a 100k measurement.

## Next

1. P0 shared matcher.
2. P2 typed errors.
3. P3 shared test harness and count ledger.
4. P4 100k benchmark.
5. Dzogchen withheld-vocabulary gate.
