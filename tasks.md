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
