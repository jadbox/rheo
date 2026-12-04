# Oracle-backed repair planner

**Status:** promoted as a fallback in `ask`/`fix`. Single-step repair runs
first; the planner runs only when no single action turns the reproduction
green.

`crates/rheo-repair` composes compiler suggestions.

## Loop

```text
cargo check (must be red)
  -> read compiler suggestions for the current state
  -> apply one
  -> rerun cargo check
  -> green: run the suite oracle
  -> red: keep the edit and recurse within max_depth
  -> dead end: restore, try the next action
```

Every applied action is checked by the shared evidence ledger
(`red_failed` / `repair_step` / `green_passed`). The plan is accepted only when
the suite passes. The caller (`fix`) takes a tree backup before the search, so
undo covers a multi-step plan.

## Baseline

`greedy` tries each suggestion once against the original state. It is the old
single-step behavior.

## Frozen cases

`cases.jsonl` (sha256 `09fca564…`): ten Rust projects with two to five missing
imports and a `cargo test` suite. No single import suggestion is green.

Measured warm, with cargo artifacts present:

```text
greedy   0/10
planner  10/10
steps    2–5
suite    cargo test green on all ten
time     6.4 s for all ten (insertions first)
```

Cold-cache time is higher; the search only runs after single-step repair fails,
so single-step cases pay no planner cost.

## Promotion

- single-step LSP/SARIF/compiler candidates first;
- planner fallback only for Cargo projects with a compiler-shaped failure;
- tree backup before search and `undo` after success;
- a persisted certificate under `.rheo/ledger/<plan>.json`; today it is
  written, not verified (`check-ledger` was removed); the R1
  `rheo receipt --plan ID` is the verifier;
- suite oracle (`cargo test` or the user's repro) before accepting;
- no wrong patch on the frozen set.

## Boundary

- Compiler suggestions and LSP code actions. A Go project with two missing
  imports composes through gopls; that test is about 3.7 s warm.
- SARIF and the attested Go repair are single-step sources; their evidence is
  static, so they are not planner providers yet.
- The planner uses `cargo check` for search and the caller's repro as the suite.
- Ten cases are a measured gate, not broad coverage.
- `predicted_effect` is recorded but never trusted.

## Reproduce

```bash
cargo test -p rheo-repair
rheo ask "fix the failing request"        # the CLI `fix` route (the standalone bin was a duplicate)
```
