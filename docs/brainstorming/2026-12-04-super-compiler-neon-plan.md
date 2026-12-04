# Neon Second Opinion & Implementation Plan — The Super-Compiler After the 60% Falsifier (2026-12-04)

## Goal Description

Answer the two post-falsifier architectural questions for `rheo-llm` grounded in `HEAD` (`80812d16`), [`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md), [`docs/philosophy.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md), [`docs/testing.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/testing.md), [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md), and direct read-only inspection of [`../dzog3d`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d):

1. **What is the right measurable target, denominator, and oracle for the super-compiler** now that the 60% lossless compaction prevalence is falsified (`dzog3d` 0.00%, `rheo-reason` 0.00%, canonical crates 0%, `dzoglang2d` ~6%, *The Undivided Universe* 0.71%) — and can a real `dzog3d` rewrite be accepted with its basic tests?
2. **Which single next law** among **(a)** real `Spec`-to-code rewrite, **(b)** loop/accumulator reader for `dzog3d`'s 544 loops, **(c)** doc/contract invariant → body guard, and **(d)** prose definitional/conditional chain gives the highest fold toward a domain-general super-compiler — with its first fixture, gate, falsifier, and losers?

---

## Decision 1 — The Honest Super-Compiler Target, Denominator, and Oracle

### 1.1 Critical Verdict on `dzog3d` and Its Basic Tests

> [!CAUTION]
> **A real `dzog3d` behavioral rewrite CANNOT be accepted using `dzog3d`'s existing unit tests as the oracle.** Direct inspection of `../dzog3d` reveals two hard blockers:
> 1. **Vacuous / missing test oracles (violates AGENTS Rule 22):**
>    - [`rheo-metrics/src/lib.rs:158-178`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L158-L178) (`mean_iou`) performs $2C$ passes over `(a, b)` ($O(C \cdot N)$), making it a genuine algorithmic rewrite target ($O(C \cdot N) \to O(N + C)$ single-pass histogram). Yet its **only** unit test at [`rheo-metrics/src/lib.rs:1629-1635`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L1629-L1635) is `mean_iou(&[0, 0, 1], &[0, 0, 1], 2) == (2, 1.0)`. A broken constant stub `fn mean_iou(_: &[u32], _: &[u32], c: u32) -> (usize, f64) { (c as usize, 1.0) }` **passes `cargo test` green**.
>    - `mask_iou` is tested on only two length-2 non-empty slices (`lib.rs:1630-1631`), never testing empty slices — hiding a real contract divergence inside `dzog3d` itself ([`holon_tree.rs:984`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/dzog-play/src/holon_tree.rs#L973-L985) returns `0.0` on empty union, while [`rheo-metrics/src/lib.rs:151`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L143-L155) and [`unfold.rs:2187`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/dzog-play/src/unfold.rs#L2175-L2191) return `1.0`).
>    - Pure candidate functions [`dzog-play/src/nav.rs:417`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/dzog-play/src/nav.rs#L417-L441) (`clear_at`), [`rheo-dzog-render/src/level.rs:1650`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog-render/src/level.rs#L1650-L1663) (`observed_geometry_active`), and [`rheo-dzog-render/src/room.rs:1402`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-dzog-render/src/room.rs#L1402-L1417) (`field_chart_order`) have **0 direct unit tests**.
> 2. **Workspace boundary (`AGENTS.md`):** `../dzog3d` is strictly read-only from `rheo-llm` unless explicitly authorized. Any `dzog3d` rewrite gate must run on a **read-only shadow copy** (or an explicit separate worktree) and never mutate `../dzog3d`.

### 1.2 The Hidden Architectural Gap: `rheo` Currently Splices Text, Not `Spec -> Code`

Inspection of [`crates/rheo-host/src/update.rs:1958-1976`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-host/src/update.rs#L1958-L1976) and [`crates/rheo-reason/src/optimize.rs:2219-2550`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2219-L2550) exposes the exact reason `rheo` does not yet prove **super-compiler rewriting**:

- Today, every algorithmic rewrite (`sort_then_first`, `argmin_loop`, `fold_loops`, `find_loops`) is a **Rust text-line string splicer** inside `optimize.rs`. It never reads the body into the shared `Body`/`Spec` IR, never transforms the IR, and never emits through the language adapters (`rheo-rust`, `rheo-ts`, `rheo-py`).
- Meanwhile, [`crates/rheo-reason/src/refine.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs) already has the right mathematical objects (`Refinement`, `RealizationForm`, `ResourceProfile::dominates`, `Obligation`, `Body::key()`), and [`crates/rheo-rust/tests/paired_spec.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/tests/paired_spec.rs) is **16 equal, 0 gaps** — yet the two halves are disconnected during `optimize`.

**What proves the engine *rewrites* (super-compiler), not *compacts* (peephole/deduper):**
A body $B_{\text{old}}$ is lifted into the shared IR, refined into a strictly better realization $B_{\text{new}}$ of the **same canonical operation**, and deterministically emitted by the target adapter:

$$\text{Source}_{\text{old}} \xrightarrow{\text{adapter read}} \text{Body}_{\text{old}} \xrightarrow{\text{refine\_body (Pareto proof)}} (\text{Body}_{\text{new}}, \text{Refinement}) \xrightarrow{\text{adapter emit}} \text{Source}_{\text{new}}$$

such that **all four** acceptance conditions hold simultaneously.

### 1.3 The Honest 4-Tuple Measure & Denominator

Replace the falsified "60% of lines deleted losslessly" target with a **4-tuple super-compiler contract** (never a line count, never a single collapsed scalar — Rule 9, Rule 21, Rule 22):

| Axis | Exact Definition | Honest Target | Falsifier |
|---|---|---|---|
| **1. Algorithmic Resource Reduction** | `Refinement::accepted()` (strict Pareto dominance on `ResourceProfile`: `passes`, `comparisons`, `allocs`, `extra_space` in [`refine.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L63-L93)) **plus** measured wall-time / allocation ratio on a fixed deterministic workload ($N = 10{,}000$, p50/p95/p99, machine + commit recorded). | Strict asymptotic or pass/alloc win (e.g. $O(n \log n) \to O(n)$, $O(C \cdot n) \to O(n+C)$, $2 \to 1$ passes), with **$>60\%$ measured work/wall-time reduction at $N = 10{,}000$** on the rewritten operation. | Rewrite only shortens syntax/lines with equal or worse `ResourceProfile` or fails to improve measured work at $N = 10{,}000$. |
| **2. One-Order IR Identity** | `Body::key(read(Source_old)) == Body::key(read(Source_new))` (the old and new code are two explicate realizations of **one** implicate `Spec`/`Body`, proven on a paired prose + Rust + TypeScript fixture). | **100% key preservation** across old code, new code, and prose sentence. | Rewrite bypasses `Body`/`Spec` via text splicing, changes `Body::key()`, or works only in Rust. |
| **3. Live Behavioral Oracle (Mutant-Kill Gate)** | Three layers: (i) `cargo test` green; (ii) **Differential Equivalence Oracle** checking `f_old(x) == f_new(x)` across a deterministic adversarial grid (empty, singleton, duplicates, ties, boundary values, NaN/Inf where applicable); (iii) **Mutant-Kill Check** (Rule 22): $M$ seeded behavioral mutants of the rewritten operation (e.g., flip `<` to `>`, drop filter, return constant) must be **100% killed** ($K/M = 1.0$). | **$100\%$ mutant kill rate** (`Live`), or else **refuse as `Unknown(weak_oracle)`**. | A rewrite is accepted when a seeded behavioral mutant survives the oracle (e.g. `dzog3d`'s basic `mean_iou` test). |
| **4. Honest Corpus Denominator** | Scan real, non-authored repos (`rheo-llm`, `dzog3d` excluding `archive/`, `dzoglang2d`) by algorithmic shape (`sort_then_first`, `two_pass_same_collection`, `nested_contains`, `order_stat_sort`, `identical_arms`) and report **`rewritten / verified_eligible / scanned_upper_bound`** separately per shape. | Honest non-zero real hits per shape with 0 false rewrites; never claim 60% of all functions in a canonical engine are rewritable. | Inflating coverage by counting accessors/archive files or extrapolating a single hot-loop speedup to whole-repo line count. |

### 1.4 Smallest Real, Non-Authored Fixtures That Prove Rewriting Today

Because `dzog3d`'s basic tests cannot kill trivial mutants (and `../dzog3d` is read-only), use **two complementary real fixtures**:

1. **Smallest Real Live-Suite Production Fixture (Strong Oracle Today, Inside `rheo-llm` — Dogfood):**
   - **[`crates/rheo-cli/src/repair.rs:189-226`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-cli/src/repair.rs#L189-L226) (`choose_action`):**
     `candidates.sort_by_key(|(_, length)| *length); if let Some((action, _)) = candidates.first() { return Some(*action); }` — `candidates` has **0 later uses**, strict Pareto win ($O(n \log n) \to O(n)$ comparisons, $O(n) \to O(1)$ extra space), covered by live unit tests (`repair.rs:486`) that **kill** a `max_by_key` or `None` mutant!
   - **[`crates/rheo-read/src/query/mod.rs:1233-1265`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/query/mod.rs#L1233-L1265) (`first`):**
     `events.sort_by_key(|event| event.page); let Some(min) = events.first().map(|event| event.page) else ...; events.into_iter().filter(|event| event.page == min)` — real production query engine code, strict Pareto win, covered by the entire `rheo-read` / Dune / Bohm live test suite!
2. **Smallest Real `dzog3d` Shadow Fixture (Proving the Differential Oracle Escalation):**
   - **[`../dzog3d/crates/rheo-metrics/src/lib.rs:158-178`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L158-L178) (`mean_iou`):** copied verbatim (read-only) into a `rheo-llm` integration test fixture.
   - **Proves two things at once:** (i) running `dzog3d`'s basic test (`mean_iou(&[0,0,1], &[0,0,1], 2)`) fails the mutant-kill check (`constant_stub` survives → **`Unknown(weak_oracle)`**, proving `rheo` refuses unsafe acceptance!); (ii) running the differential equivalence oracle (`old == new` over empty, disjoint, partial-overlap, unused-class, multi-class grids) kills **100% of mutants** and certifies the $2C \to 1$ pass / $>60\%$ runtime reduction at $N = 10{,}000, C = 16$.

---

## Decision 2 — Ranking the Four Next-Law Candidates

### 2.1 Ground-Truth Audit of `dzog3d`'s 544 Loops (Why Candidate (b) Is a Trap)

Running [`op_coverage --nonops`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/bin/op_coverage.rs) on `../dzog3d` and classifying all **544** reported `loop` functions on disk yields:

| Loop Shape in `../dzog3d` | Count | Share of 544 | Sound `Reduce`/`Fold`/`State` Target? |
|---|---:|---:|---|
| Multi / nested 2D–3D physics, voxel, raymarch, PDE loops | **329** | 60.5% | **No** — spatial/numerical kernels (`fit_to_silhouette`, `humanoid_plan`, `present_bilinear`, `box_mean`). |
| General single-loop state mutators / solvers | **111** | 20.4% | **No** — imperative physics/algebra transitions (`step`, `add`, `scale`, `compose_path`, `noise`). |
| `run_*` / CLI binary benchmark harnesses | **60** | 11.0% | **No** — test/benchmark drivers (`breakout.rs`, `demo3d/mod.rs`). |
| `docs/archive/` old snapshots *(census bug!)* | **40** | 7.4% | **No** — [`census.rs:261-265`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L261-L265) forgets to exclude `"archive"`. |
| Single `Vec::new() + push` filter/map builders | **21** | 3.9% | **Maybe** (narrow `Transform` lift; 98 more in `rheo-llm`). |
| Single floating-point accumulators (`total_energy`, `centroid`, `mean_iou`) | **16** | 2.9% | **Refused for exact associative rewrite** (IEEE-754 non-associativity / NaN). |
| Argmin / extrema loops (`filter_components`, `panel_ids`) | **3** | 0.6% | **Narrow** (already has `Body::ArgMin`). |
| Boolean early-return `any`/`all` loops (`clear_at`, `fire`) | **2** | 0.4% | **Yes** (`Body::Quantify`; 34 more in `rheo-llm`). |
| Single exact integer accumulators (`optical_difference`, `pga.rs:add`) | **2** | 0.4% | **Yes** (already covered by `C7.119`–`C7.122`). |

**The verdict from the data:** Chasing `dzog3d`'s 0.30% coverage with a game-loop reader lifts `dzog3d` coverage at most **0.30% → ~1.5%** (roughly +24 bodies out of 1,982) and still delivers **zero rewrites**. Meanwhile, a parallel scan of `rheo-llm` + `dzog3d` finds **7 `sort_first`**, **34 `two_pass_iter`**, **36 `bool_any_all`**, and **107 `vec_push_filter_map`** real functions — and `dzog3d` has **18+ order-statistic `sort_by` median/quantile sites** (`scale.rs`, `silhouette_rgba`, `fit_body_colors`, `observed_cover`).

### 2.2 Final Ranking (1 = Ship First, 4 = Ship Last)

| Rank | Candidate | Verdict & Measured Justification | Domain Generalization vs. Rust-Only Risk |
|---:|---|---|---|
| **1 (SHIP FIRST)** | **(a) — *Repaired*: Engine-level IR `Spec/Body -> Refinement -> Synthesize` algorithmic rewrite (`refine_body`) + Live Mutant-Kill & Differential Oracle** | **Largest architectural fold for smallest proof.** Bridges the exact missing link between `paired_spec` (16/0), `refine.rs` (`Refinement` Pareto proofs), and `synth_body` / adapter emitters. Proves the engine **rewrites** algorithms from the shared IR instead of splicing Rust text strings, AND establishes the **Mutant-Kill + Differential Oracle** so weak suites (like `dzog3d`'s `mean_iou` test) refuse honestly instead of accepting unsound rewrites. First law: **`SortThenFirst -> SingleScanMin` (`Body::ArgMin`)** on `choose_action` + `first` (live suite) + TypeScript parity, followed immediately in Slice 2 by **`TwoPass -> FusedOnePass`** on `dzog3d::mean_iou` (shadow fixture + differential oracle). | **100% language- and domain-neutral** because `refine_body` operates on `Body` in `rheo-reason`, and both `rheo-rust` and `rheo-ts` emit from the refined `Body::ArgMin`. *(Retires the Rust-only text splicer in `optimize.rs` for this shape.)* |
| **2 (AFTER a)** | **(b) — *Narrowed*: Engine-level `Sequence -> Quantify` (`any`/`all`) and `Sequence -> Transform` (`Vec::push`) canonicalizers** *(NOT a broad `dzog3d` game-loop reader)* | High leverage **only once (a)'s IR refinement pipeline exists** so newly lifted loops feed real rewrites. Across `rheo-llm` + `dzog3d`, early-return `bool` loops (`36` hits) and `Vec::push` builders (`107` hits) are genuine domain-neutral operations (`Body::Quantify` / `Body::Transform`). Trying to force 329 nested 3D PDE/voxel loops into `Reduce`/`State` is a **loser**. | **Language-neutral** when implemented over `Block`/`Stmt::Loop` in `rheo-reason` (like `C7.119`). |
| **3** | **(d) Prose definitional + conditional/normative chain on a real normative corpus** | Bare definitional chains are already shipped (`C7.59`–`C7.104`: 45.2% class, 66.7% dense, 0.71% Undivided). The real next prose fold is **definition + modal/conditional rule chaining** (`X is Y` + `when/if Y, must not Z` ⇒ `X must not Z`, the prose twin of [`docs/demo.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/demo.md)) on a pinned real normative spec/RFC (`10.115`). Ranked #3 because the corpus is not yet locally pinned and it does not unlock code re-synthesis. | **Domain-general** (unifies normative specs, policies, and code contracts), once a real normative corpus is pinned. |
| **4 (LAST)** | **(c) Doc/contract invariant → body guard** | `fracture.rs` is already fixed at `1.8` (PR #2 `5e1c763`), `rheo-llm` has **0** checked function-level `# Safety`/`# Panics`/`# Errors` sections (`C7.117`), and `contract::return_guard` is currently **Rust-only** (`///` + Rust `let`/tail). | **Rust-only spelling today**; wait until guard extraction reads the shared `Block` IR and a real documented-invariant corpus exists. |

---

## User Review Required

> [!IMPORTANT]
> Before any code edits begin, please confirm three architectural boundaries in this plan:
> 1. **Honest `dzog3d` Oracle Boundary:** Confirm that `rheo` must **refuse** (`Unknown(weak_oracle)`) any behavioral/algorithmic rewrite whose existing test suite fails to kill seeded behavioral mutants (as proven on `dzog3d::mean_iou`'s trivial test), requiring either a stronger live test suite (like `rheo-cli::choose_action` / `rheo-read::first`) or an explicit **Differential Equivalence Oracle + Mutant-Kill Gate** over a read-only shadow fixture (never modifying `../dzog3d`).
> 2. **First IR Refinement Law (`SortThenFirst -> Body::ArgMin`):** Confirm shipping **IR-level `refine_body(&Body) -> Option<(Body, Refinement)>`** in `rheo-reason` for `SortThenFirst -> SingleScanMin` first (with paired Rust + TypeScript + Prose fixtures, real dogfood on `choose_action`/`first`, and a `dzog3d::mean_iou` shadow oracle gate proving `WeakOracle` rejection + differential acceptance), before moving to Slice 2 (`TwoPass -> FusedOnePass`) and narrow `Quantify`/`Transform` loop lifting.
> 3. **Census Denominator Fix:** Confirm excluding `"archive"` in [`crates/rheo-rust/src/census.rs:261-265`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L261-L265) so `dzog3d`'s reported loop denominator reflects live crate source rather than 40 archived snapshot functions.

---

## Proposed Changes — First Law to Ship: IR-Driven `Spec/Body -> Refinement -> Synthesize` (`SortThenFirst -> ArgMin`) + Mutant-Kill Oracle

### Architecture Overview

```mermaid
flowchart LR
    P["Prose Spec:<br/>returns the x in xs with<br/>the smallest key(x) or None"] --> B_op["Canonical Body::ArgMin<br/>(Element, First, Total, Partial)"]
    R["Rust Code (real):<br/>xs.sort_by_key(|x| k(x));<br/>xs.first().copied()"] --> Seq["Shared Body::Sequence<br/>(Stmt::Restate sort + Tail first)"]
    T["TypeScript Code:<br/>xs.sort((a,b) => k(a)-k(b))[0]"] --> Seq
    Seq -->|"1. Body::key() canonicalizer"| B_op
    Seq -->|"2. refine_body() in rheo-reason<br/>(Refinement::accepted() Pareto proof:<br/>NLogN->Linear, Linear->Const)"| Ref["Refined Body::ArgMin<br/>+ Refinement Certificate"]
    Ref -->|"3. Adapter Emit<br/>(rheo-rust / rheo-ts)"| New["Synthesized Single-Scan Code:<br/>xs.iter().min_by_key(|x| k(x)).copied()<br/>/ xs.reduce(...)"]
    New -->|"4. Live Oracle Gate"| Gate["cargo test / node --test<br/>+ Differential Grid<br/>+ 100% Mutant-Kill Check<br/>(else Unknown(weak_oracle))"]
```

All semantic laws (`refine_body`, `Body::key()` equivalence, `Refinement` obligations, and `OracleVerdict`) live in **`rheo-reason`**; adapters (`rheo-rust`, `rheo-ts`) own only syntax reading and emission (`0163`).

---

### 1. Engine (`crates/rheo-reason`)

#### [MODIFY] [refine.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs)

1. **Add engine-level IR refinement entry point `refine_body(body: &Body) -> Option<(Body, Refinement)>`:**
   - Recognizes a `Body::Sequence { stmts, tail }` realizing `RealizationForm::SortThenFirst`:
     - A pure sort step over a local collection `coll` with a pure key closure `(param, key_expr)` (stable sort: `coll.sort_by_key(|param| key_expr)` or adapter-normalized sort step).
     - Immediately followed by a first-element read (`coll.first()` / `coll.first().copied()` / `if let Some(...) = coll.first()` / `coll[0]`) with **zero order-observing later uses** of `coll`.
     - Verifies every obligation in `sort_first_certificate(coll, key)` (`stable_sort`, `pure_key`, `one_later_use`, `order_unobserved`) dynamically — **never hardcoded** — refusing float/partial keys or order-sensitive later uses (such as `dedup`, `windows`, indexing, returning `coll`).
   - Returns `(Body::ArgMin { transform, key, target: ArgTarget::Element, tie: Tie::First, order: KeyOrder::Total, no_winner: NoWinner::Partial }, certificate)` **iff** `certificate.accepted()` is `true` (strict Pareto dominance: `comparisons: NLogN -> Linear`, `extra_space: Linear -> Const`, `allocs: Const -> Zero`).
2. **Add `OracleVerdict` and `MutantKillReport` (Rule 22 live-oracle gate):**
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq)]
   pub enum OracleVerdict {
       /// Existing suite passed, differential equivalence held, and all seeded mutants died.
       Live {
           differential_cases: usize,
           mutants_killed: usize,
           mutants_total: usize,
       },
       /// Suite passed, but at least one behavioral mutant survived — unsafe to accept.
       UnknownWeakOracle {
           survived: Vec<&'static str>,
       },
       /// Rewrite failed compilation, existing suite, or differential equivalence.
       Rejected { reason: String },
   }
   ```
   - `OracleVerdict::is_accepted()` returns `true` **only** for `OracleVerdict::Live { mutants_killed, mutants_total, .. }` with `mutants_total > 0 && mutants_killed == mutants_total`.
   - Unit tests verifying:
     - `refine_body` accepts a clean `SortThenFirst` sequence and returns `Body::ArgMin` with `Body::key(before) == Body::key(after)`.
     - `refine_body` refuses when `coll` is read again in an order-sensitive way, when `sort_unstable_by_key` is used (ties can flip), or when the key expression has a side effect / float partial order.
     - `OracleVerdict::UnknownWeakOracle` refuses acceptance when any seeded mutant survives.

#### [MODIFY] [synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs)

1. **Canonicalize pure `SortThenFirst` `Body::Sequence` in `Body::clear_spelling()` and `Body::operation()`:**
   - Call `crate::refine::canonical_sort_first_argmin(stmts, tail.as_deref())` (read-only helper shared with `refine_body`):
     - In `Body::operation()`: returns `Ok("argmin")` instead of `Err("sequence")` when all obligations hold.
     - In `Body::clear_spelling()`: lowers to `Body::ArgMin` in the **key only** (emitted `Body::Sequence` stays byte-exact on `check` / `round_trip` — Rule 16!).
   - Result: the prose sentence, the `sort_by_key + first` body, and the `min_by_key` body all share **one `Body::key()`**!

---

### 2. Adapters (`crates/rheo-rust`, `crates/rheo-ts`)

#### [MODIFY] [census.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs)

- Exclude `"archive"` alongside `"target" | ".git" | "tests" | "templates" | "examples" | "benches"` in [`collect`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L261-L265) so `dzog3d`'s denominator measures live crate code (removing the 40 archived snapshot loops).

#### [MODIFY] [code_ts.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-ts/src/code_ts.rs)

- Extend [`ts_expression`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-ts/src/code_ts.rs#L5487-L5503) for `Body::ArgMin` to emit `(ArgTarget::Element, Tie::First, KeyOrder::Total, NoWinner::Partial)` as a single-scan `reduce`:
  ```ts
  xs.reduce((best, x) => (best === null || key(x) < key(best) ? x : best), null)
  ```
- Add the corresponding reader recognition for `[...xs].sort((a, b) => k(a) - k(b))[0]` so the TypeScript adapter projects into the exact same `Body::ArgMin` key.

#### [MODIFY] [paired_spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/tests/paired_spec.rs)

- Add a new paired row **`sort_then_first_argmin`** (bringing the table from **16 equal, 0 gaps** → **17 equal, 0 gaps**):
  - Prose: ``returns the `event` in `events` with the smallest `event.page` or `None` ``
  - Rust code (imperative sort-then-first):
    ```rust
    pub fn earliest(mut events: Vec<Event>) -> Option<Event> {
        events.sort_by_key(|event| event.page);
        events.first().copied()
    }
    ```
  - **Red before** (`Sequence` ≠ `ArgMin`), **green after** (identical `Body::key()` to both the prose sentence and `events.iter().min_by_key(|event| event.page).copied()`!).

#### [NEW] [paired_spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-ts/tests/paired_spec.rs)

- Prove language neutrality (Rule 13): assert that the same prose sentence, the Rust `sort_by_key` + `first` body, the Rust `min_by_key` body, and the TypeScript `reduce` single-scan body produce **the exact same `Body::key()`**.

---

### 3. Host Pipeline & End-to-End Super-Compiler Gate (`crates/rheo-host`, `crates/rheo-rust`)

#### [MODIFY] [update.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-host/src/update.rs)

- Wire an IR-driven refinement path (`refine_ir_rust`) before the line-law fallbacks in `rust_source_laws`:
  - Explain body → `Spec` → `Body` → `refine_body(&body)` → emit through `rheo_rust::synth_with` → verify `Body::key(read(before)) == Body::key(read(after))` → emit `Refinement` certificate in the report.
  - Keep existing `sort_then_first` text law only for compound bodies (like `first` with a trailing `filter(page == min)` in `query/mod.rs:1233`) until multi-statement `SequenceBody` refinement covers trailing filters in Slice 2; record the exact boundary cleanly.

#### [NEW] [super_compiler_rewrite.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/tests/super_compiler_rewrite.rs)

End-to-end integration gate proving all four axes of the super-compiler measure:

1. **Real IR Rewrite + Live Mutant-Kill Test (`choose_action` / `earliest` shape):**
   - Runs `Source_old` (`sort_by_key` + `first`) through `explain -> Spec -> Body -> refine_body -> rheo_rust::synth_with -> Source_new` (`min_by_key`).
   - Asserts:
     - `Refinement::accepted() == true` (`NLogN -> Linear`, `Linear -> Const`).
     - `Body::key(before) == Body::key(after) == Body::key(prose)`.
     - Compiled `Source_new` passes `rustc --test` + differential grid (empty, singleton, ties preserving first minimum, reverse-sorted, random) AND kills 100% of seeded mutants (`max_by_key`, `last`, constant `None`).
     - Deterministic timing harness at $N = 10{,}000$ prints p50/p95 comparison and confirms **strict speedup** (target $>60\%$ wall-time reduction over `sort_by_key`).
2. **Real `dzog3d::mean_iou` Shadow Oracle Gate (read-only copy — zero `../dzog3d` edits):**
   - Embeds verbatim `mean_iou` from [`../dzog3d/crates/rheo-metrics/src/lib.rs:158-178`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L158-L178) and its basic test from `:1632-1634`.
   - **Proves the Oracle Falsifier:** runs the basic test against the constant mutant `(classes as usize, 1.0)` → mutant survives → `OracleVerdict::UnknownWeakOracle { survived: ["constant_one"] }` → **refused**.
   - **Proves the Differential Oracle:** runs the differential grid (empty, disjoint, partial overlap, unused classes, out-of-range class labels, 16 classes) against the single-pass histogram realization → `0` mismatches, **100% mutants killed (`Live`)**, and logs the measured $2C \to 1$ pass speedup at $N = 10{,}000, C = 16$.

---

## Falsifiers & Recorded Losers

### Falsifiers (Any One Fails the Gate)
1. **Vacuous oracle acceptance:** A rewrite is accepted when any seeded behavioral mutant survives the oracle (specifically, `dzog3d::mean_iou`'s basic test MUST yield `UnknownWeakOracle`, never `Live`).
2. **Text-splice bypass:** The `earliest` / `SortThenFirst` rewrite succeeds without passing through `Body -> refine_body -> synth_rust_body`, or `Body::key(before) != Body::key(after)`.
3. **Unsound algorithmic rewrite:** `sort_unstable_by_key` (breaks first-tie stability), a float key (`f32`/`f64` NaN), or a collection whose sorted order is observed after `.first()` is rewritten instead of refused.
4. **Rust-only leak:** `rheo-rust` and `rheo-ts` disagree on `Body::key()` for `ArgMin`, or any new mechanism branch is added to an adapter (`adapter_ratchet` must remain green).
5. **Round-trip regression:** `RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip` shows `wrong > 0` or mutates emitted source during `check`.
6. **Workspace boundary violation:** `git -C ../dzog3d status --porcelain` shows any modification.

### Recorded Losers (Do NOT Build)
1. **Accepting a `dzog3d` behavioral rewrite on `dzog3d`'s basic unit tests alone** — proven unsound on `mean_iou:1632` (passes a constant stub) and `clear_at`/`field_chart_order` (0 direct tests).
2. **Building a broad loop reader to chase `dzog3d`'s 0.30% coverage across 544 loops** — 329 are nested 3D physics/voxel/PDE loops, 111 are stateful mutators, 60 are `run_*` drivers, 40 are archived files; max sound lift is ~1.5% with **0 rewrites**.
3. **Adding another Rust-only text-line splicer in `optimize.rs`** — bypasses the shared `Spec`/`Body` IR and violates Rule 13 (`0163`).
4. **Counting floating-point accumulator reordering (`total_energy`, `centroid`) as an exact algebraic fold** — IEEE-754 addition is non-associative; requires explicit tolerance contract, not exact equivalence.
5. **Pursuing doc/contract guard checks (`(c)`) before a real documented-invariant corpus exists** — `fracture.rs` is already fixed (`5e1c763`), `rheo-llm` has 0 checked sections (`C7.117`), and the path is Rust-only.

---

## Verification Plan

### Automated Tests (Red Before → Green After)

1. **Red before:** Add `sort_then_first_argmin` to `crates/rheo-rust/tests/paired_spec.rs` and run `cargo test -p rheo-rust --test paired_spec` — confirm **red** (`Sequence` key ≠ `ArgMin` key).
2. **Engine & paired gates (green after):**
   ```bash
   cargo test -p rheo-reason refine
   cargo test -p rheo-reason synth_body
   cargo test -p rheo-rust --test paired_spec -- --nocapture
   cargo test -p rheo-ts --test paired_spec -- --nocapture
   cargo test -p rheo-rust --test super_compiler_rewrite -- --nocapture
   ```
3. **Zero-regression round-trip, census, & adapter-thinness gates:**
   ```bash
   RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip -- --nocapture
   cargo test -p rheo-reason --test form_ratchet --test adapter_ratchet
   cargo run -q -p rheo-rust --bin op_coverage -- --root=dzog3d=../dzog3d --detail
   ```
4. **Read-only `../dzog3d` guard & clean-checkout workspace gate (Rule 14):**
   ```bash
   git -C ../dzog3d status --porcelain   # must be empty
   RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh
   cargo clippy --workspace --all-targets
   ```

### Manual Verification
- Inspect the printed `super_compiler_rewrite` output: confirm `dzog3d::mean_iou` basic test reports `UnknownWeakOracle` (constant mutant survived), differential oracle reports `Live` (100% mutants killed), and both `earliest` ($N=10{,}000$) and `mean_iou` ($N=10{,}000, C=16$) print machine, commit, and p50/p95 speedup ratios.
- Confirm the real dogfood cut on [`crates/rheo-cli/src/repair.rs:189`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-cli/src/repair.rs#L189-L226) (`choose_action`) compiles cleanly, keeps `cargo test -p rheo-cli` green, and kills a `max_by_key` mutant.
