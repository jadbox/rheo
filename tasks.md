# Tasks — Rheo

> **Fresh list, 2026-12-17.** The completed architectural elegance checklist
> (`E1`–`E7`) and its measurements are archived at
> [`docs/archive/tasks-2026-12-17-architecture.md`](./docs/archive/tasks-2026-12-17-architecture.md).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[x]` **C2 — Split collect-only surface from role support.** A collectible-only
  surface assembles its own state, pickup, goal, render, loop, fixture and
  contract tests without adversary, schedule, window or sparse templates.
  - Falsifier: `a_collectible_grid_is_assembled_without_role_support` refuses
    any leaked `advance_adversaries`, `release_adversaries`, `mode_window`,
    `lives`, `collect_special`, or unused spatial constants.
- `[~]` **C3 — Demand-driven chase surface and minimal spatial exports.** The
  `chase_surface` composes walled motion, collect/pickup/goal, pursuit,
  placement, contact, render, loop, fixture and contract tests without
  unrequested lives, schedules, modes or window. Advanced role forms are
  selected only by their cues/config; the `collect` core form plans
  collect-only tests; spatial exports only constants emitted code names.
  - Falsifier: default Pac-Man emits 14 templated with no `START_LIVES`,
    `RELEASE_INTERVAL`, `WAVE_INTERVAL`, `WINDOW_TICKS` or `MODE_TRANSITIONS`;
    `a_collectible_grid_is_assembled_without_role_support` and
    `a_collect_only_plan_uses_the_collect_form_without_adversary_cases` refuse
    leaked role templates/cases; `layout_source_used_exports_only_named_constants`
    refuses unused geometry.
  - Measured: fresh Pac-Man `1 derived, 14 templated`, 6 tests, 5/5 cases;
    dungeon two ghosts `adversaries:2`, 7 tests, 6/6 cases; gems 7 tests, 5/5
    cases; coins 10 templated, 4 tests, 3/3 or 4/4 cases; advanced role prose
    retains 26 templated, 12 tests, 9/9 cases. `rheo-reason` lib 830,
    `rheo-code` lib 131, CLI build 10 pass (1 ignored); clippy clean.
