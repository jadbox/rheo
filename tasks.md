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
