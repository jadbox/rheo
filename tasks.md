# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed codegen/review/heal ledger is
> archived at
> [`docs/archive/tasks-2026-12-14-codegen-ledger.md`](./docs/archive/tasks-2026-12-14-codegen-ledger.md).
>
> **Current focus: certified code compaction and LSP-backed reuse.**
> `optimize` may delete a whole function or file only with a reachability
> witness and versioned source; `codegen`/`heal` reuse existing project,
> dependency, and standard-library APIs before emitting custom code, and never
> delete.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when
> a cited witness, a gated edit, and an oracle agree.

## Starting point (evidence, not a task)

- `plugin_lsp::compact::compact_workspace_with` already runs `cargo check`
  dead-code diagnostics, `pub` reachability, and skeleton/dispatch analysis;
  `proposed_edits` emits only machine-applicable span edits.
- `code_prompts::dead_code_path` separately reports LSP-reference candidates
  with a name-scan guard and cfg/platform refusals. Two scanners exist today.
- `plugin_lsp::api::discover_api_with` already probes completion with an
  identifier prefix and returns import paths, signatures, docs, and import
  edits; `Session` exposes workspace/document symbols, references, hover,
  diagnostics, and code actions.
- `ChangeSet::apply` models `Delete | Update | Generate` with safe roots,
  before-hashes, oracle, and restore-on-red. `rheo cli` optimize edits use a
  separate `CliEditApplier` + `undo::Backup` path with `cargo test` verification.
- `undo::Backup` captures before bytes under `.rheo/undo/<session>/<plan>/`;
  `rheo undo` restores the latest plan only when post-plan hashes still match,
  and can restore a deleted file. It is session-local, not version control.
- `worktree::dirty` and git commands already provide the versioned-tree signal
  used by the other write gates.

## 1. Shared workspace index + one dead-code ledger — `[x]`

One LSP-backed workspace view for both optimize and codegen/heal; one
dead-code report instead of two scanners.

- [x] Add a `plugin_lsp` workspace facade over symbols, references, signatures,
  and item spans, batchable in one server session.
- [x] Merge `compact_workspace_with`'s compiler diagnostics/pub reachability and
  `dead_code_path`'s LSP-reference/name-scan candidate path into one report:
  witness kind, references, compiler diagnostic, guard status, and refusal
  reason per candidate.
- [x] Preview `optimize <dir>` lists dead-function/file candidates alongside
  rewrites; `audit --dead-code` remains a read-only alias/report, not a second
  scanner.
- **Falsifier.** Two scanners disagree on the same symbol, an unresolved or
  missing LSP is called dead, or the shared facade opens duplicate sessions.

## 2. Whole-function deletion — `[x]`

- [x] Emit an exact item-span cut (visibility, attributes, doc block; reuse
  `code_source::function_item`) for a private/binary free function only when
  compiler `dead_code`, LSP `references == 0`, and the name-scan guard agree.
- [x] Refuse or label `Unknown`: `pub` library API, trait impl methods,
  `#[no_mangle]`/`extern`/FFI/linker symbols, macro/attribute-generated items,
  `cfg`-gated/platform bodies, test/entry-point references, generated/vendored
  files.
- [x] Preview shows removed/retained spans and the witness; codegen/heal still
  refuses `Delete` and never enters this path.
- **Falsifier.** A `pub`/FFI/trait/`cfg`/macro/test-referenced function is
  deleted, or the basic lane is not proven by compiler + LSP + name scan.

## 3. Whole-file deletion — `[x]`

- [x] Delete a private `.rs` file only when every top-level item is removable,
  its `mod` declaration is private/unreferenced, and no `include!`, build
  script, manifest, or string path names it.
- [x] Emit the module-wiring update and file deletion as one transaction; never
  delete entry points, manifests, tests, benches, `pub mod` library files, or
  generated/vendored files.
- [x] Share one writer/transaction path with `ChangeSet` row semantics (safe
  root, before-images, oracle, restore).
- **Falsifier.** A dangling `mod`/`include!`/path reference remains, or a
  load-bearing/entry file is deleted.

## 4. Versioned-only deletion write + undo — `[x]`

No dedicated `--dead-code` flag. Preview always reports removable functions
and files; write safety comes from versioning plus the existing undo snapshot.

- [x] `optimize <dir> --write` applies a deletion only when the target file’s
  current contents are versioned and clean: tracked in HEAD and no
  staged/unstaged difference from HEAD.
- [x] If a file is untracked, modified, staged differently, ignored, or outside
  git, refuse that deletion and still report it as
  `removable (unversioned; not deleted)`; do not mutate it. Other safe cuts may
  proceed only if the transaction remains atomic and green.
- [x] Capture before bytes in `.rheo/undo` so `rheo undo` restores a deleted
  function or file when nothing changed afterward; run the suite/check oracle
  and restore on red.
- [x] Note in receipts: version control is the durable recovery; undo is the
  session-local last-plan safety net.
- **Falsifier.** An unversioned/dirty/non-git file is deleted, a red tree is
  left behind, or `rheo undo` cannot restore a certified deletion.

## 5. Typed API need + resolver — `[x]`

- [x] Define a typed `Need` from the existing `Spec`/effect IR: effects,
  inputs, output type, error policy, crate scope.
- [x] Resolve deterministically in order: same-project utility via workspace
  symbols + `Spec`/signature compatibility → installed dependency crate API →
  standard library API via LSP completion/auto-import/signature → existing
  codegen template/law → clarify/refuse.
- [x] Use only already-installed crates/features from the project metadata;
  never add a network dependency, invent a feature flag, or let an LLM pick the
  API. Missing/ambiguous LSP is `Unknown`/clarify, never a guessed call.
- **Falsifier.** A candidate is chosen from doc score alone, an uninstalled
  crate is used, a compatible project utility is skipped, or a semantic choice
  is made by fuzzy name matching.

## 6. Generator/heal reuse binding — `[x]`

- [x] Before emitting a helper or template body, ask the resolver for an
  existing utility; emit the call and LSP import edits, or a thin adapter when
  the signature is close. Preserve original signatures, docs, and tests.
- [x] `heal` proposes an `Update` that calls an existing live utility when the
  broken body duplicates or approximates it; old templates remain the labelled
  fallback when no compatible API exists.
- [x] Receipt records `reused_apis`, `imports_added`, and custom lines emitted;
  compile/test gate decides acceptance and restores on red.
- **Falsifier.** A custom helper is emitted while a compatible project utility
  exists, an import is regex-guessed, or a reused API breaks compilation/tests.

## 7. Fixtures, measurements, docs — `[x]`

- [x] Fixtures: private dead function; dead private file with `mod`; pub API;
  trait impl; cfg-gated; `no_mangle`; macro-reached; untracked/dirty/non-git
  deletion refusal; undo-restored deletion.
- [x] API-reuse fixtures: project utility match, installed dependency/std
  library match, ambiguous candidates, LSP unavailable; record custom-code
  saved and refusal causes.
- [x] Update README/whitepaper with the two boundaries: deletion needs a
  versioned clean file + reachability witness; LSP reuse is compiler-verified,
  never global-library prose as code authority.
- **Falsifier.** Docs claim unsafe dead-code deletion, automatic dependency
  installation, or LSP semantic authority; a green test does not kill the
  revert it claims to gate.

## Landed evidence (2026-12-14)

- **One ledger / one workspace view.** `plugin_lsp::workspace::WorkspaceIndex`
  batches document symbols, workspace symbols, references, hover, rename, and
  enrichment in one session; `compact_workspace_with` shares that index between
  `pub` reachability and `dead_code::analyze_dead_code_with_compiler_and_index`.
  `audit --dead-code` and `optimize <dir>` print from the same
  `DeadCodeLedger`; the old duplicate CLI scanner is removed.
- **Deletion proof.** `optimize --write` deletes only guarded free functions
  (`compiler dead_code` + `0` LSP references + name-scan guard) and private
  unreferenced whole files; `pub`, trait/impl methods, FFI/`no_mangle`/`extern`,
  `cfg`-gated, macro/test-reached, generated/vendored, and non-function-bearing
  files refuse. Deletion and `mod` wiring are one backup/oracle transaction.
- **Versioned-only write + undo.** `versioned_clean` requires tracked in `HEAD`
  and no staged/unstaged/untracked difference; unversioned/dirty/non-git files
  report `removable (unversioned; not deleted)` without mutation. Before bytes
  live in `.rheo/undo`; `cargo test` is the oracle and a red tree restores;
  `rheo undo` restores deleted functions and files when post-plan hashes match.
  Tests: `dead_cut` unit 2, CLI `dead_cut` 2.
- **Typed resolver + reuse.** `plugin_lsp::resolve` builds `ApiNeed` from
  `Spec`/effects + signature contract and ranks project → installed dependency →
  stdlib, with semantic name/signature admission, output/error compatibility,
  installed-dependency manifest check, top-tie ambiguity as `None`, and missing
  LSP as empty/`Unknown`. `api_reuse` applies the server's import edit (or a
  deterministic import edit for a workspace symbol), adapts close argument
  shapes, preserves signature/docs/tests, and records `reused_apis`,
  `imports_added`, `custom_lines`, and `custom_lines_saved`. `heal` and
  `generate` (broken rows) emit `Update`; `heal --write` runs `cargo test` and
  restores on red. Tests: plugin-lsp `resolve` 5 (project, stdlib, dependency,
  ambiguous, unavailable LSP), `dead_code` ledger guards 1, CLI `api_reuse` 2
  (heal + generate), existing heal/generate suites green.
- **Docs.** README and whitepaper state both boundaries: deletion needs a
  reachability witness + versioned clean file; LSP reuse is compiler-verified,
  never global-library prose as code authority.

## Guardrails

- **Overlap seam, not merged semantics.** Share `plugin_lsp` workspace index,
  item-span extraction, `ChangeSet` row/transaction model, undo snapshot, and
  compile/test oracle. Keep optimize’s deletion proof separate from
  codegen/heal’s API-reuse selection; codegen/heal never emits `Delete`.
- One `Spec`/`Effect`/`Span` representation; no second codegen or dead-code
  ontology.
- No LLM in the answer, deletion, or API-selection decision; a model may
  propose search terms only.
- Every write is previewed, cited, hashed, oracle-checked, and restorable;
  deletion requires versioned clean source *and* the undo snapshot.
- Existing code is preserved by codegen/heal; deletion belongs to `optimize`
  alone.
