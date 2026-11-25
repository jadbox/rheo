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

A ledger is **not** tagged `Riddle | Repair`. It is a claim, a topological
proof, and the observations the proof cites. There is no `Warrant` type either:
an observation is the open source descriptor. Rule names are data; unknown
rules fail closed.

- [x] Core `evidence` module: `Observation` (open scheme, subject, span,
      digest, tier, payload), `Step`, `Ledger`, `RuleVerifier`, `RulePack`.
- [x] One checker: `RulePack::verify` validates the root claim, topological
      premises, observation references, rule dispatch, and unknown rules.
- [x] Riddle emits a ledger: `plan_step`/`plan_complete`, with OEWN/VerbNet
      observations; `rheo-riddle::ledger::check` uses the core checker.
- [x] Repair emits a ledger: `red_failed`/`candidate_offered`/`edit_applied`/
      `green_passed`/`undo_ready`, with process/edit/undo observations; `fix`
      checks it before reporting success.
- [x] Tests: valid ledger passes; tampered claim, unknown rule, and missing
      observation fail. Existing riddle and fix gates exercise both packs.
- [x] No application kind, no closed warrant enum, no duplicate certificate
      type.

## 8. Oracle-backed repair planner — next slice

Static catalog planning is exact; code repair is observed. Keep
`Catalog::plan` pure and prototype a stateful repair search separately.

- [x] `RepairAction`: observed diagnostic, edits, optional predicted effect,
      source, span. Predicted effects are never trusted.
- [x] Stateful search: observe -> apply -> re-observe; recurse while red;
      restore on dead end; require the same reproduction green.
- [x] Reuse the shared ledger (`red_failed` / `repair_step` / `green_passed`),
      not `Catalog::plan`.
- [x] Initial two-case set (`experiments/repair/cases.jsonl`) with a greedy
      baseline: greedy 0/2, planner 2/2, steps 2 and 3; final `cargo check`
      green on both. Superseded by the ten-case suite-backed set below.
- [x] Promote as a fallback: single-step LSP/SARIF/compiler candidates run
      first; the planner runs only when they fail. A tree backup covers undo.
- [x] Ten suite-backed cases (two to five imports), sha256 `09fca564…`:
      greedy 0/10, planner 10/10, suite green, zero wrong, 8.5 s warm for all
      ten. Single-step cases pay no planner cost.
- [x] `ask --root DIR "Fix the failing request"` routes repair intent; the
      top-level `fix` command is gone.

## 9. Repair-session invariants — next slice

- [x] Planner restore is total: restore is fallible; every apply/run/restore
      failure restores the original tree; failed search leaves byte-identical
      files. Tests for failed search and suite-red restore.
- [x] `ask` intent distinguishes imperative repair from a question:
      `Fix ...` vs `How do I fix ...?`; tests; refuse ambiguity.
- [x] Ledger identity and persistence: `Ledger` carries a rule-pack semantics
      id/version; `RulePack` verifies it; repair/multi-step ledgers are written
      under `.rheo/ledger/<plan>.json`; `check-ledger` verifies a persisted
      ledger without rerunning.
- [x] One intent parser: `ask` only classifies; `fix` owns repair flags,
      root/prompt extraction, and reproduction discovery. The duplicate flag
      parser in `maybe_fix` is gone.
- [x] Provider interface; the planner consumes `Provider`, not `cargo`
      directly.
- [x] Compiler and LSP adapters. A Go project with two missing imports is
      composed through gopls; suite/repro green, undo restores.
- [x] SARIF/attested remain single-step by design. Their evidence is a
      snapshot; replaying stale ranges in a stateful search would be unsound.
      They already share the candidate, backup, red/green, and certificate
      path. No planner adapter is added.
- [x] Python LSP profile (`pyright-langserver`) and Python project discovery
      (`pyproject.toml` -> `pytest`). Live tests skip when the server is
      absent, matching Rust/Go/TypeScript.
- [x] Project profiles: one Cargo/Go/Python/Node/Make table supplies repro, check,
      and diagnostics; `ask` and the planner fallback use it.
- [x] Tests: question vs imperative, undo after a multi-step plan, tampered
      claim, unknown rule/scheme, and semantics-version mismatch.
- [x] Tests: no-root refusal and Cargo repro discovery through `ask`.
- [x] Planner ordering: insertion actions before replacements; ten-case warm
      runtime 8.5 s -> 6.4 s. Tests unchanged.
- [x] Single-step ledger certificate also checked by `check-ledger`.
- [x] Tests: Cargo/Go/Node/Make profile selection, including the Node test
      script requirement.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 773 tests / 145
      binaries, 0 failed.
- [x] `cargo clippy -p rheo-riddle -p rheo-cli --all-targets` — clean.
- [x] Results unchanged: dev 30/30, holdout 29/30, paraphrases 30/30
      identical; zero wrong. The single holdout abstention is `open bottle`
      (bottle opener and corkscrew both remove a closure).
