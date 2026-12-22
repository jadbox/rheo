# Tasks — Rheo

> **Fresh list, 2026-12-21.** The previous completed V16 list is archived at
> [`docs/archive/tasks-2026-12-21-v16.md`](./docs/archive/tasks-2026-12-21-v16.md).
> Older archives: [`docs/archive/tasks-2026-12-21-v15.md`](./docs/archive/tasks-2026-12-21-v15.md),
> [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md),
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
>
> **V17 premise — One solver (`ask`), zero extra tools, zero dead aliases.**
> Fold V16's three standalone tools (`run_task`, `distill`, `compare`) back into
> Rheo's real verbs so callers learn nothing extra:
> - `ask` solves single task-item requests (using `change`, `compare_sources`,
>   `recall_causal_rules`, and file checks — never a weaker sidecar editor).
> - Pointing `ask` at `tasks.md` (`solve next open task` / `solve all open
>   tasks`) feeds open items through that same single-task solver, verifies
>   `Falsifier:`, and updates `[x]`/`[~]` with a compact digest.
> - Distillation & `self_heal` run **automatically** on `refused -> verified`
>   recoveries; inspect rules with `ask "what rules have you learned?"` or
>   `rheo session rules`, erase with `rheo session forget <party>`.
> - Remove `run_task`, `distill`, `compare`, and `holon_cmd.rs` completely (no
>   unused compatibility aliases).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[x]` **V17.1 — Shared `TaskIntent` classifier & frozen single-task benchmark in `holon_router.rs`.**
  Add `TaskIntent` (`Replace`, `Compare`, `Check`, `RecallRules`, `SolveQueue`,
  `Unknown`) and `classify_task_intent(text, source_path)` in
  `crates/rheo-host/src/holon_router.rs`, plus `render_causal_rules`. Falsifier:
  `cargo test -p rheo-host --lib v17_benchmark_ask_task_intent` passes and
  classifies replace/compare/check/recall/queue/unknown accurately.

- `[x]` **V17.2 — Route single-task & `tasks.md` queue solving through `ask` (and `rheo-serve`).**
  Add `maybe_holon_ask` in `crates/rheo-cli/src/ask.rs` routing `Replace`
  through `Operation::Edit` (`change`, with undo/hashes/snapshots — preview by
  default, `--write` applies), `Compare` through `compare_sources`,
  `RecallRules` through `recall_causal_rules`, and `SolveQueue` over `tasks.md`
  (solving next/all open items, verifying `Falsifier:`, flipping `[x]`/`[~]`,
  returning compact digest + `self_heal` on failure). Reuse
  `classify_task_intent` in `crates/rheo-serve/src/lib.rs` (preview-only over
  HTTP). Falsifier: `cargo test -p rheo-cli --test mcp mcp_ask_solves_tasks_and_recalls_rules`
  and `cargo test -p rheo-serve --lib serve_routes_distill_and_inline_task_preview` pass.

- `[x]` **V17.3 — Add `rheo session rules [--party P] [--json]` next to `rheo session forget`.**
  Expose read-only rule inspection on `session_command` in
  `crates/rheo-cli/src/main.rs`. Falsifier: `rheo session rules --json` exits 0
  and returns `{count, party, rules}`.

- `[x]` **V17.4 — Remove `run_task`, `distill`, `compare` tools & `holon_cmd.rs` + document workflow.**
  Delete `crates/rheo-cli/src/holon_cmd.rs` and remove `RunTask`/`Distill`/`Compare`
  variants, CLI arms, and MCP tool specs (no unused compatibility aliases).
  Document automatic distillation, rule inspection, two-source compare, and
  `tasks.md` solving concisely in `README.md` and `crates/rheo-host/src/help.rs`
  (`mcp_guide()`). Falsifier: `tools/list` in MCP test has 11 tools (no
  `run_task`/`distill`/`compare`), `cargo clippy -p rheo-host -p rheo-cli -p rheo-serve --all-targets`
  is clean with 0 warnings.
