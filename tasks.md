# Tasks — Rheo

> **Fresh list, 2026-12-22 (V26).** Previous V21–V25 list is archived at
> [`docs/archive/tasks-2026-12-22-v25.md`](./docs/archive/tasks-2026-12-22-v25.md).
> Older archives: [`docs/archive/tasks-2026-12-22-v20.md`](./docs/archive/tasks-2026-12-22-v20.md),
> [`docs/archive/tasks-2026-12-22-v17.md`](./docs/archive/tasks-2026-12-22-v17.md),
> [`docs/archive/tasks-2026-12-21-v16.md`](./docs/archive/tasks-2026-12-21-v16.md),
> [`docs/archive/tasks-2026-12-21-v15.md`](./docs/archive/tasks-2026-12-21-v15.md),
> [`docs/archive/tasks-2026-12-21-v14.md`](./docs/archive/tasks-2026-12-21-v14.md),
> [`docs/archive/tasks-2026-12-21-v13.md`](./docs/archive/tasks-2026-12-21-v13.md),
> [`docs/archive/tasks-2026-12-21-v12.md`](./docs/archive/tasks-2026-12-21-v12.md).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## V26 Rationale — TransformField (implicate order as transformation algebra)

Reboot context so this direction stays anchored to both *The Undivided Universe*
(Bohm & Hiley, Ch. 3–6, 14–15) and this codebase's measured reality:

### Why V26 exists

1. **Reuse what already exists; close the real split.**
   `crates/rheo-reason/src/field.rs` already owns `Cell`, `Scope`, `Support`,
   `FieldEvent::{Observe, Admit, Enfold, Retract}`, `Field::replay`,
   `retract_cascade`, `CounterfactualReceipt`, and `Witness`.
   `crates/rheo-reason/src/order.rs` already owns `DistinctionGrid`,
   `highest`, and `build_lattice`. The real architectural fracture is not a
   missing `Fold` type—it is the split between `field.rs` (event-sourced cells),
   `order.rs`/`higher_form.rs` (static prefix-tree LGG), `cross_order.rs`
   (Spec↔Core bridge), and `rheo-host::holon_ledger.rs` (which still persists
   full `serde_json::to_value(&pool)` `StagingPool` blobs as
   `LearningEvent::Projection` instead of incremental fold events).
2. **Generator, not enclosure (§15.7).**
   Measured earlier in `docs/brainstorming/2026-11-25-generator-as-implicate-order.md`:
   anti-unification (LGG) finds an *enclosure* (0 valid compressions across
   33 programs / 88 pairs). Bohm & Hiley write `ρ = Σₙ aₙ Tⁿ ρ₀` (§15.7 eq.
   15.5–15.9): the implicate order is an algebra of iterated, generally
   non-commuting **transformations `T`** plus multiplicities `aₙ` and explicit
   `residual`. Keep `order::highest` as structural alignment proposing `T`,
   not the storage authority.
3. **Interference and irreversible narrowing, not flat mixtures (§15.7, §5.2).**
   A flat `Frontier` set is a classical mixed state (`Σ Pᵢ`), not superposition.
   Operate on `(derivation_path, context_constraint)` pairs so incompatible
   constraints **cancel destructively** before commitment (left/right ideal
   analogy). After real oracle/environment interaction, narrow unchosen paths
   irreversibly into `Inactive` (kept for audit, barred from active answers
   unless the attested context changes). Separate `Active`, `Interfering`,
   `Inactive`, and `Passive` (caches, summaries, BM25—never causal).
4. **Non-commutativity and contextuality (§6.5, §15.7).**
   `[T_A, T_B] ≠ 0` whenever supports overlap; commute only on disjoint region
   supports. Every distinction requires an explicit experimental/scope context
   (no context-independent value map `V(A)`).
5. **Dual `PSet` invariance and curvature horizon (§15.10).**
   Treat `e^ρ_i = ∫_{R_i} φ^ρ` as an invariant pairing under dual transforms:
   moving/splitting/inlining regions (`b^j_i`) must preserve the folded
   `Transform` digest, and equivalent semantic transforms (`a^ρ_σ`) must
   preserve region `PSet` relations. Compute contact matrix `C_{ij}` over
   `Transform × Region`: block-diagonal = locally explicate; irreducible cyclic
   cross-region contact = curvature obstruction (`Unknown(horizon)`), never a
   forced flattening.
6. **Active information is form-only (§3.2, §4.2).**
   A `Transform`, connector, or constraint is causal only when its
   counterfactual changes a real projection digest (`CounterfactualReceipt`).
   Multiplicity `aₙ`, frequency, or confidence never override contradiction or
   advisory status. Cost ("low energy") only breaks ties on minimal free
   parameters at equal exactness.
7. **Higher upgrades grounded in §15.11–§15.13 (epistemic humility).**
   - **Dynamic subtlety refinement (`sub-texere`, §15.12):** When a coarser
     net leaves high residual or hits a horizon, suspend action and emit a
     targeted `SubtletyRequest` for one bounded finer layer (capped by
     `MAX_ORDER_LEVEL`).
   - **Suspended-action dry-run (§15.12):** Evaluate candidate `T` compositions
     in a virtual fold against the whole field before committing mutations.
   - **Self-revising mirror (§15.13):** Rheo's own `Transform` catalog, clause
     patterns, and admission rules are revisable `Field` cells tagged with
     scope, omissions, and horizon—falsifiable via oracle-gated feedback.
   - **Minimum resolution cutoff (§15.10, §14.6):** Below a fixed span/fuel/
     evidence grain, refuse as `Horizon`/`FuelExhausted` rather than inventing
     infinite precision.
   - **No "final/perfect" mirror (§15.13):** Ship the smallest exact core; let
     real public usage supply falsifiers. Optional LLMs/diffusion models remain
     strictly off-authority proposers (candidate `T`, region cuts, test ideas)—
     never authorities over truth or digests.

### Non-goals for V26 (explicitly deferred)

- No neural/diffusion weights inside the answer, proof, or admission path.
- No unbounded recursion beyond `MAX_ORDER_LEVEL`.
- No cross-user/multi-repo `Transform` federation until a concrete multi-repo
  benchmark exists (tracked below as post-launch `[ ]` V26.9).
- No TS/Go adapter work (still on hold per `AGENTS.md`).

---

## Tasks

### Core foundation (public-launch gate)

- `[x]` **V26.1 — Replace `StagingPool` blob snapshots with incremental `FieldEvent`s.**
  Move `crates/rheo-host/src/holon_ledger.rs` off full
  `serde_json::to_value(&pool)` `LearningEvent::Projection` snapshots so
  `holon_induction` / `holon_kernel` emit incremental `FieldEvent`s replayed
  through `Field::replay`. Keep `shape-staging.rheom` strictly a disposable
  cache.
  *Falsifier:* delete `shape-staging.rheom`, replay `FieldEvent`s, assert
  identical `Field::digest()` and `FormActivity` states; any state with no
  generating event refuses.

- `[x]` **V26.2 — Contextual `Cell` + `PSet` dual invariance law.**
  Require an explicit `Arrangement`/scope context on `TransformField` cells
  (no bare context-free assertions). Add paired refactor tests over Rust:
  region transform (move/split/merge function across files) preserves the
  folded `Transform` digest; field transform (equivalent semantic rewrite or
  alias renaming) preserves region `PSet` relations.
  *Falsifier:* a pure layout move changes the folded digest, or a
  non-equivalent edit leaves it unchanged.

- `[x]` **V26.3 — Interference pruning & irreversible narrowing (`Active` / `Interfering` / `Inactive` / `Passive`).**
  Replace flat `Frontier` bags with `(derivation_path, context_constraint)`
  pairs that cancel jointly under mutual exclusion before unfolding/codegen.
  After oracle/compiler/test narrowing, move eliminated branches to `Inactive`
  (audited, excluded from active answers unless attested context digest
  changes). Explicitly tag caches/summaries/BM25 as `Passive` (non-causal).
  *Falsifier:* two mutually exclusive constraints persist as a frontier instead
  of cancelling; an oracle-eliminated branch influences a subsequent answer
  with an unchanged source/environment digest; a `Passive` item alters a causal
  receipt.

- `[x]` **V26.4 — Non-commutative `Transform` + exact generator certificate (`ρ = Σ aₙ Tⁿ ρ₀ + residual`).**
  Introduce a typed, non-commutative `Transform` over `FieldEvent`s with
  explicit ordered composition `T_A ∘ T_B` on overlapping supports (`[T_A, T_B] = 0`
  only when region supports are disjoint). Use `order::highest` to propose `T`;
  admit only when exact replay reproduces `Field::digest()` with explicit
  multiplicity `aₙ` (compaction only, never truth weight) and `residual`.
  Optional LP/ILP selects `(aₙ, residual)` minimizing
  `cost(T) + Σ aₙ + |residual|` under exact closure. Measure first on a
  repetitive/generated domain and a hand-minimized prose control.
  *Falsifier:* any over-/under-generated atom admits; overlapping mutating
  transforms reorder silently; hand-minimized prose reports fake compression
  instead of residual ≈ 100%.

- `[x]` **V26.5 — Contact matrix `C_{ij}` locality & curvature horizon refusal.**
  Compute `C_{ij}` over `Transform × Region`. Reduce disjoint blocks to
  locally explicate independent modules; detect irreducible cyclic cross-region
  contact as a curvature obstruction and stop unfolding with
  `Unknown(horizon)` naming the obstructing cycle.
  *Falsifier:* disjoint modules fail to block-diagonalize; cyclic cross-module
  constraints force a flat answer or hang instead of returning `Unknown(horizon)`
  with the cycle.

### Higher upgrades (adaptive intelligence & humility)

- `[x]` **V26.6 — Suspended-action internal dry-run & Planck resolution cutoff.**
  Generalize edit/plan preview into a bounded suspended-action fold: evaluate
  candidate `T` compositions against the whole attested field, apply
  interference pruning, and commit only coherent plans whose
  `CounterfactualReceipt` is causal. Enforce an explicit minimum span/fuel/
  evidence grain; below it, refuse cleanly as `Horizon` / `FuelExhausted`.
  *Falsifier:* a mutation commits before virtual coherence check; sub-grain
  input fabricates precision instead of refusing by name.

- `[x]` **V26.7 — Dynamic subtlety refinement (`SubtletyRequest`, §15.12).**
  When a `Transform` yields excess residual or hits `Horizon`, emit a typed,
  bounded `SubtletyRequest` naming the exact missing distinction and refine one
  layer deeper within `MAX_ORDER_LEVEL`, gated by oracle replay. Never force a
  coarse net to guess or fall back to similarity/heuristics.
  *Falsifier:* hitting residual threshold guesses instead of emitting
  `SubtletyRequest`; exceeding `MAX_ORDER_LEVEL` truncates silently instead of
  returning `FuelExhausted`.

- `[x]` **V26.8 — Self-revising mirror (revisable engine rules, §15.13).**
  Project Rheo's own `Transform` catalog, clause patterns, and admission rules
  as `Field` cells with explicit scope, omissions, and horizon. Wire verified
  public/dogfood counterexamples to retract and re-enfold failing engine rules
  through the same oracle/change gate (no self-echo, no unverified promotion).
  *Falsifier:* an engine rule survives a verified counterexample targeting it,
  upgrades above `Inferred` without witness, or modifies itself from its own
  generated output.

### Post-launch / deferred

- `[x]` **V26.9 — Federated horizons (multi-repo text-free `Transform` exchange, §15.10).**
  Exchange *only* text-free `Transform`s, `PSet` invariants, and falsifiers
  across separate repos/instances; adopt a foreign `Transform` only after it
  passes the receiving repo's local counterfactual digest check. Blocked on a
  concrete multi-repo benchmark.
  *Falsifier:* raw source text leaks across instances; an unverified foreign
  `Transform` alters a local answer digest.

### Pre-existing carry-over

- `[x]` **V26.0 — Triage the 2 unrelated `rheo-read` reply support-gate test failures**
  noted in V25.3 (see `docs/archive/tasks-2026-12-22-v25.md`) so the workspace
  gate baseline is fully green before V26.1 lands.
  *Falsifier:* `cargo test -p rheo-read` fails without an explicit tracked cause.

---

## V26 Receipt — TransformField landed on `v26`

All V26 tasks landed as additive, bounded engine modules with falsifier tests
(no neural/diffusion weights in the authority path; no TS/Go changes):

- **V26.0** — `crates/rheo-read` support-gate tests updated to a genuinely
  unsupported sentence; `cargo test -p rheo-read --lib` green (303 passed, 2 ignored).
- **V26.1** — `crates/rheo-host/src/holon_ledger.rs`: `LearningEvent::Field` stores
  incremental per-record `FieldEvent`s (JSON cell encoding), replayed through
  `Field::replay`; legacy Projection replay retained as fallback. Tests:
  `v20_3_deletes_staging_and_replays_identically_from_ledger`,
  `v26_1_second_source_appends_only_changed_field_events`.
- **V26.2** — `crates/rheo-reason/src/transform_field.rs`: `Arrangement`, `PSet`,
  `TransformField`, `folded_digest`, `region_transform`,
  `preserves_pset_relations`; paired Rust refactor tests in
  `tests/transform_field.rs`.
- **V26.3** — `crates/rheo-reason/src/interference.rs`: `CandidatePath`,
  `InterferenceField`, `Resolution` with `Active`/`Interfering`/`Inactive`/
  `Passive`; oracle `narrow` is irreversible until context digest changes.
- **V26.4** — `crates/rheo-reason/src/generator.rs`: non-commutative `Transform`,
  ordered `Composition`, `GeneratorCertificate` with exact multiset + replay
  digest verification, generated-domain compression and hand-minimized prose
  residual control tests.
- **V26.5** — `crates/rheo-reason/src/contact.rs`: `ContactMatrix`,
  `Locality::{Explicate,Curvature}`; disjoint blocks vs named cycle horizon.
- **V26.6** — `crates/rheo-reason/src/dry_run.rs`: suspended-action `dry_run`,
  `commit_dry_run` causal+coherent gate, `ResolutionGrain` with `Horizon` /
  `FuelExhausted` refusals.
- **V26.7** — `crates/rheo-reason/src/subtlety.rs`: bounded `SubtletyRequest`
  from residual/horizon, `MAX_ORDER_LEVEL` exhaustion refusal, oracle replay
  `admit_refinement`.
- **V26.8** — `crates/rheo-reason/src/mirror.rs`: `SelfRevisingMirror` projects
  engine rules as `Inferred` field cells with scope/omissions/horizon;
  verified public/dogfood counterexamples retract and re-enfold; self-generated
  and unverified witnesses are refused.
- **V26.9** — `crates/rheo-reason/src/federation.rs`: text-free
  `TransformBundle` exchange and `adopt_foreign` local oracle + counterfactual
  digest gate; bounded two-instance test witness (production multi-repo
  rollout remains deferred).
