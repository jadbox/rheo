# Tasks — Rheo

> **Fresh list, 2026-12-21.** The previous list (V4–V12.16) is archived at
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
> Older V3 archive: [`docs/archive/tasks-2026-12-19-v3.md`](./docs/archive/tasks-2026-12-19-v3.md).
>
> **V12 summary.** V12 added VLM prompt hardening, WGSL `footguns` O(N) scan
> fix, piped-suite `pipefail`, pure Rust `use`-only multi-file edits, dirty
> tracked overlay hints, visible `write` alias for MCP `change`, warm sibling
> worktrees for external relative path deps, bounded deep follow-up hints
> (`HINT_DEEP_SOURCE_BUDGET = 64 KiB`), `grep` explain skip for >400-line
> functions, scoped doc follow-up hints, outside-root path normalization with
> target-repo hints, higher-order form folding (41 higher-order forms, max level
> 3), `--skip-existing` incremental library training, 8 CC BY / PD books, and
> retrieval/boilerplate/linked-list fixes.
>
> **V13 premise — Commander Data intelligence (universal forms, private facts).**
> Rheo learns *structural wisdom* from all MCP, OpenAI (`rheo-serve`), and CLI
> usage while keeping party-specific facts strictly local to the session. One
> typed epistemic membrane separates private episodes from shared shapes: raw
> prompts, paths, symbols, quotes, and single-party structures never cross into
> `shared`; only de-identified, allowlisted, `k ≥ 2`-corroborated (or public)
> LGG forms promote under `Tier::Inferred` and remain subordinate to proof.
>
> **Verified baseline leaks (2026-12-21 audit of code and live `./models/`):**
> - `observe_prompt_participation()` (`crates/rheo-host/src/ledger.rs:903`) writes raw prompts into `query_key` (87 raw queries in live `learning-ledger.rheom`).
> - `record_unresolved()` (`crates/rheo-host/src/ledger.rs:754`) writes raw query tokens (`["kidney"]`, `["physics"]`).
> - `ShapeProvenance.source` stores full book paths/titles and `usage:<path>` (`crates/rheo-host/src/model.rs:1544`).
> - `surface_bindings` stores 2,323 literal tokens including code identifiers (`File::open`, `TcpListener`, `ThreadPool`).
> - Live `query` participation for `"what is a closure in Rust?"` extracted `demand_effects: ["in", "is", "rust"]` and activated unrelated prose forms (`bodies_are_either_in`, `individual_thing_in_nature`).
> - `mcp.rs` only calls `log_usage()` (`~/.cache/rheo/mcp-usage.jsonl`); `rheo-serve` writes nothing back to the ledger; `agent.rs:1858`, `ask.rs:2631`, and `plan.rs:900` pass `model_dir = None` to `record_outcome`.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Phase 1 — Seal Existing Leaks

- `[x]` **V13.1 — Hash-only `query_key` in `observe_prompt_participation`.**
  Replace `format!("query:{}", prompt.trim())` in
  `crates/rheo-host/src/ledger.rs:903` with `format!("query:{}", short_digest(normalized))`
  so raw prompt text never enters `learning-ledger.rheom`. Keep query demand
  signals strictly in typed abstract fields. Falsifier: unit test feeds sentinel
  prompt `"PROJECT_ZEPHYR_SECRET_42"` through `observe_prompt_participation` and
  asserts `0` occurrences in serialized ledger JSON; replay still deduplicates
  identical prompts to the same event ID.

- `[x]` **V13.2 — Structural `unresolved` events without raw tokens.**
  Stop storing raw query tokens in `record_unresolved()`
  (`crates/rheo-host/src/ledger.rs:742-773`). Record only `query_digest`,
  `reason`, `model_id`, and abstract gap signature (e.g.,
  `missing_definition(noun_phrase)`, `unparsed_clause(cue=auxiliary)`).
  Update `rheo model ledger` display accordingly. Falsifier: unit test feeds
  sentinel entity into `record_unresolved` and asserts neither raw token nor
  substring appears in `learning-ledger.rheom`.

- `[x]` **V13.3 — Closed-vocabulary allowlist for shared `surface_bindings`.**
  Gate `ShapeModel::add_surface_binding()` (`crates/rheo-host/src/model.rs:171`)
  and `ShapeModel::verify()` so `shared` models accept only allowlisted cues
  (language keywords, grammar/logic connectives, operators, and declared public
  stdlib symbols). Arbitrary repo identifiers and domain nouns are dropped at
  enfold time. Falsifier: training on a synthetic private file containing
  `AcmeSecretVault::unlock_token` produces `0` `surface_bindings` matching
  `AcmeSecretVault` or `unlock_token`; connectives like `therefore`/`=` survive.

- `[x]` **V13.4 — Blind provenance digests (`source_ref`).**
  Replace raw paths/titles in non-public `ShapeProvenance.source` (including
  `usage:<path>` in `crates/rheo-host/src/model.rs:1544`) with a keyed digest
  `blind:<HMAC-SHA256(local_salt, party_id || source_hash)>` while keeping
  `public:<canon_id>` for verified CC BY / public-domain library entries.
  Ensure local salt lives outside shared model artifacts and git. Falsifier:
  training over `/private/acme/auth.rs` stores no path component, filename, or
  repo name in `shape-model.rheom` or `learning-ledger.rheom`, while identical
  re-runs still dedup by digest.

- `[x]` **V13.5 — Shared-store privacy verifier & migration cleanup.**
  Add `rheo model verify --privacy` (and enforce in `ShapeModel::verify()` /
  `LearningLedger::verify()`) to reject raw prompt prefixes, path separators in
  non-public `source`, and non-allowlisted shared surface tokens. Add a
  one-shot scrub/rebuild command or migration note for existing local
  `./models/learning-ledger.rheom`. Falsifier: `rheo-host` test seeds each leak
  class and asserts `verify()` refuses by named cause; clean migrated `./models/`
  passes.

## Phase 2 — Typed Epistemic Membrane (`Session` vs. `Shared`)

- `[x]` **V13.6 — Typed `Scope { Session(PartyId), Public, Shared }`.**
  Introduce a first-class `Scope` enum across ledger events, shape records, and
  domain records (`crates/rheo-host/src/ledger.rs`, `model.rs`,
  `domain/store.rs`), and register the new stores in
  [`docs/architecture-stores.md`](./docs/architecture-stores.md). Make the
  shared ledger/model API reject `Session`-scoped payloads at compile or gate
  time. Falsifier: unit test proves `Shared` admission refuses any
  `Session`-scoped record and any `DomainModel` concept lacking `Public`
  provenance.

- `[x]` **V13.7 — Party-scoped private episode store.**
  Give MCP (`root::session`), `rheo-serve` (`sessions/<id>`), and CLI sessions
  an isolated, deletable private store holding raw facts, claims, prompts,
  paths, symbol names, quotes, and proofs for that party only. Enforce
  cross-session isolation in read/ask/follow-up paths. Add explicit forget/clear
  support (`session forget`). Falsifier: session A records a private fact;
  session B queries it and gets `Unknown` with `0` leakage; deleting session A
  removes all raw bytes.

- `[x]` **V13.8 — Deterministic abstraction gate.**
  Build one pure, typed enfold filter converting a private episode into a
  blinded structural candidate: alpha-rename entities/symbols to typed slot
  variables (`?entity_0`, `?fn_0`), strip string/numeric literals and quotes,
  replace paths/titles with blind provenance digests, and drop non-allowlisted
  surface tokens. Falsifier: property/unit test runs two lexically disjoint
  private episodes with the same structure and asserts identical canonical
  candidate hashes and `0` surviving source identifiers.

- `[x]` **V13.9 — Blinded staging pool & `k ≥ 2` LGG promotion.**
  Hold single-party blinded candidates in a non-queryable staging bucket keyed
  by canonical structural hash. Promote to `Shared` (`Tier::Inferred`) **only**
  when `k ≥ 2` independent `party_id`s witness the shape (or `1` `Public`
  corpus + `1` session), anti-unified via `rheo_reason::anti_unify::generalize`
  (LGG) with a slot-count / pattern-depth cap to prevent structural
  fingerprinting. Falsifier: one session emitting a unique 10-slot pattern stays
  staged and invisible to other sessions; two independent sessions sharing a
  sub-structure promote only the LGG common core.

## Phase 3 — Unified Active Episode Stream (MCP / OpenAI / CLI)

- `[x]` **V13.10 — One blinded episode emitter across all surfaces.**
  Wire MCP (`crates/rheo-cli/src/mcp.rs`), `rheo-serve`
  (`crates/rheo-serve/src/lib.rs`), and CLI (`ask`, `change`, `review`,
  `generate_code`, `plan`, `agent`) into one episode emitter recording
  `(act, demand_sig, active_form_ids, outcome_status, refusal_code, witness_kind, ms_bucket)`
  with zero args, paths, diffs, or prompts. Resolve explicit `model_dir` in
  `agent.rs:1858`, `ask.rs:2631`, and `plan.rs:900` instead of passing `None`.
  Falsifier: integration tests across MCP, `rheo-serve`, and CLI verify each
  emits one blinded episode with `0` sentinel strings and explicit model dir.

- `[x]` **V13.11 — Learn refusal→fix transition shapes.**
  Pair consecutive same-session events where an act is refused
  (`ambiguous_match`, `missing_snapshot_files`, `compile_red`,
  `broken_link_outside_scope`, `unknown_missing_link`) and a subsequent act
  passes. Encode them as typed repair shapes
  `(precondition_failure, structural_action, postcondition_pass)` routed
  through V13.8–V13.9 so shared wisdom learns *how to recover*, not just what
  passed. Falsifier: replay a `dzog3d`-style trace fixture and verify refusal→fix
  pairs extract cleanly with `0` paths/identifiers and survive `k ≥ 2` promotion.

- `[x]` **V13.12 — Upgrade `extract_usage()` to structural AST/IR deltas.**
  Extend `extract_usage()` (`crates/rheo-host/src/model.rs:1574`) beyond coarse
  `row_kinds` to record delexicalized structural change schemas (e.g.,
  `add_import + symbol_replace(guard_added)`, `prose_section_edit_only`,
  `multi_file_split`) paired with oracle outcome and witness scope. Feed into
  `generalize_usage_shapes()` (`model.rs:1220`). Falsifier: two edits applying
  the same guard-addition refactor on different types/files anti-unify into one
  reusable `change_plan` shape with no surviving type or file names.

## Phase 4 — Signal Quality & Causal Active Learning

- `[x]` **V13.13 — Clean cue/demand extraction in `participation_from_prompt`.**
  Strip stopwords, copulas, and function words from `demand_effects`; require
  typed slots, relations, or content-word/domain cues before activating a form.
  Falsifier: held-out test confirms `"what is a closure in Rust?"` activates
  `0` unrelated philosophy/prose forms (`bodies_are_either_in`,
  `individual_thing_in_nature`) while keeping relevant Rust/code forms active.

- `[x]` **V13.14 — Counterfactual ablation utility & form decay.**
  Credit a shared form only when ablating it changes an outcome, refusal hint,
  or candidate ranking; track causal hit/miss/ablation counts per form in the
  shared ledger and decay zero- or negative-impact forms to `latent`. Keep all
  usage-learned forms `Tier::Inferred` and subordinate to `form_admission.rs`
  and proof/oracle gates. Falsifier: seeded no-op/harmful form decays to
  `latent` after negative ablation while a causal form remains active and
  improves held-out ranking/hint precision.

- `[x]` **V13.15 — Bounded incremental promotion loop.**
  Run staging promotion and decay as a bounded, idempotent step (off the hot
  read/write path or via `rheo train promote --budget-ms N`) with a receipt and
  rollback digest so active learning never regresses MCP `read`/`grep`/`change`
  latency budgets. Falsifier: benchmark confirms `< 5ms` hot-path overhead on
  MCP `read`/`change` and idempotent repeated promotion runs.

## Phase 5 — Commander Data Personality & Proactive Insight

- `[x]` **V13.16 — Commander Data register, grounded insights, and follow-up probes.**
  Extend the existing Data-register response layer
  (`crates/rheo-effect/src/response/catalog.rs`, `frames.rs`, `render.rs`) and
  attach structured optional `insights` and `suggested_follow_ups` fields across
  `rheo-serve`, MCP (`ask`/`review`/`change`), and CLI envelopes:
  - **Voice discipline:** preserve `CONTRACTION_ENABLE = FALSE`, zero filler,
    calm precision, explicit `Observed` vs `Inferred` vs `Unknown` status (no
    sycophancy, no speculation dressed as fact).
  - **Grounded additional insight:** emit 0–2 concise, pertinent observations
    directly related to the question—e.g., relevant structural trade-offs,
    edge-case constraints, contradicting/revising spans, or applicable learned
    shapes—each carrying a source span or `Inferred` form key. Omit when none
    apply (no manufactured filler).
  - **Suggested follow-up questions:** emit 2–3 concrete, falsifiable next
    questions derived from `latent` forms, `AbductiveProbes`, unresolved gaps,
    or neighboring symbols/sections (e.g., checking a boundary condition,
    comparing an alternative law, or verifying an untested invariant).
  - **Strict privacy & abstention:** insights and follow-ups derive solely from
    the active party’s session scope, `Public` corpus, and `Shared` forms—never
    another party’s private facts—and state `Unknown` plus the exact missing
    link when evidence is absent.
  Falsifiers:
  - `rheo-effect --lib response::*` tests confirm Data-register token gate
    rejects contractions/filler while allowing grounded `insight` and
    `follow_up` blocks.
  - `rheo-serve` and `rheo-cli` integration tests verify a technical question
    emits cited/tier-labelled insights and 2–3 relevant follow-up probes, an
    ungrounded question emits `Unknown` without fabricated insight, and a
    sentinel fact from session A never appears in session B’s insights or
    follow-ups.
