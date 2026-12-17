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
- `[x]` **C3 — Demand-driven chase surface and minimal spatial exports.** The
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

- `[x]` **C4 — Fix residual project-scan and changelog issues.** Session snapshot
  scanning now uses the shared skipped-directory policy (including `tests` and
  `tmpagent`); duplicate helpers were collapsed; cross-crate duplicate hoists
  are named refusals, not executable Update rows.
  - Falsifier: `proposal::tests::the_real_changelog_is_zero_delete_update_with_named_refusals`
    and `cargo test -p rheo-cli --bin rheo` pass (178 tests).
- `[x]` **C5 — Rust game user-test battery and generality assessment.** See
  [`docs/experiments/2026-12-17-rust-game-user-testing.md`](./docs/experiments/2026-12-17-rust-game-user-testing.md).
  Also fixed spatial lattice off-by-one, collectible-noun pickup selection and
  surface `fixed_score` dependencies found during testing.
  - Falsifier: the battery's accepted prompts build and pass their plans;
    plain-wall refusal and zero-learned non-Plan backends are recorded gaps.
- `[ ]` **G1 — Unified application plan IR.** Route board/CLI/HTTP/storage
  backends through `ProgramPlan` so learned forms contribute to every app kind.
  - Falsifier: removing the learned model changes a measured non-game
    application plan or template, not only comments/citations.
- `[ ]` **G2 — Generic stage/capability demand.** Replace fixed
  `input/logic/render` phases with capability partial orders shared by CLI,
  HTTP, game and workflow forms; test with construction forms from non-game
  books.
- `[ ]` **G3 — Causal learned-form receipts.** Report which learned
  contributions changed plan/template/layout/code/test digests versus
  commentary; require a causal witness for claimed gains.
- `[ ]` **G4 — Obligation-driven concept selection.** Add typed requirement
  extraction and missing concepts (walled movement without pickups/adversaries,
  path-following agents, projectiles, resource placement) with named refusals
  for unsupported domain nouns.
