# 2026-11-21 — Engine review: one join, one candidate, one ledger

**Status:** Advisory engineering review complete; P0–P4/P4b and the withheld-vocabulary gate landed; role projection deferred with no consumer.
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

1. **One join or two (P0, met).** `Match`, `Guard`, `extend_match`, `unify`,
   and `match_body` live in `src/join.rs`. `reason.rs` supplies a `BaseView`;
   `overlay.rs` supplies an `OverlayView`. The overlay's duplicate
   `match_rule` is deleted. The randomized differential test (60 programs,
   **1,732** answers) stays green. The `.rheom` verifier keeps its own rule
   check; a verifier is not a third execution path.
2. **Candidate vs admitted clause (P1, landed).** `Clause.tier` and
   `Clause.basis` are now private; `Clause::admitted` is the trusted
   constructor; `candidate` is module-private; `admit` is the only path to
   `Observed`. Accessors are read-only.
3. **Errors and invariants (P2, met).** `EngineError` lives in `src/error.rs`;
   evaluation, retraction, query, branch, and `strata` return it; `join` and
   `overlay` use it; the CLI converts through `From<EngineError> for String`.
   The remaining production `expect`s are ledger invariants, not input paths.
4. **Tiers vs roles (not scheduled).** `Tier` is a useful total-order query
   projection, but roles are not rungs. Keep the support relation primary; add
   a read-only role projection only with a failing query/test.
5. **Scale (P4/P4b, met).** 10k is 47.7–48.1 MB. The 100k memory run is
   477 MB; parse 144.8 ms, closure 960.8 ms, open p95 249 ns, point p95
   426 ns. `pointwise_hash` is now a streaming region digest, not a per-boundary
   full scan. No interning was needed for this budget.
6. **Test/doc duplication (P3, met).** `tests/common/gold.rs` owns the loader,
   schema, scoring, basis, and query checks. The argument and Dzogchen tests use
   it. `tasks.md` is the current-count ledger; `docs/testing.md` links to it.
7. **Translator gate (met).** The ablation gate proves refusal safety; the
   withheld-vocabulary gate proves recovery through a source-attested TSV:
   **5/5** recovered, **4/4** unattested refused, no-gate control **5/5**
   refused. The proposer is a role-prefix normalization, not open-domain
   induction.

## Do not

- No second algebra, GPU path, or retrieval path in the default engine.
- No five-role bilattice without a consumer.
- No speculative retraction overlay.
- No premature string interning before a 100k measurement.

## Next

1. Introduction pages 23–26 and the remaining chapters.
2. Role projection only with a failing query that names the lost role.
