# Tasks — Rheo

> **Fresh list, 2026-12-21.** The previous completed V15 list is archived at
> [`docs/archive/tasks-2026-12-21-v15.md`](./docs/archive/tasks-2026-12-21-v15.md).
> Older archives: [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md),
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
>
> **V15 summary.** V15 landed pre-routing before `write_document()` across
> `rheo-serve` and CLI, surface-parity `"inclinate"` checks (`what does X do`,
> `how does X work`, `what is X`), live MCP `OperatorChain` capture/recall,
> background `promote_bounded` every 16 serve episodes, dropped bare noun
> `"process"` from `MECHANISM_VERBS`, added suspension second-pass retry,
> explicit tacit `assumptions` in `guidance.rs`, real `question` wiring on MCP
> guidance, disposable `lattice-cache.json` (**8.56s → 4.86s** cold verify),
> `project_interference`, and `feedback.md` fixes (`7f7e3d2b`, `d90e78b1`,
> `75e7ffd6`, `1599a2a9`).
>
> **V16 premise — One undivided self-reflective core, 1-shot causal rules, and task execution.**
> Three design commitments:
> - **(A) One undivided core.** All V16 capabilities live inside the single
>   shared core (`rheo-host::holon_router` + `privacy` membrane +
>   `form_model`/`learning-ledger.rheom`), never parallel stores or sync hooks.
>   Every surface (MCP, OpenAI `rheo-serve`, CLI) calls the same functions.
> - **(B) Clear, inviting MCP tool naming.** Expose minimal high-signal tools so
>   LLMs hand off closed-loop work and distillation naturally:
>   - `run_task` (CLI `rheo task`, `rheo-serve` task dispatch): executes one
>     `tasks.md` outline deterministically with proof gates + 1-step CEGIS
>     self-heal + automatic distillation; returns a compact receipt or the exact
>     gap for the LLM.
>   - `distill` (CLI `rheo distill`, `rheo-serve` `/v1/chat/completions` +
>     automatic inside `change`/`run_task`): records a verified fix or
>     reasoning pattern as a 1-shot parametric `CausalRule` (session-scoped
>     immediately; `k ≥ 2` LGG promotion to `Shared`).
> - **(C) LLM writes `tasks.md`, Rheo executes it.** An LLM drafts structured
>   `- [ ] **ID — Title.** <action> Falsifier: <check>` items; Rheo executes
>   deterministic steps, checks falsifiers, updates `[x]` only on green (or
>   `[~]` with exact remaining gap), saving LLM round-trips and token costs.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[x]` **V16.1 — Frozen Turn-1 → Turn-2 benchmark inside `rheo-host`.**
  Add a deterministic, self-contained benchmark module (`benchmark` tests inside
  `crates/rheo-host/src/holon_router.rs` or a focused `cargo test` target) with
  disjoint renamed fixtures covering: (a) code failure→fix 1-shot recall,
  (b) complex multi-source doc Q&A (agreement, contradiction, unanswerable trap),
  and (c) grounded doc generation (0 unspanned claims, 0 code contradictions).
  Falsifier: `cargo test -p rheo-host --lib v16_benchmark` passes in `< 1s` and
  fails if 1-shot recall, contradiction detection, or unspanned-claim refusal
  is disabled.

- `[x]` **V16.2 — Parametric `CausalRule` (replace coarse tool-verb chains).**
  Extend `crates/rheo-host/src/holon_router.rs` with `FailureSignature`,
  `CausalRule` (`precondition`, `action_template`, `postcondition`, typed
  holes), `compile_causal_rule`, and `match_causal_rule`. Generalize disjoint
  renamed failure→fix episodes via slot abstraction so a single verified fix
  fires on turn 2 for a *different* file/symbol/subject within the party's
  session, and promote only the LGG core to `Shared` at `k ≥ 2`.
  Falsifier: learning `E0425` + `overlay(dirty_a.rs)` on repo A matches and
  proposes `overlay(dirty_b.rs)` on renamed repo B in 1 shot; session B does not
  see it before `k = 2`; zero sentinel leakage.

- `[x]` **V16.3 — Wire live `project_interference` + multi-source comparison.**
  Use `holon_router::project_interference` on multi-source doc/code queries in
  `rheo-host` (shared by `rheo-serve`, MCP, and CLI) to emit structured
  `constructive`, `destructive` (two-span contradiction receipt), and
  `left_only`/`right_only` gaps. Falsifier: paired two-source fixture emits exact
  constructive, destructive, and gap rows with source citations on text and JSON.

- `[x]` **V16.4 — 1-step CEGIS self-heal planner in the undivided core.**
  Add `plan_self_heal(failure, recalled_rules) -> Option<SelfHealProposal>` in
  `crates/rheo-host/src/holon_router.rs` handling structured failures
  (`missing_snapshot_files`, `ambiguous_match`, `missing_mechanism`,
  `missing_definition`). Wire into `rheo-cli` (`mcp.rs` / `run_task`) so a
  refusal returns one concrete executable recovery proposal (and records it as
  a `CausalRule` once verified). Falsifier: seeded `missing_snapshot_files` and
  `missing_mechanism` failures each produce the exact executable self-heal step.

- `[x]` **V16.5 — Re-read-gated doc generation (`outline -> ground -> audit -> revise`).**
  Add `generate_grounded_doc(spec, spans)` in
  `crates/rheo-host/src/holon_router.rs` (shared by CLI, MCP, and `rheo-serve`):
  pick a block skeleton (`definition`, `mechanism`, `constraints`, `examples`),
  fill slots strictly from attested spans, audit for unspanned claims and
  contradictions via `project_interference`, drop/mark `Unknown` any unsupported
  slot in one revision pass, and return the cited doc + explicit unfilled slots.
  Falsifier: fixture with one unspanned claim and one code-contradicting claim
  drops/flags both on revision and returns `0` unspanned claims and `0` silent
  contradictions.

- `[x]` **V16.6 — Task-outline executor (`run_task`) + `distill` across MCP, OpenAI service, and CLI.**
  Parse structured `- [ ] **ID — Title.** ... Falsifier: ...` task items from
  `tasks.md` or inline prompt text inside `crates/rheo-host/src/holon_router.rs`.
  Expose:
  - CLI: `rheo task <tasks.md|id> [--root DIR] [--write] [--json]` and `rheo distill ...`
  - MCP: `run_task` (preview by default; `write:true` executes safe steps, runs
    falsifier, updates `[x]` only on green, returns compact receipt or exact gap)
    and `distill` (records a verified 1-shot parametric `CausalRule`)
  - OpenAI service (`rheo-serve`): routes task-outline prompts and `distill`
    requests through the exact same core functions.
  Falsifier: unit + MCP integration tests parse a sample `tasks.md`, execute a
  safe task with a green falsifier, verify `[x]` flips only on pass and stays
  `[ ]`/`[~]` on fail, and verify `distill` + turn-2 recall works across MCP
  and CLI with zero sentinel leakage.

- `[x]` **V16.7 — Natural 1-shot distillation & recall across MCP, `rheo-serve`, and CLI (point B).**
  Capture real recovery hints (`snapshot_files`, `symbol_scope`, `reframe_query`)
  automatically on `refused -> verified` MCP recoveries instead of bare tool
  names; expose `mode:"recall"` (`rheo distill --recall`, `recall rules` on
  `rheo-serve`) and inviting aliases (`remember_fix`, `learn_rule`); parse both
  `distill: k=v` and natural `remember fix: <code> on <target> -> <action>(<arg>)`
  via shared `holon_router::parse_distill_prompt`; attach `self_heal` on
  `rheo-serve` refusals. Falsifier: `v16_benchmark_task_batch_executes_actions_and_stops_with_self_heal`,
  `serve_routes_distill_and_inline_task_preview`, and
  `mcp_run_task_batch_and_distill_recall_with_alias` pass with 0 warnings.

- `[x]` **V16.8 — Deterministic `Action:` execution & fail-fast batch runner for LLM-written `tasks.md` (point C).**
  Add `TaskAction` (`compare`, `check`, `replace`, `distill`),
  `extract_task_action`, and `run_task_batch` in `holon_router.rs` returning a
  compact 1-line-per-task `digest` with `stopped_at` and `self_heal` proposal on
  first failure. Wire `--all`/`--party` on CLI `rheo task`, `all`/`party` on MCP
  `run_task` (aliases `run_tasks`, `execute_tasks`), and multi-task batch preview
  on `rheo-serve`. Falsifier: `v16_benchmark_task_batch_executes_actions_and_stops_with_self_heal`
  executes B1–B3 (`replace`, `compare`, `distill`), stops at ambiguous B4 with
  `self_heal: symbol_scope(dup.txt)`, leaves B5 `[ ]`, and emits a single-line digest.
