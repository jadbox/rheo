**Plain answer up front:** For **autonomous behavioral repair** and for **committing a completed contract as `judged`**, the honest answer is **refuse until a human authors the intention** (either by authoring a contract/surface row or by explicitly freezing a test oracle and approving a bounded candidate). Under Rheo's ontology ([philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L139-L156), [0208-intention-witness.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0208-intention-witness.md#L28-L31)), form beats magnitude: stacking weak witnesses (`usage` + `name` + `body`) never upgrades a `Hypothesis` into an `Observed` universal.

---

## Question 1 — The Intention Decision Rule

### Witness Authority Matrix

Every witness keeps its epistemic tier; no witness crosses roles:

| Witness | May be authoritative for | Never authoritative for |
|---|---|---|
| **Authored contract** (`contracts.tsv` row, non-echo checkable `doc`, or authored caller contract) | Universal behavioral obligation (**Repair** direction & target) | Overriding a frozen scope veto |
| **Covering `test`** (digest-frozen, whole covering scope) | Concrete examples (`Observed` instances) and **red→green** liveness | A universal contract ([0208-intention-witness.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0208-intention-witness.md#L90-L98)), or deciding code-vs-test direction unless frozen by a human |
| **`role`** (`pub`/private, oracle helper, frozen digest, `#[cfg(test)]`) | **Veto / permission gate** on edits and scope | Behavioral intent |
| **`body`** (AST / `CoreIR` return kind & clauses) | What the code *currently does* (the factual span under judgment) | What the code *ought* to do (body-vs-body is an echo/drift-pin, [0206-silent-value-contract.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L526-L532)) |
| **`usage`** (exact LSP caller class: `Condition`/`Value`/`Discard`/`Unwrap`) | Compatibility constraint, kind hypothesis, and conflict `ReviewItem`s | Universal contract admission or code repair |
| **`name`** (identifier tokens) | Lexical tie-breaker *only* inside an already-proven morphological law (`local_class_doc`) | Contract admission or repair (a mismatch is a `ReviewItem`, never an edit) |

### Stratified Decision Rule (No Weighted Scoring)

Evaluate strictly in order; every branch emits **≥ 2 citations** or a **named refusal**:

1. **Gate 0 — Role & Scope Veto → `Refuse(RoleVeto)`**
   - Refuse immediately if `role` forbids mutation (differential oracle, digest-frozen target, `#[cfg(test)]` helper, or out-of-scope edit).
2. **Gate 1 — Repair the Code**
   - **Authoritative witnesses required to act autonomously:**
     1. An **authored checkable contract** (`contracts.tsv`, non-echo `doc`, or authored caller contract) evaluating to `Violated` against `body` (2 citations: contract span + body span), **and**
     2. A **digest-frozen covering `test`** that is **red-before** on the current body (confirming direction: body is wrong, contract is authoritative; [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L1180-L1189)).
   - **Exact threshold for "act":** Over the declared deterministic patch algebra, the surviving patch set $S_{\text{green}}$ must satisfy **all five**:
     1. Every patch in $S_{\text{green}}$ turns the **whole covering test scope** `red → green` (never a single filtered test, [tasks.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L411-L414));
     2. Every patch moves the authored contract `Violated → Satisfied`;
     3. Exact caller `usage` classes and types stay unbroken (0 new compile/type/caller violations);
     4. Re-read invariance holds (emitted source re-parses to the target IR);
     5. **Uniqueness modulo `CoreIR` equivalence:** $|S_{\text{green}} / \equiv| = 1$ (if multiple algebraically equivalent realizations survive, Pareto-extract one; if $\ge 2$ *inequivalent* patches survive, refuse `AmbiguousRepair` and emit the abductive discriminating input $\Delta$).
   - **Fallback when NO authored contract exists, only a failing covering test:**
     - Test **not** frozen by a human → **`Refuse(DirectionAmbiguous)`** (2 citations: `test` span vs `body` span; engine cannot tell if code or test is stale).
     - Test **frozen** by a human (e.g., explicit `--fix` with frozen test digest) → **never `Proven`**; emit **`CandidateRepair(OracleBound)`** for human approval *only* if $|S_{\text{green}} / \equiv| = 1$ over the whole covering scope and caller `usage` is unbroken; otherwise **`Refuse(AmbiguousUnderTestOracle)`** with abductive input $\Delta$.
3. **Gate 2 — Complete the Contract (Read-Only `Hypothesis` Proposal Only)**
   - **Autonomous write/admission to `judged`:** **Always `Refuse(NoIndependentContractWitness)`**. A body-derived sentence has one independent witness and is at most a drift-pin ([0206-silent-value-contract.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L526-L532)).
   - **Authoritative witnesses & exact threshold to emit a read-only `Hypothesis` completion:**
     1. Existing `doc`/`surface` is silent/job-label (never overwrite a checkable contract);
     2. `body` projects to a single checkable form that passes `check_in_file_with_pack == Satisfied` with `!is_echo` (if `is_echo`, refuse `EchoOnly` — e.g., all 4 current predicate candidates in [tasks.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L161-L167));
     3. Exact LSP `usage` has count $\ge 1$ and is **100% unanimous** and kind-compatible (e.g., all `Condition` for a predicate; 0 `Discard`/`Value` conflicts);
     4. `test` has **0 contradicting assertions** (any matching assertions are attached as `Observed` example citations alongside the `Hypothesis` universal);
     5. `name` does not contradict the inferred kind (a mismatch downgrades to `ReviewItem`), and `role` is non-test public/module surface.
   - **Output:** Cited `Hypothesis` (body span + exact caller spans [+ observed test example spans]). Promoting it to `contracts.tsv` / source requires explicit human authoring/ratification (`Declared` / `user_attested`).
4. **Gate 3 — Refuse (Named)**
   - Non-authoritative disagreement (e.g., bool contract discarded at exact call site, name vs usage clash) → **`Refuse(ConflictNeedsReview)`** (a `ReviewItem` with both citations, zero edits).
   - Missing oracle / silent doc / empty candidate set → **`Refuse(NoAuthoritativeWitness | NoCandidate | WeakOracle)`** naming the exact missing premise.

### One Falsifier That Kills Question 1's Rule

> **Falsifier (Q1):** A single real function where the rule returns **Act** (either admits a repair under Gate 1 or promotes a completion to `Observed`/`judged`), yet **either** (a) a semantically inequivalent body still satisfies every cited witness (false repair / under-determined universal), **or** (b) mutating/reverting the authoritative witness does not flip the verdict (non-refutable proof, violating mutant-kill / non-echo).
>
> *Concrete kill test on any weaker rule:* if Gate 1 drops the authored-contract requirement or the $|S_{\text{green}} / \equiv| = 1$ uniqueness check, it is immediately killed by `fn is_ready(x: i32) -> bool { x > 1 }` with tests `{assert!(is_ready(1)), assert!(!is_ready(0))}` (see Q2 below).

---

## Question 2 — Smallest Repair Witness Set per Scope & the Human Boundary

### Plain Answer on Failing Test + Inferred Usage-Intention

**No — a failing covering test plus an inferred usage-intention is NOT enough to admit a repair. Refuse until a human authors the intention** (either an authored contract/surface row, or an explicit human freeze of the test oracle plus approval of a uniquely determined candidate).

Two independent reasons make this a law, not caution:
1. **Inferred `usage` is not a second behavioral witness.** Knowing every exact caller uses `f(x)` in an `if` condition constrains only return-kind compatibility (`bool` predicate). It says nothing about the universal predicate (`x >= 1` vs `x == 1` vs `x != 0`). Pairing a failing test with `usage = Condition` leaves you with **one** behavioral witness (the finite test examples), not two.
2. **A failing test alone fails both direction and universal determination:**
   - *Direction:* `test_span` vs `body_span` is a symmetric contradiction until a human freezes the test or an authored contract agrees with one side.
   - *Universal (concrete counterexample):* Suppose `pub fn is_ready(x: i32) -> bool { x > 1 }` has unanimous `usage = Condition`, a job-label doc, and tests `assert!(is_ready(1))` (red) and `assert!(!is_ready(0))` (green). Three semantically inequivalent single-token patches — `x >= 1`, `x == 1`, and `x != 0` — all pass the full test suite and preserve `usage`, `name`, and `role`. Choosing one is guessing the universal from examples. (Even P12's 32/64 exact repairs relied on the benchmark harness freezing the test file and constraining the search to single-token mutations over strong tests — and still exposed degenerate greens on narrow test filters and `Roll::total`'s `sum == product` sample in [0206-silent-value-contract.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L213-L219).)

### Smallest Witness Set to Admit a Repair, by Scope

Every admitted repair must also obey **cross-scope non-interference** ([0208-intention-witness.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0208-intention-witness.md#L59-L63)): it satisfies its own scope's oracle (`red → green`) and causes **0 regressions** at the other two scopes.

| Scope | Smallest witness set to **admit a repair** | **Infer and act** (admissible) | **Ask the human** (must refuse) |
|---|---|---|---|
| **Function** *(purpose / contract)* | **Behavioral repair:** (1) Authored checkable contract (`Violated`, 2 citations) + (2) digest-frozen covering test (`red → green` over whole covering scope) + (3) $|S_{\text{green}} / \equiv| = 1$ + caller `usage`/type preservation + re-read invariance + editable `role`.<br>**Pure refactor/fold:** (1) `CoreIR`/equational equivalence proof + (2) 100% live mutant-kill covering test suite + (3) Pareto win ($\Delta R_{\text{dist}} \ge 0$ or resource drop). | Behavior-preserving algebraic folds/fusions with proof + live mutant-kill oracle; behavioral repairs backed by **both** an authored contract and a frozen red→green covering test with unique survival. | Any behavioral edit with no authored contract (unless human explicitly freezes the test oracle *and* approves a unique `CandidateRepair`); any unfrozen red test (`DirectionAmbiguous`); any $|S_{\text{green}} / \equiv| > 1$ (`AmbiguousUnderTestOracle` → ask with abductive input $\Delta$); any completion write into source/`contracts.tsv`. |
| **File** *(module purpose & exports)* | **Duplicate cut / dead private prune:** (1) Structural equivalence proof (identical AST/`CoreIR` + declared owning module) or compiler `dead_code` on non-`pub` item + (2) exact LSP workspace reference count (0 for prune; all re-bindable for cut) + (3) file-scope oracle (`one-definition` test `red → green` or clean compile) + all existing function/file tests remain green.<br>**Guide/export fix:** (1) Authored guide/file-top claim (`Violated`, 2 citations) + (2) frozen file/export test (`red → green`) + (3) 0 broken exact workspace callers. | Strictly **behavior-preserving** structural hygiene: cutting an identical helper into an already-depended-on owner (whitepaper one-definition oracle, [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L1197-L1207)), or pruning private compiler-attested dead code with 0 exact workspace references. | Any edit that alters the **public export surface**, chooses module ownership when neither file depends on the other, or resolves a guide-vs-export mismatch without a frozen oracle choosing which side is stale. |
| **Program** *(architecture invariants)* | (1) Authored, digest-pinned architecture invariant (`Violated`, 2 citations: invariant span + manifest/import span) + (2) **0 exact source references** to the offending dependency/item (proving zero semantic impact) + (3) program invariant moves `red → green` while full workspace build and all lower-scope tests remain green. | **Only** zero-reference mechanical manifest/import hygiene (e.g., removing an unused crate dependency that violates a `no-link` or `CPU-only` invariant). | **Every load-bearing architectural violation** (exact references $> 0$, e.g., `rheo-reason` actually calling a plugin crate, or an untested `pub fn` needing a real specification test). Emit the 2-citation finding + minimal dependency cut set, and refuse (`ArchitectureRepairRequiresHumanDesign`). |

### One Falsifier That Kills Question 2's Boundary Rule

> **Falsifier (Q2):**
> - **Upper-bound (soundness) falsifier:** A repair admitted under the smallest witness set at any scope (function, file, or program) that passes its scope's oracle yet either (a) produces a false behavioral repair on an unasserted input/caller, or (b) violates an invariant at another scope without being refused.
> - **Lower-bound (necessity) falsifier:** A held-out corpus of real job-label bugs (no authored contracts, unrestricted patch algebra containing inequivalent operators/thresholds) where `{failing covering test + inferred usage + name + role}` achieves **0 false repairs** without human direction-freezing or authored contracts. Until that exists, the `is_ready` counterexample keeps the refusal standing.
