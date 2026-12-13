# Neon Second Opinion & Implementation Plan — The Next Intelligence Step (2026-12-04)

## Goal Description

Answer two architectural questions for `rheo-llm` under **One complex, two projections, one order, one ledger** — grounded in the measured state of `HEAD` (`9ade8003`), [`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md), [`docs/philosophy.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md), [`docs/testing.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/testing.md), and [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md):

1. What is the exact, measurable definition of **"the smallest set of distinctions"** — and on what corpus/denominator is a **>60% reduction** honestly testable (or falsified)?
2. Which single next law among **(a)** `for`-loop accumulator reader, **(b)** doc/contract invariant → body guard, **(c)** duplicate operation → one definition, and **(d)** prose definitional/contract chain gives the highest fold across prose and code — and what is the concrete plan, paired fixture, gate, falsifier, and loser to ship it?

---

## Decision 1 — The Measure, the Denominator, and the >60% Boundary

### 1.1 Honest Critique of the >60% Premise

> [!WARNING]
> **The >60% claim is NOT supportable as a universal lossless reduction on canonical code or flat expository prose.** Asserting >60% on clean libraries (`semver`, `ryu`, `zoxide`, `rheo`) or flat narrative books (*The Undivided Universe*) violates `rheo`'s own ontology ([`docs/philosophy.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L175), [`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L53-L64)): removing an independent distinction makes a model less intelligible, and lossless compaction has a hard information-theoretic floor equal to the artifact's irreducible basis.

Every measurement already recorded in [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L19-L28) confirms this:

| Artifact Class | Measured Lossless Core Cut | Why |
|---|---:|---|
| Canonical public Rust crates (`zoxide`, `tealdeer`, `semver`, `heck`, `sd`, `human-panic`) | **0%** | Already near their irreducible basis; no dead/duplicate modules (`10.76`, `10.84`, `10.92`). |
| Real product (`dzoglang2d/grid.rs`) | **~6%** (`-19 / 311` lines) | Local line-law folds only (`12.4`). |
| `rheo-llm` itself | **<0.2%** (`-96` repair bin, `-80` JSON writer) | Named refusal on 25–50%: no redundant feature (`P0.1`, `P0.2`). |
| *The Undivided Universe* (natural book) | **0.71%** (`18 / 2,533` claims) | Expository books state premises once and omit deductive closure (`10.114`). The **61.7%** condensation (`921,801 -> 353,241`) is **explicitly lossy** (`lossy: true`, `derives_claims = false`) — it drops elaboration rather than deriving it. |
| Authored wrapper cascade (`f0 -> ... -> f5`) | **68.6%** (`35 -> 11` lines) | Synthetic redundancy: 5 of 6 distinctions were pure forwarding edges (`10.108`). |

**Where >60% *is* real:** the dream itself names the exact mechanism — *"humans and LLMs are notorious for overcomplicating solutions as they 'divide and conquer' rather than find higher laws to unite at the highest folds."* That is a claim about **unfolded, bloated, or multi-copy artifacts** whose observable contract $\Pi(A)$ has low intrinsic entropy relative to its surface realization $A$ — **not** about canonical crates or flat books.

### 1.2 Exact Definition: Irreducible Basis of the Equivalence-Quotient + Derivation-Reduction Complex

Do **not** measure "smallest set of distinctions" by raw line count, byte-level MDL/gzip (which rewards unreadable identifier shortening and breaks Rule 16), or pure call-graph transitive reduction alone (which misses duplicate implementations that share no call edge).

Define **one mathematical object across `.rhl`, code, and prose**:

Given an artifact $A$, its checked observable projection $\Pi(A)$, and the engine's sound law set $\mathcal{L}$:

1. **Admitted Distinction Set ($D_{\text{admitted}}$):** Every unit that enters the canonical complex (`.rhl`: facts + rules; prose: admitted declarative clauses; code: operation-bearing / contract-bearing functions, excluding trivial 1-line field accessors which are counted in a separate `accessor` bucket so they never inflate coverage).
2. **Equivalence Quotient ($\mathcal{Q} = D_{\text{admitted}} / {\sim_{\mathcal{L}}}$):** Collapse units that share a proven canonical identity — canonical `GroundAtom` / alpha-equivalent rule in `.rhl`; canonical clause key + entity alias in prose; spelling-erased, parameter-alpha-normalized `Body::key()` in code. Each equivalence class retains **1 canonical representative** and **all source spans** (form, not magnitude).
3. **Derivation Transitive Reduction ($B_{\text{irred}} \subseteq \mathcal{Q}$):** Iteratively delete any element $v \in \mathcal{Q}$ with a checked derivation $B \vdash_{\mathcal{L}} v$ from retained elements (`.rhl`: subsumed rule / `ProofGraph::minimal`; prose: definitional subsumption, definitional/contract chain elimination; code: forwarding wrapper, identity, dead guard, or algorithmic dominance such as `sort_then_first -> min_by_key`) **if and only if** the invariance gate holds:
   $$\Pi(\text{render}(B_{\text{irred}})) = \Pi(A)$$
   (equal `pointwise_hash` for `.rhl`; zero claim/event/number diff for prose; green compiler + live test suite that kills the revert for code).

```mermaid
flowchart LR
    A["Artifact A"] --> D["Admitted Distinctions D_admitted<br/>(plus named refusal / accessor / unparsed buckets)"]
    D -->|"Step 1: Quotient ~_L<br/>(Body::key / canonical clause / GroundAtom)"| Q["Quotient Complex Q<br/>(1 rep per class, all spans kept)"]
    Q -->|"Step 2: Derivation Reduction |-_L<br/>(chains, forwarders, subsumption, algorithmic laws)"| B["Irreducible Basis B_irred"]
    B -->|"Invariance Gate: Pi(render(B)) == Pi(A)"| R["Reported Tuple:<br/>(Coverage, R_dist, R_surf)"]
```

**Always report the 3-number tuple (never a single collapsed scalar — Rule 21):**

- **Admitted Coverage:** $C = |D_{\text{admitted}}| / |D_{\text{eligible}}|$ (with named buckets for `unparsed`, `quote`, `restate`, `accessor`, `loop`).
- **Distinction Core Reduction (the primary intelligence measure):**
  $$R_{\text{dist}} = 1 - \frac{|B_{\text{irred}}|}{|D_{\text{admitted}}|}$$
- **Exact Surface Realization Reduction (gated by invariance):**
  $$R_{\text{surf}} = 1 - \frac{\text{size}(\text{render}(B_{\text{irred}}))}{\text{size}(A)}$$
  *(Measured in AST statements / clauses / characters; lossy condensation and code-core distillation are reported in a separate `lossy: true` column and never mixed into $R_{\text{dist}}$ or $R_{\text{surf}}$.)*

### 1.3 Two Explicit Denominators & the Corpus That Makes >60% Testable

To keep the >60% claim honest and non-synthetic, split the benchmark into **two named denominators**:

| Denominator | Real Corpus | Honest Target | Why |
|---|---|---|---|
| **Denominator A — Canonical / Expository Baseline** | `rheo` crates, `dzoglang2d`, `dzog3d`, `ryu`/`semver`/`zoxide`, *The Undivided Universe*, HTML5 Pocket Reference | **0%–15% lossless $R_{\text{dist}}$** (must never hallucinate >60% here) | Tests **soundness & precision**: proves `rheo` refuses to destroy real distinctions (Rule 21, `12.1`). |
| **Denominator B — Unfolded / Bloated Real-World Corpora** *(the actual >60% testbed)* | 1. **Code (primary):** 5+ real **unmodified LLM-generated or multi-handler CRUD/CLI/plugin projects** (e.g., real multi-file solutions from pinned coding benchmarks / real vibe-coded CLI/web tools with **frozen external acceptance test suites**), plus real multi-backend repos with copy-pasted parsers/renderers/loop boilerplate.<br>2. **Prose (primary):** Real **normative specs / RFCs / policy manuals / ontologies** where high-level definitions + rules entail concrete clauses and restatements recur across sections (e.g., W3C/HTML5 spec sections + prose summaries, IETF RFC normative requirements, OWL-backed taxonomy docs). | **$\ge 25\%$ first milestone, $>60\%$ north-star test** on $R_{\text{dist}}$ and $R_{\text{surf}}$ under frozen tests / zero ledger diff | Non-authored, externally oracle-gated, and directly instantiates the "divide-and-conquer bloat" hypothesis. |

**Falsifier for the measure & 60% claim:**
- *Measure falsifier:* Any cut that raises $R_{\text{dist}}$ or $R_{\text{surf}}$ by dropping an `unparsed` sentence, counting a field accessor (`len`, `is_empty`) as an operation, inlining a single-use semantic helper (`is_pronoun`), or passing without a live test that fails on revert.
- *60% falsifier:* If on ≥5 real, non-authored, externally-tested Denominator B codebases/specs, the sound quotient + derivation core still plateaus below 25% (or below 60%) once operation coverage on operation-bearing code exceeds 50%, then the **>60% lossless claim is falsified** — proving that >60% requires **behavioral re-synthesis from spec** (architectural rewrite), not equivalence-preserving compaction of existing bodies.

---

## Decision 2 — Ranking the Four Next-Law Candidates

Ground-truth inspection of the workspace (`HEAD 9ade8003`) reveals three decisive facts before ranking:
1. **`fracture.rs` (Candidate b) is already fixed and merged** (`../dzoglang2d/crates/dzog-core/src/fracture.rs:50` already has `energy >= 1.8`, merged in PR #2 `5e1c763`; [`contract_receipt.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/tests/contract_receipt.rs#L86-L89) prints `landed` and returns), and `rheo` itself has **0** checked function-level `# Safety`/`# Panics`/`# Errors` sections (`C7.117`).
2. **Prose definitional chains (Candidate d) are already built** in [`crates/rheo-read/src/ops.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs#L2573-L2690) (`definitional-chain` + `class_closure`), hitting 41.9% on authored combined chains and saturating at 0.71% on *The Undivided Universe* solely because natural books omit stated conclusions (`10.114`).
3. **Parallel registries (part of Candidate c) are an already-recorded non-merge** ([`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L396-L406), [`0163`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0163-one-adaptation-fold.md)), and manually refactoring `OverlayProofs`/`ProofGraph` (~120 lines) adds **zero** reasoning capability to the engine. Meanwhile, a live scan of the workspace shows **hundreds of real accumulator/filter/quantifier `for` loops** (`crates/`: 107 `+=`, 37 `+= 1`, 414 `.push`, 5 bool-any; `dzoglang2d`: 5 `+=`, 5 `+= 1`, 1 bool-any; `dzog3d`: 183 `+=`, 67 `+= 1`, 265 `.push`; `tmpagent`: 78 `+=`, 9 `+= 1`, 36 `.push`) currently trapped in `Body::Sequence` as `Err("loop")`, including real functions like [`tmpagent/app-dogfood/src/stats.rs:5`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tmpagent/app-dogfood/src/stats.rs#L5-L13) (`pending_count`).

### Ranking (1 = Ship First, 4 = Ship Last)

| Rank | Candidate | Verdict & Rationale | Generalization vs Rust-only Risk |
|---:|---|---|---|
| **1 (SHIP FIRST)** | **(a) Engine-level `Block`/`Sequence` accumulator-loop canonicalizer** *(in `rheo-reason`, NOT a Rust-only `code_prose.rs` parser)* | **Largest measured fold for smallest proof.** `Body::Sequence` / `Block` already unifies Rust `for`, TypeScript `for...of`, Python `for`, and imperative prose (`for each ...`). Lifting structured single-accumulator loops (`Let(acc = id)` + `Loop { optional When(cond) -> acc += 1 / acc += expr / acc *= expr }` + `Tail::Value(acc)`) into canonical `Body::Reduce` in `Body::canonical_op()` / `Body::key()` / `Body::operation()` — **without changing emitted code on round-trip** (Rule 16) — immediately lifts operation-bearing coverage across Rust, TS, Python, and prose, AND unlocks Step 1 of the core measure (cross-style duplicate detection via `Body::key()`). | **100% domain- and language-neutral** when implemented over `Block`/`Stmt::Loop` in `rheo-reason`. *(Would become a Rust-only spelling leak if added as string-splitting in `rheo-rust/src/code_prose.rs`.)* |
| **2 (NEXT AFTER a)** | **(c) Duplicate operation → one definition — *as an engine quotient law over `Body::key()`*** | **High leverage ONLY as an engine law**, not manual cleanup. Once **(a)** + parameter alpha-renaming give real bodies canonical `Body::key()`s, `rheo` can automatically discover two functions implementing the same operation (even one written as a `for` loop and one as `.iter().filter().count()`!) and fold them into one definition + call substitution (`reduce_forwarders`). Manual `overlay`/`proof` deduplication is low-leverage Rust housekeeping; merging CLI/reader registries is a **loser**. | Engine `Body::key()` quotient is **language-neutral** (and mirrors prose duplicate-claim quotienting). Manual `overlay`/`proof` is Rust-only internal cleanup. |
| **3** | **(d) Prose definitional + conditional/contract chain** | Bare `A is B, B is C => A is C` is already implemented and bounded by corpus structure (`0.71%`). The next real prose fold is composing **definitions with conditional/normative rules** (`X is Y` + `when/if Y, Z` or `Y must not Z` ⇒ `X must not Z`, i.e., the prose twin of the `<a>` demo in [`docs/demo.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/demo.md)), measured on a real normative/RFC/spec corpus (`10.115`). | Generalizes prose ↔ contract reasoning, but requires a real closed normative corpus first (`10.115`) to avoid synthetic tuning. |
| **4** | **(b) Doc/contract invariant → body guard** | `fracture.rs` is already landed (`5e1c763`), `rheo` has 0 checked function-level doc sections (`C7.117`), and `contract::return_guard` is currently **Rust-only** (`///` + `let`/tail). Wait until a real documented-invariant corpus exists or generalize guard reading to the shared `Block` IR first. | **Rust-only today** (`contract::return_guard` has no TS/Python adapter). |

---

## User Review Required

> [!IMPORTANT]
> Before any code edits begin, please confirm two architectural boundaries in this plan:
> 1. **Key/Operation Canonicalization vs. Emitted IR (Rule 16):** This plan keeps the emitted `Body::Sequence` / `Body::Fold` unchanged during `check` / `round_trip` (so spelling provenance stays byte-exact and `wrong = 0`), while adding a pure engine canonicalization `Body::canonical_operation_body()` used by **both** `Body::key()` and `Body::operation()`. Confirm you want lossless round-trip preserved rather than rewriting the emitted IR unconditionally.
> 2. **Scope of the First Slice of (a):** This first slice lifts **exact, associative single-accumulator integer/count loops** (`count += 1` with seed `0`/`0usize`/..., `sum += elem|expr` with seed `0`/`0i64`/..., `prod *= elem|expr` with seed `1`/`1i64`/..., optionally wrapped in a single `Stmt::When` guard with empty `otherwise` and no `break`/`continue`/side-effects). Floating-point accumulators (`0.0`, `0.0f32`), multi-accumulator loops (`mean_cohesion`, `summary`), and non-identity seeds are **explicitly refused by name** in this slice. Confirm this exact soundness boundary.

---

## Proposed Changes — First Law to Ship: Engine-Level `Sequence`/`Block` Accumulator-Loop Canonicalizer

### Architecture Overview

```mermaid
flowchart LR
    P["Declarative Prose:<br/>keeps each task in tasks when !task.done<br/>and returns the count of them"] --> S["Spec -> Body::Reduce<br/>{ Count, Filter(!_0.done) }"]
    R["Rust for-loop:<br/>pending_count (stats.rs)"] --> B["Shared Block / Body::Sequence<br/>Let(count=0usize), Loop(When(!task.done, count+=1)), Tail(count)"]
    T["TypeScript for..of:<br/>pendingCount"] --> B
    IP["Imperative Prose:<br/>binds count to 0; for each task in tasks,<br/>when !task.done, adds 1 to count; returns count"] --> B
    B -->|"canonical_accumulator_reduce()<br/>(engine law in rheo-reason)"| K["One Body::key()<br/>& Body::operation() == Ok('reduce')"]
    S --> K
```

All logic lives in `rheo-reason` (zero new mechanism branches in `rheo-rust`, `rheo-ts`, or `rheo-py` — adhering to [`0163`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0163-one-adaptation-fold.md)).

---

### Engine (`crates/rheo-reason`)

#### [MODIFY] [synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs)

1. **Unify typed integer identity parsing (`exact_int_identity`):**
   - Recognize exact integer zero/one identities with optional Rust integer type suffixes (`0`, `0usize`, `0i32`, `0i64`, `0u64`, `1`, `1usize`, `1i64`, etc.).
   - **Refuse floats** (`0.0`, `0.0f32`, `0.0f64`, `1.0`) — floating-point addition/multiplication is non-associative (soundness boundary for `mean_cohesion` / NaN / rounding).
   - **Refuse non-identities** (`sum = 1`, `prod = 0`, `count = 2`).
   - Reuse this helper in both `Body::Fold` (`clear_spelling` / `operation`) and the new `Body::Sequence` accumulator lifter so `0usize` works identically everywhere.

2. **Add `canonical_sequence_reduce(stmts: &[Stmt], tail: Option<&Tail>) -> Option<Body>` (pure engine law):**
   Matches a `Body::Sequence` whose shape is strictly:
   - **Statement 0:** `Stmt::Let { decl, value: Expr::Code(init) }` (binding name `acc` extracted by stripping leading `mut ` and optional `: Type` annotation — language-neutral identifier check). No other statements before the loop in this first slice (a prefixed loop stays distinct, matching `C7.118`'s prefix negative).
   - **Statement 1:** `Stmt::Loop { pattern, iter, body, completion: None, .. }` where:
     - `body` has length 1, either a direct update or a single `Stmt::When { cond, then, otherwise, .. }` with `otherwise.is_empty()` and `then.len() == 1`.
     - The single update statement matches one of:
       - **Count:** `acc += 1` (or `acc = acc + 1` / `Stmt::Store` / `Stmt::Mutate` encoding `adds 1 to acc`) with exact zero identity → `Reduction::Count`, `map = None`.
       - **Sum:** `acc += rhs` (or `acc = acc + rhs`) with exact zero identity → `Reduction::Sum`, with `map = None` if `rhs` (stripping leading `*`) equals `pattern`, else `map = Some((pattern, rhs))` provided `rhs` does not mention `acc` and contains no assignment/control/call-mutation syntax.
       - **Product:** `acc *= rhs` (or `acc = acc * rhs`) with exact one identity → `Reduction::Product`, same `map` rule.
     - **Guards / Refusals (soundness):**
       - `cond` (if present) must not mention `acc` (accumulator-dependent guard is a stateful fold, not a filter+reduce).
       - `iter` must not mention `acc`.
       - Loop body must not contain `break`, `continue`, `return`, or any second statement.
   - **Tail:** `Some(Tail::Value(Expr::Code(t)))` where `t.trim() == acc` (returns the accumulator itself; a post-transform tail like `acc + 1` or `(acc, other)` refuses).
   - **Output:** `Body::Reduce { collection: iter, reduction, transform: Transform { collection: iter, filter: cond.map(|c| Filter::Expr(c, Some(pattern))), map, .. }, identity: Some(canonical_id) }`.

3. **Wire into `Body::operation()` and `Body::clear_spelling()`:**
   - In `Body::operation()`: before returning `Err("loop")` for `Body::Sequence { stmts, tail }`, check `canonical_sequence_reduce(stmts, tail.as_ref())`; if `Some(reduce)`, return `Ok("reduce")`.
   - In `Body::clear_spelling()`: for `Body::Sequence { stmts, tail }`, if `canonical_sequence_reduce(stmts, tail.as_ref())` returns `Some(mut reduce)`, run `reduce.clear_spelling()` and assign `*self = reduce`.
   - **Invariant:** `Body::Sequence` itself is **never mutated** during parsing or emission (`round_trip` emits the exact original loop). Only `key()` and `operation()` see the canonical `Reduce`.

4. **Normalize `*binder` dereference inside `Filter::rename` / `Transform::clear_spelling`:**
   - Ensure `Filter::Expr("*x > 0", Some("x"))` and `Filter::Expr("x > 0", Some("x"))` canonicalize to the same key (`_0 > 0`) so Rust slice references (`for x in xs { if *x > 0 { ... } }`) and TypeScript values (`for (const x of xs) { if (x > 0) { ... } }`) produce the **exact same `Body::key()`**.

5. **Unit tests in `synth_body.rs`:**
   - Positive: guarded count (`0usize`, `if !task.done { count += 1; }`, `count`) == `Reduce { Count, Filter("!_0.done") }`.
   - Positive: guarded sum (`0`, `if *x > 0 { sum += *x; }`, `sum`) == `Reduce { Sum, Filter("_0 > 0") }`.
   - Positive: mapped sum (`0`, `sum += task.weight`, `sum`) == `Reduce { Sum, Map(_0 -> _0.weight) }`.
   - Negative (falsifiers):
     - Float seed (`0.0` / `0.0f32`) → stays `Err("loop")`, key != `Reduce`.
     - Non-identity seed (`count = 1`, `prod = 0`) → stays `Err("loop")`, key != `Reduce`.
     - Accumulator-dependent guard (`if sum < 10 { sum += x; }`) → stays `Err("loop")`, key != `Reduce`.
     - Multi-accumulator (`pending` + `highest`, as in `stats.rs::summary`) → stays `Err("loop")`.
     - Prefix statement before loop, or tail expression (`count + 1`) → stays `Err("loop")`, key != `Reduce`.

---

### Adapter Paired Fixtures (Rust + TypeScript — proving cross-language & prose-code unity)

#### [MODIFY] [paired_spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/tests/paired_spec.rs)

Add three new paired rows (bringing the table from **12 equal, 0 gaps** → **15 equal, 0 gaps**):
1. **`guarded_count_loop`** *(verbatim real body from [`tmpagent/app-dogfood/src/stats.rs:5-13`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tmpagent/app-dogfood/src/stats.rs#L5-L13))*:
   - Prose: ``keeps each `task` in `tasks` when `!task.done` and returns the count of them``
   - Rust code: `pub fn pending_count(tasks: &[Task]) -> usize { let mut count = 0usize; for task in tasks { if !task.done { count += 1; } } count }`
   - **Red before** (`code` is `Body::Sequence` → key differs from `Body::Reduce`), **green after** (identical `Body::key()`).
2. **`mapped_sum_loop`**:
   - Prose: ``maps each `item` in `items` to `item.cents` and returns the sum of them``
   - Rust code: `pub fn total_cents(items: &[Item]) -> i64 { let mut total = 0i64; for item in items { total += item.cents; } total }`
3. **`guarded_sum_loop`**:
   - Prose: ``keeps each `x` in `xs` when `x > 0` and returns the sum of them``
   - Rust code: `pub fn positive_sum(xs: &[i64]) -> i64 { let mut acc = 0; for x in xs { if *x > 0 { acc += *x; } } acc }`

#### [NEW] [paired_spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-ts/tests/paired_spec.rs)

Prove the law is **not Rust-only** (Rule 13): a TypeScript paired spec test proving that:
- `function pendingCount(tasks: Task[]): number { let count = 0; for (const task of tasks) { if (!task.done) { count += 1; } } return count; }`
- AND the exact same prose sentence ``keeps each `task` in `tasks` when `!task.done` and returns the count of them``
- project to the **exact same `Body::key()`** as the Rust `pending_count` body above!

---

### Census & Floor Update (`crates/rheo-rust`)

#### [MODIFY] [op_coverage.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/tests/op_coverage.rs)

- Re-measure `cargo run -p rheo-rust --bin op_coverage -- --detail` across `rheo`, `dzog3d`, `dzoglang2d`, and `tmpagent`, and record the exact before/after operation counts and loop counts in `tasks.md` and `tasks.md` (with tree hash, clean checkout).
- Verify `op_coverage` rises strictly from real lifted accumulator loops (zero field accessors moved out of `quote`).

---

## Falsifiers & Recorded Losers

### Falsifiers (any one fails the gate)
1. **Round-trip regression:** `RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip` shows `wrong > 0` or any loop body changes its emitted spelling.
2. **Unsound lift:** A floating-point accumulator (`0.0`/`0.0f32`), a non-identity seed (`1` for sum, `0` for product), an accumulator-dependent guard (`if sum < limit`), a multi-accumulator loop (`summary`), or a loop with a `break`/side-effect is lifted to `Reduce`.
3. **Rust-only leak:** The Rust `pending_count` and TypeScript `pendingCount` produce different `Body::key()`s, or any new mechanism branch is added to `rheo-rust` / `rheo-ts` (`adapter_ratchet` must stay green).
4. **Accessor inflation:** `op_coverage` increases by reclassifying `quote`/`restate` accessors instead of `loop` bodies.
5. **No real-body lift:** `pending_count` (`tmpagent/app-dogfood/src/stats.rs`) is not lifted from `Err("loop")` to `Ok("reduce")` by the census.

### Recorded Losers (do NOT build)
1. **Adding another string-matching accumulator parser inside `rheo-rust/src/code_prose.rs`** — violates Rule 13 / [`0163`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0163-one-adaptation-fold.md); duplicates logic across Rust/TS/Python.
2. **Mutating the emitted IR from `Sequence`/`Fold` to `Reduce` during `explain`/`check`** — violates Rule 16; breaks byte-exact round-trip provenance.
3. **Merging `CliRegistry` and `rheo_read::Registry`** — already analyzed and rejected in [`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L396-L406); distinct answer projections (`PluginAnswer` vs typed `Reply`) and distinct capability sets.
4. **Treating manual `OverlayProofs`/`ProofGraph` cleanup as an intelligence law** — ~120 lines of Rust refactoring with zero generalization; wait for engine-driven `Body::key()` quotienting in Step 2.
5. **Calling lossy prose condensation (61.7%) or synthetic wrapper fixtures (68.6%) a proof of >60% core reduction on real projects** — conflates lossy dropping with lossless derivation and hides the real denominator.

---

## Verification Plan

### Automated Tests (Red Before → Green After)

1. **Red before:** Run `cargo test -p rheo-rust --test paired_spec` and `cargo test -p rheo-ts --test paired_spec` with the new `guarded_count_loop` (`pending_count`) row before implementing `canonical_sequence_reduce` — confirm **red** (code yields `Body::Sequence`, prose yields `Body::Reduce`).
2. **Unit & paired gates (green after):**
   ```bash
   cargo test -p rheo-reason synth_body
   cargo test -p rheo-rust --test paired_spec -- --nocapture
   cargo test -p rheo-ts --test paired_spec -- --nocapture
   cargo test -p rheo-rust --test op_coverage -- --nocapture
   ```
3. **Zero-regression round-trip & adapter thinness gates:**
   ```bash
   RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip -- --nocapture
   cargo test -p rheo-reason --test form_ratchet --test adapter_ratchet
   ```
4. **Operation census measurement (before vs after):**
   ```bash
   cargo run -p rheo-rust --bin op_coverage -- --detail
   ```
5. **Clean-checkout workspace gate (Rule 14):**
   ```bash
   RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh
   cargo clippy --workspace --all-targets
   ```

### Manual Verification
- Inspect the `op_coverage --detail` diff to verify every newly classified `reduce` body in `rheo`, `dzoglang2d`, `dzog3d`, and `tmpagent` is a genuine exact single-accumulator loop (spot-check 5 lifted bodies by file and line) and confirm `dzoglang2d/body.rs::mean_cohesion` (float + 2 accumulators) and `stats.rs::summary` (2 accumulators) stay refused.
