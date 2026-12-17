# Tasks — Rheo architectural elegance

> **Fresh list, 2026-12-17.** The completed testing-planner, Phase 2, and
> Phase 3 task record and measurements are archived at
> [`docs/archive/tasks-2026-12-16-testing-planner.md`](./docs/archive/tasks-2026-12-16-testing-planner.md).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Architectural elegance checklist

- [x] **E1 — One shared turn pipeline.** Move prompt classification, attachment/
  scope resolution, library/model selection, routing, and response shaping into
  one `rheo-host` turn API returning one typed `TurnOutcome`; CLI, MCP, and OpenAI
  service become renderers only and `rheo-serve` stops self-spawning `rheo`.
  *Falsifier:* a surface adds a route/scope rule the others do not share; a
  normal service turn requires locating the CLI binary.
  *Landed slice (2026-12-17):* shared structured-to-text response shaping moved
  from `rheo-serve` into `rheo_host::turn` (`direct_value_text`,
  `document_report_text`), declared soft answers share one text/JSON renderer
  (`soft_declared_text`/`soft_declared_json`) with tier `Declared`, and one
  typed `TurnOutcome` (`TurnStatus`, `plugin_api::Tier`, text, receipt, one
  `render`) now carries the shared declared-answer outcome and both CLI and
  service render it. Shared path discovery covers lexicons and packs. Fixed
  `rheo` trace fd capture leaking saved stdout/stderr fds into spawned
  `serve run` daemons (`FD_CLOEXEC`), which hung callers capturing
  `rheo serve start` output. Falsifier test: with `RHEO_BIN` pointing at a
  missing binary, the service still answers calculation and soft-assertion
  turns; a JSON-directive turn parses as JSON. **Explicit E1 scope boundary
  (2026-12-17):** E1 governs the normal
  turn pipeline (classification, soft assertions, scope/document attachment,
  writing, exact answers, JSON-directive response shaping). CLI-only operations
  whose implementation lives in the `rheo` binary — `report`, `check` (file and
  attached), codegen/update-function (`run_cli_ask`), spec generation, profile
  answers, image assessment, and prompt-only inquiry — remain explicitly
  delegated self-spawn boundaries in `rheo-serve`; they are out of E1 scope and
  keep their own integration tests. Reader-mode prose uses the separate
  `rheo-read` sidecar and falls back to `rheo_binary()` only when no sidecar is
  available. `rheo_binary()` documents both boundaries.

- [x] **E2 — Surface parity gate.** Add a portable prompt matrix exercised
  through CLI, MCP, and `/v1/chat/completions`, comparing normalized outcomes
  (status, refusal code, answer/body, citations) including JSON-only-on-request,
  attachment scope, writing, and soft-assertion turns.
  *Falsifier:* one surface returns JSON for a prose prompt or a different
  refusal/answer shape while the parity gate stays green.
  *Landed slice (2026-12-17):* `crates/rheo-cli/tests/surface_parity.rs` runs
  plain, JSON-directive, and soft-assertion prompts across CLI, stdio MCP, and
  OpenAI service. The soft-assertion divergence is closed: all three now answer
  through the shared `rheo_host::turn::{soft_declared_text,soft_declared_json}`
  renderers with tier `Declared` (CLI/MCP also answer a bare declaration/yes-no
  prompt without a source, matching the service). A grounded writing prompt now
  runs on all three surfaces using the authored `models/` copied into scratch.
  The attachment-scope turn uploads a Markdown glossary and checks all three
  surfaces answer in prose, cite the attachment, and keep the term in scope.

- [x] **E3 — One verified model snapshot.** Compile shape, domain, structural,
  guide, learning-ledger projection, and form admissions into one
  `CompiledModelSnapshot` with one canonical digest; `rheo model verify` verifies
  every layer and every answer/receipt reports the same snapshot digest.
  *Falsifier:* a guide/structural edit changes answers without changing the
  reported digest; `model verify` passes a corrupt guide/structural layer.
  *Landed slice (2026-12-17):* `CompiledModelSnapshot` + `load_snapshot` in
  `form_model.rs` verifies all five layers, admissions/ledger projections, and
  computes one snapshot digest; `model verify` uses it and reports
  `snapshot_digest`/`catalog_digest`/layer metadata; guide/structural corruption
  refuses. The `model_snapshot` field now pins on CLI/MCP JSON answers, writing
  and domain receipts, service JSON/SSE completions, and the pacman demo; the
  digest matches `model verify` and is omitted deterministically when no local
  layer exists.

- [x] **E4 — Shared finding/span/tier/refusal vocabulary and ledger taxonomy.**
  Consolidate `Finding`, `Span`, `Tier`, and `Refusal` across domain, prose,
  code, and document forms; classify stores explicitly as evidence/learning
  ledgers versus disposable indexes, caches, and session logs.
  *Falsifier:* a new finding producer invents a parallel span/tier/refusal form;
  a disposable cache is treated as an authoritative ledger.
  *Audit (2026-12-17):* distinct types/tables identified in
  `host::{finding::Finding,domain::ClaimSpan}`, `form_document::DocumentFinding`,
  `read::query::reply::{Row,Witness}`, `effect::Envelope`/`ResponseTier`, with
  five separate tier encodings. Authoritative stores: reasoner evidence ledger,
  host learning ledger, shape/domain models + manifests/receipts. Derived:
  reader ask/index/graph/knowledge caches; library `ledger.json` (index);
  session manifests, clarify JSONL, trace logs, witness/cut certificates.
  *Landed slice (2026-12-17):* `plugin_api::tier::Tier` is the canonical tier
  table (labels, titles, parsing); response/reason/reader/form/host/CLI tier
  spellings route through it and a cross-crate falsifier covers label/parse
  agreement. `plugin_api::{Span, Refusal}` are the shared provenance-span and
  named-refusal records; `ClaimSpan` is the shared `Span`, `rheo-code`
  transform refusals use the shared `Refusal`, and `rheo-core::finding::Finding`
  is the one finding identity record. `docs/architecture-stores.md` classifies
  evidence/learning ledgers, derived caches/indexes, and session/log stores.

- [x] **E5 — Split pure host logic from host I/O.** Extract pure model/form/
  finding/derivation logic out of `rheo-host` into a dependency-clean core
  module/crate family; `rheo-host` owns filesystem, process, session, and
  runtime policy only.
  *Falsifier:* a pure law or form compiler cannot be used without host filesystem
  or process dependencies; `rheo-reason` gains I/O dependencies.
  *Landed slice (2026-12-17):* new dependency-clean `rheo-core` crate owns the
  pure soft-fact, sentence-improvement, answer-reflection, shape-scheme,
  canonical-JSON/content-digest, and finding-identity laws; `rheo-host`
  re-exports them so callers keep the same paths and retains filesystem,
  process, session, and store I/O. No I/O dependency enters `rheo-core` or
  `rheo-reason`.

- [x] **E6 — Adapter thinness and plugin boundary.** Audit language adapters
  (`rheo-ts`, `rheo-py`, `rheo-rust`, `rheo-go`, `rheo-wgsl`) for duplicated
  core spec/contract/rewrite laws and move language-independent laws upward;
  keep `rheo-read` free of application plugin dispatch.
  *Falsifier:* a language adapter owns a law already defined in `rheo-reason`;
  adding a plugin capability changes the reader crate.
  *Audit (2026-12-17):* top extraction candidates are duplicated
  `spell_argmin_key`/`unparen` in TS/Py, clause-level digit-count/code-fence
  compensation, composed-device synthesis loops (`synth_composed` in all three
  emitters), delimiter/identifier/reindent helpers, and per-adapter comment/
  normalization scanners. `rheo-read` directly dispatches
  `plugin-calc`/`plugin-linalg`/`plugin-lp`/`plugin-formalities` in
  `plugin.rs`, `query/mod.rs`, `cli.rs`, `ops.rs`, `query/consistency.rs`.
  *Landed slice (2026-12-17):* `rheo_reason::adapter::{strip_outer_parens,
  spell_argmin_key, digit_count_owner}` owns the duplicated TS/Py argmin
  spelling, single outer-paren stripping, and digit-count clause parsing; Rust
  tests pass (reason/ts/py). The reader core now has no application plugin
  dependency: `rheo-read-plugins` owns the formality/math plugin composition
  and the `rheo-read` binary, `rheo-read` installs defaults through one factory,
  and the prose numeric audit moved to neutral `rheo-prose-audit` (re-exported
  by `plugin-lp`).

- [x] **E7 — Centralize path/env/hash helpers and remove machine-specific
  defaults.** One helper module for lexicons, model dirs, cache/state dirs, and
  content hashes; replace hardcoded machine paths in runtime code and tests with
  configuration/root-relative resolution.
  *Falsifier:* two crates disagree on lexicon/cache/model resolution or hash
  spelling; a runtime default names one user's filesystem path.
  *Landed slice (2026-12-17):* `plugin-api::paths` owns XDG cache/state roots
  (host documents, reader ask cache, service state now share it);
  `rheo-host::paths` owns shared lexicon discovery for CLI and service;
  `rheo-reason::canonical::fnv1a64` delegates to `plugin-api::fnv1a64`, and
  serve/lint use the shared hash. Vision model/projector defaults now require
  `RHEO_VISION_*` env vars; `setsid`/`bwrap` resolve from `PATH` (or env);
  hardcoded test corpus paths resolve from env/workspace roots and skip when
  absent.

## Measurements

- (2026-12-17) `plugin-api` path-root test passes; clippy clean with
  `-D warnings` across `plugin-api`, `rheo-reason`, `rheo-host`, `rheo-serve`,
  `rheo-cli`, `rheo-ts`, `rheo-py`, `rheo-lint`, `rheo-read`.
- Soft-assertion parity passes across CLI/MCP/service with `Declared` tier;
  `rheo-host` soft tests 9 pass; CLI ask integration 52 pass.
- Surface parity matrix passes with plain/JSON/soft/writing/attachment turns;
  tier vocabulary 3 pass; model snapshot receipts 2 pass; `rheo_host::turn` 1
  pass; `rheo_reason::adapter` 4 pass; `model verify` reports snapshot digest.
- Surface parity test passes; `rheo-host::form_model` snapshot tests 4 pass;
  `rheo-reason::adapter` extraction tests 4 pass; serve integration 67 pass;
  reason/ts/py tests pass (ts 143, py 55); `rheo-lint` 35 pass.
- Normal service turn passes with `RHEO_BIN` missing (`cargo test -p rheo-serve
  --test serve a_normal_turn_does_not_require_the_cli_binary`); surface parity
  passes after the reader-plugin split.
- `rheo-read` lib 283 pass (2 ignored); `rheo-read-plugins` calc/linalg/optimize/
  behaviour/review/prose_compact/query/contract pass; `rheo-prose-audit` 29
  pass; `plugin-api` vocabulary test pass; `plugin-lp` pass; service no-CLI
  normal-turn test pass; `cargo clippy --all-targets -D warnings` clean across
  touched crates (`plugin-api`, `rheo-core`, `rheo-prose-audit`, `plugin-lp`,
  `rheo-code`, `rheo-host`, `rheo-read`, `rheo-read-plugins`, `rheo-cli`,
  `rheo-serve`).
