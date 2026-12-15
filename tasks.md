# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed session/witness ledger is archived
> at
> [`docs/archive/tasks-2026-12-14-session-witness-ledger.md`](./docs/archive/tasks-2026-12-14-session-witness-ledger.md).
>
> **Current focus: one snapshot-bound derivation view and one transaction
> spine.** Every read/act derives from one `WorkspaceView` over the
> `ProjectSession` snapshot; every mutation, including the remaining legacy
> repair helpers, enters one `ChangePlan` with a declarative `Witness` and one
> receipt/undo path.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when
> a cited witness, a gated write, and an oracle agree.

## Starting point (evidence, not a task)

- `ProjectSession` pins root, policy, frozen paths, skip list, file hashes,
  text/page caches, tested/contract reports, and one lazy LSP workspace.
- CLI handlers still re-derive project views: `project.rs` calls
  `rheo_read::contracts::report*`, `docdrift::report`, `crawl::census`,
  `arch::findings/test_findings`, `proposal::proposals/cut_rows`, and
  `surface::*` in separate passes; `feature_review.rs`, `proposal.rs`,
  `arch.rs`, and `code_prompts.rs` repeat `scan_workspace`/`census`/contract/
  drift scans. A cached `WorkspaceView` is missing.
- `docdrift::report` and `contracts::report` read the disk themselves instead of
  consuming the session snapshot, so a report can mix snapshot files with
  current bytes and duplicate parse/scan work.
- `docdrift::apply_comment_fix`, `apply_comments_fix`, and `apply_code_fix`
  still write source directly with `.rheo-backup`; other `update::write_*`
  paths and the multi-step repair planner also keep their own backup and
  restore logic. They bypass `ChangePlan` receipts, snapshots, and `gate`.

## 1. `WorkspaceView` — one snapshot-bound derivation index — `[~]`

**Requirement.** One immutable `WorkspaceView` per `ProjectSession` snapshot
is the only project-reading surface for analysis, reports, review, optimize,
and generation. It owns or lazily caches every derived projection (files and
texts, document pages, code bodies/`Spec`s, contracts, doc-drift report,
tested coverage, dead-code ledger, LSP symbols/references) behind one
`snapshot_id`. A read or cached projection verifies the tree still matches the
snapshot (`stale_snapshot`); callers refresh by opening a new view.

**Engineering design.**

- Add `rheo_host::view::WorkspaceView` wrapping `ProjectSession`:
  - identity: `root`, `snapshot_id`, `policy_digest`, `frozen`, `test_command`,
    `write_default`, `strict`.
  - snapshot-validated reads: `read`, `exists`, `source_files(ext)`,
    `document_pages`, `rust_sources`, `ensure_current`.
  - lazily cached derivations: `tested_report`, `contract_report(pack, guide)`,
    `drift_report`, and one delegated LSP query surface (`document_symbols`,
    `workspace_symbols`, `references`, `hover`, `rename`). Cache hits call
    `ensure_current`; a changed tree refuses rather than returning mixed
    snapshot/current facts.
  - `refresh(&mut self)` re-pins the session and clears derived caches; the
    resident MCP session cache may call `refresh_if_stale` and reuse the view.
- Move disk-reading projections onto snapshot sources where they live:
  - `docdrift::report_sources(sources)` consumes `(path, text)` pairs from the
    view; `docdrift::report(dir)` becomes a thin directory wrapper over it.
  - `ProjectSession` exposes snapshot text+hash listing for projections (no
    direct `std::fs::read_to_string` inside a view projection).
  - `feature_review`, `project::report`/`report_json`, `proposal::changelog`,
    `arch::test_findings`, and contract/drift report handlers take
    `&WorkspaceView` (or a view projection) instead of re-scanning the tree.
  - Keep CLI-only formatting/printing out of the view; the view returns typed
    facts and the CLI pins `snapshot`/`policy_digest` on the JSON answer.
- Falsifier. Two derived projections on one view observe different snapshots;
  a cached projection survives an external edit without `stale_snapshot`; one
  report request opens duplicate LSP/tested/contract/drift scans; a projection
  reads disk bytes outside the session snapshot; a report citation lacks the
  view's `snapshot_id`.

**Landed slices.**

- [x] Slice A — `WorkspaceView` + snapshot-native drift/contracts/tested and
  CLI wiring (`feature_review`, project report/report_json).
- [x] Slice B — snapshot-native census/bodies (`rheo-rust::census::
  bodies_in_source`, `rheo-ts::census::function_bodies_in_source`), snapshot
  members, arch tested findings, and proposal cuts now come from the view and
  are cached; `feature_review`/`report` reuse the same facts and tested report.
- [~] Slice C — dead-code and surface projections: `WorkspaceView::dead_code`,
  `surface`, `routes`, `scoped_surface`, `capability_claims`, and lexical test
  surface are cached once per view with snapshot validation. Surface/routes/
  scoped/capability and dead-code source lists now consume snapshot texts
  (`surface_sources`, `routes_sources`, `scoped_surface_sources`,
  `capability_claims_sources_in`, `analyze_dead_code_from_sources`), including
  snapshot file-existence probes for claims. Remaining: the external LSP
  workspace index and compiler diagnostics pass (oracles, not source reads)
  still consult disk after snapshot validation.
- [x] Slice D — MCP's resident `SessionCache` now holds `WorkspaceView`s and
  refreshes only through the view; structured `report --json`,
  `feature_review --json`, and MCP `structuredContent` carry `snapshot`,
  `policy_digest`, and `view` cache counters (`WorkspaceView::cache_stats`).

## 2. One transaction spine for every writer — `[~]`

**Requirement.** Every mutation in CLI, MCP, and service enters one
`ChangePlan` transaction with a declarative `Witness`; no handler writes source
directly or keeps a parallel backup/restore path. `.rheo-backup` remains a
legacy projection written beside the source when a test expects it, never the
transaction authority.

**Engineering design.**

- Add one CLI/host-independent mutation entry:
  - `plan::apply_file_change(root, relative, before, after, label, spec, baseline)`
    wraps `ChangePlan::new(row)` + `apply_with_witness`; all one-file and
    multi-file writers call it.
  - `plan::location(root, path)` resolves the canonical plan root and relative
    path once (shared by docdrift fixes, constructs, update/refactor helpers).
  - Every write records `snapshot_before`, `snapshot_after`, `policy_digest`,
    plan receipt, and witness; legacy backup files are written before the plan
    so the receipt snapshot stays current and verifies.
- Convert remaining direct writers:
  - `docdrift::apply_comment_fix` / `apply_comments_fix` / `apply_code_fix`
    become pure preview/plan builders (`comment_fix`, `comments_fix`,
    `code_fix` returning before/after) in `rheo-host`; CLI applies through the
    shared transaction with postcondition (comment) or crate-test (code)
    witness.
  - `update::write_rust`/`write_ts`/`write_py`, `apply_update*`, `refactor_*`,
    `fill_ts`, and the multi-step `rheo-repair::planner` path use the same
    transaction witness and undo snapshot; host helpers return proposed edits
    instead of writing.
  - Every `fix drift`, `update`, `refactor`, `construct`, and legacy repair
    command emits the same plan receipt and is covered by `receipt --verify`,
    `gate --plan`, and `undo`.
- Falsifier. Any CLI/host request handler still opens a source file for write
  or restore outside the plan/worktree scratch path; the same plan on two
  surfaces yields different `plan_hash`/envelope keys; a receipt has no witness
  or snapshot; undo after a migrated writer leaves a partial file set.

**Landed slices.**

- [x] Slice A — shared `plan::location` + docdrift comment/batch-comment fixes
  through `ChangePlan` + postcondition witness with legacy backup projection;
  tests for verify/undo and unchanged output.
- [~] Slice B — pure proposals now exist for Rust/TypeScript/Python writes
  (`propose_rust_write`, `propose_ts_write`, `propose_py_write`) and docdrift
  code fixes; CLI `write` and `fix drift code` apply through `ChangePlan` with
  `new-failures-only` crate-test witnesses (Rust/TS/Python runner failure
  parsers added) and legacy backup projections, verified/undoable by tests.
  CLI `update`/`refactor`/`edit`/`fill` and Rust/TypeScript/Python proposals
  now share this path; pure proposals exist for `update`, `refactor_ts`,
  `fill_ts`, and edits (`propose_*`), and docdrift's legacy direct
  `apply_*` writers are removed. Remaining: legacy host wrappers
  (`apply_update*`, `edit_*`, `fill_ts`) stay for direct host-API test
  compatibility while no CLI handler calls them.
- [~] Slice C — the multi-step repair planner now commits its accepted result
  through one `ChangePlan` with a `repair-plan` reproduction witness and one
  plan receipt/undo (the tree capture is scratch-only and discarded before the
  plan). Remaining: the `agent` verify-repair loop still calls
  `plugin_api::apply` for per-round compiler fixes.

## Guardrails

- One `Spec`/`Effect`/`Span` representation; no second codegen or dead-code
  ontology.
- No LLM in the answer, deletion, mutation, or API-selection decision; a model
  may propose search terms or plans only.
- Every write is previewed, cited, hashed, oracle-checked, and restorable;
  deletion requires versioned clean source *and* the undo snapshot.
- Existing code is preserved by codegen/heal; deletion belongs to `optimize`
  alone.
- Keep legacy names/exit codes and `.rheo-backup` projections where tests
  expect them; aliases live in one table.
