# Tasks — Rheo

> **Fresh list, 2026-12-22.** The previous completed V17–V19 list is archived at
> [`docs/archive/tasks-2026-12-22-v17.md`](./docs/archive/tasks-2026-12-22-v17.md).
> Older archives: [`docs/archive/tasks-2026-12-21-v16.md`](./docs/archive/tasks-2026-12-21-v16.md),
> [`docs/archive/tasks-2026-12-21-v15.md`](./docs/archive/tasks-2026-12-21-v15.md),
> [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md),
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
>
> **V20 premise — One Holomovement, One Kernel.**
> Inspired by Bohm & Hiley, *The Undivided Universe* (implicate whole prior to
> explicate projections, §5.2 active/latent potential, §15.3 holomovement,
> §15.11 super-implicate order, §15.12 whole-context re-collection & suspension):
> - Keep every semantic decision in one language-neutral core (`holon_router/`).
> - Collapse parallel learning authorities into one replayable ledger.
> - Break the static-table ceiling with bounded AST anti-unification.
> - Drain duplicated CLI/MCP/`rheo-serve` intent routing behind one `evaluate` kernel.
> - Close the loop from plain prose request + observed signature to a real
>   previewed patch with derived self-verification tests.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[~]` **V20.1 — Decompose `holon_router.rs` (4,907 lines → `holon_router/*.rs`).**
  New V20 subsystems live in clean single-law sibling modules
  (`holon_induction.rs`, `holon_ledger.rs`, `holon_kernel.rs`, `holon_seeds.json`);
  mechanical relocation of the existing `holon_router.rs` body is deferred
  rather than risking copy errors without automated file-splitting.
  Split into single-responsibility submodules under `crates/rheo-host/src/holon_router/`
  (`mod.rs`, `prompt.rs`, `fit.rs`, `signature.rs`, `forms.rs`, `rules.rs`,
  `tasks.rs`, `tests.rs`) keeping the public `rheo_host::holon_router::*` facade
  100% unchanged (zero caller churn, faster incremental builds).
  Falsifier: `cargo test -p rheo-host --lib holon_router` passes all 17 tests
  and `cargo clippy -p rheo-host -p rheo-cli -p rheo-serve --all-targets` is clean.

- `[x]` **V20.2 — Externalize seed laws/templates & add bounded AST-LGG `code_form` induction.**
  Move `FORM_LAWS` (46) and `CODE_FORMS` (20) to seed JSON data
  (`crates/rheo-host/src/holon_router/seeds.json`, loaded via `include_str!`
  with runtime override support from `models/seed-forms.json`) and add
  `induce_code_forms_from_source(source)` which extracts control/effect skeletons
  across functions, anti-unifies pairs sharing `(ReceiverAccess, ReturnEffect)`
  with `>= 2` structural steps and `<= 4` typed holes (zero raw literals), and
  enfolds novel discoveries as `Latent` `induced_code_form` records.
  Falsifier: unit test feeds two unseen renamed Rust functions with the same
  control/effect skeleton and proves Rheo discovers a new `Latent`
  `induced_code_form` without editing Rust constants or leaking raw identifiers.

- `[x]` **V20.3 — Mirror & replay `FormActivity` through `learning-ledger.rheom`.**
  Add a privacy-safe ledger projection bridge (`sync_field_to_ledger` /
  `replay_field_from_ledger` in `crates/rheo-host/src/privacy/staging.rs` and
  `crates/rheo-host/src/holon_router/forms.rs`) so `learning-ledger.rheom`
  becomes the authoritative history of `Latent`/`Active`/`Quiescent` transitions
  and `shape-staging.rheom` can be deleted and rebuilt identically from the ledger.
  Falsifier: test deletes `shape-staging.rheom`, rebuilds from
  `learning-ledger.rheom`, and verifies identical `(latent, active, quiescent)`
  counts and form shapes with zero raw path/symbol leakage.

- `[x]` **V20.4 — One Turn Kernel (`holon_router::evaluate`).**
  Add `TurnInput`, `TurnAction`, `TurnOutcome`, and pure
  `evaluate(input: &TurnInput) -> Option<TurnOutcome>` in
  `crates/rheo-host/src/holon_router/kernel.rs` unifying `RecallRules`,
  `Learn`, `Compare`, `Check`, `SolveQueue`, and `DiagnoseCodingTask`. Route
  both `crates/rheo-cli/src/ask.rs` and `crates/rheo-serve/src/lib.rs` through
  this single kernel (identical results across CLI, MCP, and HTTP by construction).
  Falsifier: parity test runs the same 5 inputs through `evaluate` and verifies
  matching `kind`, `status`, and core payload, plus existing `ask`/`serve`/`mcp`
  tests stay green.

- `[x]` **V20.5 — Direct preview synthesis from `ObservedSignature` + `code_form`.**
  Add `synthesize_preview_patch(sig, spec) -> Option<SynthesizedPreview>` in
  `crates/rheo-host/src/holon_router/signature.rs` producing a concrete,
  contract-preserving preview patch (keeping `pub`/`async`/`ReturnEffect`) plus
  derived self-verification unit tests for `lookup_or_compute_cache` and
  `bounded_retry_loop` (read-only preview; never silently mutates files). Wire
  into `UnsolvedTaskDiagnosis`, `ask.rs`, and `mcp.rs`.
  Falsifier: test on `"add data caching to query method in SQL.rs"` emits a
  real preview wrapper preserving `pub async fn query` + `Result<Vec<String>, DbError>`,
  bypassing cache on `Err`, with derived unit tests and explicit mutability note.
