### Verdict

**Yes — the envelope-projected flat `ResponseKind` table in `rheo-persona` is the right seam for 11.1–11.6.** Making the response catalog a `ComplexProgram` pack from the start is the wrong abstraction today for four source-verified reasons, **provided three concrete gaps between decision 0201 and the current `rheo-effect` types are fixed before 11.1/11.2.**

---

### 1. Why the flat `ResponseKind` table beats `ComplexProgram` for 11.1–11.6

1. **`ComplexProgram` is a fixed multi-domain proof pack, not a prioritized dispatch table.**
   - [`ComplexProgram`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L130-L167) hardcodes one 7-sort `.rhl` header and 16 proof/contradiction rules in [`ComplexProgram::program`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L779-L809), and [`ComplexProgram::evaluate`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L830-L833) re-parses and closes the full `.rhl` text on every call.
   - Datalog computes an unordered set-valued least fixpoint with no negative heads and no defaults ([`docs/whitepaper.md`](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L372), [L409-L415](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L409-L415)). Modeling first-match priority selection inside Datalog either forces explicit pairwise negative-guard stratification across closed predicates or still requires a Rust post-selector on top.
   - Even [`DomainPack`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/domain_pack.rs#L132-L136) caps declared relations at arity `1..=3` ([`domain_pack.rs`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/domain_pack.rs#L218)), so a 5-axis guard `(intent, status, basis, has_next, frame)` does not fit without reification.

2. **Crate layering and compile boundaries stay clean.**
   - [`rheo-effect/Cargo.toml`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/Cargo.toml#L6-L7) depends only on `plugin-api`, and [`personality-plugin/Cargo.toml`](file:///tmp/opencode/rheo-crossowner/crates/personality-plugin/Cargo.toml#L9-L11) depends only on `plugin-formalities` and `plugin-api`.
   - `rheo-persona` depending only on `rheo-effect` (plus `plugin-formalities`) keeps `rheo-reason` out of the response-projection layer, matches the existing declarative catalog pattern in [`PageCatalog`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L319-L408) (load-time uniqueness + typed hole checks + named refusal on miss), and aligns with [`docs/whitepaper.md`](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L329-L334) (*"A dispatch table is one law and a row table"*).

3. **Epistemic boundary: projection vs. ledger.**
   - [`docs/philosophy.md`](file:///tmp/opencode/rheo-crossowner/docs/philosophy.md#L197-L199) separates *Projection* (view over retained state) from *Evidence* (provenance ledger). Putting acts, templates, and `Evaluate(Stance)` into `ComplexProgram` mixes stylistic rendering policy into the truth complex that mints spans and `.rheom` certificates—working directly against 0201's core invariant that stance and act tokens never enter the ledger ([`0201-smart-personality.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L52-L62), [L87-L89](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L87-L89)).
   - Note that 11.7 ([`0203-pragmatic-goal-precondition.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0203-pragmatic-goal-precondition.md#L19-L30), [L65-L71](file:///tmp/opencode/rheo-crossowner/docs/decisions/0203-pragmatic-goal-precondition.md#L65-L71)) does **not** contradict this split: `DomainPack` computes `admissible(action, goal)` inside `rheo-reason` and writes the answer + citations into `Envelope`; `rheo-persona` still only projects that `Envelope`.

---

### 2. Three concrete seam gaps to fix in 11.1–11.2 (verified against the code)

Decision 0201 assumes fields on `Envelope` and guard semantics that do not match the current code:

1. **`Basis` has no `Inferred` variant — provenance ≠ epistemic tier.**
   - 0201 defines `Act::Derive` as `"basis: Inferred"` and guards the `inference` row on `ok, inferred basis` ([`0201-smart-personality.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L71), [L128](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L128)).
   - In [`crates/rheo-effect/src/lib.rs`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L698-L718), `Basis` is **source attribution** (`Declared | Book | Library | Explicit | Attested | External | None`). Epistemic tier (`Observed | Inferred | Predicted | Hypothesized | Hypothetical`) lives in [`crates/rheo-reason/src/complex.rs`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/complex.rs#L15-L26), not on `Envelope`.
   - **Fix in 11.1:** Carry a closed epistemic/support tier on `Envelope` (or `ResponseContext`) separately from `Basis`, rather than overloading `Basis` with `Inferred`.

2. **`Intent`, `Next`, and `personality-plugin` do not yet line up with 0201's catalog.**
   - [`rheo_effect::Intent`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/request.rs#L77-L90) has no `Profile` or `Courtesy` variant (required by the `profile` and `courtesy` rows at [`0201-smart-personality.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L131-L132)).
   - [`personality_plugin::respond`](file:///tmp/opencode/rheo-crossowner/crates/personality-plugin/src/lib.rs#L82-L96) returns a bespoke `PluginAnswer` JSON (`"status":"answer","kind":"personality"`) instead of an [`Envelope`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L906-L916), and [`rheo-serve`](file:///tmp/opencode/rheo-crossowner/crates/rheo-serve/src/lib.rs#L5280-L5282) extracts raw `.text` directly. For 11.6 profile parity, `personality-plugin` must construct an `Envelope::rows(None, Basis::Declared, vec![row("answer", ...)])` (matching [`0179-answer-body.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0179-answer-body.md#L31-L49) and [`ENVELOPE_KEYS`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L844-L852)).
   - [`Next`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L875-L901) immediately erases the difference between `Next::command` and `Next::question` into `Vec<String>`, and [`Envelope::unknown`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L1022-L1028) drops `body` to empty rows while [`SpecResolution::Clarify`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/request.rs#L503-L507) lives outside `Envelope`. Retaining a typed `Next` item kind (`Command | Question | Choice`) lets `Solicit` vs. `Clarify` render cleanly without guessing from raw strings.
   - Similarly, 0201's `{answer}` slot ([`0201-smart-personality.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L101)) must be extracted explicitly across all three [`Body`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L779-L783) variants (`Rows` via `rows[0].detail`, `Artifact`, `Plan`), while keeping [`realize.rs`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/realize.rs#L90-L204) as the upstream proof-sentence producer rather than a second competing renderer.

3. **0201's default table already has a shadowing bug under declared-order first-match.**
   - In [`0201-smart-personality.md`](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L111) and [L124-L133](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L124-L133), row 1 (`answer`: `ok`, any basis) unconditionally shadows row 2 (`answer_with_next`: `ok`, `has_next`) and row 3 (`inference`: `ok`, inferred basis).
   - **Fix in 11.2 (also makes a future lift lossless):** Represent `Guard` as closed predicate data (never Rust closures) and enforce **disjoint guards (no shadowed/dead rows)** at catalog load time—the exact discipline of [`PageCatalog::new`](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L325-L408) and the dead-branch rejection in [`rheo-reason/src/table.rs`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/table.rs#L1-L23). Disjoint guards make the flat table **order-independent**, so lifting rows to `.rhl` facts later preserves semantics 1:1.

---

### 3. The first concrete falsifier that forces lifting `ResponseKind` into `ComplexProgram`

The flat table holds as long as response selection is a **stateless, single-envelope lookup** over a closed product `(intent, status, tier, basis, has_next, frame)` with no cross-surface proof obligations.

**First concrete falsifier (normative policy audit / two-span contradiction over the response catalog):**

> **A host policy or workspace doc (`personality.md` or a domain policy document) states a normative response constraint** — for example, *"under `Frame::Repair` or `Status::Refused`, Rheo must never emit `Evaluate` or `Solicit`"* — **and Rheo must prove whether the active `ResponseKind` catalog satisfies or violates it with a two-span receipt (or abduce via [`Knowledge::abduce_unknown`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L457-L475) which missing predicate caused `no_response_kind`).**

Why this is the exact threshold:
- A Rust `&[ResponseKind]` table is opaque to `rheo-reason`: `ComplexProgram` cannot join prose normative claims (`signed` / `declares_*`) against `ResponseKind` rows to derive a contradiction receipt the way [`arch_contradiction`](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L479-L519), [L808](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L808) joins guide claims against `Cargo.toml` facts.
- The **runtime twin** of the same threshold is **multi-turn / multi-envelope relational selection**: the first rule whose act eligibility requires joining across prior turns or multiple envelopes (e.g., *"suppress `Solicit(next)` if the same `next` was already offered or refused in an earlier turn of this session"*, or *"combine an `Observed` document row with a `Declared` session fact that contradicts it to force a `Refuse`/conflict act sequence"*). Implementing joins, history provenance, or conflict resolution inside `rheo-persona` would create a second rule engine in violation of `AGENTS.md` Rule 10 (*"One logic, one algebra"*) and [`docs/philosophy.md`](file:///tmp/opencode/rheo-crossowner/docs/philosophy.md#L198).

When either trigger lands, **only the selection facts (`ResponseKind` guard + act list)** lift into `ComplexProgram` (a clean 1:1 projection if 11.2 keeps guards as closed, disjoint data); slot templates, the Data-register token gate, and text rendering stay in `rheo-persona`.
