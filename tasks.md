# Tasks — Rheo

> **Fresh list, 2026-12-21.** The previous completed V14 list is archived at
> [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md).
> Older archives: [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md),
> [`docs/archive/tasks-2026-12-19-v3.md`](./docs/archive/tasks-2026-12-19-v3.md).
>
> **V14 summary.** V14 split `privacy.rs` into 8 focused submodules (`6eb6d382`),
> added a resident stamp-keyed `CompiledModelSnapshot` cache and ledger
> projection compaction (`learning-ledger.rheom` **30.2 MB → 8.97 MB**), created
> `holon_router.rs` (`NormalizedPrompt`, `select_surface`, `check_mechanism_fit`,
> `OperatorChain`), populated real `active_forms` and structured `demand_sig` on
> MCP/serve episodes, removed boilerplate from `guidance.rs`, and folded live
> `form_utility` decay into `outcome::record_outcome` (`7751a5f3`). Live
> `rheo-serve` on `"What does a kidney do in 3 paragraphs?"` dropped **36.7s →
> 14.1s** and abstained cleanly with `unknown: missing_mechanism`.
>
> **V15 premise — Tight integration, surface parity, and Data-like suspension.**
> Audit of HEAD (`6eb6d382`) found several V14 primitives still only half-wired:
> - `select_surface` runs only on the error branch of `writing_answer`, not before `write_document()`.
> - `check_mechanism_fit` runs only on `rheo-serve` text mode, not JSON mode or CLI `ask`.
> - `OperatorChain` has zero production callers; `promote_bounded` is still manual.
> - `guidance::attach` receives `question: None` on MCP/CLI paths.
> - Cold `rheo model verify` still takes ~8s recomputing `order_lattice()` / `higher_orders`.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Phase 1 — Pre-Routing & Surface-Parity `"inclinate"` Gate

- `[x]` **V15.1 — Pre-route before `write_document()` across `rheo-serve` and CLI.**
  Run `NormalizedPrompt` + `select_surface` *before* entering `writing_answer`
  when a prompt is a trailing-shape question (`What does X do in 3 paragraphs?`)
  with no explicit write cue (`write`/`generate`/`draft`). Only enter
  `write_document()` when `select_surface` picks `Surface::Writing` (explicit
  writing cue, or active domain match in the cheap cached domain lookup).
  Falsifier: unit/integration tests verify `"What does a kidney do in 3 paragraphs?"`
  never enters `write_document()` on `rheo-serve` or CLI when no matching domain
  exists, while `"what is Clifford math in 3 paragraphs"` and explicit
  `"write ..."` requests still route to `Writing`.

- `[x]` **V15.2 — Surface-parity `"inclinate"` gate (text, JSON, and CLI).**
  Run `check_mechanism_fit` inside `rheo-serve` JSON mode as well as text mode,
  and inside the CLI `ask` library answer path (`crates/rheo-cli/src/ask.rs` /
  `json_out.rs`). Extend the gate cleanly to cover `what does X do`,
  `how does X work`, and `what is X` (requiring a definitional/mechanism clause,
  not incidental mentions). Falsifier: CLI text/JSON and `rheo-serve` text/JSON
  all return `unknown: missing_mechanism` on *Dune*/*Sacred Mushroom* kidney
  mentions and pass on a real mechanism/definition clause.

## Phase 2 — Live `OperatorChain` Capture/Recall & Background Promotion

- `[x]` **V15.3 — Wire 1-shot `OperatorChain` capture and recall in MCP.**
  Track the last 2–4 blinded tool acts per MCP session, call
  `record_operator_chain` on every verified recovery (`refused → verified`),
  and consult `recall_session_chains` on repeated refusals to emit the prior
  winning operator sequence as `next:` before generic advice. Falsifier: MCP
  test executes a `refused → verified` pair and confirms the next refusal in
  that session recalls the exact chain while another session does not.

- `[x]` **V15.4 — Opportunistic background `promote_bounded` in `rheo-serve`.**
  Run `privacy::promote_bounded(model_dir, 100)` off the request path when new
  episodes accumulate (bounded, idempotent, never blocks responses). Falsifier:
  integration test appends `k ≥ 2` corroborated blinded episodes and verifies
  promotion runs without blocking chat latency.

## Phase 3 — Suspension Train-of-Thought & Tacit Assumptions

- `[ ]` **V15.5 — Suspension → bounded second-pass search (§15.12).**
  When `check_mechanism_fit` suspends an initial retrieval, run one bounded
  second pass (e.g., definition/function query against the next candidate
  source or session `OperatorChain` recall) within a strict ms budget before
  emitting `Unknown`. Falsifier: two-book fixture where book 1 only mentions
  `X` incidentally and book 2 explains what `X` does resolves to book 2;
  neither explaining emits `Unknown`.

- `[ ]` **V15.6 — Explicit tacit assumptions + pass `question` to MCP/CLI `guidance::attach`.**
  Surface `assumptions` / `constraints` strictly from `FormScope`, `obligations`,
  `falsifiers`, and missing predicates, and pass the real canonical question
  into `guidance::attach` on MCP and CLI paths. Falsifier: MCP `ask` and CLI
  `ask --json` emit question-anchored follow-ups with zero boilerplate or
  trailing-shape leakage.

## Phase 4 — Fast Cold Verify & Two-Slit Interference

- `[ ]` **V15.7 — Disposable `lattice-cache.json` sidecar.**
  Cache derived `order_lattice()` / `higher_orders` digests keyed by
  `catalog_digest` (registered as a disposable derived cache in
  `docs/architecture-stores.md`) so cold `load_snapshot` skips recomputing the
  lattice when unchanged. Falsifier: cold `rheo model verify --model-dir models`
  drops significantly while invalidating immediately when `catalog_digest`
  changes.

- `[ ]` **V15.8 — Two-slit cross-source interference projection.**
  For multi-source queries (prose + code, or 2+ books), emit constructive
  agreements, destructive two-span contradictions, and one-sided gaps.
  Falsifier: paired fixture proves agreed claims, contradicting spans, and
  one-sided gaps project with exact source citations.
