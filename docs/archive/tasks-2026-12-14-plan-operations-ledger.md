# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed compaction/reuse ledger is
> archived at
> [`docs/archive/tasks-2026-12-14-compaction-reuse-ledger.md`](./docs/archive/tasks-2026-12-14-compaction-reuse-ledger.md).
>
> **Current focus: simplify the write path and the CLI/MCP skin.**
> One transaction ledger for every mutation; one typed operation registry for
> CLI and MCP. Keep the engine's exactness; remove the duplicated surfaces.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names
> a falsifier. A claim is not done because it prints a proposal; it is done
> when a cited witness, a gated write, and an oracle agree.

## 1. One `ChangePlan` transaction for every mutation — `[x]`

**Goal.** Every mutating surface emits one plan, applies it through one writer,
and recovers through one undo/receipt path. `edit`/`heal`, `optimize`
(rewrites + certified dead cuts), `generate`, and the spec changelog stop
owning separate writers and rollback semantics.

**Engineering detail.**

- **Row and plan model.** Reuse `rheo_code::proposal::{Change, FileChange,
  Kind, Oracle}` as the row. Add a plan envelope over rows:
  - deterministic `plan_hash` over row identities, kinds, before/after hashes,
    `Oracle` labels, and the versioned-delete policy;
  - per-row witness/citation (existing `spec`/`code`), `basis`, unified diff,
    and oracle;
  - a delete policy that requires versioned-clean source (tracked in `HEAD`,
    no staged/unstaged/untracked difference) for every `Kind::Delete`;
  - a `preview` form that never writes and returns `plan_id`, `plan_hash`,
    rows, touched files, and before/after hashes.
- **One writer (`plan::apply`).**
  - validate explicit apply intent and, when supplied, `plan_hash`; a mismatch
    refuses `stale_plan` without touching bytes;
  - validate safe relative paths, frozen paths, before-images for every row,
    and absence for every `Kind::Generate`;
  - combine rows touching the same file in memory so a mixed plan is one
    atomic write; validate the chained before/after images;
  - snapshot every touched path under `.rheo/undo/<session>/<plan_id>/` before
    the first byte;
  - write/update/delete all rows, run the plan oracle(s) once (cargo/test or
    row oracle), and on any failure restore every file and discard the plan;
  - on success finalize the undo manifest (after-hashes) and write one
    `change-plan/v1` receipt under `.rheo/plans/<session>/<plan_id>.json`
    (status, root, rows, files, oracle, undo dir, recovery note).
- **Migrate the mutators.**
  - `dead_cut::apply` emits `ChangePlan` rows (function span updates + module
    wiring update + file delete) and calls the shared writer; preserve
    `removable (unversioned; not deleted)` reporting and red restore.
  - `heal` targeted function/file (and reuse path) emits one `Update` row and
    calls the shared writer; preserve existing heuristic `heal/v1` receipt as a
    compatibility projection while recording the plan receipt.
  - `generate` `apply_changes` emits `Generate`/broken-row `Update` rows
    through the shared writer; retain the codegen no-`Delete` refusal.
  - spec changelog `apply` uses the same writer; legacy `ChangeSet` row/select
    rendering remains for preview and unit compatibility.
- **Verify, gate, undo.**
  - `receipt --verify <path>` / `receipt --ledger <path>` accepts
    `change-plan/v1`: recompute plan hash, verify each row's after-image or
    deletion, and report `verified` or the named mismatch.
  - `gate --plan <path>` (or `--receipt <path>`) treats a valid applied plan
    receipt with a passing oracle and matching working tree as the witnessed
    change, refusing stale/tampered receipts.
  - `rheo undo` continues to restore the latest plan only when post-plan hashes
    match; a mixed function/file/generate plan restores byte-for-byte and
    refuses partial conflict.
- **Surfaces.** CLI/MCP preview JSON carries `plan_id`, `plan_hash`, rows,
  touched paths, and before/after hashes; write needs explicit `--write` /
  `write: true` (or typed `apply`) and never infers a delete from preview.
- **Landed slice (2026-12-14).**
  - [x] `plan::ChangePlan`: deterministic `plan_hash`, typed rows over
    `rheo_code::proposal::Change`, preview JSON, atomic multi-row writer,
    safe-root/frozen/before-hash checks, versioned-clean deletion, one undo
    snapshot, restore-on-red, `change-plan/v1` receipt under
    `.rheo/plans/<session>/<plan_id>.json`.
  - [x] `dead_cut::apply` routes whole-function cuts, module wiring, and file
    deletion through `ChangePlan`; unversioned refusal and undo preserved.
  - [x] `heal <FILE:FN>` (including LSP reuse) routes through `ChangePlan`,
    exposes `plan_id`/`plan_hash`/`plan` in preview JSON/text, and keeps the
    `heal/v1` receipt as a compatibility projection.
  - [x] `generate --write` routes `Generate`/broken-row `Update` rows through
    `ChangePlan`; preview JSON carries `plan_id`, `plan_hash`, and plan rows.
  - [x] Spec changelog `apply` routes selected rows through `ChangePlan`.
  - [x] `receipt --verify` / `--ledger` verifies `change-plan/v1` row hashes,
    plan hash, and current file after-images; `gate --plan <receipt>` accepts
    a verified applied plan as its read-only witness.
  - [x] Tests: `plan::tests` 5 (mixed apply/undo, stale hash, unversioned
    delete refusal, red mixed restore), `change_plan` 1, existing
    `dead_cut`/`generate`/heal/api-reuse suites green.
  - [x] `CliEditApplier`, optimizer rewrite/fold writes
    (`plan_collapse_scalar_writers`, `plan_dedupe_identical_file`,
    `plan_file_in` + shared `ChangePlan`), full-file content writers
    (structured/prose/python/rust/coverage), and `heal --diff` copy-back all
    route through `ChangePlan`.
  - [x] README/whitepaper document `change-plan/v1`, `receipt --verify`,
    `gate --plan`, and session-local undo; integration tests cover mixed
    apply/undo, content-heal undo, optimizer fold undo + receipt verification.
- **Falsifier.** Any surface deletes an unversioned/dirty/non-git file, a red
  oracle leaves a partial tree, a stale `plan_hash` still writes, a mixed plan
  cannot be restored byte-for-byte, or `receipt --verify` accepts a tampered
  after-image.

## 2. One typed operation registry; CLI and MCP become thin skins — `[x]`

**Goal.** Define each capability once and derive CLI/MCP schemas, dispatch,
status, and structured output from that definition. Stop hand-rebuilding CLI
argv in MCP and stop concatenating stdout/stderr into text.

**Engineering detail.**

- **Operation core.** Add a typed `Operation` request/envelope layer:
  - `OperationRequest` variants for the capability families (`ask`,
    `summarize`, `inspect_media`, `change`/edit/optimize/generate, `undo`,
    `receipt`/verify, `gate`), with typed argument structs instead of
    `Vec<String>`;
  - `Envelope { status, body, citations, rows, plan_id, plan_hash, oracle,
    receipt, undo, next, error_class }` with one status vocabulary shared by
    CLI exit codes and MCP results;
  - one capability registry: canonical name, aliases, argument schema,
    read/write class, CLI usage, MCP tool name/description, and whether it
    requires an oracle/preview.
- **CLI adapter.** Keep existing command names and aliases as table entries.
  Parse argv into the typed request, call the same dispatcher, render text or
  `--json` from the envelope. Help is generated from the registry; aliases and
  removed-command diagnostics are data, not duplicate parser branches.
- **MCP adapter.**
  - Generate `tools/list` schemas and descriptions from the registry; keep the
    six advertised names (`ask`, `edit`, `optimize`, `summarize`,
    `generate_code`, `inspect_media`) as compatibility aliases, plus the
    canonical `change` and `undo`/verify tools when enabled;
  - `tools/call` calls the same operation dispatcher in-process in the
    long-lived MCP process rather than reconstructing argv and spawning a child
    per call (or, where a child is unavoidable during migration, uses the
    registry's canonical invocation only);
  - return both `content` text and MCP `structuredContent` carrying the
    envelope; map exit/status to `isError` consistently (`ask` findings are
    answers; failed writes are errors);
  - keep the resident workspace/LSP/undo session state in the server process
    and ensure one request does not open duplicate LSP sessions.
- **Migration slices.**
  1. registry + envelope + generated `tools/list`/help + `structuredContent`
     for read-only and existing tool calls;
  2. in-process `change`/`undo`/verify dispatch over the Task 1 `ChangePlan`
     writer, with legacy tool aliases preserved;
  3. remove dead argv reconstruction branches and duplicate description
     strings; keep one alias table.
- **Tests.** Equivalence tests run the same operation through CLI and MCP and
  compare status, diff, receipt, refusal reason, and plan hash; unknown/stale
  args refuse with the same class; `tools/list` schema matches the typed parser;
  one tool call opens at most the declared LSP sessions.
- **Landed slice (2026-12-14).**
  - [x] `operations.rs` registry: typed request structs for `ask`, `edit`,
    `optimize`, `summarize`, `generate_code`, `inspect_media`, `undo`;
    one alias table; one argument parser shared by MCP calls; MCP
    `tools/list` generated from the registry; CLI help appends registry lines.
  - [x] MCP returns `structuredContent` beside text; `generate_code` executes
    in-process through `generate::run_operation` and returns the full
    structured report; other operations keep a single registry-built child
    invocation during migration.
  - [x] Canonical `undo` tool added; `rheo_generate_code`/legacy aliases still
    resolve.
  - [x] Test `operations` compares CLI and MCP `generate` previews: same
    `plan_hash` and structured result; registry `tools/list` includes the
    new schema.
  - [x] Resident MCP dispatches `ask`, `edit`, `optimize`, `summarize`,
    `inspect_media`, `undo`, `verify`, and `gate` in-process through captured
    typed handlers; `generate_code` runs directly through
    `generate::run_operation`; normal calls never rebuild argv or spawn a
    child. The explicit `RHEO_BIN` diagnostic override remains only for the
    timeout test path.
  - [x] Canonical `change` tool routes to edit/optimize/generate over the
    shared `ChangePlan`; `verify` and read-only `gate` tools added; CLI alias
    table and help lines come from the registry.
  - [x] Tests: CLI/MCP generate + `change` previews share `plan_hash` and
    structured content; MCP suite exercises in-process dispatch; `RHEO_BIN`
    timeout fixture still passes.
- **Falsifier.** The same operation through CLI and MCP produces different
  status/receipt/diff, an MCP description advertises a flag the parser rejects,
  one request opens duplicate LSP sessions, or a write bypasses the shared
  `ChangePlan` writer.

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
