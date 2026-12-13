# Proposal — Gratification by Residue: the span is the unit of acceptance

**Status:** rejected by Phase 0 (2026-12-02); **recorded loser**. Phases 1–6
are not built. One measurement survives as a deferred trigger: line laws before
the per-function gate (see *Refinement*). The whitepaper is unchanged; if the
trigger fires, a new proposal starts from that body.

**Target:** `tasks.md` item 1 (the refusal tails, by class), then item 4 (the
optimizer's remaining churn). A companion decision paper is written only after
Phase 0 reproduces.

**One line:** the unit of acceptance is the **span**, not the artifact; a span
the reader cannot represent is a **frozen residue**, not a veto on the rest.

**Gratification** here is the artifact-level distance to canonical form. This
proposal *defers* it: a non-zero residue is accepted when every move has a
span-level proof.

## 0. Summary

- Rheo's gates are still whole-artifact: a body must explain, project, and
  synthesize before any law runs; prose must re-extract to a zero ledger diff.
  One unreadable span refuses an artifact that is otherwise movable.
- The law proposed here is not a new solver. It is a change of the **unit of
  proof**: each move is a span patch with its own witness, and an unreadable
  span is kept byte-exact and named. The artifact is `partial`, not `refused`.
- The answer path does not move. `check` and `ask` refuse a frozen span by
  name; `audit` keeps it as `Unknown`, labelled `unparsed`. Only proposal paths
  (`simplify`, `plan`, `fill`) carry one.
- A frozen span can also be **lifted**: a higher-order reading (a definition, a
  contract, a composition) that makes it lawful. The lift is attested, not
  guessed, and it discharges the residue.
- Phase 0 is a probe with a stop rule. If the known refusals are naming and
  declaration laws rather than unreadable spans, the law never fires and is
  recorded as a loser instead of built.

## 1. The defect

Three code paths gate the whole artifact before the local laws:

| path | gate | site |
| --- | --- | --- |
| Rust | `explain_function` → `project_prose` → `synth_with` → **then** the ten line laws | `crates/rheo-host/src/update.rs` `optimize_file_with` |
| TypeScript | `explain_slice` → `project_prose` → `ts_synth` → **then** the source laws | `crates/rheo-host/src/update.rs` `optimize_ts_with` |
| Python | `explain_function` → `project_prose` → `synthesize_spec_with` (no source laws) | `crates/rheo-host/src/update.rs` `optimize_py_with` |

The Rust comment states the rule: *"The sentence gates the whole pass: the body
must explain and project before any law."* That is the top-down controller. It
means a body with one unrepresentable clause loses every move the other clauses
could prove. The same shape appears in the exact-compaction law
(`docs/whitepaper.md`, "The law of exact compaction"): prose re-extracts the
ledger and demands zero diff; code demands a green compiler and tests. Those are
artifact-level invariants used as **preconditions**, not as checks.

Two consequences follow, and both are measurable today:

1. The refusal tails are not a property of the clauses. They are a property of
   the *worst clause in the body*. A class of twenty-four Python refusals says
   nothing about whether nineteen of them are one clause away from a move.
2. A new adapter cannot ship a partial statement table. Until it reads every
   shape in a file it refuses the file, even where its laws are exact.

This is the defect rule 1 names: a global progress monitor vetoes the local move
that makes progress.

## 2. The law

The laws are language-neutral; the adapter supplies spelling and a keyword set.

- **L0 — unit.** A *move* is a span patch: `(law, before_span, after_span,
  proof)`. The artifact is a set of spans partitioned into `moved`, `frozen`,
  and `refused`. Success is per span.
- **L1 — local witness.** A move is accepted iff
  1. the patched span re-reads under the adapter's own reader, and the law's
     before/after sentence is the same mechanism (a closed round trip, or the
     law's own proof);
  2. no step and no declared binding is erased (`erased_binding`);
  3. no free name of a frozen span is erased;
  4. the covering test names the function or the crate's suite is green;
  5. the patch is a line splice over spans, so comments and layout survive.
- **L2 — residue.** A span the reader cannot represent is **frozen**: its bytes
  are byte-exact, it carries no claim, no tier, and no step, and it names its
  reason and its span. It keeps its place in the discourse circuit; later spans
  are not renumbered, so identity survives the gap. It never vetoes a move
  elsewhere. The artifact is `partial`; the residue is the obligation.
- **L3 — answer boundary.** A frozen span is a named non-answer on every answer
  path (`check`, `ask`, `audit`, `explain`): `Refused` for code, because the
  body cannot be checked; `Unknown`, labelled `unparsed`, for prose, because
  the sentence is kept but unsettled. A proposal path (`simplify`, `plan`,
  `fill`) may carry it, marked. A frozen span never upgrades to `Observed` and
  never becomes a fact.
- **L4 — no cross.** Spans are disjoint and ordered. No move may cross a frozen
  span; an overlap refuses. The splicer checks this before it writes.
- **L5 — adjacency.** A multi-step path whose residue rises is lawful only when
  the rise is adjacent to a frozen span. A rise with no adjacent frozen span is
  churn and is refused. This is the control that separates a work-around from a
  random walk.
- **L6 — discernment.** A span is frozen only when the adapter's own refusal
  names it and no law moves it. Freeze the named span, retry; repeat until the
  rest reads or the same span is named again. A law's declination is not a
  freeze; a body that refuses without naming a span is `refused`, not
  `partial`. The frozen set is the minimal set the refusal names, never a
  convenience.
- **L7 — lift.** A frozen span is a question to the whole. A *lift* is a
  higher-order reading that makes the span lawful: a definition, a contract, a
  composition, a reification, or an alias, each attested by its own span. A
  lift is accepted iff it is (a) attested — every new distinction has a source
  span and a proof; (b) conservative — the lower-order artifact and the frozen
  bytes are preserved; (c) re-read — the lifted artifact projects back to the
  lower-order artifact plus the new support; and (d) discharged — the span's
  status changes from `frozen` to `lifted`, with the witness span; the bytes
  stay. A lift that leaves the residue unchanged is commentary, not a lift.

L6 is the control on the residue. Without it, `frozen` becomes the place where
the engine puts everything it finds hard, and `partial_yield` is won by freezing
the body. The residue must be the obstacle the refusal names, not a mood.

L7 is the order-of-orders move: the frozen span is not patched at its own level;
the reading is raised to an order in which the span is lawful. The witness is
found in the whole — the closure of attested spans — never invented. That is the
only oracle the engine can have: it unfolds what is enfolded, and the scribe
writes the unfoldment with a span. It is not a prediction and not a similarity
guess. (The super-implicate order is the analogy, not the mechanism.)

L2 is the existing "unparsed is not dead" rule lifted from prose to code. It is
not a relaxation of soundness: an unparsed claim is still kept and still
`Unknown`; a frozen span is still a named non-answer — `Refused` for code,
`Unknown` for prose. L3 is what keeps the answer path exact.

**Why this is not a score.** There is no confidence, no threshold, and no
magnitude. A span is moved or it is not; a proof stands or it does not; a
residue is counted, never weighted. Form, not magnitude.

### Worked shape (illustrative)

A Rust body with one construct no law reads:

```rust
fn tick(state: &mut State) {
    state.n += 1;
    unsafe { ffi::poll(&mut state.raw) };   // frozen: no law, no spec
    state.total += 1;                       // movable: a store law
}
```

Baseline: `explain_function` refuses, so the report is `refused 1`. After L0–L2:
`frozen 1` (the `unsafe` statement, bytes exact), `moved 1` (the store, if a
source law proves its span), `refused 0`, `check` refuses the frozen span by
name, and the covering test still names `tick`. The example is illustrative;
the law that fires is whichever proves its own span.

A Python body with one shape the adapter has not tabled:

```python
def apply(self, item):
    if item is None:
        return
    result = {k: f(v) for k, v in item.pairs}  # frozen: shape not tabled
    self.items.append(result)                   # movable: the append law
```

The comprehension is masked before the splitter, restored at its indent; the
append is rewritten; the function is `partial`, not refused. The shape is
illustrative; G3 names the real one from the bucket. A prose document with one
unsupported sentence is the same: the claims it can witness compact, the
sentence is kept and returned as `Unknown`, labelled `unparsed`.

### What this buys

- **Partial movement.** A damaged artifact yields the moves it can prove
  instead of a single refusal. The residue is named.
- **Graceful degradation.** A new adapter ships a partial statement table and
  is useful on the part it reads; the unsupported shapes are frozen, not fatal.
- **A work queue, not a wall.** The residue is an obligation the next pass, the
  planner, or the author can target. The problem becomes a graph of movable and
  frozen spans, which is a higher-level representation than one parse result.
- **Higher unifying solutions.** A frozen span can be discharged by a lift — a
  definition, a contract, a composition, a reification, or an alias — not only
  by a future adapter. The problem is solved at a higher order, not patched at
  its own.
- **Bounded claim.** No new inference, no new search, no answer-path change. The
  gain is measured in moved spans and named residues, nothing else.

## 3. The representation: mask and restore, not a second tree

The repository already has the mechanism. `rheo-rust/src/code_prose.rs`
`explain_function` calls `mask_raw_strings` → `explain_body` → `restore_raw`:
a raw string is one literal, so it is replaced by a name-like token before the
statement splitter sees a `;` inside it, then restored. A frozen span is the
same act, generalised:

```rust
// rheo-reason::adapter — one law, the adapter supplies the token shape.
pub struct Frozen {
    pub span: crate::spec::Span,
    pub reason: String,       // the adapter's named refusal
    pub hash: u64,            // fnv1a64 of the exact bytes
}

pub fn mask_opaque(text: &str, frozen: &[Frozen]) -> Result<(String, MaskTable), String>;
pub fn restore_opaque(text: &str, table: &MaskTable) -> Result<String, String>;
```

Invariants, each a test:

- the token is unique in the text; a collision refuses by name;
- each token occurs exactly once after masking and is restored exactly once;
- `hash(restored) == hash(original)` for every frozen span;
- a missing or duplicated token refuses, never silently re-emits;
- the mask is applied before the clause splitter, so a `;`, a `{`, or a newline
  inside a frozen span cannot split a clause.

The frozen span enters the one `Spec` as an **`opaque` effect row**: a code
operand in backticks, `kind: opaque`, `relation` the reason, `object` the token.
It carries no claim, no tier, and no step; `project_code` never evaluates it,
and `synth` emits the operand verbatim. The mask is kept through explain →
project → synth and restored only at the final write, so the parser sees a
placeholder in the right position and the frozen bytes never reach the sentence
as text. This is a row in the one tree, not a second tree: it avoids the open
defect that `Body` is a parallel AST.

Free names for L1.3 are an adapter row, not a core law: each adapter supplies
`free_names(bytes) -> BTreeSet<String>` (identifiers minus its keyword set). The
core intersects that set with the names a move erases. A move that drops a name
the frozen span uses refuses. This is the guard that stops a partial rewrite from
breaking the part it cannot see.

**Dead-code scans are the sharp edge.** `drop_dead_stores` decides death by
scanning the body (`dead`, `reads`, `mentions`). On a masked body that scan
cannot see the names inside a frozen span, so a store whose only use is frozen
would look dead. The liveness scan therefore runs on the **original** text with
span awareness, or the mask injects the frozen free names as reads at the mask
position. `drop_dead_calls` and `drop_dead_discards` are effect-class laws, not
liveness laws, and are unaffected. A zero-trip loop around a frozen span is
kept: a proof that it never runs is not a license to erase the unknown.

## 4. Phase 0 — the probe (no behaviour change)

The probe makes the defect visible before any law is written. It is the whole
go/no-go.

- Add `FrozenSpans` to the reader entry points, default empty. A test-only
  constructor freezes a chosen span. No production path sets it yet.
- Add `crates/rheo-host/tests/frozen_probe.rs`. For each body in a corpus:
  1. run the pass unchanged and record `moved`, `refused`, `unchanged`;
  2. freeze the span the refusal **names** (L6); a refusal that names no span
     is not a candidate and is recorded as `plain_refusal`;
  3. record `moved_with_frozen`, `frozen`, and the delta
     `moved_with_frozen - moved_without_frozen`; a freeze that enables no move
     is decoration and counts as zero;
  4. record the artifact residue: `unmoved_movable + frozen`.
- Bucket the refusals by name (rule 18): print the body, reproduce one per
  class. Start with the 24 Python refusals, the 2 not-exacts (TS fold binders,
  Rust `else if`), the range-fold refusal, and the tmpagent shapes.
- Gate **G0:** the probe runs on Rust, Python, and TS corpora; the bucket is
  recorded in `tasks.md`; `frozen_on_answer = 0`. The probe is a harness, so this
  gate is expected to pass.
- **Stop rule.** If `moved_with_frozen - moved_without_frozen = 0` for every
  body in every corpus, and the bucket shows the refusals are naming and
  declaration laws, stop. Record the loser. Do not build Phases 1–6. The known
  tmpagent result already warned this may happen: 56 of 61 refusals are unnamed
  callables, which a frozen span cannot fix.

## 5. The plan

Each phase is independently shippable and independently falsifiable. Do not
start a later phase to dodge a failing earlier one.

### Phase 1 — the mask law

- Generalise `mask_raw_strings` / `restore_raw` into
  `rheo-reason::adapter::{mask_opaque, restore_opaque}`. Keep the raw-string
  caller as the first user; no behaviour change.
- Tests: a raw string; a nested block; a multi-line span; a span containing the
  token (refuses); a span containing `;`, `{`, `}`, and a newline; a restore
  that drops one token (refuses); a restore with a duplicate (refuses).
- Gate **G1:** 100% round trip on the synthetic corpus; 0 bytes changed; the
  existing raw-string tests are byte-identical.

### Phase 2 — local-first Rust and TypeScript

- Reorder `optimize_file_with` and `optimize_ts_with`: run the source laws
  **before** the sentence gate. The sentence gate runs only when no source law
  fired, or when the writer's print is the candidate.
- If the body does not explain, still emit the lawed source as a candidate,
  with the unreadable span recorded as `frozen(reason)`. The candidate is a
  proposal; `check` still refuses it.
- Add L1.3: `free_names(frozen) ∩ erased_binding(before, after) = ∅`.
- Gate **G2:** the clean Rust corpus is byte-identical (baseline 4347 / 0
  wrong, 0 refused_synth/spec/explain, 0 lossy, 0 differs); the TS/TSX rows are
  unchanged; on the probe, ≥1 body with a frozen span moves ≥1 other span;
  `erased_frozen_name = 0`; `frozen_bytes_changed = 0`.
- Falsifier: a move that crosses a frozen span; a move that erases a frozen
  span's free name; a dropped comment; a clean-corpus regression of one body.

### Phase 3 — per-span Python

- `optimize_py_with` currently re-emits the whole body. Add the mask path:
  `explain_function` masks the frozen clause, `project_prose` and
  `synthesize_spec_with` run on the masked text with the `opaque` row carried
  through, and the writer restores the frozen clause at its original indent as
  the last step.
- A frozen *statement* is masked before the splitter, so its terminator is not
  moved. A frozen *expression* is masked inside its clause; the clause keeps
  its own terminator.
- A function with no frozen span takes the existing path, byte-identical.
- Gate **G3:** the bucketed Python class becomes `partial` where the frozen span
  is the only blocker; the exact/byte-exact figures on `packaging` (502/502)
  and the 8 installed packages (5739/5766) do not fall; `frozen_on_answer = 0`;
  every partial carries a covering test that names the function.
- Falsifier: a partial body that differs from the original only in the frozen
  span; a partial body with a lost comment; a partial body with no covering
  test; a frozen span that reaches an `exact` row.

### Phase 4 — the same law in prose and logic

- **Prose.** A claim the reader cannot bind is a frozen claim. The document
  still compacts the claims it can witness; the ledger diff is per claim, not
  one zero/one over the document. `audit` still returns the frozen claim as
  `Unknown`, labelled `unparsed`.
- **Logic.** A rule outside the fragment is a frozen rule with a span. The
  theory still compacts the in-fragment rules; `pointwise_hash` is over the
  in-fragment subset plus the frozen rule hashes, and `check` refuses a frozen
  rule on the answer path.
- Gate **G4:** a document with one unparsable sentence yields a partial
  compaction with the frozen claim named; 0 contradictions dropped; 0 claims
  upgraded; the 2258 claims over 40 docs and the 0 contradictions over 252
  documents do not fall.
- Falsifier: a frozen claim counted as a claim; a contradiction hidden by a
  partial pass; a `pointwise_hash` that ignores a frozen rule.

### Phase 5 — the envelope and one obligation type

- `OptimizeReport` gains `moved: Vec<Move>`, `frozen: Vec<Frozen>`, and keeps
  `refused`. `check --json` gains `frozen` rows and `status: partial` for a
  proposal; a partial `check` is `status: refused` with `reason_code: frozen`.
- Unify `program_plan::Realization::Missing` and a frozen span as one
  `Obligation { span, reason, discharge }`. The constructor and planner may
  carry obligations; an undischarged obligation in an answer is a named
  non-answer — `Refused` for code, `Unknown` for prose. One law, two
  projections: a missing plan component and a frozen code span are the same
  object.
- **Discharge.** A frozen span is re-read on every pass. When the adapter's
  table gains the missing shape, the same artifact becomes `exact` with no
  migration; `Obligation.discharge` names the missing law. The frozen set per
  corpus must shrink as the table grows. A frozen span that survives a
  capability claiming to cover it is a bug, not a residue.
- Gate **G5:** `check` rejects a tampered frozen span; a certificate hashes
  every frozen span and every moved span; an obligation in an answer is a named
  non-answer; the frozen set shrinks when a capability lands; the envelope is
  the same shape for code, prose, and logic.
- Falsifier: a frozen span with no hash; a certificate that verifies after a
  frozen byte changes; a second obligation type.

### Phase 6 — the lift (order of orders)

- A frozen span is a query to the closure: is there an attested witness — a
  definition, a contract, a composition, a reification, an alias — that makes
  the span lawful? The witness is a span; the application is a proof.
- The lift does not rewrite the frozen bytes. It adds a support and re-reads
  the artifact at the higher order; the lower-order artifact is preserved.
- The query uses the materialized closure, not a new retrieval path: no BM25,
  no BFS, no embedding. A witness that is not in the table is not a lift.
- Gate **G6:** on the frozen set from Phases 2–3, ≥1 lift per artifact class;
  `lift_yield > 0`; `lift_unsupported = 0`; `lift_residue_unchanged = 0`;
  `lift_roundtrip_loss = 0`; no lift in an answer path without a proof.
- Falsifier: a lift with no source span; a lift that changes the frozen bytes;
  a lift that is a similarity guess; a lift that leaves the residue unchanged;
  a lift that erases a lower-order step.

## 6. Metrics

All figures are per corpus and per tree, recorded in `tasks.md`. The hard guards
are zeros; the yield is measured, never targeted before G0.

| metric | definition | target |
| --- | --- | --- |
| `clean_regressions` | bodies whose canonical form changes on a clean corpus | **0** |
| `frozen_bytes_changed` | frozen spans whose bytes differ after a pass | **0** |
| `frozen_on_answer` | frozen spans admitted as an answer, claim, tier, or rule | **0** |
| `erased_frozen_name` | moves that erase a name a frozen span uses | **0** |
| `crossed_frozen` | moves whose span overlaps a frozen span | **0** |
| `detour_without_frozen` | accepted multi-step rises with no adjacent frozen span | **0** |
| `partial_yield` | bodies where the minimal named frozen set enables ≥1 move ÷ bodies with a span-named refusal | measured |
| `frozen_not_named` | frozen spans the adapter's refusal did not name | **0** |
| `frozen_survives_capability` | frozen spans still present after the adapter table covers their shape | **0** |
| `plain_refusal` | refusals that name no span; recorded as `refused`, never frozen | reported |
| `residue` | frozen spans per artifact | reported |
| `lift_yield` | frozen spans discharged by a lift ÷ frozen spans with an attested witness | measured |
| `lift_unsupported` | lifts with no source span or proof | **0** |
| `lift_residue_unchanged` | lifts that leave the span frozen | **0** |
| `lift_roundtrip_loss` | lifted artifacts that do not project back to the lower-order artifact plus the support | **0** |
| `residue_discharged` | frozen spans discharged by a lift | reported |

The baseline is `tasks.md` at the implementing commit: Rust 4347 / 0; Python
5739/5766; TSX 290/299; tmpagent 1335/1398. A partial pass may not lower any of
them.

## 7. Falsifiers

This proposal is rejected if any of these holds:

1. A frozen span's bytes change.
2. A frozen span is admitted as an answer, a claim, a tier, or a rule.
3. A move erases a step, a declaration, or a free name of a frozen span.
4. A move crosses a frozen span.
5. A clean-corpus body changes by one byte.
6. An accepted multi-step path rises with no adjacent frozen span.
7. A body is counted as `moved` when its only difference from the original is
   the frozen span. That is `unchanged`, not a move.
8. A certificate verifies after a frozen byte is tampered with.
9. The probe's `partial_yield` is zero and the refusal bucket is naming and
   declaration laws. Then the law is a recorded loser, not a feature.
10. A frozen span the adapter's refusal did not name, or a law's declination
    counted as a freeze.
11. A frozen span survives the capability that covers its shape; the artifact
    is not re-read to `exact`.
12. A lift with no source span or no proof.
13. A lift that changes the frozen bytes or erases a lower-order step.
14. A lift that leaves the span frozen; that is commentary, not a lift.
15. A lift admitted to an answer path without a proof.

## 8. Risks and mitigations

| risk | mitigation |
| --- | --- |
| A partial rewrite looks like a fix but leaves a hole. | The report names every frozen span and its reason; `check` refuses it; the covering test names the function; the residue is counted, not hidden. |
| The mask token collides with real source. | A unique token with a collision check; a missing or duplicate token refuses. The raw-string mask is the precedent. |
| A move breaks the frozen span's dependency. | `free_names(frozen)` is intersected with `erased_binding`; a drop of a used name refuses. |
| The frozen span is inside a moved span. | Spans are disjoint and ordered; the splicer refuses an overlap before writing. |
| A new adapter ships a partial table and calls it done. | The partial row carries `frozen`, and `check` refuses; the adapter's capability row is `partial`, never `supported`. |
| The mask hides a semantic change. | The patch is a line splice over spans; the frozen bytes are hashed; a diff over the artifact shows exactly the moved spans. |
| The probe is expensive to run on every gate. | The probe is a corpus job, not a unit test; run it at the decision point and when an adapter's statement table changes. |

## 9. Non-goals

- Not a stochastic search, a beam, a score, or a retry loop.
- Not a relaxation of the answer path: a frozen span is a named non-answer, not
  a guess.
- Not a second IR, a second tree, or a second adapter. The mask is a text
  placeholder carried as one `opaque` row; the law lives in the shared clause
  grammar.
- Not a reason to skip the covering test, the backup, or the closed round trip.
- Not a claim that a partial artifact is correct. It is *more moved*, with a
  named residue.
- A lift is a query over the existing closure, not a second solver, a new
  fragment, or a new retrieval path.

## 10. Rollout and stop rule

1. Run Phase 0. Record the bucket, the probe rows, and the residue. **If the
   stop rule fires, record the loser and close the proposal.**
2. Ship Phase 1 alone. It is a pure refactor with a round-trip gate.
3. Ship Phase 2. The clean Rust corpus must be byte-identical before Phase 3.
4. Ship Phase 3 on the bucketed class only; do not widen to a second class
   before the first is green.
5. Ship Phase 4 and Phase 5 only when Phases 2–3 have a measured
   `partial_yield > 0` and every hard guard is zero.
6. After each adapter table grows, re-run the probe. The frozen set must shrink;
   a span that survives its capability is a bug, and the obligation re-opens.
7. Ship Phase 6 only after G5. A lift must name its witness; if no witness is
   found in the frozen set, record the loser and keep the residue.

The decision paper is written after Phase 2, when the law has a measured body
and a clean-corpus zero. Until then this is a proposal, and the whitepaper does
not change.

## 11. Open questions

- Is the opaque row a full `Effect` (`kind: opaque`) or a side table on the
  `Spec`? The row keeps one tree and one writer; the side table keeps
  `project_code`'s evaluator untouched. Decide at G2 with a real body.
- Can `free_names` be exact for every adapter without a parser? A lexical scan
  plus the keyword table is the bounded claim; a span with an unusual identifier
  grammar refuses.
- Is `status: partial` a new envelope value or a `frozen` row inside `ok`? The
  answer path argues for a distinct `refused` status; the proposal path argues
  for `partial`. Decide at G5 with the first consumer.
- Should the residue be an input to the planner's cost, or only a report? A cost
  would be a magnitude; keep it a report until a consumer proves otherwise.
- Is a lift a new projection, a new rule, or a definition in the same fragment?
  The conservative-extension reading says a definition; decide at G6.
- What attests a contract for an opaque block: a doc comment, a type, a test?
  The span must be a source span; decide per adapter.
- Can the witness query be a closure query, or does it need a second index? The
  no-second-retrieval law says closure; test it.

## Phase 0 result (2026-12-02) — the stop rule fired; recorded loser

The proposal was re-read after the refusal buckets closed (E1c/E3/E6 gated;
gate 415 at `b4138167`). The bucket below is the probe's own evidence, so the
harness in §4 is not built: it would have measured zero.

**The bucket.**
- `optimize crates/rheo-rust/src`: **15 refused**, every message of one class —
  `the rewrite erases the binding `X`` (e.g. `rest`, `with_semi`, `inner`,
  `ok`). Spot runs on `rheo-effect/src` and `rheo-read/src` are the same class.
  This is L1's second witness (no declared binding erased): a **law-level**
  refusal, not an unreadable span.
- Python corpus: **0 refused** (5739/5766 exact). tmpagent: **0 body refusals**
  (1813/1813). Neither has a span to freeze.
- Real-world TypeScript (210 files, 980 explained body lines): the file-level
  "names functions but none was read" bucket is **closed** (object-literal
  namespaces now bind); the remaining refusals name a **pattern** or a
  **mechanism clause** (`has no pattern `MCPLogLevel.ERROR``, `no declared
  mechanism cue`, `outside the declared grammar`), never a byte span.
- The `else if`/fold-binder `differs` and the probe `inconclusive` are
  canonicalisation and probe records, not refusals.

**Why this stops it.** L6 freezes only a span the refusal *names*. No current
refusal names a byte range, so `plain_refusal` is the whole bucket and
`frozen_not_named` would equal the frozen set if anything were frozen. A freeze
that enables no move is decoration (§4 step 3), so
`partial_yield = moved_with_frozen - moved_without_frozen = 0` by construction.
The bucket is exactly the naming/declaration case the stop rule names.

**Verdict.** Per §10.1, Phases 1–6 are not built and this proposal is a
**recorded loser**, not a feature. The diagnosis in §1 is still true (the
artifact-level gate does veto local moves) but its remedy is not a frozen span:
the observed obstacles are binding/declaration laws and mechanism tables, which
a partial artifact cannot discharge. The L7 *lift* law is preserved intact as
the order-of-orders move for a future where a refusal names a span; it was not
needed here.

**What reopens it.** An adapter refusal that names a byte span, reproduced on a
body where freezing that span enables at least one proved move elsewhere
(`partial_yield > 0`). Until then, effort belongs to the clause/mechanism
tables and the binding-preserving rewrites, not to a residue mask.

## Refinement (2026-12-02) — the operative split, and what survives

The stop rule fired correctly, but its stated reason was a proxy. The operative
distinction is not "names a span" but **reader-side unknown vs writer-side
unsafe**:

- A **reader-side** refusal is a span the reader cannot represent. That is the
  mask's domain.
- A **writer-side** refusal is a law that would erase a binding or break a
  borrow. That is the guard's domain (`erased_binding`, `borrowed_initializer`,
  the comment guard).

Every current refusal is writer-side: 4 borrow, 4 multi-use/closure, 3 on
`itoa`; the population shrank from 15 to 8 while this proposal was open.
Freezing a binding declaration is locatable, but it contradicts the move that
erases it (L1.2/L4), so the freeze enables nothing. The recent laws are not L7
lifts: they delete the binding; a lift preserves the frozen bytes and adds a
witness elsewhere. They refine L1.2's witness (use-coverage), not the mask.

**What survives — one measurement, not a mask.** The gate reorder is still a
real defect in principle. The trigger is a counter:

`gate_blocked_moves` = bodies where the reader refuses ∧ a line-law splice
passes `erased_binding`, `borrowed_initializer`, the comment guard, and the
suite.

If `gate_blocked_moves > 0` on a clean corpus, reorder the line laws before the
per-function gate. **Falsifier:** a body where the unreadable span's free names
or order decide a move's safety, so a plain splice is unsound and only a mask
lets the rest move. That is the mask's true reopen condition; until it appears,
the counter is the work, not the mask.

**The guard is necessary, not sufficient.** The one unsafe partial rewrite was
caught by the compiler (E0716), not by `free_names`. `free_names` is a lexical
backstop; the compiler and the covering test remain the oracle. If the mask is
ever built, this caveat is a law, not a note.

**Lesson.** A proposal must name a *stable* refusal class, measured after the
cheap laws have fired. The 15→8 shrink is the general lesson: the proposal was
chasing a set that better laws were already dissolving.

**L7 stays parked, not deleted.** It was never a response to writer-side
refusals. Its trigger is a frozen span that survives the adapter table, or a
refusal that names a span; with no frozen spans it has no consumer.