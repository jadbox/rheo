### Verdict up front — three losers in the current A4/A5 seam

Before answering the three questions, name three losers in [proposal-gratification-v2.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/proposal-gratification-v2.md) (§14.7–14.8) and [2026-12-03-cost-layer.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/brainstorming/2026-12-03-cost-layer.md):

1. **Loser 1 — Tier-1 operation row vs. Tier-2 algorithm cost row.** That splits one relation (`CanonicalOp` vs. its `Realization`) into two parallel vocabularies. `support_of` (`any`), `sort-then-first` (`min-by`), and `two-pass` (`one-pass`) are all realization changes over one `Body`/`Spec` ([synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs)).
2. **Loser 2 — Finite witness grid as an equivalence witness.** A 5-point grid (empty, singleton, boundary, duplicate, mutant) is a **falsifier on the law**, never a proof of semantic equivalence. Treating it as part of the soundness proof violates *observed never upgrades; unknown abstains* ([whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md)).
3. **Loser 3 — Designing A5's four algorithms before measuring real sites.** The three cited sites (`support_of`, `Camera.at`, `mean_cohesion` in [tasks.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L209-L215)) are all tier-1 operation sites (`any`, `argmin`, `mean`), and `Reduction` in [synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs#L12-L20) does not yet include `ArgMin`. A5's four algorithm rows (`one pass`, `hash membership`, `min-by`, `capacity`) currently have **0 reproduced corpus sites** — the exact pre-A1 trap that produced zero-hit laws (`guard subsumption`, `push-loop`).

---

### 1. Smallest sound cost witness & offline checkability

Compare the three candidates:

| Candidate | Soundness | Offline checkable by `rheo receipt`? | Why it fails alone |
| --- | --- | --- | --- |
| **Measured `cost_delta` on a corpus** | **Unsound** | **No** (machine/CPU/allocator/N-dependent; only its hash checks) | Magnitude over form. Never proves equivalence; silently overfits one corpus's input sizes (`N=1000` wins while `N=4` or `|a|=0` regresses). |
| **Complexity class (`O(n²)->O(n)`)** | **Unsound** | **No** (unless derived from IR) | Cannot express `O(n)->O(n)` wins (`one pass`, `capacity`), hides allocation/space regressions, and breaks on degenerate inputs (`O(|a|·|b|) -> O(|a|+|b|)` turns `O(1)` into `O(|b|)` when `|a|=0`). |
| **Refinement proof + structural `ResourceProfile` partial order** | **Sound** (within discharged obligations) | **Yes** (re-parse spans, verify law + obligations + IR resource order in `O(|AST|)`) | Requires factoring **strict Pareto wins** from **incomparable tradeoffs**. |

**Smallest sound witness:** a **two-part refinement certificate** `(RefinementProof, ResourceOrder)` over two `Body`/`Spec` projections:

1. **`RefinementProof`** (semantic soundness — checkable without re-running search):
   - `law_id` from a closed, audited catalog of refinement laws;
   - `(before_ir_hash, after_ir_hash)` re-projected from `(before_span, after_span)`;
   - `obligations`: discharged, adapter-checkable proof predicates required by `law_id` (same pattern as A2's `is_fresh_local`/`is_pure_value`), e.g.:
     - `sort_first_to_min_by`: `sorted_binding_dead_after_first` (use-coverage), `total_order_no_nan` (`Ord` or proven total comparator), `tie_break_preserved` (first-min matches), `pure_comparator` (fewer calls must not drop effects/panics).
2. **`ResourceProfile`** (cost soundness — a small tuple derived deterministically from the IR, compared **componentwise in a partial order**, never collapsed to a scalar):
   ```text
   ResourceProfile = (passes, comparisons, allocs, extra_space)
   // e.g. passes:      Exact(k, coll) | ShortCircuit(coll) | Product(c1, c2) | Sum(c1, c2)
   //      comparisons: Zero | Linear(c) | NLogN(c) | Quad(c)
   //      allocs:      Zero | Const(1) | LogGrowth(c) | Linear(c)
   //      extra_space: Const | Linear(c)
   ```
   - **Strict Pareto win** (`after <= before` on every axis, `<` on at least one):
     - `two_pass(xs) -> one_pass(xs)`: `passes: 2(xs) -> 1(xs)`, `allocs: 0 -> 0`, `extra_space: Const -> Const`. **Proved purely from the certificate; no benchmark needed.**
     - `sort_then_first(xs) -> min_by(xs)`: `comparisons: NLogN -> Linear`, `allocs: <=`, `extra_space: <=`. **Proved purely from the certificate.**
     - `exact_size_push -> with_capacity`: `allocs: LogGrowth -> Const(1)`, `extra_space: Linear -> Linear`. **Proved purely from the certificate** (only when exact size & no filter).
   - **Incomparable tradeoff** (e.g., `nested_contains(a, b) -> HashSet(b)`):
     - `passes: |a|·|b| -> |a| + |b|` (worse when `|a| = 0`), `allocs: 0 -> 1` (worse), `extra_space: Const -> Linear(b)` (worse).
     - The partial order **exposes the tradeoff instead of hiding it**. Such moves **refuse by default**; they are admitted only when `Goal` explicitly licenses the traded dimensions **plus** an `Observed` corpus measurement (machine, percentiles, RSS per [testing.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/testing.md#L268-L282)) is attached as **empirical evidence** (`Observed` tier — never upgraded to a universal proof).

**Concrete falsifiers for Q1:**
- *Unsound grid-as-proof*: `xs.sort_by(|a,b| a.total_cmp(b)); xs[0]` → `xs.iter().min_by(|a,b| a.partial_cmp(b).unwrap())` passes empty/singleton/sorted/duplicate non-NaN grids and panics on `NaN`. Any witness that accepts it from the grid is falsified.
- *Unsound Big-O*: `a.iter().any(|x| b.contains(x))` → `HashSet(b)` probe on `|a| = 0, |b| = 100_000` (turns `O(1)` into `O(|b|)` + heap allocation). Any witness that claims unconditional win is falsified.
- *Receipt tamper*: edit `after_span` to a non-dominating body or drop one obligation fact; `rheo receipt` must reject without re-running the optimizer search.

---

### 2. How `Goal` constrains cost rewrites without corpus overfitting (+ smallest rejecting gate)

**Core design rule: fail-closed observational equivalence by default.**
A rewrite must not assume "anything not mentioned in `Goal` may change." By default, all four axes are frozen at their strictest setting:
- `numeric = Exact` (no float reassociation, no NaN/signed-zero/overflow change),
- `order = SourceOrder` (exact tie-break, iteration, and short-circuit order),
- `effects = ExactTrace` (same observable calls, mutations, panics, OOM behavior, allocations),
- `api = ExactSignatureAndBounds` (no new generic bounds like `+ Eq + Hash` on `T`).

`Goal` then has **two explicit roles** (reusing the `8-E7` capability vocabulary from [tasks.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L68)):
1. **Tighten budgets/capabilities:** `NoAlloc`, `ConstSpace`, `Deterministic` (forbids randomized `HashMap` iteration order), `FrozenApi`.
2. **Scope-bound equivalence relaxations** (the *only* way a non-identity semantic change is unlocked): e.g., `ties = AnyMin`, `order = Unordered`, `alloc = Permitted(Linear)`.

**Why this prevents corpus overfitting:**
- **Legality** depends only on `(BeforeIR, AfterIR, LawObligations, FrozenGoal)` — **never on a corpus**. A corpus benchmark can never authorize a semantic change or override a capability cap.
- **Pareto-dominating rewrites** need no corpus timing at all.
- **Tradeoff rewrites** (incomparable `ResourceProfile`) may consult a corpus only when `Goal` permits the traded axes, and must pass a **size-regime split**: held-out corpus p95 win **and** no regression beyond `goal.regression_bound` on adversarial degenerate regimes (`|outer| ∈ {0, 1}`, `|inner| ∈ {0, 1, 4}`).

**Smallest gate that rejects a plausible "faster" unproved rewrite (4 checks, fail-closed):**

```text
admit_cost_move(before, after, law, goal):
  1. Obligation gate:   all law.obligations(before, after, adapter_facts) == Proved
                        else Refuse(UnprovedObligation(id))
  2. Goal/Policy gate:  law.relaxed_axes ⊆ goal.permitted_relaxations
                        ∧ after.capabilities ⊆ goal.capabilities
                        ∧ after.api_and_bounds == before.api_and_bounds
                        else Refuse(FrozenViolation(axis))
  3. Resource order:    if profile(after) <_goal profile(before) -> Ok(ProvedPareto)
                        else if incomparable ∧ goal.permits_tradeoff(profile(before), profile(after)):
                          require heldout_corpus_p95_win ∧ degenerate_regime_guard({0,1,4})
                          -> Ok(ObservedTradeoff)
                        else Refuse(IncomparableOrNotBetter)
  4. Mutant falsifier:  finite grid (empty, singleton, boundary, NaN/overflow/tie/dup) agrees
                        ∧ seeded mutant disagrees.
                        // If steps 1–2 passed but grid disagrees: HARD FAIL (unsound law bug).
```

Notice step 4's role: it **tests the law for soundness bugs**, rather than pretending to prove the rewrite.

**Concrete falsifiers for Q2 (plausible "faster" rewrites the gate MUST reject):**
1. **Sparse-filter `with_capacity` OOM amplification:**
   `let mut out = Vec::new(); for x in xs { if pred(x) { out.push(f(x)); } } out` → `Vec::with_capacity(xs.len())`. Faster on dense corpora and **identical on every finite value grid**, yet on `xs = 0..10^9` with `pred = |_| false` it OOM-aborts where the original allocates 0 bytes. **Rejected at Gate #1 (`UnprovedObligation(tight_upper_bound)`) and Gate #2 (`FrozenViolation(panic_oom)`).**
2. **No-break `any` with unproved predicate purity:**
   `let mut found = false; for x in xs { if p(x) { found = true; } } found` → `xs.iter().any(p)`. Faster (short-circuits), passes pure tests, drops effects/panics after the first match. **Rejected at Gate #1 (`UnprovedObligation(pure_predicate)`).**
3. **Float `argmin`/`mean` (`Camera.at` / `mean_cohesion`):**
   Switching an `f32` loop to pairwise/reassociated sum or `min_by` that mishandles `NaN`/`-0.0`/tie-break. **Rejected at Gate #2 (`FrozenViolation(numeric_exact)` / `FrozenViolation(order_ties)`).**
4. **Generic `HashSet` membership:**
   Adding `Eq + Hash` to a generic `T` breaks callers (**Gate #2 `FrozenViolation(api_bounds)`**); even on concrete types, empty/tiny `a` regresses (**Gate #3 `IncomparableTradeoff` / degenerate regime guard**).

---

### 3. Is a cost row the right abstraction? What to build first, and what to refuse

**No — a separate tier-2 "cost row" is the wrong abstraction.** Name it a loser.

**The more general object (one law, one vocabulary, no scalar score):**
Follow [philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md) (*implicate spec vs. explicate realization*) and [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md) (*one complex, two projections*):

- **One object:** `(CanonicalOp, Realization, ResourceProfile)` where:
  - `CanonicalOp` is the existing `Body`/`Spec` ([synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs)) — **what** is computed (`Quantify`, `Reduce(Sum/Average/ArgMin)`, `FilterJoin`, `Transform(Collect)`).
  - `Realization` is **how** it is computed (`ImperativeLoop`, `IteratorChain`, `TwoPass`, `FusedOnePass`, `SortThenFirst`, `SingleScanMin`, `NestedLoopProbe`, `HashProbe`, `DoublingCollect`, `PreallocCollect`).
  - `RefinementLaw` maps `(CanonicalOp, Realization_a) -> (CanonicalOp, Realization_b)` under checked `obligations`, preserving `CanonicalOp` and `FrozenGoal`.
- **One partial order (zero scalar score):**
  1. `frozen_violations == 0 ∧ obligations == Proved` (hard guard)
  2. `ResourceProfile(after) <_goal ResourceProfile(before)` (strict Pareto dominance; tradeoffs refuse unless Goal + held-out + degenerate-regime gate license them)
  3. `CanonicalOp` directness (operation depth / canonical library form when `ResourceProfile` is equal — this is all of A4!)
  4. `law_count` and bytes remain reports only.

Under this single object, A4 (`ImperativeLoop -> IteratorQuantify` for `support_of`) and A5 (`SortThenFirst -> SingleScanMin`, `TwoPass -> FusedOnePass`) are **the same `Move`, same `Witness`, same `MoveLedger`**.

#### What to build first (strict order)
1. **Land 4.17 (`support_of`: boolean accumulator → `Body::Quantify`) using the unified witness shape** — explicit `has_break ∨ pure_predicate` obligation, `ResourceProfile` (`FullScan -> ShortCircuit` when no-break + pure; `Exact(1) -> Exact(1)` when `break` present), and the no-break impure-predicate refusal test.
2. **Run an A1-style read-only corpus scan before writing any A5 rewriter.** Scan `rheo-llm` + `dzog3d`/`dzoglang2d`/`implicatemodel` + `webui`/`favorfind` for actual instances of `two_pass_same_collection`, `sort_then_first`, `nested_contains`, and `unfiltered_exact_size_push`. Record exact counts and reproduced body names in `tasks.md`; close any shape with 0 real sites as a recorded loser.
3. **Build ONE strict-Pareto refinement first** — whichever of `two_pass -> one_pass` or `sort_then_first -> min_by` actually has `≥ N` real sites from step 2 (and add `ArgMin` to `Reduction` if `Camera.at`/`Follow.at` proves the shape). Both are zero-tradeoff Pareto wins, so they prove the offline-checkable `rheo receipt` certificate end-to-end without coupling soundness to benchmark noise.

#### What to refuse (hard boundaries now)
- **Refuse `nested_contains -> HashSet` as a default/automatic rewrite** until `Goal` supports explicit space/alloc/size-regime permissions and the adapter checks `Eq + Hash` + non-generic API bounds.
- **Refuse `Vec::with_capacity(xs.len())` on any filtered/guarded loop or non-`ExactSizeIterator`** (OOM contract change).
- **Refuse float reassociation and NaN-changing `min_by`/`argmin`** (relevant to `Camera.at`/`mean_cohesion`) unless `Goal` explicitly relaxes `numeric`/`ties`.
- **Refuse any move whose only semantic witness is the finite grid or passing tests**, or whose only cost witness is a raw corpus `cost_delta` without a `ResourceProfile` check.
- **Refuse adding a second "tier-2 cost row" table or a second cost/search engine.**

**Concrete falsifier for Q3:**
If implementing `ImperativeLoop -> IteratorQuantify` (A4, `support_of`) and `SortThenFirst -> SingleScanMin` or `TwoPass -> FusedOnePass` (A5) requires two distinct `Move`/`Witness` types, a second IR vocabulary beside `Body`/`Spec`, or a scalar weight to pick between them, then the unified `(CanonicalOp, Realization, ResourceProfile)` abstraction is falsified.
neon-exit=0
