# Tasks

The prior ledger is archived at
[`docs/tasks-archive/2026-11-25-tasks.md`](./docs/tasks-archive/2026-11-25-tasks.md).
This file tracks the completed review items and the next design slices.

## 1. Contextual sense selection

- [x] Use the riddle's object/place to choose among artifact senses at the same
      verb distance; sense-id tie-break only after context.
- [x] Carry context tokens from the binder into the capability layer.
- [x] Test with a lemma that has several artifact senses with the same purpose
      (`brush` + `clean` → bottlebrush/clothesbrush/toothbrush).
- [x] No regression on dev, holdout, or paraphrases.

## 2. Effect axioms from frames

- [x] Check whether VerbNet/FrameNet states result predicates for
      `cool`/`warm`/`see`/`open`. VerbNet `other_cos-45.4` states a caused
      state change (Agent → Patient → Result); `see`/light has no such frame.
- [x] Use `other_cos-45.4` as the frame warrant for `cool`/`warm`/`open`; keep
      the gloss + causal axiom for `see`.
- [x] Tests for the caused-state frame and for the unframed light path. The
      proof prints `frame=verbnet:other_cos-45.4#NP V NP.patient`.

## 3. Go fallback duplication

- [x] Replace the direct write/restore in the `ParseForm` fallback with the
      shared candidate + backup + rerun path.
- [x] Keep the file/line output and the red/green gate.
- [x] Existing Go fix test stays green.

## 4. Binder breadth

- [x] Add `for <verb>ing` goal binding (`... for cutting bread?`).
- [x] Add `Which should I use to/for <verb> ..., A or B?` forms.
- [x] Unit tests for the new forms and for refusal.

## 5. OEWN sharing

- [x] Replace `RefCell` caches with `Mutex` caches.
- [x] Assert `Oewn: Send + Sync`.
- [x] No behavior or metric change.

## 6. SARIF multiple `"runs"`

- [x] Search every `"runs"` occurrence, not only the first.
- [x] Add a test with an earlier decoy `"runs"` string.
- [x] No change to the CLI fix tests.

## 7. Shared evidence ledger — first slice

A certificate is **not** tagged `Riddle | Repair`. The core must not learn
application names. A certificate is a claim plus a proof graph plus external
observations; rule names are data and unknown rules fail closed.

- [ ] Define `Warrant` as an **open** source descriptor:
      `scheme` (URI/string), `subject`, `span`, optional `digest`, optional
      payload. No closed enum and no application names in the core; known
      schemes have a registered resolver, unknown scheme = error.
- [ ] Define `Certificate` as:
      `claim` (root predicate), `initial`/`final` digests, `steps` (reuse
      `rheo-reason::proof` nodes where possible), `observations`, `warrants`,
      `checks`. Example claims: `reaches(goal, state)`,
      `green(repro, patch, suite)`. No top-level application kind.
- [ ] Add a rule registry: `plan_step`, `apply_edit`, `observe`, `hash`,
      `suite`. Unknown rule = error, never trust.
- [ ] `fix` emits a certificate: red digest, candidate warrant, edit spans,
      green digest, suite result, undo digest.
- [ ] The riddle plan emits the same schema with OEWN/VerbNet warrants and a
      `reaches` claim.
- [ ] One `check` verifies either certificate from the graph/observations
      without rerunning.
- [ ] Tests: a riddle plan and a repair certificate share the schema; a
      tampered step, warrant, or digest fails; an unknown rule fails.

## 8. Oracle-backed repair planner — next slice

Static catalog planning is exact; code repair is observed. Keep
`Catalog::plan` pure and prototype a stateful repair search separately.

- [ ] Define `RepairAction`: observed precondition (diagnostic/condition),
      edits, predicted effect (optional), warrants, span.
- [ ] Search: observe -> action whose observed precondition matches -> apply ->
      re-observe -> continue while the reproduction is red. Verify the final
      red/green and suite.
- [ ] Reuse the certificate/proof shape from §7, not `Catalog::plan`.
- [ ] Freeze a bug set with multi-step cases (import + qualify, rename + call
      sites) and a greedy first-green baseline.
- [ ] Promote only with a measured multi-step win, zero wrong patches, and no
      material runtime regression. Equal to greedy = delete it.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 755 tests / 141
      binaries, 0 failed.
- [x] `cargo clippy -p rheo-riddle -p rheo-cli --all-targets` — clean.
- [x] Results unchanged: dev 30/30, holdout 29/30, paraphrases 30/30
      identical; zero wrong. The single holdout abstention is `open bottle`
      (bottle opener and corkscrew both remove a closure).
