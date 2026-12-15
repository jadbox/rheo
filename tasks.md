# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed plan/operations ledger is archived
> at
> [`docs/archive/tasks-2026-12-14-plan-operations-ledger.md`](./docs/archive/tasks-2026-12-14-plan-operations-ledger.md).
>
> **Current focus: shared project session and one witness oracle.**
> One snapshot/policy/root/index view for every read and write; one declarative
> oracle runner producing witnesses consumed by every admission gate.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when a
> cited witness, a gated write, and an oracle agree.

## Starting point (evidence, not a task)

- Root/policy/frozen/ignore/cache logic is re-derived in `rheo-cli::policy`,
  `rheo-host::update::CrateContext`, `plugin_lsp::WorkspaceIndex`,
  `rheo-read` caches, `content_gate::Worktree`, and each CLI module.
- Admission oracles are duplicated: `plan::verify_crate`,
  `rheo-host::update::run_test_scope`/`CrateContext::covering_oracle`,
  `content_gate::run_suite`/worktree red-before, structured parse re-reads, and
  prose contradiction checks. Their baseline, scope, timeout, and rollback
  rules differ.
- `ChangePlan` receipts carry `plan_hash`, files, and oracle error text but no
  snapshot id or structured witness; `gate --plan` trusts the receipt's
  applied status and current after-images without a replayable witness.

## 1. One `ProjectSession` — shared snapshot, policy, root, and indexes — `[x]`

**Requirement.** Every operation over a project gets one immutable session
view: canonical root, `rheo.toml` policy, frozen paths, skip list, content
snapshot (`snapshot_id` and per-file hashes), and a place for shared parsed
indexes/caches. Reads verify the file still matches the snapshot; writes go
only through `ChangePlan` and refresh the session. Receipts and answers pin
`snapshot_id` so citations and before-images are reproducible.

**Engineering plan.**

- Add `rheo_host::session`:
  - `Policy` (`frozen`, `test`, `write`, `strict`) with canonical parse,
    digest, `is_frozen`, and `root_for`; move the law out of `rheo-cli::policy`
    and make the CLI a thin re-export.
  - `ProjectSession::open(root)` canonicalizes the root, loads policy, folds
    policy frozen paths into one frozen set, and snapshots project files with
    `rheo_reason::adapter::skipped_dir` skip rules; `snapshot_id` hashes root,
    policy digest, and sorted `path:hash` entries.
  - `read`/`exists`/`hash`/`ensure_unchanged` verify current disk against the
    snapshot (named `stale_snapshot` refusal); `refresh`/`refresh_path`
    updates the snapshot after a committed plan.
  - Accessors: `root`, `policy`, `policy_digest`, `snapshot_id`, `frozen`,
    `test_command`, `write_default`, `strict`, `cache_dir`, `skipped_dir`.
- Wire `ProjectSession` into the shared writer: `plan::apply` opens the
  session, merges its frozen paths into the frozen check, records
  `snapshot_before`/`snapshot_after` in the `change-plan/v1` receipt, and
  refreshes after success (and on restore). Existing callers keep their
  tokens but no longer invent policy roots.
- Expose the session to MCP/CLI operations: parse `root` once, cache sessions
  by canonical root in the resident MCP server, and include `snapshot_id` in
  structured results/envelopes where available; refresh cached sessions after
  writes.
- Replace duplicate CLI policy parsing with the `rheo-host` type and keep the
  existing policy/frozen tests green.
- **Landed slice (2026-12-14).**
  - [x] `rheo_host::session::{Policy, root_for, ProjectSession, FileStamp}`:
    policy parse/digest moved out of `rheo-cli::policy` (CLI re-exports it);
    snapshot walk with skip list, per-file hashes, `snapshot_id`, policy/frozen
    accessors, `read`/`exists`/`hash`/`ensure_unchanged` with
    `stale_snapshot`, `refresh`, cache dir.
  - [x] `ChangePlan` opens a `ProjectSession`, merges policy frozen paths into
    validation, records `snapshot_before`/`snapshot_after`/`policy_digest` in
    receipts, refreshes after witness execution; preview JSON includes
    `snapshot`/`policy_digest`; `heal` JSON pins snapshots.
  - [x] Resident MCP caches `ProjectSession` by canonical root, attaches
    `snapshot` to structured results, refreshes after mutating operations.
  - [x] Session/policy tests: snapshot pin, stale read, refresh, parent
    escape, frozen policy refusal through `ChangePlan`, policy tamper digest.
  - [x] Next slice — session indexes and CLI snapshot pins (2026-12-14).
    - `ProjectSession`: snapshot-validated text/page caches, `source_files`,
      cached tested/contract reports, lazy shared `WorkspaceIndex`
      (`document_symbols`, `workspace_symbols`, `references`, `hover`,
      `rename`), `refresh_if_stale`, `reset_lsp`; cache hits re-verify the
      snapshot instead of surviving an external edit. Resident MCP refreshes on
      external change.
    - `pin_snapshot` derives the project root from any target path and CLI
      `json_out` pins ask envelopes, summary, report, feature review, spec,
      generate, receipt/content/diff/gate/core/optimize/image/demo answers with
      `snapshot`/`policy_digest`.
    - `feature_review`, `project` contract reports, `docdrift::exact_callers`
      and `code_prompts::where_used` read through the session helpers.
    - Tests: cached page/LSP reuse and stale cache refusal; MCP snapshot
      changes after an external edit; CLI snapshot/policy pin across covered
      JSON answers.
    - `content/v1` and `diff/v1` receipts now also pin `snapshot_before`,
      `snapshot_after`, and `policy_digest` (landed with the worktree-witness
      slice below).
- **Falsifier.** Two operations on one root observe different policy/content
  or frozen sets; a cached/session read survives a file change without
  `stale_snapshot`; one request opens duplicate LSP/root views; a path escapes
  the session root; a receipt has no snapshot pin.

## 2. One `Witness` oracle engine — one admission law for every gate — `[x]`

**Requirement.** Every admission gate uses one declarative oracle runner and
records one structured `Witness`. Red-before, strict vs new-failures baseline,
scope, timeout, output digests, file before/after digests, and rollback live in
one place. Receipts store witnesses; `receipt --verify` validates them;
`gate --plan` consumes them; witnesses can be replayed deterministically.

**Engineering plan.**

- Add `rheo_host::witness`:
  - `OracleSpec` with stable `spec_digest`: `Command { argv, env, cwd }` or
    `Shell { command, cwd }`, `Postcondition { path, expected_hash }`, plus
    `scope`, `paths`, `baseline` (`Strict | NewFailuresOnly`), `require_red`
    (`None | Failed`), and `timeout`.
  - `Witness { spec_digest, snapshot_id, scope, baseline, paths,
    before_digests, after_digests, red_before, outcome, exit_code,
    stdout_digest, stderr_digest, summary }` with JSON round-trip.
  - Runner `run_witness(session, spec, baseline_failures)`: executes bounded
    command/shell or postcondition check, captures stdout/stderr tails and
    digests, parses failing test names for `NewFailuresOnly`, evaluates red
    before when required, and never trusts caller prose.
  - `capture_baseline(session, spec)` and `replay_witness(session, &Witness)`
    re-run the spec and compare spec digest, snapshot/paths, outcome, and
    after-images; replay refuses a stale or tampered witness.
- Wire into `ChangePlan`: `plan::apply_with_witness` carries an `OracleSpec`
  through the same atomic writer (preserving custom closures for compatibility),
  stores the witness in the plan receipt, and refuses on witness failure with
  full restore. Migrate optimize/dead-cut/heal/generate/content gates:
  - command/shell gates use `OracleSpec::Command`/`Shell` through the runner;
  - structured/parse/postcondition gates use `Postcondition` witnesses;
  - worktree gates record the covering-suite witness rather than ad hoc
    `oracle_error` strings.
- Receipts/gate: `receipt --verify` validates witness outcome/digests and
  supports replay; `gate --plan` requires a passed witness (or names the
  missing/invalid witness) and reports `witnessed`/`refused`.
- Tests: one spec yields the same witness shape across heal/optimize/generate;
  `NewFailuresOnly` tolerates pre-existing failures but refuses a new one;
  red-before requirement refuses a green revert; replay passes unchanged and
  fails on tamper; witness round-trips through JSON/receipts.
- **Landed slice (2026-12-14).**
  - [x] `rheo_host::witness`: `OracleSpec` (`Command`, `Shell`,
    `Postcondition`, `Postconditions`) with stable `spec_digest`, JSON
    round-trip, timeout, env/cwd; `Witness` with snapshot ids, before/after
    digests, baseline failures, red-before, outcome, exit/output digests;
    `probe_before`/`finish_witness`/`run_witness`/`capture_baseline`/
    `replay_witness`.
  - [x] `plan::apply_with_witness` runs red/baseline probe before writes,
    executes `finish_witness` after writes, atomically restores on failure,
    stores the witness in `change-plan/v1`; `receipt --verify` validates
    witness spec/outcome/after-images/snapshot and `--replay` re-executes;
    `gate --plan` requires a passed witness.
  - [x] Migrated: optimize rewrites/folds, compact `CliEditApplier`, dead-cut
    deletion, targeted heal/enable reuse, generate writes, structured/content
    writers (postcondition / file-set postcondition), and `heal --diff`
    copy-back.
  - [x] Tests: witness strict/baseline/red/postcondition/json/replay/tamper
    unit tests; plan mixed witness + policy frozen; receipt replay and
    missing-witness refusal; existing dead-cut/generate/heal/optimize/diff
    suites green.
  - [x] Next slice — worktree witnesses and legacy writers (2026-12-14).
    - Witness `Shell` env, output tails/digests, `red_compile` classification,
      and red-required replay. `content_gate::rust_content`,
      `coverage_content`, and `heal_diff` run worktree before/after states
      through `probe_before`/`finish_witness` (production `MustFail`, coverage
      green-only) and store `worktree_witness`, snapshots, and the final
      `ChangePlan` postcondition witness in `content/v1`/`diff/v1` receipts.
    - `prose_heal`, `optimize_wgsl`, `agent::write_construct` (append and
      new-file + module wiring as one plan), and `fix` accepted edits go
      through `ChangePlan` with declarative witnesses; legacy `.rheo-backup`
      projections are written before the transaction where tests expect them.
    - Tests: worktree assert/compile/new-surface/coverage witness receipts;
      prose/WGSL/Python-construct/Rust-construct plan verify+undo; fix
      acceptance witness; no direct source write remains in the migrated
      handlers.
- **Falsifier.** The same change is accepted by one surface and refused by
  another; a green test that survives reversion is admitted; a missing,
  stale, tampered, or unreplayable witness is accepted by `gate --plan` or
  `receipt --verify`.

## Guardrails

- One `Spec`/`Effect`/`Span` representation; no second codegen or dead-code
  ontology.
- No LLM in the answer, deletion, mutation, or API-selection decision; a model
  may propose search terms or plans only.
- Every write is previewed, cited, hashed, oracle-checked, and restorable;
  deletion requires versioned clean source *and* the undo snapshot.
- Existing code is preserved by codegen/heal; deletion belongs to `optimize`
  alone.
- Keep legacy names/exit codes working until an explicit migration decision
  removes them; aliases live in one table.
