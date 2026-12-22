# Tasks — Rheo

> **Fresh list, 2026-12-21.** The previous completed V13 list is archived at
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md).
> Older archives: [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md),
> [`docs/archive/tasks-2026-12-19-v3.md`](./docs/archive/tasks-2026-12-19-v3.md).
>
> **V13 summary.** V13 landed the epistemic privacy membrane (hashed query
> keys, abstract unresolved signatures, allowlisted shared surfaces, blind HMAC
> provenance, typed `Scope`, `PrivateStore`, deterministic abstraction gate,
> `k ≥ 2` LGG staging pool), blinded `episodes.jsonl` across MCP/serve/CLI,
> structural `extract_usage()` deltas, stopword/copula-filtered demand cues,
> counterfactual ablation/decay, bounded `rheo train promote`, Data-register
> `insights`/`suggested_follow_ups`, legacy `covered_by` witness compat, and
> trailing-shape fallback regressions (`bbd7ae17`, `22257782`, `7dbdc1a6`,
> `7c096647`).
>
> **V14 premise — One holomovement, tight unification (inspired by Bohm & Hiley, *The Undivided Universe*).**
> V13 built the privacy and active-learning primitives, but the live engine
> still has split plumbing:
> - `privacy.rs` is a 2,060-line catch-all holding crypto, private episodes, `episodes.jsonl`, staging, and ablation.
> - Live `models/episodes.jsonl` rows carry `"active_forms": []` and verb-only `demand_sig`.
> - `load_snapshot` takes ~6.5s (and `ask` runs it twice: ~13s before reading a page); `learning-ledger.rheom` is 29 MB (16.4 MB embedded projection snapshots).
> - `ask` and `rheo-serve` still dispatch through an `if/else` waterfall instead of one whole-context router guided by higher-order forms.
> - `"What does a kidney do in 3 paragraphs?"` returned *Children of Dune* / *Sacred Mushroom* as `[Observed]` `yes` and echoed `"What does kidney paragraphs??"` in follow-ups.
>
> V14 turns those separate primitives into one fast, resident, self-revising
> holomovement: enfoldment and unfoldment as one cycle (§15.3), higher-order
> forms sweeping in lower choices (§15.11), active form over magnitude (§3.2),
> non-commuting operator chains (§15.7), and `"inclinate"` suspension before
> emitting weak or ungrounded answers (§15.12).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Phase 1 — Structural Unification & Resident Core (V14.1)

- `[x]` **V14.1a — Split `crates/rheo-host/src/privacy.rs` into focused submodules.**
  Break the 2,060-line monolith into `crates/rheo-host/src/privacy/{mod.rs, crypto.rs, scope.rs, episode.rs, staging.rs, utility.rs, scrub.rs}` keeping the exact public facade re-exported from `rheo_host::privacy`. Falsifier: `cargo test -p rheo-host --lib privacy` passes with zero broken callers and clippy clean.

- `[x]` **V14.1b — Resident stamp-keyed `CompiledModelSnapshot` cache.**
  Cache the verified snapshot in memory inside `crates/rheo-host/src/form_model.rs` keyed by canonical model dir + layer file `(present, len, mtime_nanos)` stamps. Invalidate automatically on any file change. Eliminates repeated multi-second ledger/holon verification inside a single `ask` and across `rheo-serve`/MCP requests. Falsifier: repeated `load_snapshot(Some(&dir))` calls in the same process run in `< 5ms` warm (measured with `time`/instant) and invalidate immediately when any layer file is mutated.

- `[x]` **V14.1c — Compact superseded projection snapshots in `learning-ledger.rheom`.**
  Keep only the latest `Projection` event per layer when compacting/scrubbing (preserving full `fold_shape_model` / `fold_domain_model` / `fold_holon_projection` reconstruction invariants), and expose `rheo model compact`. Falsifier: live `learning-ledger.rheom` shrinks significantly while `rheo model verify` passes and reconstruction tests stay green.

## Phase 2 — Whole-Context Router (End the Waterfall) (V14.2)

- `[x]` **V14.2a — Canonical prompt normalization once at entry.**
  Strip trailing writing-shape suffixes (`in N paragraphs`, etc.) and directives (`respond in json`) into a typed `NormalizedPrompt { raw, canonical, requested_shape, requested_count, wants_json }` shared by CLI, MCP, and `rheo-serve`. Falsifier: `"What does a kidney do in 3 paragraphs?"` yields `canonical == "What does a kidney do?"`, `requested_shape == Some("paragraph")`, `requested_count == Some(3)`.

- `[x]` **V14.2b — Unified candidate surface scoring.**
  Replace ad-hoc `writing_answer` → `discourse_answer` → `library` fallthrough with one whole-context scorer (`SurfaceProposal { surface, score, reason, active_forms }`) so domain/library questions never crash inside `writing` when no explicit write cue (`write`/`generate`/`draft`) or matching domain finding exists. Falsifier: `"What does a kidney do in 3 paragraphs?"` selects the question/library surface directly (never `writing`), with zero `writing:` error and fast warm serve latency.

## Phase 3 — The `"inclinate"` Question-Act Fit Gate (V14.3)

- `[x]` **V14.3a — Predicate/mechanism alignment for `what does X do` / `how does X work` / `what is X`.**
  Before emitting `yes: N witness(es)` as `[Observed]`, check whether candidate passages actually carry a mechanism/function/definition clause about the subject `X` (not incidental mentions in fiction, etymology, or OCR noise). Suspend with `Unknown(missing_mechanism)` and suggest concrete next actions when none match. Falsifier: kidney query with only *Children of Dune* / *Sacred Mushroom* / unrelated fragments abstains with `Unknown` (never cites fiction as `yes`); with a physiology fixture it cites the exact mechanism clause.

## Phase 4 — Real Active Episodes & 1-Shot Operator Chains (V14.4)

- `[x]` **V14.4a — Populate real `active_forms`, `demand_slots`, and structured `demand_sig` on every episode.**
  Stop emitting `"active_forms": []` and verb-only `demand_sig` in MCP, CLI, and `rheo-serve`. Derive demand from the canonical prompt / tool act and record active form IDs without leaking raw text, paths, or private identifiers. Falsifier: live `episodes.jsonl` records non-empty `active_forms` on relevant queries and distinct structural `demand_sig` values while leaking zero sentinel strings.

- `[x]` **V14.4b — Non-commuting 1-shot operator chains (`op₁ → op₂ → ...`).**
  Represent learned procedures and repairs as ordered algebraic chains where order matters (`Verify → Heal ≠ Heal → Verify`). Store 1-shot chains immediately inside `Scope::Session(party)` (reusable on turn 2 by that party), and hold blinded operator chains in staging until `k ≥ 2` independent parties promote the LGG common core to `Shared`. Falsifier: session A records a 1-shot chain and reuses it on turn 2; session B cannot see it until a second independent party corroborates it, with zero identifier leakage.

## Phase 5 — Super-Implicate Guidance & Live Feedback Loop (V14.5)

- `[x]` **V14.5a — Super-implicate guidance without boilerplate.**
  Update `crates/rheo-host/src/guidance.rs` to use the canonical normalized question (never raw trailing-shape text like `"What does kidney paragraphs??"`), prefer real `FormGraph`/latent gaps/`AbductiveProbes`/code-contract gaps, and **omit** generic fallback filler when no concrete insight or probe exists. Falsifier: guidance on `"What does a kidney do in 3 paragraphs?"` has zero `"paragraphs"` leakage and zero filler strings; guidance with real latent forms/hints emits exact grounded probes.

- `[x]` **V14.5b — Higher-order constraint feedback & live decay.**
  Wire verified lower failures directly into `FormGraph` retraction / `record_form_ablation` (off hot read path or bounded inline on write/verify failures) so negative outcomes actually decay ineffective forms without requiring manual `train promote`. Falsifier: ablating or failing a causal form updates the active set on the next call and records a witness in the ledger.
