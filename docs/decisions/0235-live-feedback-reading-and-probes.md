# 0235 — Live feedback, whole-context readers, and abductive probes

**Status:** Accepted (2026-12-20).

## Source

V10.10 made realizations and plans field-native but left three gaps before the
movement was live end to end: fix/repair and real compiler/test outcomes did
not feed the same loop, the live readers still carried private candidate
scoring, and `Unknown` gaps were reported without a typed probe in the field.
Following *The Undivided Universe*: a failure is an event in the one movement,
a reading is chosen by the whole context, and a probe is a hypothetical
distinction at the boundary—never an admitted fact.

## Laws

1. **Every fix/repair attempt is an outcome.** `fix` records one candidate-level
   outcome per attempt: failed candidates are `restored` with source/action
   steps and red digest, planner search returns every real compiler/test
   `Attempt`, success is `verified` with the repair ledger and plan digest, and
   no attested repair is `unknown`. `ChangePlan` suppresses duplicate fix
   outcomes. `agent::verify_and_repair` records its compiler-fix rounds.
   `build_into` records a real `cargo test`/node/demo failure as `restored`
   with causal targets, then retries within the bounded cap only when
   re-enfoldment changes emitted files.
2. **One reading resolver in the live readers.**
   `reading::resolve_candidates_with_lexicon` is the shared resolver for propositional
   disjunction boundaries and first-order top-level `either` boundaries.
   Candidate order is normalized; unique attested coverage wins; ties and
   unattested candidates stay a named frontier.
3. **Unknown gap → hypothetical field probe.** `AbductiveProbe` carries query,
   gap, `lookup`/`probe`/`question` kind, missing keys/property, and witness.
   `AbductiveProbes` projects them as non-contact `Hypothetical` cells under
   `abduction/` and round-trips through `FieldProjection`; retracting or
   tampering a cell refuses, and a probe can never upgrade above
   `Hypothetical`. Datalog `Knowledge::abduce_probe_into_field`, first-order
   `MissingLink`s, and propositional `Uncertain` all yield probes; `rheo ask`
   emits them in JSON and text without admitting them into the proof.

## Evidence

- `rheo_repair::planner::tests::search_returns_each_real_candidate_outcome_in_order`
- `rheo-cli --test outcome_loop` (4 passed: build test failure, fix outcomes,
  code edit, answer/document/generate)
- `rheo-cli --test ask` (54 passed, including `truth_query_unknown_gaps_expose_hypothetical_abductive_probes`)
- `rheo_reason::abduce_unknown` (7 passed: typed probes, field round-trip,
  retraction refusal, first-order/propositional probes)
- `rheo-reason --lib` 987, `rheo-repair --lib` 6, `rheo-host --lib` 318,
  `rheo-code --lib` 151; `build` 13 passed (1 ignored), `generate` 9,
  `movement` 6, `v9_field`/`v10_learning`/`v1010_realization` 1/1/2.
- JustLogic **1040/1050** (4 same generator wrong-definite, 1 wrong-uncertain,
  5 refused), ProofWriter dev **181/199 open (18 NAF), 199/199 closed, 199
  replayed**; clippy `-D warnings` clean for `rheo-reason`, `rheo-repair`,
  `rheo-cli`.

## Falsifiers

- A fix/repair or build test failure leaves no outcome, duplicates a fix
  outcome, retries an unchanged program, or names retraction without a changed
  re-enfoldment.
- A live reader commits an ambiguous boundary outside the shared resolver, or
  candidate order changes the reading.
- A probe is admitted as an asserted/observed fact, survives retraction or
  cell tampering, or is omitted from an `Unknown` answer.
