# Proposal v2 — The Move Calculus: repair, fold, and prose under one witness

**Status:** proposed. Phase 0 is measurement only; no code until a counter fires.

**Supersedes:** `docs/proposal-gratification.md` (recorded loser: the mask had
no consumer; the current refusals are writer-side, not reader-side).

**One line:** hold the frozen, move the movable, prove each move, write the
ledger.

**Doctrine:** one `Move`, one `Frozen`, one `Witness`, one `Ledger`; three
projections — repair, concision, prose.

## 0. Why v2

v1 tried to represent an obstacle as a frozen span in the optimizer. Phase 0
fired the stop rule: every current refusal was writer-side — a binding that
would be erased, a borrow that would break — not a reader-side unknown. The
mask had no consumer. The lesson was not that the principle was wrong; it was
that the principle was in the wrong subsystem.

v2 moves the same law to where the search actually is (`rheo-repair`) and to
the fold (`rheo-simplify` and the statement laws), then adds prose as the third
projection. A frozen constraint is not a masked byte range. It is the thing a
move may not change.

## 1. The spine

| projection | frozen | movable | goal | oracle |
| --- | --- | --- | --- | --- |
| **repair** | test / repro / public API | source spans | green | compiler + test |
| **concision** | contract / type / covering test | body spans | most direct fold | round-trip + test |
| **prose** | ledger / claim set / contradiction pair | claims | minimal claim set | re-extract, zero diff |

One law: a move is a span patch with a local witness; a frozen constraint is
never entered; the search may lower the global measure temporarily; the ledger
records every move.

Why one law and not three: a repair edit, a law rewrite, and a claim compaction
are all `(law, before_span, after_span, witness)`. The frozen constraint
differs, the witness differs, the shape does not. This is the "one complex, two
projections" claim applied to action.

## 2. The law

- **M0 — unit.** A *move* is `(law, before_span, after_span, witness)`. A
  repair edit and a fold rewrite are the same record.
- **M1 — witness.** A move is accepted iff its own witness stands:
  1. no step and no declared binding is erased;
  2. no borrow is broken (where the adapter can see one);
  3. comments and layout survive the splice;
  4. the patched span re-reads under the adapter;
  5. the covering test names the function or the suite is green.
  A witness is a checked proof, never a score.
- **M2 — frozen.** A *frozen* constraint is a path, an API, a contract, a claim
  set, or a contradiction pair the move may not change. It is named, hashed, and
  reported. A move that enters a frozen constraint refuses by name.
- **M3 — search.** A repair is a bounded search over moves. It may take a step
  that raises the raw error count if the step is witnessed and adjacent to the
  frozen constraint or the diagnostic span. The goal is green.
- **M4 — fold.** A program is a fold of laws: `fold(body) -> (laws, canonical)`.
  The most direct fold is the shortest law sequence, with a tie-break on
  residue — not the shortest byte string.
- **M5 — ledger.** Every move is recorded in one `MoveLedger`; the final
  artifact carries it. `check` verifies the ledger without re-running the
  search.
- **M6 — lift (parked).** A frozen span that survives the adapter table may be
  lifted by an attested witness — a definition, contract, composition,
  reification, or alias. No frozen span, no lift. This is v1's L7, kept as a
  design option with a trigger, not as work.

The three properties of the fold: **terminate**, **join**, **extract**. The
honesty check: **name the gap**.

## 3. Phase 0 — counters (no build)

Measure the class before the mechanism. Every counter is per corpus and per
tree, recorded in `log.md`.

- [ ] **R0.1 `detour_needed`** — failures where no single action greens, but a
  two-step path does, and the first step raises the raw error count.
- [ ] **R0.2 `frozen_violation`** — repairs that edit the repro or the test.
- [ ] **R0.3 `repeat_blocked`** — paths that need the same edit twice at
  different sites.
- [ ] **C0.1 `gate_blocked_moves`** — bodies where the reader refuses ∧ a
  line-law splice passes `erased_binding`, `borrowed_initializer`, the comment
  guard, and the suite.
- [ ] **C0.2 `fold_residue`** — bodies where the canonical form adds bytes or
  laws; the current fold baseline.
- [ ] **P0.1 `prose_order_drift`** — documents whose claim ledger changes when
  the claim order is permuted.
- [ ] **P0.2 `prose_alias_cycle`** — alias or merge chains that cycle.

**Gate G0:** all counters on the clean corpus, per tree, in `log.md`; no
behaviour change.

**Falsifier:** a counter with no reproduced body; a class that is only a name.

**Stop rules:** if `detour_needed = 0`, skip Phase 3. If
`gate_blocked_moves = 0`, skip the gate reorder. If `frozen_violation > 0`, fix
the policy before any frontier. If `prose_order_drift = 0` and
`prose_alias_cycle = 0`, the prose confluence work is already held.

## 4. Phase 1 — the move calculus

- [ ] **M1.1 `Move`** — `(law, before_span, after_span, witness)` in
  `rheo-reason`, shared by `rheo-repair` and `rheo-host`.
- [ ] **M1.2 `Frozen`** — one constraint type: `FrozenPath`, `FrozenApi`,
  `FrozenSpan`, `FrozenContract`, `FrozenClaimSet`.
- [ ] **M1.3 `Witness`** — the small enum described in M1; each variant carries
  its own proof.
- [ ] **M1.4 `MoveLedger`** — the ordered moves and witnesses.
- [ ] **M1.5 one shape test** — a repair edit and a fold rewrite produce the
  same `Move` serialization.

**Gate G1:** the optimizer and the repairer call the shared witness without
behaviour change; the clean corpus is byte-identical; clippy 0.

**Falsifier:** a second `Move` / `Witness` type; a witness that is not a
checked proof; a core branch on the frozen kind.

## 5. Phase 2 — repair: the frozen constraint

- [ ] **R2.1 `FrozenPaths`** — the repro and test files are immovable. A
  provider action that edits one refuses by name. A public API is movable only
  through a declared shim.
- [ ] **R2.2 state memory** — replace `seen: HashSet<action-id>` with a hash of
  the diagnostics plus the file hashes. The same edit at two sites is allowed; a
  cycle is pruned; backtrack restores the tree.
- [ ] **R2.3 local witness per edit** — every applied edit passes
  `erased_binding`, `borrowed_initializer`, the comment guard, and the sandbox;
  the compiler's next diagnostics are the observation.
- [ ] **R2.4 adjacency** — a step that raises the raw error count is lawful only
  when its span is adjacent to the frozen constraint or the diagnostic's span.

**Gate G2:** a seeded provider suggestion that edits the test refuses; a seeded
two-site same-edit repair succeeds; a cycle is pruned; the clean corpus is
unchanged.

**Falsifier:** a repair that greens by editing the test; a state hash that drops
a needed path; a move with no witness.

## 6. Phase 3 — repair: the frontier

Build only if `detour_needed > 0`.

- [ ] **R3.1 partial order, not a score** — states are ordered by
  `frozen_violations` (must be 0), then `distinct_error_classes`, then
  `unresolved_spans`. A state with more raw errors but fewer classes may be
  preferred. Ties are explored; no scalar weight.
- [ ] **R3.2 the frontier** — a bounded best-first search over that order. The
  frozen constraint is never entered; the repro is the oracle at every step.
- [ ] **R3.3 the control** — `backtracks / frozen_constraints` must rise with
  the number of frozen constraints. A flat curve is churn, not a deferred move.

**Gate G3:** a seeded two-step detour greens with a ledger;
`detour_without_frozen = 0`; the backtrack curve rises with the frozen count;
the clean corpus is unchanged.

**Falsifier:** a frontier that enters a frozen violation; a detour with no
adjacent obstacle; a scalar weight smuggled into the order.

## 7. Phase 4 — concision: laws and the most direct fold

- [ ] **C4.1 law discovery** — from the corpus, find repeated statement-sequence
  shapes not yet a law. Each candidate is a `(shape, rewrite, proof)` row. A
  law must fire on ≥N real bodies and erase no step; a law that never fires is a
  loser.
- [ ] **C4.2 `fold`** — `fold(body) -> (laws, canonical)` where the composition
  of the laws is the body and the projection is the contract.
- [ ] **C4.3 concision frontier** — order candidate folds by `law_count`, then
  `residue`. A form shorter in bytes but longer in laws is not more concise.
- [ ] **C4.4 use-coverage witness** — a law that cannot fire because it would
  erase a binding is a use-coverage case, not a mask case. `use_coverage`
  proves the binding dead or rewrites the use. The compiler remains the oracle
  for borrow and lifetime.
- [ ] **C4.5 termination measure** — every law decreases a well-founded order:
  law count, AST size, or a structural measure. A law that can increase it is
  refused or paired with a decreasing law.
- [ ] **C4.6 local confluence** — check critical pairs of overlapping laws. A
  non-joinable pair is a missing law or a named conflict.
- [ ] **C4.7 canonical intermediate + extraction** — fold to a **law graph**,
  then extract the source deterministically. The graph is the normal form; the
  writer is the extraction.
- [ ] **C4.8 completeness falsifier** — two contract-equivalent bodies with
  different canonical forms → a missing law; record the pair.

**Gate G4:** `project(fold(body)) == project(body)`; a law fires on ≥N real
bodies; the 15→8 writer-side class closes or is named; the termination measure
decreases on every step; every critical pair joins or is named; the covering
test is green; no step erased.

**Falsifier:** a fold that changes the contract; a "concise" form that adds a
law; a law that fires only on its example; a non-terminating law; a
non-joinable pair that is not named.

## 8. Phase 5 — prose: the claim fold

Prose is the third projection, and the strongest test: a claim and an effect
share one `Spec`; the same `Move` / `Frozen` / `Witness` / `Ledger` runs on
both. The reader is the adapter; the ledger is the oracle.

- [ ] **P5.1 claim graph** — a document projects to claims as nodes; supports,
  aliases, and contradiction pairs are edges. Each claim keeps its span.
- [ ] **P5.2 claim fold** — `fold(doc) -> (claim laws, canonical claim set)`.
  The minimal claim set preserves the ledger; it is not a summary.
- [ ] **P5.3 termination** — a merge or alias decreases the number of distinct
  entities or claims. A split that increases the count needs a paired decrease.
  A cycle is a bug.
- [ ] **P5.4 confluence** — the final ledger does not depend on claim order. A
  non-joinable pair is a missing identity/alias law or a real ambiguity.
- [ ] **P5.5 extraction** — the claim graph extracts to a canonical prose
  sentence or to the shared `Spec`. The re-extraction is the witness: the same
  ledger, zero diff.
- [ ] **P5.6 completeness falsifier** — two paraphrases that entail the same
  claim but compact differently → a missing reader/identity law; record the
  pair.
- [ ] **P5.7 frozen claim and definitional lift (parked)** — an unparsable
  sentence is `Unknown`, labelled `unparsed`, and kept. A definition elsewhere
  in the document may lift it; that is M6, with its own trigger.

**Gate G5:** a 200-claim document compacts to the same ledger under claim-order
permutation; a paraphrase pair with the same ledger but different compaction
names the missing law; `audit` still returns `Unknown` for an unparsable
claim; a cut without a re-extract witness refuses.

**Falsifier:** a summary counted as compaction; a cut without a witness; a claim
order that changes the verdict; a "most concise" claim that drops a span.

## 9. Phase 6 — the ledger and the oracle

- [ ] **S6.1 one ledger** — a repair plan, a fold, and a prose compaction produce
  the same `MoveLedger` shape.
- [ ] **S6.2 `check` verifies the ledger** — every witness, every frozen
  constraint, every round-trip; a tampered move fails.
- [ ] **S6.3 M6 stays parked** — the lift activates only when a frozen span
  survives the adapter table, or a refusal names a span. No frozen span, no
  lift.

**Gate G6:** one ledger shape; `check` rejects a tampered move; no model in the
answer path; no second retrieval path.

**Falsifier:** a second ledger type; a witness that is not a proof; a lift with
no source span.

## 10. Metrics

All figures are per corpus and per tree, recorded in `log.md`. Hard guards are
zeros; yields are measured, never targeted before G0.

| metric | definition | target |
| --- | --- | --- |
| `frozen_violation` | repairs that edit a frozen path/API/contract | **0** |
| `detour_without_frozen` | deferred steps with no adjacent frozen constraint | **0** |
| `move_without_witness` | moves admitted without a checked witness | **0** |
| `termination_violation` | laws that increase the fold measure | **0** |
| `nonjoinable_unnamed` | critical pairs that do not join and are not named | **0** |
| `fold_contract_diff` | folds whose projection differs from the source contract | **0** |
| `prose_cut_without_witness` | cuts not re-extracted to the same ledger | **0** |
| `prose_order_drift` | documents whose ledger differs under claim permutation | **0** |
| `detour_needed` | failures that require a two-step deferred path | measured |
| `repeat_blocked` | paths needing the same edit twice | measured |
| `gate_blocked_moves` | bodies where the per-function gate blocks a proved law | measured |
| `law_yield` | bodies a new law fires on | measured |
| `fold_law_count` | laws in the canonical fold | measured |
| `prose_gap` | paraphrase pairs with the same ledger but different forms | reported |

Baseline: `tasks.md` at the implementing commit — Rust 4347 / 0; Python
5739/5766; TSX 290/299; tmpagent 1335/1398; prose 2258 claims over 40 docs,
0 contradictions over 252 documents.

## 11. Global falsifiers

The proposal is rejected if any of these holds:

1. A move is admitted without a checked witness.
2. A frozen constraint is entered, or a repair greens by editing the test.
3. A fold changes the contract.
4. A law does not terminate.
5. A non-joinable pair is not named.
6. A "most concise" form adds a law.
7. A prose cut has no re-extract witness.
8. A summary is counted as a compaction.
9. Claim order changes the verdict.
10. A model is in the answer path.
11. A second ledger type exists.
12. A lift has no source span.

## 12. Risks and mitigations

| risk | mitigation |
| --- | --- |
| The frontier becomes a score. | A partial order only: frozen violations, then distinct error classes, then unresolved spans. |
| The state hash is expensive. | Hash diagnostics plus file hashes, not the whole tree; measure before the frontier. |
| The prose "most concise" becomes a summary. | The witness is re-extraction; a summary is a new artifact, not a compaction. |
| The law set is incomplete. | Name the gap; never claim completeness. |
| A frozen API blocks a legitimate repair. | A declared shim is the only movable path; the API row is explicit. |
| A law only fires on its example. | The ≥N real-body gate and a recorded loser. |
| The mask returns by stealth. | M2 is a constraint set, not a byte mask; the v1 mask stays a recorded loser. |

## 13. Non-goals

- Not a general problem solver. The target is a damaged substrate with a frozen
  goal: a failing test, a borrow error, a broken API, a contract that must not
  change.
- Not a summarizer. Prose compaction is a projection, not a new text.
- Not a new logic or a second algebra. The fragment is unchanged.
- Not a scalar score. The frontier is a partial order on form.
- Not a model in the answer path.
- Not "most concise in bytes." The form is the law, not the length.
- Not a ZX/quantum surface. The default is symbolic (`Q = 0`).

## 14. Rollout and stop rules

1. Run Phase 0. Record every counter and the bucket. **If a counter's class has
   no reproduced body, close that slice.**
2. Ship Phase 1. The clean corpus must be byte-identical.
3. Ship Phase 2. `frozen_violation = 0` before Phase 3.
4. Ship Phase 3 only if `detour_needed > 0`.
5. Ship Phase 4. A law that never fires is a loser; a non-joinable pair is
   named, not hidden.
6. Ship Phase 5 only after Phase 1 and the prose counters. The re-extract
   witness is the gate.
7. Ship Phase 6 after Phases 2 and 4. One ledger, one `check`.

## 15. Where this belongs in `tasks.md`

Proposed placement, not applied:

- Add a program row **11 — The move calculus (repair, fold, prose)** with state
  "proposed; Phase 0 counters first (`docs/proposal-gratification-v2.md`)";
  acceptance: "a repair plan, a fold, and a prose compaction produce one
  `MoveLedger`; `check` verifies all three."
- Under **Next work item 1** (the refusal tails), add: "The writer-side class
  (borrow, multi-use, `itoa`) is the first consumer: Phase 0 R0.1–R0.3. No mask;
  the v1 mask is a recorded loser."
- Under **item 4** (optimization), add: "C4.5–C4.8 (terminate, join, extract,
  name the gap) are the next optimization step."
- Under **item 10** (the prose half), add: "P5.1–P5.6 run the same move calculus
  on the claim ledger; prose is the third projection."
- Do not add a new top-level next-work number until Phase 0 names a consumer.
  The program row is enough for consideration.
