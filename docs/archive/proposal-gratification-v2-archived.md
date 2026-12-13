# Proposal v2 — The Move Calculus: repair, fold, and prose under one witness

> **Archived 2026-12-04.** The open tasks are merged into [`tasks.md`](../../tasks.md); this file is the design record (the move calculus, the amendments, the best-bang table). Do not add new tasks here. The live checklist is `tasks.md`.

**Status:** proposed. Phase 0 counters first; R1 ships only the slices a counter
names. No code before G0. **Amendment A6 (2026-12-03):** the measured slices
under A2/A4/A5 have landed — 4.15 (operator run, token comments, deferred-slot
guard, Python fold/call), 4.19, 4.21, 4.22, 4.23/4.23b — while the `MoveLedger`,
R1, and the fold search remain gated. **Amendment A7 (2026-12-03):** each
phase's acceptance must carry the proof of the thing it claims — a paired
prose/code `Spec`, an operation-coverage denominator, a live-test witness, and
a rendered prose compaction. R5 leaves the critical path. See §14.9. **Amendment A1 (2026-12-03):** the *measuring half* of
R3 — C4.1 (law discovery) and C4.8 (the completeness falsifier) — runs now, ahead
of R1; R3's machinery (C4.2/C4.3/C4.5–C4.7) and the `MoveLedger` stay behind
Phase 0 and R1. See §14.5.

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

| projection | frozen | movable | objective | oracle |
| --- | --- | --- | --- | --- |
| **repair** | test / repro / public API / goal | source spans | green | compiler + test + goal |
| **concision** | contract / goal / type / covering test | body spans | most direct operation | round-trip + test + goal |
| **prose** | ledger / goal / claim set / contradiction pair | claims | minimal derived claim set | re-extract, zero diff, goal |

One law: a move is a span patch with a local witness; a frozen constraint is
never entered; the search may lower the global measure temporarily; the ledger
records every move.

The **contract** column is checked by the body-versus-contract audit (tasks
10.2): a body that contradicts its doc comment, precondition, or type is a
finding with two citations, and a concision move that would change the contract
is refused. Illogicality and concision are the same search with the contract
frozen, not two subsystems.

The `objective` column is the outcome; the frozen **goal** is the declared
invariant — the app's or paper's law: a claim or invariant with a named oracle
(`rheo.toml [frozen] goals`, the Live contracts, a policy check, a modality
check, the covering test). The contract is the local shadow; the goal
is the object. A goal with no oracle refuses; a rewrite that keeps the contract
but enters a goal is `goal_violation`.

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
  5. the covering test names the function or the suite is green;
  6. no declared goal is entered, and its named oracle checks.
  A witness is a checked proof, never a score.
- **M2 — frozen.** A *frozen* constraint is a path, an API, a contract, a
  **goal**, a claim set, or a contradiction pair the move may not change. It is named, hashed, and
  reported. A move that enters a frozen constraint refuses by name.
- **M3 — search.** A repair is a bounded search over moves. It may take a step
  that raises the raw error count if the step is witnessed and adjacent to the
  frozen constraint or the diagnostic span. The goal is green.
- **M4 — fold.** A program is a fold of laws: `fold(body) -> (laws, canonical)`,
  where `canonical` is a `Body`/`Spec` over the existing operation vocabulary
  (`Body::{Reduce, ArgMin, Fold, FoldBy, Quantify, FilterJoin}`,
  `Reduction::{Sum, Product, Max, Min, Count, Average}`). The most direct fold
  is the shortest **operation** sequence; `law_count` and residue are reports.
- **M5 — ledger.** Every move is recorded in one `MoveLedger`; the final
  artifact carries it. `rheo receipt` verifies the ledger without re-running
  the search.
- **M6 — lift (parked).** A frozen span that survives the adapter table may be
  lifted by an attested witness — a definition, contract, composition,
  reification, or alias. No frozen span, no lift. This is v1's L7, kept as a
  design option with a trigger, not as work.

The three properties of the fold: **terminate**, **join**, **extract**. The
honesty check: **name the gap**.

## 3. Phase 0 — counters (no build)

Measure the class before the mechanism. Every counter is per corpus and per
tree, recorded in `tasks.md`.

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

**Gate G0:** all counters on the clean corpus, per tree, in `tasks.md`; no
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
  `FrozenSpan`, `FrozenContract`, `FrozenClaimSet`,
  `FrozenGoal { id, scope, claim, oracle }`.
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
- [ ] **C4.2 `fold`** — `fold(body) -> (laws, canonical)` where `canonical` is
  a `Body`/`Spec` over the existing operation vocabulary
  (`Body::{Reduce, ArgMin, Fold, FoldBy, Quantify, FilterJoin}`,
  `Reduction::{Sum, Product, Max, Min, Count, Average}`), and the projection is
  the contract. **Operation laws:** each operation row carries its identity,
  associativity/commutativity, order/stability, empty case, overflow/NaN case,
  and duplicate case. `sort`/`unique` are lawed or refused; they are not
  monoids. **RealizationForm (A5):** one object is `(CanonicalOp,
  RealizationForm, ResourceProfile)`; a refinement law maps two realizations of the same
  `CanonicalOp` under proved obligations and a componentwise resource order.
  There is no second tier or table.
- [ ] **C4.3 concision frontier** — order candidate folds by **operation
  count/depth**, then the operation laws. `law_count` and `residue` are reports,
  never the definition. A form shorter in bytes but not the operation is not
  more concise.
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
  different canonical `Spec`s → a missing law; record the pair. The instrument
  is `Spec` equality, not sentence equality (equal sentences with different
  `Spec`s are a false duplicate; different sentences with equal `Spec`s are a
  missed one).

**Seam (A2).** The line laws that feed this phase read one **adapter-lexed
token stream**, not a syntax flag table; see §14.6. A fold may not cross a later
binding that writes or shadows a free variable of the folded RHS, and a
substitution may not move an effect across a conditional, comprehension,
generator, or store target. The rewrite is one law; the proof predicates
(fresh local, pure value) are the adapter's.

**Semantic seam (A3).** A fold is not a shorter line; it is the **essential
operation**. C4.2/C4.3 carry a closed operation vocabulary (sum, product,
collect, any, all, filter, map, join, unique, sort, …) and a body-to-operation
**equivalence witness** under the contract; the fold orders by operation
count/depth. `law_count` and byte residue are tie-breaks and reports, never the
definition of concision. See §14.7.

**Gate G4:** `ops(fold(body)) == ops(body)` and
`contract(fold(body)) == contract(body)`; a finite witness grid (empty,
singleton, boundary, duplicate) and a mutant that must disagree; a law fires on
≥N real bodies; the 15→8 writer-side class closes or is named; the termination
measure decreases on every step; every critical pair joins or is named; the
covering test is green; no step erased; `law_count` is reported, not gated.
For a realization refinement, add the obligation facts, the contract, the
goal, and the componentwise `ResourceProfile`; the finite grid is a falsifier,
not a proof; a raw benchmark never authorizes a semantic change.

**Falsifier:** a fold that changes the contract; a "concise" form that adds a
law; a law that fires only on its example; a non-terminating law; a
non-joinable pair that is not named.

## 8. Phase 5 — prose: the claim fold

Prose is the third projection, and the strongest test: a claim and an effect
share one `Spec`; the same `Move` / `Frozen` / `Witness` / `Ledger` runs on
both. The reader is the adapter; the ledger is the oracle.

- [ ] **P5.0 the assess intent** — `report on <file>`, `analyze <file>`,
  `assess <file>`, and `what does this say, and does it contradict itself?` are
  one intent, `AskIntent::Assess`. The first three are aliases; the question is
  the canonical spelling. The table is closed and exact: a phrase plus a prose
  target. A code target routes to the code audit, never the prose table. An
  unlisted phrasing falls through or refuses by name; it never becomes `Assess`
  by similarity. The answer is the claim table, the contradiction pair, and
  `Unknown` — not a summary.
- [ ] **P5.1 claim graph** — a document projects to claims as nodes; supports,
  aliases, contradiction pairs, and **`entails`** edges
  `(premises, rule_id, conclusion, interval)` are edges. Each claim keeps its
  span. The graph is the existing `compact_prose`/`GraphReport`, not a second
  graph.
- [x] **P5.2 claim fold** — `fold(doc) -> (claim laws, canonical claim closure)`.
  The minimal **derived** claim set preserves the ledger; it is not a summary.
  **Superfluity (A3):** a claim is removable only when a retained claim or rule
  **derives** it on the same interval, with the derivation as the witness; a
  duplicate is the same canonical key; a hedge is a modality, not a claim; an
  unsupported claim is `Unknown` and **kept**, never cut for lack of support.
  The normal form is the claim graph/closure, not a paragraph. See §14.7.
- [ ] **P5.3 termination** — a merge or alias decreases the number of distinct
  entities or claims, under the identity law (token containment, same head, ≥2
  tokens) or a roster; reuse `compact_prose`'s four partitions. A split that
  increases the count needs a paired decrease. A cycle is a bug.
- [ ] **P5.4 confluence** — the final ledger does not depend on claim order. A
  non-joinable pair is a missing identity/alias law or a real ambiguity.
- [ ] **P5.5 extraction** — the claim graph extracts to a canonical prose
  sentence **and** to the shared `Spec`; the document projection is a render
  by deletion only (duplicates and derived claims, with derivation footnotes;
  `Unknown` kept), never a paraphrase. The witness is `re-extract(rendered) ==
  ledger`, zero diff, and every source number preserved outside a cut
  sentence. A5/A7.
- [ ] **P5.6 completeness falsifier** — two paraphrases that entail the same
  claim but compact differently → a missing reader/identity law; record the
  pair.
- [ ] **P5.7 frozen claim and definitional lift (parked)** — an unparsable
  sentence is `Unknown`, labelled `unparsed`, and kept. A definition elsewhere
  in the document may lift it; that is M6, with its own trigger.

**Gate G5:** a 200-claim document compacts to the same ledger under claim-order
permutation; a paraphrase pair with the same ledger but different compaction
names the missing law; `audit` still returns `Unknown` for an unparsable
claim; a cut without a re-extract witness refuses; the three aliases and the
canonical question return identical rows; `analyze <code-file>` routes to the
code audit; a six-document public fixture (council report, news article, patient leaflet,
product recall, charity report, terms of service) covers stated, conflicts,
`Unknown`, and forecast, and its near-misses are not conflicts.

**Falsifier:** a summary counted as compaction; a cut without a witness; a claim
order that changes the verdict; a "most concise" claim that drops a span;
`report on` returns a paragraph; `analyze <code-file>` returns the prose
table; an unlisted phrasing is silently mapped.

## 9. Phase 6 — the ledger and the oracle

- [ ] **S6.1 one ledger** — a repair plan, a fold, and a prose compaction produce
  the same `MoveLedger` shape.
- [ ] **S6.2 `rheo receipt` verifies the ledger** — every witness, every
  frozen constraint, every round-trip; a tampered move fails.
- [ ] **S6.3 M6 stays parked** — the lift activates only when a frozen span
  survives the adapter table, or a refusal names a span. No frozen span, no
  lift.

**Gate G6:** one ledger shape; `rheo receipt` rejects a tampered move; no model
in the answer path; no second retrieval path.

**Falsifier:** a second ledger type; a witness that is not a proof; a lift with
no source span.

## 10. Metrics

All figures are per corpus and per tree, recorded in `tasks.md`. Hard guards are
zeros; yields are measured, never targeted before G0.

| metric | definition | target |
| --- | --- | --- |
| `frozen_violation` | repairs that edit a frozen path/API/contract/goal | **0** |
| `goal_violation` | rewrites that keep the contract but enter a declared goal | **0** |
| `detour_without_frozen` | deferred steps with no adjacent frozen constraint | **0** |
| `move_without_witness` | moves admitted without a checked witness | **0** |
| `termination_violation` | laws that increase the fold measure | **0** |
| `nonjoinable_unnamed` | critical pairs that do not join and are not named | **0** |
| `fold_contract_diff` | folds whose projection differs from the source contract | **0** |
| `prose_cut_without_witness` | cuts not re-extracted to the same ledger | **0** |
| `prose_order_drift` | documents whose ledger differs under claim permutation | **0** |
| `assess_alias_drift` | the three assess aliases and the canonical question produce different rows | **0** |
| `detour_needed` | failures that require a two-step deferred path | measured |
| `repeat_blocked` | paths needing the same edit twice | measured |
| `gate_blocked_moves` | bodies where the per-function gate blocks a proved law | measured |
| `law_yield` | bodies a new law fires on | measured |
| `fold_law_count` | laws in the canonical fold (a report, not the objective) | reported |
| `op_yield` | bodies a new operation law fires on | measured |
| `op_refusal` | operation candidates refused for an equivalence/order/empty case | measured |
| `entailed_claim_pairs` | claims removable only by a named derivation | measured |
| `cost_delta` | a realization's measured time/space change; Observed, never the proof | reported |
| `resource_win` | refinements that strictly Pareto-dominate on the resource profile | measured |
| `incomparable_tradeoff` | refinements refused (or goal-licensed + held-out) for a tradeoff | measured |
| `obligation_unproved` | refinements admitted with an unproved obligation | **0** |
| `contract_pair_findings` | two bodies whose `Spec`s disagree, with two citations | measured |
| `repair_without_oracle` | contract repairs with no authoritative oracle | **0** |
| `prose_gap` | paraphrase pairs with the same ledger but different forms | reported |
| `public_claim_yield` | public claims extracted ÷ hand-labeled claims | measured |
| `public_conflict_precision` | true conflicts ÷ all reported conflicts | **1.0** |
| `public_conflict_recall` | true conflicts found ÷ all labeled conflicts | measured |
| `public_unknown_recall` | `Unknown` rows that name the missing link ÷ all labeled unknowns | measured |
| `public_summary_leak` | public answers that narrate instead of tabulate | **0** |
| `public_genre_gap` | technical yield − public yield | reported |
| `paired_spec_identity` | paired prose/code fixtures whose `Body::key()`/`Spec` is equal ÷ all paired fixtures | **1.0** |
| `op_coverage` | accepted bodies with a canonical operation ÷ accepted bodies, per tree | measured; floor set at the first census, never lowered |
| `live_test_witness` | repairs accepted with a frozen test that was never red or kills no mutant | **0** |
| `prose_law_coverage` | entailment rules that fire, by connective (conjunction, implication, comparative, quantifier, temporal, causal) | reported; a zero is a named gap |
| `rendered_doc_faithful` | rendered compactions that add a sentence, paraphrase, or lose a number | **0** |

Baseline: `tasks.md` at the implementing commit — Rust 4347 / 0; Python
5739/5766; TSX 290/299; tmpagent 1335/1398; prose 2258 claims over 40 docs,
0 contradictions over 252 documents.

## 11. Global falsifiers

The proposal is rejected if any of these holds:

1. A move is admitted without a checked witness.
2. A frozen constraint is entered, or a repair greens by editing the test.
3. A fold changes the contract or a declared goal.
4. A law does not terminate.
5. A non-joinable pair is not named.
6. A "most concise" form adds a law or changes an operation.
7. A prose cut has no re-extract witness or no derivation.
8. A summary is counted as a compaction.
9. Claim order changes the verdict.
10. A model is in the answer path.
11. A second ledger type exists.
12. A lift has no source span.
13. A refinement has an unproved obligation, a non-dominating resource
    profile, or a faster algorithm that changes overflow/NaN/order/effects.
14. A contract repair has no authoritative oracle (test, goal, or doc priority).
15. A paired prose/code fixture has different `Spec`s and the difference is
    not a named missing law.
16. A fold gate ships without an operation-coverage table for its tree.
17. A repair receipt accepts a frozen test that was never red, and no mutant
    of the changed operation is killed.
18. A rendered prose compaction adds a sentence, paraphrases, or loses a
    number outside a cut sentence.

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
- Not a general public-prose claim. The public table is bounded to the measured
  public genres; a document outside them is a named refusal.
- Not one score across genres. The technical and public corpora are reported
  separately; an average hides the gap.
- Not a summary on failure. If the table cannot be produced, the view names what
  it could not read; it does not narrate.
- Not a new logic or a second algebra. The fragment is unchanged.
- Not a scalar score. The frontier is a partial order on form.
- Not a model in the answer path.
- Not "most concise in bytes." The form is the law, not the length.
- Not a ZX/quantum surface. The default is symbolic (`Q = 0`).

## 14. Rollout — the best-bang phases

The proposal's Phases 0–6 are the *capability* order. The rollout below is the
*shipping* order: each R phase has one benefit, one gate, and one falsifier. The
one-month receipt is R1, not the whole arc.

### 14.1 The best-bang table

| rollout | month | best-bang scope | benefit | gate |
| --- | --- | --- | --- | --- |
| **R1 Repair receipt** | M1 | counters, move types, frozen paths, state hash, local witness, `MoveLedger`, `rheo receipt`, plain receipt, **read-only assess receipt** (operation sequence, contract, goal, named refusal) | “Fix this failing test and prove you didn't cheat — and show what the code *is*.” | `frozen_violation = 0`; a seeded two-step detour greens; a tampered receipt fails; the plain receipt is readable; the assess receipt names the operation and the goal, not only a green test; the frozen repro was **red before** and kills a mutant after (A7/C7.3). |
| **R2 Frontier** | M2, **deferred** | partial order, state hash, adjacency | Deferred: it is a repair heuristic and the only phase whose benefit is a temporary worsening. Reopen only when `detour_needed > 0` on a measured corpus. | Reopened only by a measured `detour_needed`; a read-only assess receipt in R1 covers the month. |
| **R3 Fold and law graph** | M3 | Rust + TS/Python fixtures; full adapters P1: termination, local confluence, canonical law graph + extraction, `use_coverage` | “The most direct fold” and “why it stopped.” | `project(fold(body)) == project(body)`; law count decreases; every critical pair joins or is named; test green; the TS and Python fixtures return the same law graph; one law with adapter proof predicates, and a per-language *rewrite* branch is a bug; the canonical form names an **operation** with an equivalence witness, and `law_count` is a tie-break, not the objective; the **paired spec table** is `N/N` equal and the **`op_coverage`** census is recorded per tree (A7/C7.1–C7.2). |
| **R4 Prose claim graph** | M4 | 40-doc technical + 6-doc public fixture: claim graph, order independence, re-extract witness, plain document table (default), academic export | Claims with citations, contradiction pairs, and an honest `Unknown`. | `prose_order_drift = 0`; re-extract zero diff; a paraphrase pair names the missing law; the assess intent returns the cited table; public false-conflict precision is 1.0; the rendered document preserves every source number outside a cut sentence (A7/C7.4); the yield is reported with its connective coverage, not as a pass at zero cuts. |
| **R5 Bounded Gödel step (demo, A7)** | after R6 | the engine's own `rheo-reason`/`rheo-host`: receipt, `better` predicate, held-out check | The agent reviews itself and proves the rewrite does not regress. | Contract preserved; no step erased; law count or residue improves; test green; a failed receipt reverts. Not on the critical path. |
| **R6 One ledger, three readers** | M6 | machine `rheo receipt`; coder diff + law graph; academic claims; public kept / changed / unknown / why | The same proof serves all three audiences. | One `rheo receipt`; the three views agree; no public claim without a citation; the 20-doc held-out set. |
| **R7 The last mile** | M7 | refusal `next`, safe by default, doctor, policy file, timeout | The tool is usable by a new user without reading the docs. | A new user can install, run `doctor`, preview a fix, and gate CI with `--strict`; every refusal has a `next`; no write without `--write`. |

**Capability mapping.** R1 covers Phases 0–2; R2 = Phase 3; R3 = Phase 4; R4 = Phase 5; R6 = Phase 6; R5 is the Phase-6 demo after R6; R7 = the pragmatic surface. The R phases are the shipping order; Phases 0–6 are the capability order. One numbering is enough.

**Sequencing note.** **Decision: R3 before R4.** The fold is the shared law
and the code corpus is the exact first consumer; the prose table reuses its
termination and confluence. If the public fixture fails, swap them. The
law-discovery loop is in R3, so recursive improvement starts there. R5 is the
engine-rewrite demo, after R6; the plan no longer calls a droppable step the
capstone (A7). Dependencies: R1 → {R3, R4}; R6 needs R3 and R4; R7 needs R6.

**R1 — Repair receipt.** The month slice. It turns the DFS into a
proof-carrying repair: the test is frozen, the state is hashed, every edit has a
witness, and `rheo receipt` verifies the ledger. The receipt has two renderings:
the machine JSON and a plain **changed / frozen / tests / unknown** view. The
plain view is part of R1's acceptance, not a later flag. Falsifier: a repair
that greens by editing the test; a receipt that verifies after a tampered move.

**Example.** A crate fails `cargo test` with a borrow error. `rheo fix --repro "cargo test -p foo" --preview` proposes a two-line patch; the receipt says `moved 2`, `frozen 1` (the test), `test green`, and `binding x preserved`. The reviewer sees the test hash unchanged and merges without re-reading the diff twice.

**R2 — Frontier, only if measured.** Built only when `detour_needed > 0` on a
clean corpus. If the counter is zero, skip to R3 and record the loser. The
best-bang scope is the partial order and adjacency, not a general planner.
Falsifier: a frontier that enters a frozen violation; a detour with no obstacle;
a scalar weight.

**Example.** Splitting a function fixes a borrow error but creates a missing import; a one-step tool refuses. The frontier takes the split (raw errors 1 → 2), then the import (2 → 0), and greens. The ledger records the dip and both steps' adjacency to the frozen test.

**R3 — Fold and law graph.** The coder's highest-value slice: a body is a fold
of laws, and the most direct fold is the shortest law sequence, not the shortest
byte string. Termination and local confluence make “most direct” well-defined;
the law graph is the explanation; `use_coverage` closes the writer-side refusal
class. The **law-discovery loop** is the recursive lever: a new law is a row
that must fire on ≥N real bodies, keep the clean corpus byte-identical, and
pass the covering test; it can feed R4. Rust is the first adapter; TypeScript
and Python adapters are **P1**, each a lexer + block splitter + statement table,
not a second engine. The same law graph must hold in all three; a
language-specific branch is a bug. Falsifier: a fold that changes the contract;
a “concise” form that adds a law; a non-joinable pair not named; the TS or
Python fixture needs a language branch.

**Example.** A 40-line guarded accumulator becomes `guard → filter → fold(sum)` and a two-line iterator chain; `--why` says it stopped because no law reduces the law count. The reviewer edits the `fold` law, not forty lines.

**R4 — Prose claim graph.** The academic's and the public's highest-value slice:
claims are nodes, supports and contradictions are edges, and the ledger is the
oracle. The smallest scope is the 40-doc technical corpus plus the 6-doc public
fixture in §14.3, order independence, and the re-extract witness. No general paraphrase. The plain table is the default for
the assess intent (`report on`, `analyze`, `assess`) on a document; `--json`
opts into the machine envelope. A single question still gets its cited answer.
The table is closed, and a code target still routes to the code audit. The
public table is bounded to the six genres in §14.3; a document outside them is
a named refusal. This is R4's acceptance, not a later flag. Falsifier: a summary counted as compaction; a
cut without a witness; a claim order that changes the verdict.

**Example.** A 30-page council report on a new bus lane. A resident asks, “Report on the bus-lane report” — one of the aliases for “what does this say, and does it contradict itself?” Rheo returns:

| what it says | where | status |
| --- | --- | --- |
| “62% of residents supported the scheme” | p. 3 | stated |
| “fewer than half of residents supported the scheme” | p. 19 | conflicts with p. 3 — same consultation |
| “journey times will fall by 15%” | p. 7 | `Unknown`: no baseline or measurement period |
| “emissions are expected to fall” | p. 12 | a forecast, not a result |

The resident sees what the report says, where it says it, and what it does not
settle — without reading 30 pages and without a summary that hides the conflict.

**R5 — Bounded Gödel step (demo, after R6).** The self-rewrite needs the
receipt and the fold. The proved predicate is `contract_preserved ∧
no_step_erased ∧ no_frozen_violation ∧ (law_count_after < law_count_before ∨
residue_after < residue_before) ∧ test_green`. That is a bounded Gödel step,
not a global utility proof. The law-discovery loop is R3; this is the engine
rewrite demo, outside the critical path (A7). Falsifier: a self-rewrite that
passes the test but changes the contract.

**Example.** The agent rewrites one of its own refused bodies from a 40-line loop to `fold(sum)`; the receipt proves the contract is unchanged, no step erased, the law count lower, the suite green, and the held-out corpus better. A second rewrite that would erase a binding is reverted with a named refusal.

**R6 — One ledger, three readers.** The envelope is last because it depends on
the fold and the prose graph. The coder gets the diff and the law graph; the
academic gets claims and citations; the public gets kept / changed / unknown /
why. One `rheo receipt`; no second engine, no summary, no claim without a
citation. Falsifier: a public answer with no citation; a public answer that
omits a refused row; a `check --receipt` that shadows the certificate verifier.

**Example.** One repair yields one ledger: the coder sees the diff and law graph; the academic sees the claim and citation; the public sees “3 lines changed, tests untouched, build passes, one thing I couldn't check.” All three agree because they read one ledger.

### 14.2 R7 — the last mile

R7 is not a new capability. It is the trust and polish around R1–R6. The plain
views are not here: they are acceptance tests of R1 (the repair receipt) and R4
(the document table). The machine envelope is R6; R7 does not repeat it. R7 is
what a person who has not read this document still needs.

**Example.** A new user runs `rheo doctor` (missing `bwrap` → install command),
then `rheo receipt --json --strict` in CI; a refusal says “test file frozen;
run `rheo fix --preview` to see the patch.” No dead ends.

- [ ] **P7.1 Refusal `next`.** Every refusal carries `reason_code`, a plain
  `why`, and a `next` that is a command or a question, never “try again.” This
  is the first item for both audiences. Gate: no refusal without a `next`.
- [ ] **P7.2 Safe by default.** Every write verb requires `--write`; preview is
  the default. `simplify` stays preview-first. Gate: no write without
  `--write`.
- [ ] **P7.3 `rheo doctor`.** Check only the declared tools; a missing optional
  tool warns, a missing required tool fails; print the resolved policy and test
  command. Gate: a missing tool is a named refusal, not a hang or a bare
  “refused.”
- [ ] **P7.4 Policy file (P1).** `rheo.toml`: `frozen`, `test`, `write`;
  `--strict` makes a frozen violation or an unknown a non-zero exit.
  `language` is derived; the policy overrides only an ambiguous glob. Optional;
  defaults from `Cargo.toml` / `package.json`; hash it into the receipt. Gate: a
  receipt needs no flag the policy declares.
- [ ] **P7.5 Latency guard (P1).** `--timeout` on the external oracles only —
  the LSP, the suite, the network — naming the phase, the elapsed time, and the
  knob. No partial write. Gate: a cold LSP or a loaded machine returns a named
  refusal.

**Priority.** P7.1–P7.3 are P0; P7.4–P7.5 are P1 (ship after the first three).

**Moved out of R7.** The academic export (`--claims --jsonl`,
`--contradictions --report`) is R4/R6 work; the workspace summary
(`check . --summary`) is an R3/R6 coder feature. Both are acceptance tests of
the phase that produces the ledger, not last-mile flags.

**Gate R7 (P0):** a new user can install, run `doctor`, preview a fix; every
refusal has a `next`; no write happens without `--write`.
**Gate R7 (P1):** `--strict` after the policy file; a frozen violation or an
unknown is a non-zero exit.

**Falsifier:** a refusal with no `next`; a write without `--write`; a hang; a
receipt that needs a flag the policy file declares; a public answer with no
citation.

### 14.3 The public-genre boundary

The 40-doc corpus is technical prose. The public table is a different genre.
The public surface is bounded to the six genres below until a fresh set says
otherwise.

| document | what it must test | near-miss it must not flag |
| --- | --- | --- |
| council report | stated, conflict, `Unknown`, forecast | “capital cost” vs “total cost” |
| news article | quoted vs direct claim; a date conflict | two different events |
| patient leaflet | dose, warning; a real conflict (“take 2” vs “do not exceed 1”) | adult dose vs child dose |
| product recall | model + date scope | two models, different dates |
| charity report | a table row; a percentage | two denominators |
| terms of service | “may” vs “must”; a conditional | a permission is not an obligation |

**Gate.** A real public document yields one true conflict with both citations,
one near-miss that is not a conflict, one `Unknown` that names the missing link,
one forecast, one quoted claim, and one table row. **Decision rule:** conflict
precision `1.0` and recall ≥ `0.5` → ship with a named coverage boundary;
precision `< 1.0` → refuse the public view; recall `< 0.5` → ship the table and
name the missing law. **Fallback:** if the table cannot be produced, the view
names what it could not read (table, pronoun, baseline) and does not summarize.

**Metrics are per genre.** The six `public_*` rows in §10 are reported beside
the technical corpus, never averaged into one score.

### 14.4 Stop rules

1. **R1:** run Phase 0; record every counter and the bucket. **If a counter's
   class has no reproduced body, close that slice.**
2. **R2:** only if `detour_needed > 0`; otherwise record the loser and skip.
3. **R3:** a law that never fires is a loser; a non-joinable pair is named, not
   hidden.
4. **R4:** the re-extract witness is the gate; a summary is not a compaction.
5. **R5:** a self-rewrite is kept only with the receipt; a failed receipt
   reverts.
6. **R6:** one ledger, one `receipt`; the three views agree.
7. **R7:** no new capability; if an R1–R6 phase slips, R7 waits. The last mile
   is not a place to hide a missing capability.

### 14.5 Amendment A1 — the measuring half of R3 runs now (2026-12-03)

**Decision.** Promote **C4.1** (law discovery: a law must fire on ≥N real
bodies) and **C4.8** (two contract-equivalent bodies with different canonical
forms → a missing law) from R3 to the next measured step, ahead of R1. Nothing
else in R3 moves: C4.2 (fold), C4.3 (concision frontier), C4.5–C4.7
(termination, confluence, law graph + extraction) and the `MoveLedger` stay
behind Phase 0 and R1.

**Why.** Law discovery had been done by hand and produced two zeros in a row:
the guard-subsumption law had **0 valid instances** over six real trees and this
repository's Rust, and the push-loop law had **7 sites, none canonical**. C4.1
is that rule stated as a measurement (≥N real bodies, otherwise a recorded
loser); C4.8 is the instrument that turns "another law by hand" into a named
gap. The cost is a corpus scan, not a mechanism.

**What changes.** The next optimizer step is a measurement per tree:
(a) statement-sequence shapes repeated ≥N times that no law owns;
(b) pairs of functions whose sentences are equal while their canonical bodies
differ. Both counts go in `tasks.md`; only a fired shape gets a law.

**What does not change.** R1 is still the first *shipping* slice (the repair
receipt); Phase 0 counters still gate any mechanism; no `MoveLedger` before
R1; a zero is recorded and never promoted into a law.

**Gate.** The two counts per tree in `tasks.md`, and, for each fired C4.8 pair,
the two sentences and the two canonical forms. **Falsifier:** a promoted law
with no ≥N bodies; a "missing law" claimed from a sentence difference that is
spelling, not structure.

**Result (first run, 2026-12-03).** `chatformer/website/src`: 60 functions, 0
equal-sentence groups. `opt-webui/src`: 704 functions, 3 groups — two genuine
duplicates (same sentence *and* same body: `ChatStore.getActiveProcessingState` /
`getCurrentProcessingStateSync`, and `MCPStore.availableTools` / `getToolNames`)
and one basename artifact (two `+page.ts` files). **C4.8 fires zero times:** no
pair has equal sentences with different canonical bodies, so no missing law is
claimed. The duplicates are the concision the corpus actually contains; the
follow-up is a same-sentence **report** (tasks 4.12), not a law and not a
rewrite by default.

### 14.6 Amendment A2 — the line-law seam is a token stream (2026-12-03)

**Decision.** The line laws that feed C4.2/C4.5–C4.7 (`inline_returns`,
`fold_return_locals`, `inline_call_argument`) must read an **adapter-lexed
token stream**, not a syntax flag table. `LineSyntax` (bare binding,
terminator, tail, comment, `mask: fn(&str) -> Vec<bool>`) was a measured first
cut; it is a loser as a multi-language seam. The stream is
`Token { kind, start, end }` with a closed `TokenKind`: `Ident`, `DeclKw`,
`ReturnKw`, `DeclAssign`, `Assign`, `CompoundAssign`, `Op`, `Literal`,
`Comment`, `Delim`, `Terminator`, and interpolation tokens (`InterpOpen`,
`InterpClose`, `InterpSpec`, `InterpDebug`). One non-lexical fact stays data:
`tail_is_return`.

**Why.** `LineSyntax` cannot express Go `x := v` (declare) versus `x = v`
(assign), block comments, or an f-string format spec; it forced the shared
laws to recover interpolation by peeking at `$`/`!code`. A `Vec<bool>` mask
erases the difference between a plain `{…}`, a template `${…}`, an f-string
`{…}`, a format spec, and a debug spelling. Measured wrong rewrites:
`f"{n:x}"` → `f"{n:2}"`; `f"{x=}"` changes the debug spelling;
`f"{item!r}"` becomes a nested same-quote string; a comprehension,
conditional, generator, or walrus/comprehension target re-evaluates, skips, or
rewrites a store; a Rust `format!` is data, not interpolation.

**What changes.** The laws are unchanged; the **adapter** lexes. A fourth
language (Go) is a lexer and a token-kind table, not new flags. Interpolation
is paired tokens, so a format spec, conversion, or debug spelling is never an
`Ident` and the law refuses it. `TS_LINE`/`PY_LINE` become lexer
configurations, not law branches.

**One law; adapter proof predicates.** The rewrite is one law; the **proof
obligations** are the adapter's: `is_fresh_local` (Rust `let`, TS
`let`/`const`, Python bare assignment unless `global`/`nonlocal`),
`is_pure_value` (Rust field/move rules, Python `@property`/`__add__`, TS
getters/`valueOf`), and one shared **non-interference** check: a fold may not
cross a later kept binding that writes or shadows a free variable of the folded
RHS. A per-language *rewrite* branch is still a bug; a per-language *proof
predicate* is the syntax seam.

**What does not change.** C4.1/C4.8 (the measuring half) and R1 are untouched;
no `MoveLedger` before R1; no law is promoted from an example.

**Gate/falsifier.** The Go pair `x := a + 1; return x` (inline) versus
`x = a + 1; return x` (refuse) is one test; `y = a or f(); return y.strip()`
must parenthesize or refuse; `f"{n:x}"`, `f"{x=}"`, `f"{item!r}"`, and the
comprehension/conditional/generator/walrus cases must refuse. A law that needs
a new flag to accept a fourth language, or a substitution that reorders, skips,
or repeats an effect, is the loser.

**Result (first narrow cut, 2026-12-03).** The current `inline_returns` accepts
only exact `return name` and one template literal with one interpolation
exactly equal to the binding. On real `anyio` the proposals drop **37 → 1**
(the 36 wider call-argument sites are refused); the six wrong shapes refuse;
`double`/`area`/`greet` still rewrite. `LineSyntax` is retained only as the
transition row until A2 lands; tasks **4.15** carries the migration.

**Result (seam slices, 2026-12-03).** The operator run is one longest match:
`=` alone is `Assign`, `+=`/`<<=`/`??=` are `CompoundAssign`,
`==`/`!=`/`<=`/`>=`/`=>`/`===`/`!==` are `Op`, `:=` is `DeclAssign`. The old
single-byte test read the `=` of `==`/`+=` as an `Assign` (the AGENTS-16
failure). `has_line_comment` now reads `TokenKind::Comment`, so `//` inside a
URL is data and `/* … */` is seen. `inline_call_argument` refuses a deferred
slot (closure/lambda, comprehension/generator, conditional, short-circuit
`&&`/`||`/`??`/`and`/`or`, walrus store target): a value cannot move from one
evaluation to zero or many. Python now runs `fold_return_locals` and
`inline_call_argument` after `inline_returns`. The remaining seam is the six
`LineSyntax` flags plus the raw helpers in `optimize.rs`; the ordered migration
is tasks 4.15. The binding row is now token-based (`binding_with`): Go `x:=v`
without spaces, one write only, an optional annotation, and the trailing
`;`-stripped value; a tuple pattern, `let mut`, a chain, and a Python
annotation refuse. Mention counts now read the `Ident` stream too: a string,
comment, member, or struct key is not a use; a Rust formatting macro's `{name}`
is; `xé` is one identifier (the lexer consumes Unicode letters and never slices
a byte). `whole_value` is token-depth too: a top-level `;` refuses while
`[0; 4]` is a repetition, a trailing operator/open delimiter refuses, a closing
delimiter is whole, and a `)` inside a string is data. Interpolation
substitution now splices an `Ident` token (plain template/f-string
interpolation included; a property, object key/shorthand, string, Rust format
literal, format spec, or debug spelling refuses), and the `object_inside`
`$`-peek is deleted. `argument_is_deferred` now splits top-level commas from `Delim` tokens and
`deferred` reads closure/lambda/arrow/comprehension/conditional/short-circuit/
store tokens. The return/binding row is token-derived too: a bare `Assign`
gated by the locals table, a `ReturnKw` plus the last `Terminator`, a bare tail
from `Language::implicit_tail()` (Rust only), and a template from its
`InterpOpen`/`InterpClose` tokens. `LineSyntax` holds only `language`; the
string flags are gone. The wrapper-to-`Language` collapse and the now-unused
`line::*_mask` helpers are the next cleanup.

### 14.7 Amendment A3 — the goal is semantic, not a shorter line (2026-12-03)

**Decision.** Keep the move calculus, the contract column, and the ledger. Add
three obligations that make the plan a **super compiler** rather than a repair
ledger:

1. **Goal set.** The frozen column is `(contract, goal)`. `goal` is a set of
   declared claims/invariants (idempotence, ordering, no network, API shape, a
   paper's thesis). A rewrite is legal only if it preserves both. The contract
   is local; the goal is the app's or paper's law. A goal violation is a
   finding, not a style change.
2. **Operation vocabulary.** C4.2/C4.3 use the **existing** `Body`/`Spec`
   vocabulary (`Body::{Reduce, ArgMin, Fold, FoldBy, Quantify, FilterJoin}`,
   `Reduction::{Sum, Product, Max, Min, Count, Average}`), not a second list,
   with a **body-to-operation equivalence witness** under the contract. Each
   operation row carries its identity, associativity/commutativity,
   order/stability, empty, overflow/NaN, and duplicate cases; `sort`/`unique`
   are lawed or refused. The fold orders by operation count/depth;
   `law_count` and bytes are reports. A shorter line that is not the operation
   is not a fold.
3. **Prose redundancy.** P5 adds an **entailment/superfluity** law: a claim
   entailed by another in the same scope is a finding with the **derivation**
   `(premises, rule_id, conclusion, interval)`; a duplicate is the same
   canonical key; a hedge is a modality; an unsupported claim is `Unknown` and
   **kept**. A claim is removed only with its derivation. The prose normal form
   is the claim graph/closure.

**Why.** C4's current fold measures a law sequence; the line laws are a seed.
Without a goal and an operation vocabulary, "concise" remains a syntactic proxy
(a shorter line), the same failure v1's byte mask had one level up. The ledger
is the trust layer; it is not the compiler's semantics.

**What does not change.** R1 remains the first *shipping* slice; the
`MoveLedger` stays behind Phase 0 and R1; no model in the answer path; a
refusal is first-class.

**What runs now.** The measuring half of A1 (C4.1/C4.8) stays; add **P5.1/P5.2
measurement** (entailed-claim pairs and redundant prose sentences) to the same
measuring window. No fold machinery, no prose mechanism.

**Gate/falsifier.** A rewrite that preserves the contract but breaks a declared
goal; a fold to `sum` that changes order, overflow, or NaN behavior; a shorter
line that is not the operation; a prose cut that removes a non-entailed claim or
drops a citation. Each is a loser for A3.

**Status.** Proposed; the measuring half runs now, the machinery waits for
Phase 0/R1. The next operation-vocabulary measurement is tasks **4.16**; the
prose measurement is **10.3**. **10.3 landed (2026-12-03):** `entailments` adds
`identity` and `and-elimination` edges over one `GraphReport`; a sentence whose
every claim is a derived conjunct of a retained compound is removed only with
the edge as its invariance allowance. Measured on the 5-book `corpora/text`:
HTML5 **434 claims, 34 identity pairs, 34 duplicate sentences removed**, 0
and-elimination; the conjunction fixture removes 1 and is `sound`. The 40-doc set is present at
`crates/rheo-read/tests/gold/prose-docs/` (40 docs, 2258 gate claims, 1081
compact-admitted claims). Measured at `84188c6`: **1 `identity` pair, 0
`and-elimination`, 0 sentences removed, 133 `prose_gap` candidates**, 0
non-sound docs. The 5-book figures are the diagnostic cross-check. **P5.6 is
instrumented (review-only):** the compact report lists near-duplicate
candidates over non-scaffolding sentences (bibliography/page-furniture filtered,
content-word containment witness), labelled `suggested, not observed`; the
introduction yields **5** and the Undivided Universe markdown **677**, while the
exact `entails` remain the only cuts. A candidate is never a removal.

**A4 (2026-12-03).** A3 is wired into the spine: the frozen column is
`(contract, goal)` (the §1 table and M1.2/M2), M4/C4.2/C4.3/G4 use the existing
`Body`/`Reduction` operation vocabulary with a finite witness grid, P5.1/P5.2
use an `entails` derivation edge and a closure normal form, and **R2 is
deferred** (R1 carries a read-only assess receipt). A3 no longer sits beside
the spine.

**First measurement (2026-12-03).** Real operation candidates: `support_of`
(boolean `any`), `Camera.at`/`Follow.at` (argmin), `mean_cohesion` (mean);
identical-arm dead guards in `eval_holon_field` and `systems.rs`; and a
doc/body guard mismatch in `fracture.rs:50` (doc 1.8 versus body 1.75 plus a
cohesion clause) that is a real gameplay bug. The landed operation
laws are the boolean accumulator (4.17), the partial `Min`/`Max` (4.22), the
sort-then-first refinement (4.19), and the argmin source law + `Body::ArgMin`
(4.23/4.23b). The contract predicate (10.4) is landed for Rust: the real
`fracture.rs:50` reports the doc's `energy >= 1.8` against the body's `1.75`
with both citations; a prose doc with one fenced threshold is partial and only
the shared-lhs difference is claimed, never a per-phrase alias.

### 14.8 Amendment A5 — one refinement object, not a cost row (2026-12-03)

**Decision (corrected after Neon).** A separate tier-2 "cost row" is a loser:
it splits one relation into two vocabularies. Use **one** object:

`(CanonicalOp, RealizationForm, ResourceProfile)`

- `CanonicalOp` is the existing `Body`/`Spec` — **what** is computed
  (`Quantify`, `Reduce(Sum/Average)`, `ArgMin`, `FilterJoin`,
  `Transform(Collect)`).
- `RealizationForm` is **how** (`ImperativeLoop`, `IteratorChain`, `TwoPass`,
  `FusedOnePass`, `SortThenFirst`, `SingleScanMin`, …). The planner's
  `Realization` is a name collision; use `RealizationForm` here until it is
  renamed.
- `RefinementLaw` maps `(Op, RealizationForm_a) -> (Op, RealizationForm_b)` under a
  closed obligation catalog; A4 and A5 are the **same** `Move`/`Witness`/ledger.
- `ResourceProfile = (passes, comparisons, allocs, extra_space)`, derived
  deterministically from the IR, compared **componentwise** in a partial order;
  never a scalar.

**One ledger row, two admission laws.** A4 and A5 share the **row**
`(op, from, to, obligations, witness, profile)`; they do not share the
admission predicate. A4 is a normalization (equivalence, equal-profile
canonicalization is admitted); A5 is a refinement (strict Pareto, or a
goal-licensed tradeoff). The witness is a sum: `Equivalence | Refinement`.
This is why 4.17 (equal-profile `any`) is an A4 move and must not be refused
by A5's strict rule. A4 and A5 are one ledger, not one admission law.

**Soundness.** Admit a refinement only when:

1. every obligation is **Proved** from adapter facts (`has_break ∨
   pure_predicate`, `sorted_binding_dead`, `total_order_no_nan`,
   `tie_break_preserved`, `pure_comparator`, …);
2. the goal is **fail-closed**: numeric exact, source order, exact effects, API
   exact; only explicit relaxations (`ties = AnyMin`, `order = Unordered`,
   `alloc = Permitted(Linear)`) unlock a change;
3. `ResourceProfile(after)` strictly Pareto-dominates `before` on every axis,
   with at least one strict; an incomparable tradeoff refuses by default. It is
   admitted only when the goal licenses the traded axes **and** a held-out p95
   win plus a degenerate-regime guard pass; it is `Observed`, never a universal
   proof. A corpus number never authorizes a semantic change;
4. the finite grid (empty, singleton, boundary, NaN/overflow/tie/dup) is a
   **falsifier**, not an equivalence proof: it must agree, a seeded mutant must
   disagree, and a disagreement is a hard law bug.

**Measure before a rewriter.** No A5 rewriter before an A1-style corpus scan
for `two_pass_same_collection`, `sort_then_first`, `nested_contains`, and
`unfiltered_exact_size_push`; a zero-hit shape is a recorded loser. Add
`ArgMin` to `Reduction` only if `Camera.at`/`Follow.at` is real — they are; it
is a `Body` row (4.23b), not a `Reduction` variant. Build **one** strict-Pareto
law first (`two_pass -> one_pass` or `sort_then_first -> min_by`), then the
certificate end-to-end.

**First strict-Pareto results (2026-12-03).** Two in-project sites and one
read-only witness:
- `crates/rheo-read/src/query/mod.rs:1233 first`: `sort_by_key` + `first` +
  a later `filter(page == min)`.
- `crates/rheo-cli/src/repair.rs:220 choose_action`: `sort_by_key` +
  `if let Some(...) = candidates.first()`, no later use.
- `../dzog3d/crates/dzog-play/src/play.rs:1472 fuse_light_field`:
  `sort_by` + `order[0]` (read-only; witness, not applied).
Profile for the two in-project sites: **comparisons n log n → n; allocs 1 → 0;
extra_space O(n) → O(1); passes equal** (a stable sort's merge buffer is the
O(n) space; the rewrite is not “no alloc/space change”). The law checks
`stable_sort`, `pure_key` (a field/tuple path, never a call or operator),
`one_later_use`/no later use, and `order_sensitive` (no `take`/`last`/`dedup`/
`windows`/`rev`/`sort`/`nth`/`skip`/`step_by` after the filter). `Min` is
enough for these rows; `Camera.at`/`Follow.at` are the `Body::ArgMin` row
(4.23), landed separately.
This is the first `(CanonicalOp, Realization, ResourceProfile)` row, not a
separate cost table.

**ArgMin correction (2026-12-03, tasks 4.23).** The first argmin law was a
recorded loser on IEEE-754: `partial_cmp().unwrap_or(Greater)` lets a NaN win
(`[1.0, NaN]`), `total_cmp` breaks `-0.0`/`+0.0` and `-NaN`, and `!d.is_nan()`
lets an overflowed `+INFINITY` win. The loop's seed is `distance = +INFINITY`
and its test is `d < distance`, so the exact domain is `d < +INFINITY`;
filtering it makes `partial_cmp().unwrap()` total. The key is mapped once per
element (the source evaluates `d` once) and the map binds the source's own
binders, so there is no `2(n-1)` work and no `a`/`b` capture. `ArgMinFacts`
records each obligation, and A4 normalization now needs a strict
`canonical_rank` increase, so the reverse move is refused. Measured on
`tmpagent/argmin-probe`: both real bodies rewrite, the five adversarial vectors
pass, `check` is 2/2 byte-exact, and re-optimize is a no-op. `Body::ArgMin` is
4.23b (one canonical op for 4.19 and 4.23), landed in Rust, TypeScript, and
Python.

**4.23b — the one ArgMin row (landed inert, three emitters).** Do not put a Rust
`project` string on the IR. The row is
`Body::ArgMin { transform, key: (param, expr), target: Element|Index,
tie: First|Last, order: KeyOrder, no_winner: Partial|FirstIndex }`, where
`KeyOrder = Total | Partial(KeyDomain)` and
`KeyDomain = NotNan | BelowPosInf | Finite`. `BelowPosInf` is the exact domain
of the `distance = +INFINITY; if d < distance` loop; it excludes NaN and an
overflowed `+INFINITY`, which is what makes `partial_cmp` total. The empty guard
and the tail (`offsets[best]`, `xs.get(best).copied()`) stay in the enclosing
`SequenceBody`, so `Camera.at` and `Follow.at` are one row. 4.19 is
`Element, Total, Partial`; 4.23 is `Index, Partial(BelowPosInf), FirstIndex`.
Adapter proof predicates: `domain_preserved`, `tie_preserved`,
`single_key_eval`/`pure_key`, `sentinel_dead`, `no_capture`. The types and the
variant are landed; Rust/TS/Python emit the `Index, First, BelowPosInf,
FirstIndex` row (Rust also `Element, Total, Partial`), and every other policy
refuses by name. The prose reader is landed: `argmin_clause` reads the
comma-free index/element sentence, `spec`/`sequence` carry `argmin_index` /
`argmin_element`, and a bind + argmin is a `SequenceBody` tail. The two
certificates build a `Body::ArgMin`, so `Refinement.op` is `Body::key()`. The
other projection closes: the writer's chain reads back as the same sentence
(`code_prose::argmin_body`) and `mechanism_summary` names it.

**Boundary (4.23c/4.23d, landed).** The prose form is a controlled, comma-free
sentence; a general-English paraphrase refuses. The key may name outer
parameters (`time`); `signature()` now binds every free identifier with the
element type, and a `Total` element key over a float refuses by name because
`f64` has no `Ord`. The Rust writer still refuses an argmin without a declared
signature; TypeScript and Python infer it (the Python `add` path writes and the
8 adversarial vectors pass). The key's arithmetic method is adapter spelling:
`(x).abs()` becomes `Math.abs(...)` / `abs(...)`, and a method outside that
closed set refuses rather than leaking Rust syntax.

**A4 orientation.** `accepted_normalization` requires
`to.canonical_rank() > from.canonical_rank()` in addition to a no-worse profile
and proved obligations; equality alone is symmetric and can cycle (C4.5). The
ledger witness is a sum `Equivalence | Refinement`, not two unguarded booleans.

**Landed (first certificate, 4.21).** `Body::key()` erases
`prefix`/`binders`/`copied`/`cloned`/`map_ref` and alpha-normalizes every scoped
binder to `_0`/`_1` (whole identifiers only, never `x.field`, never quoted
text); `refine.rs` carries
`Cost`/`ResourceProfile` (componentwise `dominates`)/`RealizationForm`/
`Obligation`/`Refinement`; `profile(form)` derives the tuple, not a field.
`sort_then_first` builds `sort_first_certificate` and emits only if accepted:
`SortThenFirst → SingleScanMin`, comparisons `NLogN → Linear`, allocs
`Const → Zero`, extra_space `Linear → Const`, passes equal. `Min`/`Max` over an
empty collection now carry `identity: None` and `Type::OptionInt` (4.22,
landed). `ArgMin` is a `Body` row, not a `Reduction` variant, because it carries
the key and the tie/empty policy; it is landed inert with three emitters
(4.23b). Gate 516 is green; the figures are in `tasks.md`/`tasks.md`.

**Refuse.** `HashSet` as a default (space/alloc/API bounds); `with_capacity(
xs.len())` on a filtered or non-`ExactSizeIterator` loop (OOM contract); float
reassociation or a NaN-changing `argmin`/`mean`; a grid- or test-only proof; a
raw `cost_delta` as the proof; a second cost table or engine.

**Cross-body contradiction and witnessed repair.** A contract is not only
doc-vs-body: two functions' `Spec`s can disagree (`f` returns `Result`, `g`
assumes `T`; an invariant holds in one, not the other). Add a `contract_pair`
audit with two citations. A repair is legal only when a named oracle (a test, a
goal, a doc priority) chooses the authoritative side; otherwise `Unknown`.

**Sequencing.** A line-level operation law with a real consumer (4.17) may land
before R1; the fold search/`MoveLedger` waits.

**Why.** A4 can say "this loop is `any`"; the unified object lets it say "this
sort-then-first is `min-by`" without a second vocabulary. The finite grid and a
raw benchmark are the two false proofs Neon named; a refinement certificate and
a componentwise resource order are the checks that survive offline. The ledger
row is one; the admission predicate is two.

**Falsifier.** Two distinct ledger-row types; a scalar weight; a grid accepted
as proof; a benchmark authorizing a semantic change; a cost claim with no
`ResourceProfile`; a contract repair with no oracle; an equal-profile A4 move
(`any`, equal profile) refused by A5's strict rule.

### 14.9 Amendment A7 — the super-compiler acceptance (2026-12-03)

**Decision.** Keep the phases and the ledger. Add four **P0 acceptance gates**,
three P1 items, one deletion, and two corrections. The question is not whether
the pieces work; it is whether the completed plan *exhibits* one complex. The
evidence says it does not yet: the 40-doc corpus exists and yields **1
entailment in 1081 compact-admitted claims (2258 gate claims) with 0 cuts**; no test asserts a paired prose/code
`Spec`; `goal_violation` has no oracle in the repo; and a real technical
document (`The_Undivided_universe.md`) loses three numbers and exits 1.

**P0 gates.**

1. **C7.1 paired spec gate.** A table of `(sentence, body, language)` where
   `project_prose("body", sentence)` and the adapter's body projection return
   the same `Body::key()`/`Spec`, and both directions re-read. Initial rows:
   argmin index/element, filter+map+join, boolean quantifier, fallback, digit
   count, list join, quotient/remainder, guard chain, filter emptiness. A
   mismatch is a named missing law; a skip is not allowed. R3's gate adds
   `N/N equal, 0 wrong`. The table lives in the **adapter** crate
   (`crates/rheo-rust/tests/paired_spec.rs`), not `rheo-reason`: the engine may
   not depend on an adapter, and the adapter owns the body projection.
2. **C7.2 operation coverage census.** Per tree, every accepted body is a
   canonical operation or a named refusal cause (`effectful`, `multi_write`,
   `external_call`, `unknown_type`, `no_operation_row`, …). `op_coverage` and
   the top causes go in `tasks.md` with the tree. The first census sets the
   floor; later runs may not lower it. A fold gate without the table fails.
3. **C7.3 live-test witness.** R1's frozen repro must be red before the move
   (digest recorded) and, after it, the covering test either names the changed
   function or kills a seeded mutant of the changed operation.
   `Witness::LiveTest { red_before, mutant_killed }`; otherwise the witness is
   `Unknown`. Freezing a test that never failed is not a proof.
4. **C7.4 prose yield, render, numeric invariance.** R4 reports
   `entailed_claim_pairs` **and** `prose_law_coverage` by connective, with the
   refusal cause for each uncovered class. P5.5 renders a document by deletion
   only; the witness is `re-extract(rendered) == ledger` and every source
   number preserved outside a cut sentence. The 40-doc 1/1081 compact baseline is a
   named gap, not a pass. The Undivided Universe `number_diff` is the first
   falsifier.

**Result (first cut, 2026-12-03).** The Rust table holds **11 rows: 6 equal,
5 named gaps**. Equal: argmin index/element, filter+map+join with a literal
separator, quantifier, fallback, and list join under the render reader. The
gaps are pinned with their causes: the `comma` metavariable, the digit-count
`Quote`, the uninterpreted default `.join`, the parenthesised `divmod` quote,
and the non-normalised `+` order. Two reader laws fell out: Rust
`explain_function` now reads `.iter().any`/`.all` as the quantifier sentence
(the TS adapter already did), and `quantify_clause` accepts the unfenced
one-letter pattern that `harmonize` produces. `round_trip` stays
**exact=4606, lossy=15, wrong=0**; the fixture file is excluded from the corpus
so a test table cannot move the score. The gaps are the next C7.1 work, not a
pass.

**C7.2 first census (2026-12-03).** `cargo run -p rheo-rust --bin
op_coverage -- --detail` over the four trees:

| tree | accepted | operations | coverage | quote | restate | sequence | control | state | loop | compute | unbuilt |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| rheo | 4284 | 29 | 0.67% | 1243 | 488 | 2329 | 181 | 12 | 0 | 0 | 2 |
| dzog3d | 1982 | 6 | 0.30% | 678 | 152 | 1067 | 53 | 25 | 0 | 1 | 0 |
| dzoglang2d | 274 | 0 | 0.00% | 35 | 24 | 195 | 8 | 11 | 0 | 0 | 1 |
| tmpagent | 875 | 124 | 14.17% | 232 | 43 | 380 | 27 | 11 | 2 | 56 | 0 |

The denominator is the finding: the operation vocabulary names **29 / 4284**
repo bodies (0.67%), 6/1982 in `dzog3d`, 0/274 in `dzoglang2d`, and 124/875 in
`tmpagent`. `sequence` (unit/statement bodies) and `quote` (an unread value
expression) dominate; the next law is a value reader, not another line rule.
The test floor is **50 bps** for `rheo` and **1350 bps** for `tmpagent`
(`crates/rheo-rust/tests/op_coverage.rs`); the external trees are manual
because they are outside the clean checkout. A drop fails; a gain is evidence.

**C7.3 first slice (2026-12-03).** `evidence::Witness::LiveTest` records the
red-before digest and the mutant-killed verdict. The `repair/v1` ledger adds a
`live` observation, and a `live_test` step only when both are true. `fix`
proves an edit by reverting it, rerunning the frozen repro (must fail),
re-applying, and rerunning (must pass); the first seed is the pre-move body.
`rheo receipt --ledger <path>` verifies the pack and prints
changed/frozen/tests/live/unknown; a tampered live payload fails. The Go
attested fix is the end-to-end fixture. **Boundary:** the multi-step planner
has no reversible single edit, prints `live: unknown`, and its
`repair-plan/v1` ledger is refused by this receipt; the planner live seed is
the next slice.

**C7.4 first slice (2026-12-03).** The Undivided Universe failure was a
**wrapped numeric claim**: the LP audit normalized a line break and a terminal
period, the reader kept both, the raw-string `numeric_sentences` match missed
the claim, and the sentence was cut as `meta_discourse`. `sentence_key` now
normalizes whitespace and terminal punctuation before the numeric match. The
document is sound: exit 0, **numbers 180 -> 180**, `number_diff 0`, a
**905,720**-character clean render from a 927,220-character source, and a
**910,352**-character annotated render with the cut ledger. `cuts` carries every
cut; semantic cuts (duplicate/entailed) get their own footnote, layout cuts are
grouped by page and reason. The 40-doc gold renders **40/40 sound**
(`crates/rheo-read/tests/compact_render.rs`), and `prose_half` stays
**2258/2258** render-exact.

**C7.4 coverage table (2026-12-03).** The 40-doc aggregate is **identity 1,
implication 1, conjunction 0, comparative 0, quantifier 0, temporal 0, causal
0**; every zero is a named gap, printed by the gate. The implication pair is
`doc-036` `c_24` -> `c_37`: **`query is observer idempotent`** -> **`query is
observer`**, witness `` `observer` is the head of `observer idempotent`;
`idempotent` is a postpositive adjective ``. It is sound and re-extracts with
zero claim/event/number difference. The conclusion is **reported, not cut**:
its sentence also carries "may propose a cut", which the claim graph does not
represent. The Undivided Universe is identity 12, all other classes 0. The
review is still blunt: the clean render is only **2.3% shorter**; 5,918 of
8,210 sentences are `unparsed`, 245 are layout cuts, 8 are bibliography
duplicates, and no and-elimination cut fires. One semantic law now fires; the
prose fold is still mostly a lexical/layout filter.

**C7.5 first cut (2026-12-03).** The per-doc corpus has no second clean
cut: the conjunction candidates are noisy, and the one clean definitional
conclusion (doc-036) carries an extra clause. The real cut is cross-document:
`doc-036` `c_24` **`query is observer idempotent`** entails `doc-010` `c_33`
**`The query is an observer.`**. `document_set_cuts` records the pair;
`render_set_cut` removes the sentence and appends a fenced set ledger. The set
claim ledger loses exactly the conclusion, and the sentence has no numbers or
events.

**C7.5 all-set measurement (2026-12-03).** Across all 40 docs the law finds
**2 pair(s), 1 unique sentence**: doc-002 `c_16` and doc-036 `c_24` both entail
doc-010 `c_33`; **0 other claim diff**. The first all-set run also tried
doc-036 `c_37` (`The query is an observer; it may propose a cut`) and the clause
guard refused it, which is why the set test checks for a second clause and a
number. Cross-document duplication is real: **10 duplicate claim keys** and
**5 duplicate essential sentences** across the 40 docs. The next semantic law
is therefore **document-set identity**, not another definitional variant.

**Coverage census (2026-12-03).** The reader extracts **2,262** claims over the
40 docs; the graph admits **772** and marks **309** candidate. The 1,748 read
skips, in characters: code fence **20,125**, heading **8,586**, no verb in the
declared lexicon **24,982** (387), no terminal period **9,322** (198), not a
declarative claim **2,850** (37), table row **9,982** (150). The auxiliary law
and the blockquote join add **+4 claims / +513 chars** (no-verb −4, no-terminal
−6). The candidate class makes **240 sentences / 33,232 chars (10.5%)** visible:
`essential` **91,627 / 317,946** (**28.8%**), `unparsed` **60.6%**, candidate
**10.5%**, and **0 contradictions**. The fold is still reader-bound: the render
is only 2.3% shorter because the essential quarter is small. The next test is a
**reader law for the no-verb/auxiliary class**; document-set identity (10 claim
keys, 5 sentences) is real but secondary.

**R1 first slice (2026-12-03).** `--frozen` guards candidate edits by path;
the `repair/v1` ledger records each frozen path with an FNV digest, and
`rheo receipt --ledger` recomputes it, failing if the file changed.
`rheo receipt --assess FILE[:FN] --goal CLAIM` is a read-only assess: it prints
the audit's operation/contract line, the declared goal (`not run`), and the
named refusal, and writes nothing. Tests: a frozen source edit refuses, the
Go attested fix records `main_test.go`, a changed frozen file fails the
receipt, and the assess receipt reads `area`. **Planner (2026-12-03):** the multi-step search now guards and records frozen
paths too. `rheo_repair::planner::Request` carries the frozen set; a planner
whose only candidate edits one refuses by name; the `repair-plan/v1` ledger
records frozen digests and cites them, and `rheo receipt` verifies both
`repair/v1` and `repair-plan/v1`.

**C7.1 separator slice (2026-12-03).** The punctuation word is a shared
spelling: `separator_key` canonicalizes `comma` to `", "` in the body key, so
the prose `comma` and the code literal are the same operation. The comma
filter-join and list-join pairs now match; the Rust table is **8 equal, 3 named
gaps** (digit count, `divmod` quote, non-normalised `+` order).

**C7.8 sentence-level coverage classifier (landed 2026-12-03).** Every
compact `unparsed` sentence names one `CoverageCause` with characters;
`coverage` is in the report/JSON, and the 40-doc gate asserts the sentence and
character sums equal `unparsed_count`/the unparsed chars.

**C7.9/C7.10 admission census and relation refusal (landed 2026-12-03).** The
compact sentence now carries a page-local line; a per-page `read_document` maps
each line to its skip or claim, so `other` is materially smaller. Negative and
speculative reader claims move to the visible `Candidate` class instead of
`unparsed`. The remaining parsed-but-unadmitted sentences split by graph reason
and then by shape. Admitting the parsed relations (`relation_active`,
`relation_passive`, `relation_reported`) failed its precision gate on the Go
chapter 2 gold: candidates 46 -> 266 and precision 33/46 (72%) -> 41/266
(15.4%), so the admission was reverted. The cause is a named refusal, not a
repaired reader: **`claim_relation_refused` 542 / 59,154 chars**. **Final
partition (40 docs):** relation_refused 542 / 59,154, `claim_parse_miss` 244 /
18,065, `no_verb` 310 / 21,870, `no_terminal` 69 / 14,229, `other` 116 /
18,999, `not_declarative` 31 / 4,473, `heading` 342 / 7,015, `table` 14 /
3,976; `claim_shape_miss`, `claim_index_miss`, `claim_seam_miss`,
`claim_negative`, `claim_speculative`, `code`, and `page_furniture` are 0;
`candidate` is **598 / 78,144** as its own class.

**C7.11 clause identity (landed 2026-12-03).** A claim's identity is its
clause; the sentence is provenance. Every `PatternParse` and `ClaimRow` carries
both, `claims.tsv` writes a ninth clause column (an older eight-column ledger
reads its quote as the clause), and the report exposes the per-sentence
coverage cause. A comma before `and` is a clause boundary only when both sides
carry a verb, so noun coordination stays whole. The Go chapter 2 gate measures
**P=36/49 (73%), R=50/66 (76%), F1=75%** (was 33/46, 48/66, 72%); the 40-doc
relation refusal is **540 / 58,711** chars, `claim_parse_miss` 243 / 17,472,
`no_verb` 308 / 21,630.

**C7.12 matrix verb (landed 2026-12-03).** A clause has **one matrix verb**.
The clause reader uses WordNet noun morphology, requires a subject head
noun/pronoun/name and an object noun-phrase start, rejects a copula-owned
candidate and a noun-before-copula object, admits proper names outside the
lexicon, and refuses a one-word adjective+verb as intransitive. Claims use the
matrix selector; **events keep the full parse set**, because serial predicates
(`glanced ..., saw ...`) are multiple events. Measured: Go ch2 **P=38/52
(73%), R=54/66 (82%), F1=77%** (was 33/46, 48/66, 72%); the 40-doc
`claim_relation_refused` is **205 / 26,950** (from 540 / 58,711) and essential
claims rise to **1291**. The counterfactual row "What does Mipham summarize?"
now expects `answer` because the admitted claim is a second support after the
event retraction; the event-only question stays `unknown`.

**C7.13 parse-miss partition (landed 2026-12-03).** `claim_parse_miss` is
partitioned into four named causes with per-sentence evidence:
`claim_negative_miss`, `claim_copula_miss`, `claim_auxiliary_miss`, and
`claim_no_shape_miss`. The negative reader falls back to a copula when no
content verb follows `not` (`X is not Y`); a content verb after `not` keeps its
own predicate. Measured (40 docs): negative **158 / 13,193**, copula **117 /
10,370**, no-shape **112 / 8,685**, auxiliary **7 / 461**; essential 1291,
candidate 677. The event and claim are independent supports: retracting either
leaves the other answer, and removing both abstains
(`a_claim_and_an_event_are_independent_supports`).

**C7.14 copula predicates (landed 2026-12-03).** A copula that is not the
article/plural definition is read as `property` (bare predicate adjective or
hyphenated shape), `value` (numeric or proper value), or `state` (clause
complement or progressive); each is admitted as its own claim kind. A contrast
apposition `X <verb> Y, not Z` reads the positive clause and adds one negative
candidate with the same predicate. Measured (40 docs): essential **1358**,
`claim_copula_miss` **88 / 7,796** (from 117 / 10,370), `claim_negative_miss`
**153 / 12,579**, candidate 666. External book *The Undivided Universe* exits
**0**, `sound=true`, `numbers 180 -> 180`, with 8210 sentences, 2478 essential,
and 3722 claims (`property` 226, `state` 78, `value` 24).

**C7.15 adjective predicates (landed 2026-12-03).** WordNet's adjective lemmas
are loaded and cached (`wn-full 3` / `wn-ask 4`), so a predicate adjective is a
`property` before the same surface is read as a noun. Leading temporal/focus
adverbs are skipped; a manner adverb before a determiner stays a comment, not a
definition. Coordinate predicates keep `property`; clause complements keep
`state`. Measured (40 docs): essential **1400**, copula miss **57 / 4,991**
(from 88 / 7,796), candidate 666. *The Undivided Universe*: 2512 essential,
copula miss **522 / 60,380**, sound, `numbers 180 -> 180`. The HTML5 holdout is
sound, `numbers 12 -> 12`, 1842 sentences, 630 essential, 915 claims, and is a
checked test (`the_html5_holdout_book_is_sound`).

**C7.16 bounded subjects (landed 2026-12-03).** A relative clause inside the
subject (`All that is clear about X is that ...`) keeps the full subject span
and takes the matrix copula after the relative clause; a complementizer `that`
after a copula is not this shape. A coordinated subject keeps its leading
determiner. Measured: 40-doc essential **1401**, copula miss **57 / 4,991**;
Go ch2 **P=39/54 (72%), R=56/66 (85%), F1=78%**; *The Undivided Universe* 2517
essential, copula miss **518 / 60,045**, sound, `numbers 180 -> 180`; HTML5
holdout 634 essential, sound, `numbers 12 -> 12`; prompt holdout 46/46.

**C7.17 illogicality receipt (landed 2026-12-03).** A contradiction requires a
shared predicate; two empty states, or one empty object and one non-empty
object, are different states, not a denial. `CompactReport::illogicality_receipt`
emits one receipt: a contradiction with two citations, else a duplicate cut with
its retained span, derivation, and soundness; a clean document reports `none`.
*The Undivided Universe* no longer reports the false p202/p178 pair, has **0
contradictions**, a duplicate receipt with two page citations, and a **sound**
render (`numbers 180 -> 180`). The receipt JSON carries `kind`, `left`, `right`,
`derivation`, `cut`, `sound`.

**C7.18 one receipt for prose and code (landed 2026-12-03).**
`IllogicalityReceipt::from_contract` projects a real `Verdict::Violated` into
the same two-span shape as prose: doc citation, body citation, guard
derivation, checked soundness. The fixture is
`../dzoglang2d/crates/dzog-core/src/fracture.rs:50 carve_cleavage_fissure`:
the doc says `energy >= 1.8`, the body says `energy >= 1.75`; both are printed.
A doc atom outside the body is a named refusal with no citations.

**C7.19 a verified rewrite receipt (landed 2026-12-03).** A finding is not a
rewrite. A fixture copy of the doc/body guard (`doc energy >= 1.8`, `body
energy >= 1.75`) fails its covering test, the edit changes the body to `1.8`,
and the same test passes. The receipt carries the doc/body citations, the
`guard` derivation, the cut, and soundness. Without a covering test the
receipt is a named refusal: `no covering test names the authoritative side`.
Tests: `a_contract_repair_has_a_red_then_green_live_test`,
`a_contract_repair_without_an_oracle_refuses_by_name`.

**C7.20 a real-file rewrite without an oracle refuses (landed 2026-12-03).**
The real `../dzoglang2d/crates/dzog-core/src/fracture.rs:50
carve_cleavage_fissure` guard is a two-citation finding (doc `energy >= 1.8`,
body `energy >= 1.75`), but the file is outside this workspace and has no
covering test that names the authoritative side. The repair receipt is the
named refusal `no covering test names the authoritative side`. The fixture copy
remains the red-then-green proof; a real repository rewrite needs an oracle.

**C7.21 a real prose rewrite receipt (landed 2026-12-03).** `SetCut` carries the
retained premise page/sentence and exposes `receipt()`. The real `doc-036 ->
doc-010` definitional cut is a `set-cut` receipt: the `observer idempotent`
premise, the `observer` conclusion, the `set-definitional-subsumption`
derivation, the cut sentence removed from the body and quoted only in the
ledger, and exactly **0 other claim diff** with a sound render. The code side
has a fixture and a refusal; the prose side now has a real derivation.

**C7.22 a real duplicate cut (landed 2026-12-03).** The host and the code
reader carried byte-identical `matching_brace` helpers; the host already
depends on `rheo-code`. The code reader's matcher is public, the host imports
it, and the duplicate is removed. The covering test is the one-definition scan:
**red before** (`host=1 code=1`) and **green after** (`host=0 code=1`). The
receipt names the removed host span (line 1126), the retained code span (line
854), both frozen file digests, the derivation, and soundness. Host 76 tests and
`rheo-code` 23 tests stay green. This is the first real repository code rewrite
with a two-citation receipt, not a fixture copy.

**C7.23 one engine brace matcher (landed 2026-12-03).** The host, the code
reader, and the Rust emitter each carried the same simple `matching_brace`.
`rheo-reason/src/code_source.rs` owns one public matcher,
`rheo_reason::adapter` re-exports it as the thin API, and the three adapters
import it. `contract`'s comment-aware matcher is renamed
`matching_brace_ignoring_comments` because it is a different law. The covering
test scans host/code/rust/engine for `fn matching_brace(` and requires one
definition; the receipt names the removed group, the retained engine span, the
frozen digests, and soundness. The adapter ratchet stays green.

**C7.24 a duplicate predicate cut (landed 2026-12-03).**
`rheo-probability/src/event.rs` had byte-identical `list_continues` and
`sum_continues`; the sum caller now uses `list_continues` and the duplicate is
removed. The covering test scans the file for one definition: red before (2),
green after (1). The receipt names the removed span, the retained span, the
frozen digest, the derivation, and soundness. The probability suite stays green
(25 + 7 tests).

**C7.25 doc/body guard repair with an authorized worktree (landed 2026-12-03).**
The user authorized a worktree oracle for
`../dzoglang2d/crates/dzog-core/src/fracture.rs:50 carve_cleavage_fissure`
(doc `energy >= 1.8`, body `energy >= 1.75`). The worktree test uses a fresh
asteroid: 1.79 must not fully cleave (red at the body 1.75), and 1.8 must
(green after the body edit to 1.8). The patch is merged as PR #2
(`https://github.com/jadbox/dzog2d/pull/2`, state MERGED, merge commit
`5e1c763`); `main` is `5e1c763`. The same two-citation receipt names the doc, the body, the `1.75 ->
1.8` cut, and soundness. After landing the historical test prints `landed` and
returns, so the gate is valid before and after.

**C7.26 the CLI page parser is the reader page parser (landed 2026-12-03).**
`rheo-cli/src/ask.rs` carried a byte-identical copy of
`rheo-read/src/reader.rs::pages`, including its two markdown-page helpers. The
CLI imports the reader's `Page` and `pages as parse_pages`; the copy is removed.
The covering test scans ask.rs and reader.rs and requires one definition: red
before (2), green after (1). The receipt names the removed CLI span, the
retained reader span, the frozen digest, the derivation, and soundness. The
`rheo-cli` tests stay green.

**C7.27 quoted speech and cross-page actions are not contradictions (landed
2026-12-03).** Dune reported seven contradictions: four were dialogue
attributions and three were cross-page narrative actions. Quoted speech is
attributed, not asserted; a reporting state is not truth-apt; a past-tense
action with no year across pages is a revision candidate, not a denial. Dune now
reports **0 contradictions and 3 revisions** (the committed gate test reports
the edition it loads). Tests:
`quoted_speech_and_cross_page_actions_are_not_contradictions`,
`dune_reports_no_quoted_speech_contradiction`.

**C7.28 `never ... without ...` is a necessary condition (landed 2026-12-03).**
The project whitepaper reported a contradiction between "The clause is the
comparison and certificate span" and "A clause is never asserted without a
span." The negative fact is a necessary condition, not a denial of the
predicate; the polarity pair now skips `never`/`not ... without`. The whitepaper
gate `the_whitepaper_reports_no_false_contradiction` and the unit case assert
zero false contradictions. Dune remains 0 contradictions, 3 revisions.

**C7.29 a known true positive has a two-citation receipt (landed 2026-12-03).**
The repo's consistency gold has a known positive pair: `The door is open.` /
`The door is not open.` The consistency check returns one pair, and the same
`IllogicalityReceipt` names both spans, the positive/negative derivation, no
cut, and soundness. This is the second independent true positive and the
positive path of the receipt; the first is the merged dzog2d doc/body guard.

**C7.30 code-like sentences are not prose events (landed 2026-12-03).** The
full Go book's compression was unsound: a struct/example sentence on p355
produced a spurious `call` event (`agent=best_adapted_screenplay_nomin`) that the
render removed. The event projection skips code-like sentences; claims are
unchanged, so Go ch2 stays P=39/54 (72%), R=56/66 (85%), F1=78%. The full Go
book is sound: 7157 sentences, 2381 essential, 4237 claims, 222 numbers, zero
claim/event/number diff. Test: `the_go_book_is_sound`.

**C7.31 an escaped quote does not split a match arm (landed 2026-12-03).**
`separator_key` was refused with `an arm has no \`=>\`` because arm splitting
ended a string at an escaped quote and then split on the comma inside it.
`split_arms` now tracks the escape. The whole `synth_body.rs` is explained
**52/52**, and the dogfood test `rheo_explains_its_own_separator_key` asserts
`receipt --assess` reports no refusal.

**C7.32 page-local code examples are not contradictions; multi-cut receipts
(landed 2026-12-03).** The Rust book reported "this code will compile" (p102)
against "this code won't compile" (p145); the referent is a page-local code
example, not a document-wide subject. Deictic sentences (`this code`, `this
example`, `the program`, ...) now require the same page. The Rust book reports
**0 contradictions, 10 revisions**, sound over **7909 sentences**.
`CompactReport::illogicality_receipts` returns every duplicate receipt; the Go
book yields **5** two-citation duplicate receipts with a sound render.

**C7.33 a fragment subject is not a contradiction; shell code is data (landed
2026-12-03).** The Bash book reported "you own the file" vs "you do not own the
file" from two branches of one script/output block. The parser subject was `own
the`, a fragment ending in a determiner; a contradiction now requires a real
subject. Shell statements are code-like, and second-person subjects are
deictic. The Bash book reports **0 contradictions**. The Rust book exposes 14
duplicate receipts and the Go book 5; all two-citation and sound.

**C7.34 an unsound compaction names its first lost row and number (landed
2026-12-03).** `CompactReport` now carries a `refusal` when the render is
unsound, with the claim/event/number counts and the first diff of each. The Bash
book's table/code render reports **15 claim, 0 event, 7 number diffs**, naming
the first lost claim and number instead of silently `sound=false`.
`the_bash_book_has_a_named_refusal_for_its_table_defect` asserts the refusal.

**C7.35 the Rust book exposes a multi-cut duplicate ledger (landed
2026-12-03).** The Rust book's sound render has **14** two-citation duplicate
receipts and a cut ledger with at least two `[duplicate]` rows. The gate asserts
the multi-cut ledger and every receipt's two citations and soundness. This is a
real multi-sentence trim of a 7909-sentence book, not the single doc-036 ->
doc-010 set cut.

**C7.36 a sound render keeps an unproven cut; the Bash book is sound (landed
2026-12-03).** Three defects made the Bash render unsound: a non-markdown page
was reflowed to its kept sentences (losing table columns), a table row was read
as a prose claim/number, and a duplicate/meta cut that changed the rebuilt
ledger was still applied. The clean render is now the source bytes minus the
cut spans for every page; a table row (two or more column gaps) is data; a
number's identity is its unit, dimension, value, role, and subject; and any cut
that changes the ledger is **retained** (`kept: its cut changes the ledger`)
while a bare folio stays a safe cut. Measured: the Bash book is sound with
**491** folio cuts and **160** retained cuts, zero claim/event/number diff; the
Rust and Go books stay sound.

**C7.37 a numbered title is not the next claim's subject (landed 2026-12-03).**
Bun reported "Node.js does not support TypeScript natively" against "Bun
natively supports TypeScript" because the numbered title `1. Running TypeScript
in Node.js` was glued to the assertion and became its subject (`running
typescript`). A numbered title line with no terminator, ending in a noun,
followed by a subject-bearing sentence, is its own passage. Bun reports **0
contradictions** over 6427 sentences; the Undivided Universe, Rust, Go, and Bash
stay sound. The Go book's five duplicate cuts were heading-glued code rows and
are now kept; Rust still yields 14.

**The core thesis (2026-12-03).** A compressed document or program is not a
shorter list of the same parts; it is the smallest set of distinctions from
which the rest is derivable. The engine should unit at the highest fold, not
divide-and-conquer. Mundane human and LLM work overcomplicates by splitting one
law into many helpers; the core reunites them. For prose the core is
definitions plus normative constraints; for code it is the public contract, the
invariants, and the essential operation. The measured ceiling is large
(condensation 61.7%, law core 95.4% on the Undivided Universe; Bash core
95.4%), but the selector is the hard part: a cue table is a bounded first cut,
and the next law ranks by the claim/contract graph, not lexical cues. A core is
always `lossy`; it is never `sound`.

**C7.38 a condensation is a labelled, lossy projection (landed 2026-12-03).**
`rheo-read --compact --condense` keeps the exact spans of essential (admitted
claim/event/number) sentences and drops candidates, unparsed prose, scaffolding,
duplicates, and entailed sentences, with a per-class drop receipt and
`lossy: true`. It never sets `sound=true`; the lossless render stays the
invariance witness. Measured: Undivided **921,801 -> 353,241 chars (61.7%)**,
2,546/8,318 sentences kept; Rust 65.1%, Go 61.3%, Bash 61.9%; every lossless
witness sound.

**C7.39 a law core is a bounded, lossy selection (landed 2026-12-03).**
`rheo-read --core` keeps a definition claim or a normative sentence
(`must`/`invariant`/`contract`/`guarantee`/`law`/`principle`) and drops the
rest with the class receipt. Measured: Undivided **921,801 -> 36,744 chars
(95.4%)**, 265 sentences; Bash **764,655 -> 34,997 (95.4%)**, 255. It is a
distillation, not a proof; a law without a cue is a named loss.

**C7.40 a code core is the assessed contract and mechanism (landed
2026-12-03).** `rheo receipt --assess FILE --core` projects each function to its
contract (arguments, return) and essential mechanism, with `lossy: true` and a
source/core character receipt. It reuses the code reader, not a second parser.
Measured: `ops.rs` **147,948 -> 9,323 chars (93.7%)**, 81 functions, 0 refused;
`consistency.rs` **163,918 -> 12,502 (92.4%)**. It is a distillation, not
runnable code.

**C7.41 a condensation is a reading render (landed 2026-12-03).** The
condensation joins only the kept sentences, heals a hyphen at a wrap, collapses
the page's layout, drops navigation pages as a named `navigation` class, and
keeps page citations. The lossless witness stays byte-preserving. Measured:
Undivided **921,801 -> 331,801 chars (64.0%)**, 2,434 sentences; the core
**29,295 (96.8%)**, 207. The TOC/static-number noise is gone.

**C7.42 a definitional law core is a candidate (landed 2026-12-03).** A
term-roster definition relation and a framing filter reduce the Undivided core
to **36 sentences / 5,359 chars (99.4%)**, but a spot check still finds
copular fragments and classifications. A term-frequency order is a recorded
loser: it puts common terms first, not fundamental ones. The shipped object is a
**definitional term basis** (`kind: term_basis`, `derives_claims: false`); the
deductive core is `Unknown` until a checked derivation relation `R` exists
(Neon verdict, `docs/brainstorming/2026-12-03-prose-core-neon-reply.md`). The
next law is `R` plus a hand-labelled gold. Falsifier: a real term definition is
dropped, or a copular classification is counted as a law.

**C7.43 a deductive core is the roots of a checked entailment relation (first
slice, 2026-12-03).** `CompactReport` now carries a `core` receipt with
`status`, `admitted`, `entailed`, `roots`, `udr`, `closure_coverage`, and
`unparsed_frontier`. Only entailed claims may be dropped; the Undivided
Universe has **18** checked entailments over **2,579** admitted claims (0.7%
coverage), so the core is nearly the full ledger. A 30-claim gold measures the
term basis (**4/10** laws kept, **3/3** artifacts excluded). A 50% prose core
still has no proof.

**C7.44 a peephole line count is not a code core (first slice, 2026-12-03).**
The code core is a **93.7%** contract/mechanism summary. The optimizer on
`consistency.rs` applied **6** law-witness rewrites (**net -7 lines**) with the
crate suite green, but the inlining reduced clarity and is not an
essential-operation reduction; the change was reverted. The named refusal
stands: a 25–50% code rewrite needs a synthesis oracle.

**C7.45 a round trip is not a reduction (first slice, 2026-12-03).** `check`
on `quantity_scope`, `clean_sentence`, `contains_word_ci`, and
`first_copula_at` is **exact**: the synthesizer re-emits the source. The
optimizer's 6 law-witness rewrites (net **-7** lines) were green but a
readability regression and were reverted. The code core remains a **93.7%**
contract/mechanism spec; a verified essential-operation reduction has no proof.
The named refusal stands.

**C7.46 a fold is read exactly but is not a line reduction (first slice,
2026-12-03).** `quantity_claims` was rewritten from a nested accumulator loop to
`pages().flat_map(...).filter_map(...).collect()`. The crate suite is green,
`check` is exact, and the diff is **9/9 lines (net 0)**. The higher-law form is
verified; the 25–50% code-core claim is a named refusal.

**C7.47 a fold that removes a line (first slice, 2026-12-03).**
`parse_sentence_with` rewrote its clause accumulator as
`clauses.into_iter().flat_map(|clause| parse_clause(...)).collect()`:
**4 insertions / 5 deletions (net -1 line)**, crate suite green, `check` exact.
A verified higher-law reduction, but one line. A 25–50% code core is a named
refusal: the remaining bulk is features and contracts.

**C7.48 a reading render keeps paragraphs, headings, and antecedents (landed
2026-12-03).** The condensation preserves source paragraph breaks, keeps
numbered section headings as `##` structure, and carries the nearest complete
admitted antecedent for a deictic opener. Measured: Undivided **60.2%**
(367,271 chars), **1,211** paragraphs, **50** headings, **205** antecedents;
lossless witness sound. The antecedent is a heuristic, not a resolved referent.

**C7.50 one identifier predicate (landed 2026-12-03).** The engine's
`block::identifier` and the Rust emitter's `is_identifier` were byte-identical.
The engine owns it, `rheo_reason::adapter` re-exports it, and the emitter
imports it: **5 insertions / 16 deletions (net -11 lines)**, `rheo-reason` +
`rheo-rust` green. The one-definition oracle is
`crates/rheo-rust/tests/one_identifier.rs`.

**C7.49 the core keeps OCR equation law spans (landed 2026-12-03).** An
unparsed span with `=` or an `(N.N)` reference is kept in the core with its
page citation, ranked after definitions. Measured: Undivided **415 sentences /
57,835 chars (93.7%)**, **379 law spans**; the gold `(3.1)`, `(4.1)`, `(8.2)`
are present and term-basis recall rises **4/10 -> 9/10**, 3/3 artifacts
excluded. The equation is kept as an OCR span, not parsed.

**C7.52 the core reports definitional support and an undefined frontier
(landed 2026-12-03).** The `core` receipt carries `defined_terms`,
`supported_claims`, and a top-20 `undefined_frontier`. Undivided: **34 defined
terms**, **554 / 2,579** admitted claims supported (21.5%); the frontier is led
by `theory`, `function`, `particle`. This is a support graph, not an
entailment; a supported claim is kept. The next definitional law grows the
basis from the frontier, with the gold as the precision gate.

**C7.53 a leading adjective does not reject a definition (landed
2026-12-03).** The subject's head noun is the term; requiring the first content
word to be a noun rejected `ontological interpretation`, `quantum theory`, and
`relativistic particle`. The fix raises defined terms **15 -> 34** and supported
claims **138 -> 334 / 2,579 (13.0%)**; the frontier is `theory` 72, `function`
65, `particle` 63, `interpretation` 54. The core is **436 sentences / 60,412
chars (93.4%)**, 379 law spans; gold **9/10**, 3/3 artifacts. Next: a reader law
for the frontier terms, or a user code target.

**C7.54 a frontier term is a review item, not a missing definition (measured
refusal, 2026-12-03).** The top undefined terms are common nouns (`theory` 72,
`function` 65, `particle` 63, `interpretation` 54). Their copular sentences are
state claims ("the particle is at rest", "the theory is valid"), not
definitions; a frontier reader would admit states as laws. The next law is a
technical-term filter (multi-word/rare), not a blanket reader.
Falsifier: a state claim is admitted as a definition, or a technical term is
dropped with the common ones.

**C7.55 the undefined frontier splits common from technical (landed
2026-12-03).** A term used by at least 2% of admitted claims is `common`; the
rest is the technical review list, noun-filtered. Undivided: common `theory`
70, `function` 63, `particle` 62; technical `way` 47, `particles` 39, `space`
32, `approach` 31, `equation` 23, `field` 22, `universe` 21, `momentum` 19,
`physics` 19, `apparatus` 17. Residual noise
(`above`, plural `particles`) is a review-list limitation. Next: a technical
definition reader for the named terms, or a user code target.

**C7.56 a technical frontier term is used, not defined (measured refusal,
2026-12-03).** The technical terms occur in claims/specifications, not
definitions: `order` -> "the implicate order is universal"; `field` -> "this
field is given by R and S"; `state` -> "this state is stable"; `universe` ->
"the universe is essentially participatory"; `apparatus` -> "the apparatus is
in a well-defined state"; `physics` -> "what physics is all about". A technical
definition reader would admit those as laws. The book assumes these terms. Next
trigger: a corpus with explicit definitional cues, or a user-provided app.

**C7.57 a cue names a definition the copula misses (landed 2026-12-03).**
"we call the implicate or enfolded order", "we shall define what we call the
quantum potential", "we call spin", and "what is called an observable" are
definitions the `definition` copula misses. The cue reader scans the sentence
ledger, stops at prepositions, takes the head noun, and runs before the support
receipt. Measured: defined terms **41 -> 51**, supported claims **334 -> 554 /
2,579 (21.5%)**; core **450 sentences / 63,026 chars (93.2%)**, 379 law spans;
gold **9/10**, 3/3 artifacts. Falsifier: a cue names a non-term and it is
admitted, or a real cue definition is dropped.

**C7.58 a cue definition widens the term basis, not the deductive core
(measured boundary, 2026-12-03).** The cue reader raises defined terms to 51
and supported claims to **554 / 2,579 (21.5%)**, but the core stays **18 / 2,579
(0.7%)**: a cue defines a term (0-cell), not a claim (1-cell). The book's "we
call the implicate order" yields no premise chain. A deductive core needs
claim-level entailment, which the text supplies 18 times. Next trigger: a corpus
with explicit claim entailments, or a user app.

**C7.59 a definitional chain is checked, but the book has none (landed
2026-12-03).** `definitional-chain` derives `A is C` from `A is B` and `B is C`
(a definition) with a noun kind-of gate; the conclusion is cut only when its
sentence carries that single claim. Fixture: robin/bird/animal -> **1
entailment, 1 removed, sound**. The Undivided Universe supplies **0** chains
under the gate, so the deductive core stays **18 / 2,579 (0.7%)**.

**C7.60 mundane apps are canonical; the chain corpus is empty (measured
refusal, 2026-12-04).** Three real apps with green suites are already canonical:
`gen-pacman` (6 tests), `daily-rust` (14 tests; `inventory.rs`, `csv.rs`),
`gen-cli` (1 test). The 40-doc gold has **31 entailments / 0 definitional
chains**; the Rust book **35 / 0**. The chain rule fires only on the
robin/bird/animal fixture. A verified 25–50% deletion or a natural chain corpus
needs a user target.

**C7.61 a genuine five-chain taxonomy: 4 chains, 31.3% core coverage (landed
2026-12-04).** `crates/rheo-read/tests/gold/claim-chain.md` has five explicit
chains; 4 fire and the tree chain is refused because "A plant is an organism"
is a `candidate`, not an admitted definition. Measured: **16 admitted, 5
entailed, 11 roots, 31.3% coverage, 4 removed, UDR 0, sound**. The Undivided
book still has 0 chains. Falsifier: a candidate bridge is used as a premise, or
a chain conclusion is cut when its sentence carries another claim.

**C7.62 natural corpora do not chain definitions; real apps are canonical or
peephole (measured refusal, 2026-12-04).** Definitional-chain count is 0 on
HTML5 (42 entailments), Bash (69), Go (393), the 40-doc gold (31), and the Rust
book (35); the rule fires only on the authored taxonomy. The feature audit is
empty: `opt-ext`/`real-rust` propose peephole inlines (11/11 tests green),
`daily-rust`/`gen-pacman` have 0 dead functions, `adler2`/`gen-cli` are
canonical. Trigger: a natural chain corpus or a user app with a processible
redundant feature.

**C7.63 no local ZIM; every available natural text has zero definitional
chains (measured refusal, 2026-12-04).** There is no `*.zim` under
`/mnt/storage` and no `zimdump`/`kiwix-serve`, so the Wikipedia corpus cannot be
extracted. The remaining texts chain 0 times: dzogchen-atiyoga (0/136),
dzogchen-introduction (0/152), HTML5 (42), Bash (69), Go (393), 40 docs (31),
Rust (35). Only the authored taxonomy fires (4, 31.3%). Trigger: the ZIM file
and tools, or a user chain corpus.

**C7.64 a natural encyclopedia does not state the chain closure (measured
refusal, 2026-12-04).** Simple English Wikipedia **Dog** says "Dogs are
mammals, usually to be kept as pets…" and gives the classification as a table;
**Mammal** says "Mammals are in the class Mammalia. They are a group of
vertebrate animals." No article states "Dogs are animals", so the chain rule
fires 0 times. An encyclopedia states each fact once, not its closure; the rule
needs a closed taxonomy/spec that states the conclusion.

**C7.65 a closed explanatory page states the chain; an additive suffix hid it
(landed 2026-12-04).** `koragraph.in/learn/type-hierarchies` says "A dog is a
mammal. … a mammal is an animal, so a dog is an animal too." The object was
`animal too`; a sentence-final additive adverb (`too`, `also`, `as well`,
`either`, `even`) is now stripped. Measured: **66 admitted, 1 chain, 65 roots,
UDR 0, sound, removed 0** (the sentence carries premise and conclusion). The
encyclopedia pages still yield 0.

**C7.66 a public app is canonical; a textbook taxonomy does not state the
closure (measured refusal, 2026-12-04).** Public `rust-cli/human-panic` (5 tests)
is already canonical in all four files and has 0 dead functions. OpenStax
Biology 20.1 has **61 admitted / 0 chains**. The Koragraph closed page remains
the only natural text with an explicit conclusion (1 chain, 1.5%). A 25–50%
prose core needs a closed spec that states its conclusions.

**C7.67 a larger closed taxonomy reaches a 43.1% core (landed 2026-12-04).**
`tests/gold/claim-chain-large.md` is a real biological classification with 31
explicit chains. Measured: **72 admitted, 31 chains, 41 roots, 43.1% coverage,
31 removed, UDR 0, sound**. This is the first corpus-scale core in the 25–50%
range; the Undivided book still has 0 chains (0.7%). The corpus is a closed
authored taxonomy, not encyclopedic prose.

**C7.68 a property syllogism is not a kind-of chain; a plural copula is
unparsed (measured boundary, 2026-12-04).** Wikipedia **Syllogism** (45,852
chars) gives 130 admitted / 0 kind-of chains: its example is a property
syllogism ("All men are mortal"), and the HTML extraction glues citation
brackets and `therefore` to the subject. A clean "Mammals are animals." is
`claim_copula_miss`; the plural bridge never enters the graph, so a
plural/singular lemma comparison has no consumer and was reverted. The
singular-bridge taxonomy remains 31 chains / 43.1%. Next law: admit a plural
generic copula.

**C7.69 a plural generic copula is a definition and chains by lemma (landed
2026-12-04).** `Mammals are animals.` was `claim_copula_miss`. A bare plural noun
object after `are` is now a definition (`is_noun && !is_adjective`), while a
bare adjective (`Variables are local.`, `All men are mortal.`) stays a property.
The chain compares terms by WordNet lemma, so `A dog is a mammal.` and `Mammals
are animals.` form one chain. Measured: the plural fixture is **3 admitted, 1
chain, 1 removed, sound**; the singular taxonomy is unchanged (**31 chains /
43.1%**), the Undivided book unchanged (**18/2,579, 0 chains**), Koragraph 1
chain.

**C7.70 a general colon clause boundary regresses event prompts (measured
loser, 2026-12-04).** Splitting `X: Y` whenever both sides carry a verb, plus
stripping a leading `therefore/thus/hence` from the subject, raises the Decision
Lab page from 0 to **2** chains, but the Dune prompt gold falls from **0.90
(27/30)** to **0.87 (26/30)**. The lost rows are event questions; the split
separates a reporting verb from its report. The discourse strip alone is neutral
and has no consumer, so both are reverted. Refusing quoted speech and a
reporting/cognition verb list (`said`, `thought`, `wondering`, ...) still leaves
**0.87**: the corpus has **1,518** colon candidates, led by dialogue/thought
frames and narrative explanations. A colon split must be a cataphoric lead-in
cue, not a general boundary.

**C7.71 a cataphoric lead-in colon splits without regressing event prompts
(landed 2026-12-04).** A colon introduces a claim only after a cataphoric
lead-in noun (`following`, `structure`, `syllogism`, ...), only when the right
side has a verb and no quoted speech; a dialogue or thought frame (`He thought:
...`) is refused. A leading inferential adverb is stripped from the subject.
Measured: Decision Lab **117 admitted, 2 chains, 2 removed, sound**; Dune
prompts stay **0.90 (27/30)**; the large taxonomy unchanged (**31 chains /
43.1%**); the Undivided book **18/2,577, 0 chains, sound** (the denominator
moves from 2,579; entailed is unchanged). The cue class is a closed lexicon.

**C7.72 a speculative cue is a word, not a substring (landed 2026-12-04).**
`speculative` matched substrings: `plants` contained `plan`, `division`
contained `vision`, `greatest` contained `test`; all were falsely candidate.
The **claim** gate now matches whole words/lemmas, while the **event** gate
keeps the measured legacy substring behavior (the event gold is the authority;
a reported thought stays an event). Measured: new plural corpus **75 admitted,
34 chains, 34 removed, UDR 0, 45.3%, sound**; five-chain taxonomy **5/5**;
singular large **35/77 = 45.5%**; Undivided **18/2,536 (0.71%)**, 0 chains,
sound, term basis **52 terms / 535 supported (21.1%)**; Dune roles **44/48
exact (0.92)**, events exact, prompts **0.90**. The event gate retains the
legacy substring list; the claim path is precise.

**C7.73 a modal gates the event verb it precedes (landed 2026-12-04).** The
event gate was a whole-sentence substring match; it caught `plan` in `plants`
and any modal anywhere in the sentence, including an embedded complement after
the event verb. `speculative_event` now tokenizes the sentence, finds the event
verb, and checks for a modal **before** it. A modal in an embedded complement
after the verb (`told Alia that his strength would contain`) does not gate the
reporting event. Measured: Dune roles **45 found / 44 exact (0.92)**, events
**exact** (0 failures), prompts **0.90**; the Undivided **18/2,536**, 0 chains,
sound; the plural corpus **34 chains**; the five-chain taxonomy **5/5**. The
claim and event paths are both precise.

**C7.74 the reader binary imports the library hash (landed 2026-12-04).**
`crates/rheo-read/src/bin/rheo-read.rs::fnv` was byte-identical to
`crates/rheo-read/src/index.rs::document_hash`. The binary now calls the library
at all 3 roster-hash sites: **net -9 lines** (3 insertions / 12 deletions),
`rheo-read` suite green, clippy clean. The covering test `one_document_hash.rs`
is red before (`fn fnv(`) and green after. A public `heck` clone (112 + 16
tests) had no duplicate body. This is a duplicate operation cut, not a 25-50%
feature rewrite; the code core remains the **93.7%** contract/mechanism summary.

**C7.75 one identifier predicate, four callers (landed 2026-12-04).**
`block::identifier` is the engine's one predicate; `synth_body::identifier`,
`rheo-py::simple`, and `rheo-ts::simple` were byte-identical copies.
`synth_body` now imports `crate::block::identifier`; `rheo-py` and `rheo-ts`
import `rheo_reason::adapter::identifier as simple`. Source cut: **4 insertions
/ 25 deletions (net -21 lines)**; the one-definition test gains 21 lines, so the
repo diff is net 0. The `one_identifier` test scans all three (red before: three
copies; green after). This is a thin-adapter duplicate cut, not a 25-50% feature
rewrite.

**C7.76 canonical public crates have no dead production module (measured
refusal, 2026-12-04).** Four public crates with green suites: `semver` **88
functions, 0 unreferenced**, no duplicate body; `heck` 112 + 16 tests, no
duplicate body; `zoxide` 18 tests, **112 functions, 1 candidate = the `#[test]
write_preserves_permissions`**; `sd` **46 functions, 0** in the library, and
`main` the only candidate in the CLI. `human-panic` is 0 dead (C7.66). The
engine's own duplicate cuts remain the real wins: C7.74 (net -9) and C7.75 (net
-21). A 25-50% feature deletion needs a product with a genuinely redundant
feature; canonical public crates do not have one.

**C7.77 the dead-code audit excludes entry points and tests (landed
2026-12-04).** The audit called `entry_point` with the qualified name, so a
nested `#[test]` slipped through, and `main` had no rule. `code_reader::
entry_point` now treats `main` as an entry point; `lsp_dead_code` checks the
**bare** name; `rheo_rust::code_prose::entry_point` scans for a `#[test]`/
`#[cfg(test)]` attribute above the `fn`, including inside `mod tests`. Measured:
`zoxide` **112 functions / 0 candidates** (was 1, the `#[test]`); `sd-cli`
**2 / 0** (was `main`); `sd/src` 46/0; `semver` 88/0. Test:
`main_and_nested_tests_are_entry_points`.

**C7.78 property inheritance: `A is B`, `B has P` gives `A has P` (landed
2026-12-04).** A second syllogism form, not only kind-of chains. The
`entailments_with` rule `property-inheritance` joins a definition premise with a
`has` bridge and a `has` conclusion; the `has` path now uses the shared
`subject_phrase`, so `Therefore, cats have lungs` strips the discourse marker.
Measured on the natural 25-example deductive corpus (`maestrovirtuale.com`):
**115 admitted, 4 property chains, 8 entailed, 107 roots, UDR 0, sound**.
Witnesses: elephants/hair, cats/lungs, this object/triangles/three sides,
birds/cells. The kind-of taxonomies are unchanged (35/77, 34/75); the Undivided
is unchanged **18/2,536**, 0 property chains, sound. Test:
`property_inheritance_entails_the_conclusion`. The remaining examples are
property syllogisms polluted by list labels (`Premise II:`, `Conclusion:`), a
named normalization gap.

**C7.79 a list label is not part of the subject (landed 2026-12-04).**
`Premise II:`, `4-Premise I:`, and `Conclusion:` were glued to the claim subject
because the colon rule required the left to end with a cataphoric cue and the
generic clause guard required 3 words on each side. `is_cataphoric_lead_in` now
splits the left on non-alphanumeric and matches a cue in a <=4-word label; the
label colon may have a one-word left. Measured on the natural 25-example corpus:
**111 admitted, 7 property chains, 11 entailed, 100 roots, UDR 0, sound** (was
115/4/8). New witnesses: nightingales/feathers, Prius/doors, Sun/light. The
kind-of taxonomies are unchanged (35/77, 34/75); the Undivided is unchanged
**18/2,536**, 0 property chains, sound.

**C7.80 a 25-chain property corpus is a 44.6% core (landed 2026-12-04).**
`crates/rheo-read/tests/gold/claim-property.md` has 25 explicit `A is B`,
`B has P`, `A has P` triples across mammals (hair/lungs), birds (feathers), fish
(scales), reptiles (scales), and plants (chlorophyll). Measured: **56 admitted,
25 property chains, 31 roots, 25 removed, UDR 0, 44.6%, sound**. This is the
property analogue of the 43.1% class taxonomy and the first corpus-scale
property core in the 25-50% range. Test:
`the_property_chain_taxonomy_has_a_quarter_core`.

**C7.81 a multi-word noun phrase is judged by its head (landed 2026-12-04).**
The kind-of gate called `is_noun` on the whole phrase, so `Snakes are
cold-blooded animals` was refused. The gate now checks the last word (the head)
of the lemma for both the bridge object and subject. Measured on the natural
25-example corpus: **111 admitted, 7 property + 1 kind-of = 8 chains, 12
entailed, 99 roots, 6 removed, UDR 0, sound**. The new witness is `Snakes are
reptiles.` and `Reptiles are cold-blooded animals.` The class taxonomies are
unchanged (35/77, 34/75); the property corpus unchanged (25/56); the Undivided
unchanged **18/2,536**, 0 chains, sound. Test:
`a_multi_word_noun_head_chains`.

**C7.82 a particular quantifier is not a universal definition (landed
2026-12-04).** The WPI logic worksheet (`web.cs.wpi.edu/~dd/ALL/class-1.pdf`)
exposed `Some professors are musicians` admitted as a definition, chaining with
`Some musicians are golfers` to derive `Some professors are golfers` — an
invalid particular syllogism (undistributed middle). `particular_subject`
(`some`, `many`, `most`, `few`, `several`, `certain`, `various`, `a few`) now
blocks the copula definition and `has` paths. Measured: **102 admitted, 24
entailed, 3 kind-of chains, 0 property, 2 removed, UDR 0, sound** (was 106/26/4;
the invalid chain is gone). The Undivided is **18/2,533**, 0 chains, sound
(admitted 2,536 -> 2,533; entailed unchanged). Taxonomies unchanged (35/77,
34/75, 25/56).

**C7.83 one prose-path predicate, three callers (landed 2026-12-04).**
`rheo-code::code_reader::is_prose_path` is the canonical extension check;
`rheo-cli::code_prompts::is_prose_doc` and `rheo-cli::docs::is_doc` were
byte-identical copies. The CLI now calls the code reader's predicate; both
duplicates are removed: **5 insertions / 19 deletions (net -14 lines)**. The
`one_prose_path` test is red before (two `fn` copies) and green after.
`rheo-cli` and `rheo-code` are green; clippy clean. This is a thin-adapter
duplicate cut, not a 25-50% feature rewrite.

**C7.84 canonical public crates have no duplicate module (measured refusal,
2026-12-04).** Scanned `zoxide` (112 functions), `tealdeer` (89), `semver` (88),
`heck` (112 + 16 tests), `sd` (46 library), and `human-panic` (16): **0 dead
production functions and 0 duplicate function bodies**. The audit now excludes
`main`/`#[test]` (C7.77), so the 0 is a production count. The engine's own
duplicate cuts are the real wins: C7.74 (FNV, net -9), C7.75 (identifier, net
-21), C7.83 (prose path, net -14), **total net -44 source lines**. A 25-50%
feature deletion needs a product with a genuinely redundant feature; canonical
public crates do not carry one.

**C7.85 negative class inheritance: `No B are P`, `A is B` gives `No A are P`
(landed 2026-12-04).** `No X are Y` is parsed as a `negative_definition` and
admitted; a negative sentence with another verb or an indefinite subject (`No
one is able to employ ...`) is refused, because it describes an event/clause,
not a class. The `negative-inheritance` rule joins a definition `A is B` with a
negative bridge `No B are P` and a negative conclusion `No A are P`. Measured on
the studylib 17-syllogism worksheet: **41 admitted, 1 negative chain, 1 removed,
UDR 0, sound**; the Celarent witness is `All Greeks are philosophers.` and `No
philosophers are evil.` The WPI worksheet is 105 admitted / 25 entailed / 3 kind
/ 0 negative / sound; the Undivided is **18/2,533**, 0 negative, sound; the
taxonomies are unchanged (35/77, 34/75, 25/56). The Bohm gold is 21/21 after the
clause guard.

**C7.86 Cesare: `All A are B` and `No C are B` give `No C are A` (landed
2026-12-04).** The studylib worksheet's fourth syllogism is `All students are
eligible for student government.` + `No teachers are eligible for student
government.` + `No teachers are students.` The positive premise is a copular
`rule`, not a definition; `cesare` indexes copular positives
(`definition`/`property`/`rule`) by object and joins a negative bridge whose
object matches, with a negative `No C are A` conclusion. Measured on the
studylib worksheet: **41 admitted, 1 cesare + 1 negative-inheritance = 2
negative-form chains, 2 removed, UDR 0, sound**. The Undivided is unchanged
**18/2,533**, 0 cesare, sound; the WPI is unchanged 105/25/0/0/sound; the
taxonomies are unchanged. Test: `cesare_entails_the_conclusion`.

**C7.87 Darii and Ferio: particular premises (landed 2026-12-04).**
`Some X are Y` is a `particular_definition` and `Some X are not Y` a
`particular_negative`; both are admitted only when the subject is a particular
quantifier and the predicate has no other verb. **Darii** (`All A are B` + `Some
C are A` gives `Some C are B`) is the existing chain labeled `darii` when the
premise is particular. **Ferio** (`No A are B` + `Some C are A` gives `Some C
are not B`) is a new `ferio` rule. The positive chain skips negative premises.
Fixtures: Darii **1 chain / 1 removed / sound**; Ferio **1 chain / 1 removed /
sound**. The studylib worksheet is **41 admitted, 2 entailed (Celarent +
Cesare), 0 Darii, 0 Ferio, sound**: its particular examples are invalid (#13)
or term-mismatched (#7), a named boundary. The Undivided is unchanged
**18/2,533**, 0 Darii/Ferio, sound; the taxonomies are unchanged.

**C7.88 Festino and Baroco: the second-figure particular forms (landed
2026-12-04).** **Festino** (`No A are B` + `Some C are B` gives `Some C are not
A`) and **Baroco** (`All A are B` + `Some C are not B` gives `Some C are not A`)
join the particular's object with the bridge's matching object and fire a
`particular_negative` conclusion. Fixtures: Festino `No Greeks are Romans.` +
`Some Athenians are Romans.` gives `Some Athenians are not Greeks.` — **1 chain
/ 1 removed / sound**; Baroco `All Greeks are philosophers.` + `Some Athenians
are not philosophers.` gives `Some Athenians are not Greeks.` — **1 chain / 1
removed / sound**. The studylib worksheet is **41 admitted, 2 entailed (Celarent
+ Cesare), 0 Festino, 0 Baroco, sound**: it has no second-figure shape. The
Undivided is unchanged **18/2,533**, 0 Festino/Baroco, sound; the taxonomies are
unchanged.

**C7.89 Dimatis and Bramantip: the figure-4 forms (landed 2026-12-04).**
**Dimatis** (`Some P are M` + `All M are S` gives `Some S are P`) fires;
fixture `Some Greeks are philosophers.` + `All philosophers are mortal.` gives
`Some mortals are Greeks.` — **1 chain / 1 removed / sound**. **Bramantip** (`All
P are M` + `All M are S` gives `Some S are P`) is **refused** without an
existence premise: the two universals do not entail the existential. Fixture
`All Greeks are philosophers.` + `All philosophers are mortal.` + `Some mortals
are Greeks.` leaves the existential `essential` (not entailed), 0 `bramantip`
edges, sound. The sound conclusion is the universal `All P are S` (Barbara),
which the chain rule already handles when stated. The studylib worksheet is **41
admitted, 2 entailed (Celarent + Cesare), 0 Dimatis, 0 Bramantip, sound**; the
Undivided is **18/2,533**, 0 Dimatis, sound; the taxonomies are unchanged.

**C7.90 the natural Wikipedia syllogism page fires its chain (measured
2026-12-04).** Re-ran `en.wikipedia.org/wiki/Syllogism` (fetched at C7.68) with
the current fragment: **135 admitted, 5 entailed, 2 kind-of chains, sound** (was
130 admitted, 0 chains). The witness is `Socrates is a man.` + `All men are
mortals.` -> `Socrates is mortal.`, which the page states twice. The bookdown
categorical-logic page is **66 admitted, 3 entailed, 0 chains**: its `All dogs
are animals` conclusion is glued to the following clause (no terminal), a named
extraction boundary. The WPI worksheet is 109 admitted / 26 entailed / 3 kind;
the studylib worksheet is 41 admitted / 2 entailed (Celarent + Cesare). The
Undivided is unchanged **18/2,533**, sound.

**C7.91 the class corpus reaches 66 chains (landed 2026-12-04).**
`claim-chain-large.md` grew from 35 to **66** explicit chains with insects (6),
arachnids (4), crustaceans (4), mollusks (4), worms (3), flowering plants (6),
and conifers (4). Measured: **146 admitted, 66 kind-of chains, 80 roots, 66
entailed, 66 removed, UDR 0, 45.2%, sound**. This is a larger closed class
corpus in the 25-50% range; the natural Wikipedia page fires 2 chains (C7.90);
the Undivided is unchanged **18/2,533**. Test:
`the_large_chain_taxonomy_has_a_quarter_core` (66/146).

**C7.92 no feature-level redundant command in the scanned public CLIs
(measured refusal, 2026-12-04).** `zoxide` has distinct `add`, `edit`, `import`
(atuin/autojump/fasd/z/z.lua/zsh-z), `init`, `query`, `remove`. `tealdeer` has
distinct `--list`, `--edit-page`, `--edit-patch`, `--render`, `--platform`,
`--language`, `--update`, `--no-auto-update`, `--clear-cache`, `--config-path`,
`--override`, `--pager`, `--raw`, `--quiet`, `--show-paths`, `--seed-config`,
`--color`. `bat`'s `--plain` is an intentional alias for `--style=plain` (and
`--style=plain --paging=never`), not redundant code; its duplicate-body scan
found only trait signatures/parser artifacts. The dead/duplicate audits are 0
across zoxide (112 functions), tealdeer (89), semver (88), heck (112 + 16 tests),
sd (46), and human-panic (16). The engine's own cuts are net -44. A 25-50%
feature cut needs a product with a genuinely redundant feature; none is in the
scanned set.

**C7.93 a cue definition with a definiens is a claim (landed 2026-12-04).**
`We call X Y` now emits a `definition` claim `X is Y`; a bare `we call X`
remains a 0-cell naming. The defined-term noun gate accepts a text-defined term
(`holomovement`) not in WordNet. Fixture: `We call the implicate order the
holomovement.` + `The holomovement is a process.` -> `The implicate order is a
process.` — **1 definitional-chain, 1 removed, sound**. The Undivided still has
**0 cue chains** (its cue sentences are namings without a definiens); the
term-basis *projection* remains 52/535 and `derives_claims=false`, but a cue with
a definiens is now a claim-level premise in the graph.

**C7.94 a 20-chain cue-definition corpus is a 32.8% core (landed
2026-12-04).** `crates/rheo-read/tests/gold/claim-cue.md` has 20 explicit `We
call X Y` + `Y is a Z` + `X is a Z` triples with coined terms (holomovement,
enfoldment, soma, quantum potential, ...). Measured: **61 admitted, 20 cue
chains, 38 roots, 23 entailed, 20 removed, UDR 0, 32.8%, sound**. This is the
claim-level cue analogue of the class/property corpora: the cue definition is a
premise, not a 0-cell. The term-basis *projection* flag remains
`derives_claims=false`; the **cue-definition graph** derives 20 claims. The
Undivided still has 0 cue chains (its cues are namings). Test:
`the_cue_definition_corpus_has_a_quarter_core`.

**C7.95 a 111-chain combined closed corpus is a 41.9% core (landed
2026-12-04).** `crates/rheo-read/tests/gold/claim-combined.md` concatenates the
class (66), property (25), and cue (20) corpora. Measured: **265 admitted, 111
chains (86 class + 25 property), 151 roots, 114 entailed, 111 removed, UDR 0,
41.9%, sound**. This is the combined closed spec: all three forms in one corpus,
111 chains. The Undivided is unchanged **18/2,533**; the natural Wikipedia page
fires 2 chains. Test: `the_combined_closed_corpus_has_a_quarter_core`.

**C7.96 a 20-example natural page yields 0 chains (measured refusal,
2026-12-04).** `intellspot.com/deductive-reasoning-examples/` (20 examples,
21,031 chars): **115 admitted, 0 class/property/negative chains, sound**. The
examples are premise/conclusion labels (`Premise 1:`, `Conclusion:`), if/then
rules, and term-mismatched (`A robin is a type of bird`, not `a robin is a
bird`), so no clean `A is B`/`B is C`/`A is C` or `B has P` triple. This is the
natural-corpus boundary: lesson prose states premises, not the closure. The
authored closed specs are the chain-bearing corpora: class **66/146 = 45.2%**,
property **25/56 = 44.6%**, cue **20/61 = 32.8%**, combined **111/265 = 41.9%**.

**C7.97 the definitional closure is a read-only projection with witnesses
(landed 2026-12-04).** A design review
(`docs/brainstorming/2026-12-04-closure.md`, Carmack/Hiley/Data) decided the
closure is a **definitional** projection, not a class proof: counts are not
proof, so each derived link carries its two-premise middle; `roots` was renamed
`top`; a class term is bounded at 8 words. `class_closure` reports `direct`,
`derived`, `covered`, `top`, and `pairs`. Fixture: 3 direct -> **3 derived**
(`alpha -> gamma via beta`, ...), covered 6, top 1, sound. Combined corpus:
direct 207, **derived 26**, covered 233, top 90, 26 clean pairs. The Undivided:
direct 66, **derived 0**, covered 66, top 64 — its 66 class definitions are a
flat list, not an order; the initial 1 derived pair was a long OCR artifact,
removed by the term bound. The closure is read-only: no new claim rows, no cut,
the stated core/render unchanged.

**C7.98 the closure answers a class question with a two-premise proof (landed
2026-12-04).** `closure_answer(report, wordnet, subject, object)` answers a
class-membership question: a stated link is `subject -> object (stated)`; a
derived link is `subject -> middle; middle -> object`; an absent link is `None`
(a refusal). Fixture: `alpha -> delta` gives `alpha -> gamma via beta; gamma ->
delta`. Combined corpus: `rose -> organism` gives `rose -> plant (stated);
plant -> organism`. The Undivided closure has **0 derived**; an absent query
returns `None`. `WordNet::noun_lemma` prefers a noun lemma over a verb exception
(`rose` is a flower, not the past of `rise`), so singular and plural agree; the
class chain rules use it.

**C7.99 the transitive reduction measures the smallest distinctions (landed
2026-12-04).** `class_closure` reports `reduction` (the minimal direct edges
whose closure equals the full closure) and `redundant` (stated direct edges
implied by a path), with `redundant_pairs`. Fixture (`alpha->beta`,
`beta->gamma`, `gamma->delta`, `alpha->gamma`): direct 4, derived 2,
**reduction 3, redundant 1** (`alpha -> gamma via beta`), sound. The class
corpus is **reduction 80 / redundant 66** (45.2%); the combined is **121 / 86**
(41.5%); the Undivided is **66 / 0** (flat definitions). A
`transitive-reduction` sentence cut was attempted; it adds no cut beyond the
chain, so it was reverted. The dream's >60% is **not confirmed** on these
corpora; a deeper order would be needed.

**C7.100 a deeper hierarchy proves the reduction cut; the core roots equal the
reduction (landed 2026-12-04).** The 4-level fixture
`alpha->beta->gamma->delta->epsilon` + `alpha->epsilon` has no 2-step bridge for
the shortcut; the `transitive-reduction` cut removes `Alpha is an epsilon` via
the 4-step path: **1 removed, roots 4 = reduction 4**, sound. The class corpus
is **146 admitted, 66 entailed, roots 80 = reduction 80**, redundant 66, removed
66, sound: the core is exactly the smallest distinctions. The combined is 265
admitted / 111 entailed / roots 154 (121 reduction + 33 non-definition claims) /
redundant 86, sound. The 2-level class/combined redundancies are a second proof
(the chain cuts them); the 4-level is the new consumer. `entailed_count` is the
**unique** entailed claims; the small chain gate is 5 chains / 5 entailed (the
old 6th was an identity duplicate).

**C7.101 the adapters import the engine wrappers (landed 2026-12-04).** The
forwarding-wrapper scan found `reader_seq::{closes_char, flat, fence}`,
`code_prose::flat`, and `code_ts::fence` as single-call wrappers around
`rheo_reason::adapter`. They now import `rheo_reason::adapter::{closes_char,
flatten as flat, fence}` and the wrappers are removed: **4 insertions / 21
deletions (net -17 lines)**. The `one_adapter_wrapper` test is red before, green
after. The scanned public crates' single-call bodies were API seams, trait
impls, or feature gates (`init_log` is a cfg seam); the engine's adapters had the
real forwarding wrappers. This is a real multi-line cut but not a 25-50%
feature rewrite; that still needs a product with a genuinely redundant feature.

**C7.102 a dense five-level hierarchy reduces by two-thirds (landed
2026-12-04).** `crates/rheo-read/tests/gold/claim-dense.md` has 15 direct
definitions (5 base edges + 10 shortcuts). Measured: **reduction 5, redundant 10
(66.7%), 10 removed, roots 6, sound**; the chain cuts the 2-step shortcuts and
the `transitive-reduction` cuts the longer ones. The core is the 5 base
distinctions. This **demonstrates** the >60% reduction on an overcomplex closed
hierarchy; it does **not** measure the prevalence on real projects (canonical
crates 0%; class 45.2%; Undivided 0%). The 25-50% **code** cut still needs a
product target.

**C7.103 a logic worksheet's invalid examples are not factual premises
(measured soundness refusal, 2026-12-04).** The WPI worksheet's reduction has 4
pairs: `fido -> mammal via dog`, `penguin -> animal via bird`, `poodle -> animal
via mammal` (valid), and **`poodle -> dog via beagle`** (invalid): the `poodle ->
beagle` premise is the conclusion of the worksheet's **invalid** Example 18. The
reduction treats every stated claim as a premise; the "Invalid example" label is
meta-discourse, not a claim. The `poodle -> dog` cut is **unsound** without an
assertion context; the read-only count (4/22 = 18%) is not a factual core. The
closed factual corpora (class 80/66, dense 5/10) are the sound reduction sources;
the natural worksheet is pedagogical. This is the **quoted-speech analogue**
(rule 51): an example is attributed, not asserted. The whitepaper records the
pedagogical-example law.

**C7.104 a pedagogical example paragraph is a candidate context (landed
2026-12-04).** A paragraph whose **first sentence** is an example heading
(`Example N`, `Invalid example`, `Valid example`, `For example:` with a colon)
marks its claims as **candidate**, not factual premises. Fixture: the invalid
poodle/beagle example is candidate; the `poodle -> dog` reduction is gone; the
factual cats chain fires; sound. The **Wikipedia Syllogism** page's "For
example" paragraph: its **2 kind chains drop to 0** (admitted 135, entailed 1);
the C7.90 "2 natural chains" was an **example**, not a factual chain. The **WPI
PDF** labels are not paragraph-initial, so its `poodle -> dog via beagle`
remains a **named layout limitation**. The class/dense corpora are unchanged
(146/66/80; 16/10/5).

**C7.105 one order, two projections: the recent laws have code projections
(landed 2026-12-04).** The whitepaper's shared-IR section states the code
projection of each recent prose law: definition -> contract; chain/closure ->
contract composition; transitive reduction -> a wrapper or duplicate operation;
cue definition -> `type`/`use ... as` naming (0-cell); assertion context -> a
doc-comment fenced example or test fixture (shown, not the contract); closure
answer -> a contract question from the callees' contracts. The adapter is a
lexer, block splitter, and statement table; the mechanism lives in the engine. A
**paired fixture** is the proof (rule 20): a prose sentence and its adapter body
are the same operation iff `Body::key()` / `Spec` is equal. A second code
optimizer is not the design.

**C7.106 a doc-comment example is not the contract (landed 2026-12-04).**
The code projection of C7.104. A Rust function with a `/// # Examples` fenced
block explains exactly as the bare function; the example is **shown**, not the
contract. The paired fixture `a_doc_example_is_not_the_contract` (disjoint
`crates/rheo-rust/tests/one_order_example.rs`) asserts the equality. This is the
one-order proof: the prose example is a candidate; the code doc example is not
the contract.

**C7.107 a dense wrapper chain is the code transitive reduction; the engine
lacks the scan (measured 2026-12-04).** A closed Rust crate `dense-code` has a
7-function private wrapper chain `total -> f0 -> ... -> f5` (35 lines, test
green). The engine's `simplify` says **already canonical**; `audit --dead-code`
reports **0 unreferenced**. The **call-chain transitive reduction** is the
missing law. A manual cut (replace `total` with the identity, delete `f0..f5`)
is **11 lines, net -24 (68.6%)**, test green. The code capability is 68.6% on
the overcomplex fixture; the real canonical crates are 0. The one-order table
maps the transitive reduction to a wrapper; the code projection is the
**call-chain scan**, which the engine lacks. Next law: a call-chain reduction
scan (a private wrapper whose callers reach the callee via a chain; inline the
core; the test is the oracle).

**C7.108 the call-chain transitive reduction is an engine law (landed
2026-12-04).** `code_source::{forwarder, identity, reduce_forwarders}` reads a
private free function whose whole body forwards its own parameters to another
local function (a **forwarder**) or returns its sole parameter (an **identity**),
then removes the definitions and substitutes every code call. The dense fixture
`total -> f0 -> ... -> f5 -> x` is reduced **35 -> 11 lines (68.6%)** by
`simplify <file> and overwrite`, the crate test green; the manual C7.107 cut is
now the engine's own output. Guards: a public fn, a method, a statement body
(`f(x);`), a reordered argument list, a doc block/attribute, or a forwarder used
as a value is refused. `simplify` preview names each removed wrapper; a
named-function request keeps its target. Dogfood: `crates/rheo-host/src/query.rs`
is already canonical; `code_source.rs`/`ops.rs` propose only the existing line
laws, no false wrapper.

**C7.109 a single-use helper is a distinction, not a redundancy (measured
boundary, 2026-12-04).** A read-only survey of 253 source files found **117
candidate** private single-use one-expression helpers (registry `semver` 1; the
regex call count is a candidate generator, and `rust-analyzer` references are
the measurement oracle). The top are lexical predicates: `common_capital` (195
lines of `matches!`), `term_stopword` (133), `is_intransitive` (46),
`is_boundary` (46), `expression_shaped` (40), `is_prose_word` (40), `stats_for`
(34), `is_pronoun` (32). Inlining `is_pronoun(word)` into its one call site
replaces a name with a 32-line table; the code is longer and less legible. The
call count is not the criterion; **the body's semantic content** is. The
forwarder/identity law is the exact boundary: its body names nothing new. A
single-use helper that states a predicate is kept; the shipped law stays
parser-only.

**C7.110 a pure method alias needs the receiver's type (measured boundary,
2026-12-04).** `dzoglang2d/crates/dzog-core` previews propose 2/8/3 line-law
rewrites and **no forwarding-wrapper removal**; its `*_wrapped_at` methods
branch (`if !periodic { return self.pressure_gradient_at(x, y); }`), so they are
mechanisms. A true method alias `fn get(&self) -> T { self.read() }` is the same
law, but substituting `x.get()` -> `x.read()` needs the receiver's type: a
parser-only scan cannot distinguish another type's `get`. The method pass waits
on an LSP-validated reference count plus a covering test; the shipped law stays
parser-only and free-function-only.

**C7.112 a multi-step code core composes its operations (landed 2026-12-04).**
The fix for C7.111. `mechanism_summary` returns `composes `a`, `b`, …` when a
body has two or more distinct bare calls and no declared
fold/map/argmin/first/guard. `receipt --assess
crates/rheo-reason/src/code_source.rs:reduce_forwarders --core` now reports
`composes `library_function_names`, `forwarder`, `identity`, `resolve`,
`only_called`, `item_range`, `substitute_calls`, `tidy``; `ops.rs` is **94.1%**
(204,388 -> 11,965 chars) with **21** composition summaries. A pure accumulator
keeps `sets`, a value chain keeps `a value chain`, and receiver/path/macro
calls (`x.insert`, `Type::new`, `matches!`) and a call inside a string
(`"#[cfg(test)]"`) are not composed operations; `find_pattern_in_files` is
`a loop over paths`, not `composes cfg, pattern_matches`.

**C7.111 the code core's mechanism names a step, not the operation (measured
dogfood gap, 2026-12-04; fixed in C7.112).** `rheo receipt --assess
crates/rheo-reason/src/code_source.rs:reduce_forwarders --core` reported the
contract correctly (`takes 1 argument; returns (String, Vec<String>)`) but the
mechanism as `sets reduced over &names`, a loop binding. The essential operation
is "elide private forwarding wrappers and identities and substitute calls." The
93.7% core was a contract + first step, not a purpose; the code analogue of the
prose core's 0.71%. The next law — a core mechanism is the **distinct operations
the body composes** — landed in C7.112.

**C7.113 a real product's line-law preview is ~6%, not 25–50% (measured
boundary, 2026-12-04).** Read-only `simplify
dzoglang2d/crates/dzog-core/src/grid.rs` proposes 8 line-law rewrites, **67
removed / 48 added lines (net -19, ~6% of 311)**, no wrapper removal. The 25–50%
code cut is demonstrated only on the authored dense fixture (68.6%); a real
product's local redundancies are a few percent. The hard criterion needs a
product with a genuinely redundant **feature** (or authorization for a
feature-level rewrite), not another peephole.

**C7.51 a 25–50% code core has no safe target in the engine (measured
refusal, 2026-12-03).** On real crates, `tmpagent/adler2` is already canonical
(0 rewrites, suite green) and `tmpagent/itoa` proposes 4 peephole `let`-inlines,
not a feature deletion. The engine's own code is a public foundation; folds and
duplicate predicates are real but small (net -1, -11). The claim waits on a
user-provided mundane app with a green suite and a redundant feature.
Falsifier: a feature is deleted without its covering test, or a peephole is
sold as the code core.

**C7.43 a code core with a green oracle.** A core projection is not a rewrite.
The next evidence is a real file whose essential mechanism is re-emitted with a
test suite staying green and a measured line reduction, or a named refusal. The
optimizer already carries the oracle (`law_proven`, the crate suite); the core
supplies the selection. Falsifier: a projection is called a rewrite without a
green oracle, or a contract is dropped.

**C7.10 (after C7.38).** A precision-gated relation admission **per clause**:
admit one named relation class only when the extractor's gold precision stays
at or above the 70% gate; otherwise the named refusal stands. The earlier
sentence-level one-per-unclaimed-sentence gate was 61% and must be re-measured
under clause identity. `claim_parse_miss` is the following verb/lexicon gap,
and a no-verb reader law stays last.

**C7.1 closure (landed 2026-12-03).** Digit count and `divmod` are structured
rows, not quote normalization: `Body::DigitCount` and
`Body::QuotientRemainder` carry the sentence and their Rust emitter/reader, and
`Body::key()` makes the prose and code the same operation. The Rust paired
table is **10 equal, 1 named gap**: `sign + 2` vs `2 + sign` stays refused
until a typed commutativity law exists. A quote-key erase remains refused.
`round_trip` is **exact=4644, wrong=0**, with the engine's `separator_key` the
one refused explain.

**P1 items.** C7.5 document-set fold (the 40 docs are a set: same key across
docs, cross-doc contradiction with two citations); C7.6 a counterexample
corpus (one named fixture per measured wrong rewrite) plus an adapter-thinness
scan (a `Language::` branch in a shared law must be a proof predicate or a
spelling table row; a Go surface is lexer + table + one emitter, zero
engine-law edits); C7.7 the vertical slice (one real file: finding + fold +
prose update + one receipt, the three views agreeing) as R3's acceptance.

**Deletion.** R5 leaves the critical path. Its predicate is the composition of
existing checks; a capstone that the plan itself says can be dropped is a demo.
Keep it after R6, or not at all.

**Corrections.** The 40-doc corpus is present (A3 and tasks 10.3 said absent);
`docs=40 claims=2258` is the gate count and 1081 is the compact stage. The
Undivided Universe number loss is a P0 defect (tasks 10.7), and
`experiments/repair/README.md` still claims a removed `check-ledger` verifies.

**Why.** A7 is the difference between three precise neighbors and one system.
The paired spec is the one-complex claim made checkable; the coverage
denominator makes "essential operation" a measurement rather than a slogan; the
live test makes the receipt honest; the render makes prose a rewrite rather
than a report. None adds a second law or a second ledger.

**What does not change.** The phases, the `Body` vocabulary, the token seam,
the one `evidence::Ledger`, and the refusal discipline. R1 remains the first
shipping slice; A7 tightens what its receipt may claim.

**Falsifier.** A7 is rejected if the paired gate needs a per-language `Spec`; if
the census cannot name a refusal cause for ≥ 90% of accepted bodies; if the live
test kills no mutant on a real repair; if the render adds a sentence,
paraphrases, or loses a number; or if a Go surface needs a core-law branch.

## 15. Where this belongs in `tasks.md`

Placement (the manager has added item 11 and the cross-references; this section
is the record):

- Program row **11 — The move calculus (repair, fold, prose)** records state
  "proposed; Phase 0 counters first (`docs/archive/proposal-gratification-v2-archived.md`)";
  acceptance: "a repair plan, a fold, and a prose compaction produce one
  `MoveLedger`; `rheo receipt` verifies all three."
- Next work item 1 (the refusal tails) records: "The writer-side class
  (borrow, multi-use, `itoa`) is the first consumer: Phase 0 R0.1–R0.3. No mask;
  the v1 mask is a recorded loser."
- Item 4 (optimization) records: "4.17 (`any`/`all`), 4.19 (sort-then-first),
  4.21 (`Body::key`/`RealizationForm`/`ResourceProfile`), 4.22 (partial
  `Min`/`Max`), and 4.23/4.23b (argmin source law + `Body::ArgMin`) have
  landed; C4.5–C4.8 (terminate, join, extract, name the gap) are the next
  optimization step."
- Item 10 (the prose half) records: "P5.1–P5.6 run the same move calculus
  on the claim ledger; prose is the third projection."
- **Sequenced after this proposal:** the plantools block (tasks **9.0–9.6**,
  `docs/plantools.md`) is third-party harness polish, not a consumer named by
  Phase 0; it runs only after the v2 phases.
- **Inside this proposal, as the frozen column:** the body-versus-contract
  audit (tasks **10.2**) is not a separate tool. §1 already freezes the
  **contract** for the concision projection; 10.2 is that column's check. A
  contradiction is a finding with two citations (and a reason to move, e.g. a
  dead arm or a wrong body); a cut that would change the contract is refused.
  The finding shares the `Spec` and the span, and its witness is the same
  re-extraction.
- A7's C7.1–C7.7 are item 11's acceptance (the 40-doc measurement is 10.3;
  the lost-number defect is 10.7); they add no new top-level number.
- Do not add a new top-level next-work number until Phase 0 names a consumer.
  The program row is enough for consideration.

## 16. Current work (2026-12-04) — the one-order additions

The dream is one order, two projections: a prose sentence and its code body are
the same operation, and every law is a paired fixture. The recent measured work
adds these tasks and boundaries:

- [x] **C7.108 automatic call-chain reduction.** `code_source::{forwarder,
  identity, reduce_forwarders}` elides a private forwarding wrapper or identity
  and substitutes calls. Dense fixture **35 -> 11 lines (68.6%)**, crate test
  green; guards: public/method/statement/reordered/doc/value-used/cycle/`main`.
- [x] **C7.109 a single-use helper is a distinction, not a redundancy.** 117
  candidates; inlining `is_pronoun(word)` replaces a name with a 32-line table.
  Only a pure alias is elided.
- [x] **C7.110 a method alias needs the receiver's type.** The parser-only law
  refuses it; an LSP-validated reference count is the oracle.
- [x] **C7.111/C7.112 the code core composes its operations.** `mechanism_summary`
  returns `composes `a`, `b`…`; `reduce_forwarders` now names its operations, not
  `sets reduced over &names`. `ops.rs` core **94.1%**, 21 compositions; a call
  inside a string is data.
- [x] **C7.113 a real product's line-law preview is ~6%, not 25–50%.**
  `dzoglang2d/grid.rs`: 67 removed / 48 added, net -19 of 311.
- [ ] **P0.1 A genuine feature-level cut in rheo itself.** The 25–50% criterion
  needs a redundant **feature** and a green suite. Survey: `rheo-riddle` (3,436
  lines, no path consumer; its own binary/experiment), `rheo-catalog` (340, no
  consumer; a stated foundation), `audit --dead-code` 0 in `rheo-serve`/`rheo-cli`.
  Measure a feature cut or name the refusal; do not call a ~6% line-law preview
  the core.
- [ ] **P0.2 The closed factual corpus.** The Undivided is 0.71% because it states
  no closure; a corpus that states its conclusions is the only way to test the
  deductive core at scale.
- [ ] **P0.3 The one-order paired-fixture gate.** A prose sentence and its adapter
  body are the same operation iff `Body::key()`/`Spec` is equal; the C7.1 table is
  **10 equal, 1 named gap** (typed commutativity).
- [ ] **P0.4 Real-world usage.** Refusal `next`, safe-by-default, `rheo doctor`,
  policy file, latency guard (P7.1–P7.5).
