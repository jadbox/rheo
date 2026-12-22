# Tasks — Rheo

> **Fresh list, 2026-12-22.** The previous completed V20 list is archived at
> [`docs/archive/tasks-2026-12-22-v20.md`](./docs/archive/tasks-2026-12-22-v20.md).
> Older archives: [`docs/archive/tasks-2026-12-22-v17.md`](./docs/archive/tasks-2026-12-22-v17.md),
> [`docs/archive/tasks-2026-12-21-v16.md`](./docs/archive/tasks-2026-12-21-v16.md),
> [`docs/archive/tasks-2026-12-21-v15.md`](./docs/archive/tasks-2026-12-21-v15.md),
> [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md),
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
>
> **V21 premise — One field, every tool, verified feedback only.**
> V20 built the folding/unfolding core (`Fold`, `UnfoldPlan`, `ObservedSignature`,
> `holon_kernel`, `holon_induction`, `holon_ledger`), but `read`, `grep`,
> `change`, `generate_code`, and `review` still mostly sit outside it, and a
> few soundness/parity gaps remain:
> - Never grant `OracleGreen` from a read-only preview; earn it only from a
>   real verified `change` write.
> - Never let `read` fold its own insight footer back into the field.
> - Make CLI, MCP, and `rheo-serve` render the same `Guidance`, `ObservedSignature`,
>   and `UnfoldPlan` facts from `rheo-host`.
> - Keep the advertised MCP tool list tight; no redundant schemas.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[x]` **V21.1 — Soundness fixes: preview `OracleGreen`, self-echo folding, cache key formatting.**
  - Removed `OracleGreen` + no-op `Fold::Source` from the read-only preview branch
    in `crates/rheo-host/src/holon_kernel.rs`.
  - Replaced blind `{name}.to_string()` key formatting with `{:?}` Debug
    formatting plus a key note; preview test asserts no `.to_string()` on slice params.
  - `crates/rheo-cli/src/mcp.rs` now folds raw file bytes on `read` (never
    appended insight/uniform-report text) with a per-session content-digest memo.

- `[x]` **V21.2 — Unified `guidance.rs` + verified `OracleGreen` on real green `change`.**
  - `crates/rheo-host/src/guidance.rs` consumes singular `abductive_probe` and
    surfaces its `probe_question` as a follow-up.
  - `record_mcp_chain` / `apply_verified_edit_feedback` folds raw touched `.rs`
    bytes and grants `OracleGreen` to matching active `code_form`s only after a
    real verified `change` (`write: true`, non-error), then syncs the ledger.

- `[x]` **V21.3 — Quiet `read` / `grep` semantic annotations shared across CLI, MCP, and serve.**
  - `crates/rheo-host/src/insight.rs` adds `rust_semantic_line` (receiver access,
    `ReturnEffect`, up to 2 active matched `code_form`s) as a `semantic` insight
    only on focused `function` or ranged `.rs` reads.
  - `grep` attaches at most 2 active `forms` per `.rs` file; `render_grep`
    prints `forms: ...` header. Covered by `v21_3_read_emits_semantic_line_and_grep_attaches_active_form`.

- `[x]` **V21.4 — Wire `generate_code` to observed signatures & learned `CODE_FORMS`.**
  - `crates/rheo-cli/src/generate.rs` consults `holon_kernel::evaluate` on prose
    prompts before generic generation: returns synthesized preview for observed
    signature + active `code_form`, or injects grounded `Feature:` spec.
  - Covered by `v21_4_generate_grounds_observed_signature_and_synthesizes_preview`.

- `[x]` **V21.5 — Token-tight advisory `review` law checks + 3-surface parity test.**
  - `crates/rheo-cli/src/code_prompts.rs` `audit_file` appends at most 2 advisory
    lines per function for fallible-without-error-context, direct write without
    temp+rename, and unbounded loop without break (never alters audit exit status).
  - `crates/rheo-serve/src/lib.rs` `v21_5_serve_and_kernel_parity_with_abductive_probe`
    proves serve/kernel parity on compare + uninterpretable refusal carrying
    `abductive_probe`. Also `v21_5_law_advisories_flag_fallible_and_unbounded_forms`
    in CLI tests.

## V22 — Grep polish & unification checklist

- `[x]` **V22.1 — Per-symbol `purpose:` in grep results.**
  Add a short deterministic purpose line (leading doc comment first sentence → plain control-step phrase → contract summary) to each enclosing code symbol and doc section in both JSON and text output (≤80 chars, no model needed).
  Falsifier: `grep` on a documented fixture emits `purpose: <doc sentence>`; on an undocumented fixture emits a control-step or contract fallback; no `models/` required.

- `[x]` **V22.2 — Drop `forms:`/`form:` tags and model lookups from grep.**
  Remove the V21.3 per-file `forms` field, `forms:` text header, and `match_code_forms`/`shape-staging.rheom` lookup from `grep_report_with_cache` and `render_grep` (form guidance stays in `read`/`review`/`generate_code`).
  Falsifier: grep JSON has no `forms` key, text has no `forms:` line, and `grep` does no model-dir IO.

- `[x]` **V22.3 — Trim grep footer to decision-changing signals.**
  Remove the `--- rheo grep insight ---` banner and boilerplate `N match(es) in M file(s) (direct)` summary for normal non-truncated results; keep 0-match/capped/truncated hints; omit duplicate `[symbol]`/`[impact]` insight lines; compress too-common impact to `file-local only`.
  Falsifier: normal 1-match text has no banner and no summary footer; capped/0-match still emit their hints; specific-symbol impact line remains.

- `[x]` **V22.4 — Unify `rheo grep` with `rheo ask "grep/search/find ..."` across surfaces.**
  Add `insight::parse_grep_prompt` and route it through `holon_kernel::evaluate` → `grep_report` + `render_grep` (identical to `rheo grep`), so CLI `ask`, MCP `ask`, and `rheo-serve` share one path. Natural-language prompts (`find an API to write a file`) must fall through unchanged.
  Falsifier: `rheo ask "search query"`, `"grep query"`, `"find query"`, `"grep query SQL.rs"` produce the same report/rendering as `rheo grep`; `find an API to write a file` still routes to existing code-focus behavior.

- `[x]` **V22.5 — Unified doc grep for markdown/txt/json/html.**
  Extend grep sections/purpose/grouping to markdown headings (existing), plain-text paragraphs, HTML `<h1..h6>` headings, and JSON top-level keys (with value preview), reusing the same `section` JSON shape, grouped headers, purpose lines, and next-read hints as code grep.
  Falsifier: grep on `.md`, `.txt`, `.json`, `.html` fixtures emits grouped section headers with `purpose:` and next reads; markdown behavior stays backward compatible.

## V23 — MCP & OpenAI-service user testing

- `[x]` **V23.1 — MCP `optimize` and `check <file>` routes restored.**
  Removed `optimize ` from `looks_like_coding_task` so `optimize` reaches the
  code rewrite path instead of codegen refusal; `TaskIntent::Check` now requires
  an `exists`/`present` cue, so bare `check <file>` and `review mode=check`
  return the check report. Covered by `v23_mcp_fixes_escape_preview_and_structured_root`,
  `v23_service_chat_reads_grep_and_optimize_share_core`, existing audit tests.

- `[x]` **V23.2 — Write path containment and shell/structured previews.**
  `change` now rejects single-edit, create, and multi-edit targets (including
  symlinks) escaping the workspace root. Shell previews include the unified
  diff; structured JSON/YAML writes anchor `.rheo` backups/receipts at the
  workspace git root, not the file's subdirectory.

- `[x]` **V23.3 — Service chat shares read/grep/optimize core.**
  `read src/lib.rs` (plain or JSON) returns the shared read report instead of
  HTTP 400; `grep cache docs`, `search cache docs`, `search for cache`, and
  `find cache in docs/guide.md` parse while natural prompts still fall through.
  Grep text now renders `context_lines`; `read .` skips build/VCS noise; focused
  reads omit no-op contract refusals and test-function coverage hints.

- `[x]` **V23.4 — Grep purpose reuses explain/summarize intent.**
  `symbol_purpose` consumes `code_reader::explain` (the same body sentence the
  summarize path projects): natural prose returns are kept, simple call-only
  returns become intent phrases from name + body (e.g. `outdoor_sky` →
  `produces outdoor sky`), and long/complex bodies fall back to name/effect
  purpose instead of echoing the signature summary. Covered by
  `v23_purpose_reuses_explain_intent_not_signature_echo`.

## V24 — Foundation polish after V23

- `[x]` **V24.1 — One shared `read/show/cat` prompt route.**
  Added `insight::parse_read_prompt` + `looks_like_read_target`; routed CLI
  `ask`, MCP `ask`, `agent_task`, and service chat through
  `holon_kernel::evaluate`; deleted the service-only read branch and duplicate
  helper. Natural prompts (`read the docs`) still abstain/fall through.
  Covered by `v23_mcp_fixes_escape_preview_and_structured_root` and
  `v23_service_chat_reads_grep_and_optimize_share_core`.

- `[x]` **V24.2 — Prose `review explain/describe` no longer leaks reader refusal.**
  `code_prompts::maybe_file_prompt` routes prose `explain`/`describe` to
  `prose_report`; MCP regression covers it in `v23_user_testing`.

- `[x]` **V24.3 — Stale plan-fixture expectation refreshed.**
  `plan_selects_components_by_effect_signature` now expects `5 derived, 4 template`,
  matching `inquiry.rs` and the `tick_loop` template already in the plan.

- `[x]` **V24.4 — Service `/mcp` unified onto the shared typed operation kernel.**
  Added `rheo-ops` (`crates/rheo-cli/src/lib.rs`, `kernel.rs`, `common.rs`)
  so `rheo-cli`, stdio MCP, and `rheo-serve` share one typed `Operation`
  registry and in-process executor. `/mcp` projects it onto service names
  (`rheo_read`, `rheo_grep`, `rheo_ask`, `rheo_review`, `rheo_change`,
  `rheo_optimize`, `rheo_gate`, `rheo_undo`, `rheo-help`, ...), injects `root`,
  and deletes the duplicate service handlers and definitions. Evidence:
  `mcp_catalog_projects_shared_registry` (serve)
  and `v24_service_mcp_executes_shared_operations_in_process` (cli).
  Falsifier: a shared call returns a different payload shape through stdio
  MCP and `/mcp`, or `/mcp` advertises a duplicate shared tool name.

- `[x]` **V24.5 — Stale `tool_command` error-stream assertion refreshed.**
  `read_and_grep_return_content_with_structural_insight` checks stdout+stderr;
  the `ask check` error is printed to stderr by the CLI top-level.

- `[x]` **V24.6 — Shared kernel review hardening.**
  Service `/mcp` forces `root` to the configured workspace (ignoring client
  overrides) and strips `root` from projected schemas; in-process operations
  serialize on a process lock around global cwd/fd capture; kernel facade
  tests run as `rheo-ops` integration tests; capture temp files clean up on
  setup failure; the stale cwd-dependent directory-token test now passes from
  any package cwd. Evidence: `v24_service_mcp_executes_shared_operations_in_process`,
  `rheo-ops --test kernel`, `rheo-ops --lib`, and
  `mcp_catalog_projects_shared_registry`.

- `[x]` **V24.7 — README and document edit performance.**
  Trace logs showed ~14s per README edit; `suggest` was ~0.3s (kept default
  `true`). Hot spots were model-feedback ledger sync and outcome ledger
  re-verification of the 15 MB `learning-ledger.rheom`. Verified edit feedback
  now folds only `.rs` (doc prose is folded on read); unchanged staging skips
  ledger sync; verified appends save without re-hashing the full chain; simple
  outcomes skip snapshot compilation; `canonical_json` streams into one buffer.
  Copied-model benchmark: README edit 13.5–16s -> 1.9–4.0s; `notes.txt` plan
  write 7.8s -> 1.9s. Evidence:
  `mcp::tests::unchanged_staging_skips_ledger_sync`,
  `mcp::tests::doc_edit_feedback_skips_model_folding`.

Brainstorm record: [`docs/brainstorming/2026-12-22-foundation-polish.md`](docs/brainstorming/2026-12-22-foundation-polish.md).

## polish2

Critical remaining debt:

- `[x]` **1. Native typed execution, not CLI emulation.** Every `Operation`
  variant dispatches directly through `execute_native` (typed entrypoints in
  `ask`, `optimize`, `summary`, `content_gate`, `receipt`, `gate`, `image`,
  `movement`, `demo`, `generate`, `insight`, `undo`). Removed the centralized
  `prepare_in_process` CLI-argument fallback,
  `OPERATION_LOCK`, `CurrentDirGuard`, `capture_io`, and process-global
  `set_current_dir`/fd redirection. In-process output uses the thread-local
  `out::capture` seam; paths resolve against explicit roots (including the
  thread-local edit root) so concurrent roots do not race. `prepare_cli` and
  `cli_args` remain only for the explicit `RHEO_BIN` child transport and
  parity/unit tests. Evidence: `native_read_and_grep_run_without_cross_root_cwd_races`,
  `fallback_ask_captures_output_per_root_without_cwd_races`, `rheo-ops --lib`
  (255), `--test kernel` (6), `rheo-cli --test mcp` (51), and
  `v23_service_mcp_executes_shared_operations_in_process`.
- `[x]` **2. `rheo-ops` owns the shared modules.** Moved all 60 shared modules
  from `crates/rheo-cli/src/` into `crates/rheo-ops/src/`. Removed the
  `[lib] path = ...` shim, `test = false`, `#![allow(dead_code)]`, and
  duplicate dependencies from `rheo-cli/Cargo.toml`; `rheo-cli` is now a thin
  binary calling `rheo_ops::cli`. Fixed `duplicate_cut.rs` `include_str!` path.
  Evidence: `cargo test -p rheo-ops --lib` (255/255) and `--test kernel` (5/5);
  zero clippy warnings across `rheo-ops`, `rheo-cli`, `rheo-serve`, `rheo-host`.
- `[x]` **3. One service catalog.** Traces showed zero real legacy-service
  tool calls, so removed `legacy_tool_definitions`, the legacy `/mcp` dispatch
  arms, `tool_base`, chat native detection, and service `NATIVE` list. `/mcp`
  now advertises only the shared registry plus discovered operator MCP tools;
  MCP `resources/list` and `resources/read` remain. Evidence:
  `mcp_catalog_projects_shared_registry`,
  `legacy_service_tools_are_undeclared`, `removed_legacy_service_tools_are_refused_on_mcp`,
  and `v24_service_mcp_executes_shared_operations_in_process`.
- `[x]` **4. Service read/path confinement.** Added `resolve_path_confined`,
  `read_report_confined`, `read_batch_report_confined`, `grep_report_confined`,
  and `grep_batch_report_confined` in `rheo-host::insight`, plus
  `call_tool_confined` in `rheo_ops::kernel` enforcing root containment
  (absolute paths, `..`, symlinks, batch items, `FILE:FN`, `fn X in FILE`).
  Service `/mcp` routes all shared calls through `call_tool_confined`; CLI and
  local stdio keep unconfined operator access. Evidence:
  `confined_read_and_grep_refuse_paths_outside_root`,
  `call_tool_confined_refuses_all_escaping_paths`, and
  `v24_service_mcp_executes_shared_operations_in_process`.
- `[x]` **5. Typed `KernelError`.** Added
  `KernelError { InvalidArgs, Refused, Internal }` mapping to JSON-RPC
  `-32602`, `-32001`, and `-32603` across `rheo_ops::kernel`, stdio MCP
  (`RpcError`), and `rheo-serve`. Evidence:
  `kernel_error_maps_to_distinct_jsonrpc_codes` and live `/mcp` `-32001` check
  in `v24_service_mcp_executes_shared_operations_in_process`.

## V25 — Public-release user testing and profiling

- `[x]` **V25.1 — Cross-surface user testing in `tmpagents/usertest-polish-2026-12-22`.**
  Exercised CLI (document Q&A, overview, `@path`, read/meta/function, grep,
  summarize, audit/review, replace preview/write + undo, optimize,
  generate preview/write), stdio MCP (`read`, `grep`, `ask`, `review`,
  `summarize`, `change` preview/write + `undo`, `optimize`, `generate_code`
  preview/write, `rheo_*` aliases), and OpenAI service (`/v1/models`,
  `/v1/chat/completions`, `/mcp` tools + resources, uploaded-document Q&A,
  confined-path `-32001` refusals). Fixed rooted `@path` resolution under
  `--root`, bare document overview questions (`what is in docs/guide.md?`),
  and the `audit`/`review` CLI hint. Covered by
  `overview_question_and_rooted_at_path_resolve`.
- `[x]` **V25.2 — 100 KB performance fixes.**
  Debug-binary timings on the fixture (`sizes/*-100k.*`): `audit` code
  13.2s -> 0.17s (precomputed function slices in `law_advisories`); `optimize`
  code >120s timeout -> 1.08s (linear forwarder reduction, prefiltered
  cascade/math/fold/join passes); `read --function` code 2.5s -> 0.285s
  (precomputed slices, linear identifier scan, indexed test-module/owner and
  check-range lookups); prose `summarize` 100 KB markdown 14.1s -> 3.26s
  (deduplicated consistency facts, subject-grouped polarity passes, one reader
  render instead of two). Full before/after table in
  `/tmp/opencode/prof_cli.txt` and `/tmp/opencode/prof_cli_after.txt`.
  Other measured 100 KB results: `read` md 25ms / rs 164ms, `grep` md 32ms /
  rs 72ms, `summarize` rs 385ms, `ask read` md 327ms / rs 470ms,
  `optimize` 100 KB 1.08s, `generate_code` preview 1.2s, write 12.8s (runs
  the generated crate suite).
- `[x]` **V25.3 — Regression coverage and stale path fix.**
  Added `repeated_identical_facts_collapse_to_one_polarity_pair`,
  `overview_question_and_rooted_at_path_resolve`; updated the large-file
  subblock test to the moved `crates/rheo-ops/src/ask.rs`. Existing unrelated
  `rheo-read` reply support-gate failures remain (2 tests; untouched by this
  slice).
