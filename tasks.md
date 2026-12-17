# Tasks — Rheo

> **Fresh list, 2026-12-17.** The completed architectural elegance checklist
> (`E1`–`E7`) and its measurements are archived at
> [`docs/archive/tasks-2026-12-17-architecture.md`](./docs/archive/tasks-2026-12-17-architecture.md).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[~]` **C2 — Split collect-only surface from role support.** A collectible-only
  surface assembles its own state, pickup, goal, render, loop and contract
  tests without adversary, schedule, window or sparse templates.
  - Falsifier: `a_collectible_grid_is_assembled_without_role_support` refuses
    any leaked `advance_adversaries`, `release_adversaries`, `mode_window`,
    `lives` or `collect_special`.
  - Measured: coins prose emits `1 derived, 9 templated`, 4 tests pass, 1
    acceptance case matches; monster prose retains the 26-template maze
    surface; form tests 8 pass; CLI build tests 10 pass (1 ignored).
