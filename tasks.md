# Tasks

The prior ledger is archived at
[`docs/tasks-archive/2026-11-25-tasks.md`](./docs/tasks-archive/2026-11-25-tasks.md).
This file tracks the six review items.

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

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 755 tests / 141
      binaries, 0 failed.
- [x] `cargo clippy -p rheo-riddle -p rheo-cli --all-targets` — clean.
- [x] Results unchanged: dev 30/30, holdout 29/30, paraphrases 30/30
      identical; zero wrong. The single holdout abstention is `open bottle`
      (bottle opener and corkscrew both remove a closure).
