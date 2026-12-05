### Short Verdict

1. **Q1:** **Yes — restate the milestone and drop the universal "≥25–50% lossless reduction" number** (record a Decision `0185` parallel to [0183-coverage-gate.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0183-coverage-gate.md)). The only honest self-contained ≥25% structural denominator inside this repo is **self-hosting splicer retirement** in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs) (S1.2/S5.1), which must be labelled as engine-architecture consolidation, not arbitrary user-code compression.
2. **Q2:** **Pick (c) — S1.2: structural `Fold`/`Seq`/`Let` in [egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs) + the Banana-Split multi-pass fusion axiom replacing the text splicers.** It is the single bottleneck currently blinding (b), has real tested sites and frozen oracles today, and replaces three separate Rust splicers with one language-neutral `CoreIR` law.

---

### 1. Is "no product-scale reduction without external repos" right?

**Yes — and deeper than missing repos: the bare 25–50% lossless percentage is falsified as a property of canonical artifacts.**

- **Why the three self-contained candidates fail as general 25–50% proof:**
  - *Existing canonical crates & books:* `semver`, `zoxide`, `sd`, `heck`, `human-panic`, `crates/` (0.79% `op_coverage`, 5 small duplicate groups left), and *The Undivided Universe* (0.71% deductive core, 0 modus ponens) already sit near their irreducible basis ([docs/philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L175)). Rule 137 already tripped the D7 falsifier across 5+ real corpora.
  - *Authored "realistic" app:* Refuse. We already know authored controls hit 43–68.6% (`dense-code`, `order-corpus`, `claim-dense`, `width-corpus`); they prove a law works, never prevalence (Rules 214, 219).
  - *[docs/whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md) / [AGENTS.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/AGENTS.md) decomposition:* Already measured at **0 clean repeated-definition groups** on `whitepaper.md` (Rule 235) and **0 groups** on Rust Reference sections (Rule 246). Natural specs state each definition once; the 60%+ condensation is explicitly lossy (Rule 62).
- **The one honest self-contained ≥25% denominator in this repo:**
  - **Subsystem denominator:** [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs) has **3,847 production lines** (6,011 total), including **~1,200+ lines** of ad-hoc algorithmic Rust text splicers ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2273-L3500): `fold_loops`, `sort_then_first`, `argmin_loop`, `rescan_to_histogram`, `fused_sums`, `two_pass_counts`). Replacing those splicers with `CoreIR` axioms in [egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs) (currently 663 production lines) gives a real, frozen-test-gated **≥25–40% lossless reduction of the optimizer subsystem**. Call it honestly what it is: **S1.2/S5.1 self-hosting engine reduction**, not an automated compression rate on arbitrary user repos.
- **Restate the dream acceptance (drop the universal LOC %):**
  1. **Algorithmic work reduction (super-compiler):** ≥50% measured runtime/pass reduction at $N=10{,}000$ (`6→1` passes, `6.6×` `mean_iou`, $O(n\log n)\to O(n)$) driven strictly by `egraph.rs` + `Complex` obligations + `OracleVerdict::Live` — valid on canonical code even at 0 LOC delta.
  2. **Structural basis folding:** 0 false cuts on Denominator A (`crates/`, `dzog3d`, canonical public crates, *Undivided Universe*, Rust Reference) + autonomous $k\ge 2$ discovery where $\Delta R_{\text{dist}} \ge 0$, net LOC $< 0$, and live mutants die — reported per cluster `(quotient, net_lines, callers)`, never stretched into a whole-repo %.
  3. **Whole-project verification (S4.1):** 2-span prose↔code contradictions + rule-driven abductive witnesses over one `Complex`.

---

### 2. Highest-yield next engine law: pick (c) S1.2 (`CoreIR` axiom library)

**Why (c) beats (a) and (b):**

- **Why not (a) S2.3/S3.2 prose factoring:** Already proven lossless on closed taxonomies (43–45%) and natural Koragraph (1 group, 2/2). Natural references and `whitepaper.md` yield 0 clean groups because authors omit deductive closure, not because factoring is broken. Further English parser tuning in [ops.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs) (5,597 lines) has low yield toward the unified code+prose engine.
- **Why not (b) S2.2 call-graph higher-law composition *yet*:** On `HEAD`, [EGraph::add](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs#L99-L122) collapses `Fold`, `Let`, `Branch`, `Loop`, `Seq`, and `Law` into **opaque `ENode::Leaf(term.key())`**. That is why S2.2 stalled on `crates/` (Rules 241–243): `generalize_with` cannot see semantic equivalence across loops, iterator chains, and multi-pass runs, while shallow syntactic folds lose lines to `rustfmt` closure expansion (+5 lines in `plugin-lsp`, +92 lines in `dzog3d`, Rules 224–225). **Doing (c) first is what unblocks (b).**
- **Exact first slice of (c):**
  1. Promote `CoreNode::Fold`, `CoreNode::Let`, and `CoreNode::Seq` from opaque `ENode::Leaf` to real structural `ENode`s in [egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs#L22-L122) (preserving deterministic union-find, Pareto `ResourceProfile` extraction, and offline `verify` replay).
  2. Encode **one higher law — Banana-Split (multi-pass catamorphism fusion)** — as a Horn-guarded `CoreIR` axiom backed by `Complex` obligations (`same_source(xs)`, `pure(f1)`, `pure(f2)`, no intervening mutation):
     $$\text{Seq}([\text{Let}(a,\ \text{Fold}(xs, f_1)),\ \text{Let}(b,\ \text{Fold}(xs, f_2))]) \equiv \text{Let}((a, b),\ \text{Fold}(xs,\ f_1 \otimes f_2))$$
     One language-neutral law subsumes **three** Rust splicers in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2978-L3322) (`two_pass_counts`, `fused_sums`, `rescan_to_histogram`) on real tested sites (`review::counts`, `dzog3d::provenance_totals`, `pair_sums`, `mean_iou`) and fires identically on Rust and TypeScript `CoreIR`. Follow immediately with `loop → fold` to retire `fold_loops` (`dzog3d::norm_sq`, `tmpagent/ledger:balance`).

**Falsifier (any one fails the gate):**
1. Any of `two_pass_counts`, `fused_sums`, or `rescan_to_histogram` still rewrites with `egraph.rs` disabled, or bypasses `egraph.rs` via a text splicer.
2. `Fold`, `Let`, or `Seq` remain opaque `ENode::Leaf`s in [egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs).
3. The fusion axiom fires when an obligation fails (mutated/different source, impure predicate, or order-sensitive float reordering) or accepts a rewrite when a seeded mutant survives `text_oracle` / `OracleVerdict::Live`.
4. A paired Rust + TypeScript multi-pass fixture fails to fire the exact same `CoreIR` axiom and produce a verifiable proof certificate.
5. Retiring the replaced splicers does not yield a net-negative production LOC diff in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs) with all frozen tests green.

**What to freeze now:**
- **Freeze [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs) splicers and `optimize::site_term`:** no new text-splicing laws; only delete splicers as `egraph.rs` axioms reach parity + `Live` mutant kill.
- **Freeze S2.3 prose factoring and S2.2a shallow `sketch_scan` heuristics:** both sit at their measured ceilings until structural e-classes in `egraph.rs` unlock cross-spelling `generalize_with`.
- **Freeze the universal "≥25–50% lossless reduction" whole-repo gate** (withdraw in Decision `0185`) while keeping all existing workspace, `dzog3d`, and differential oracle suites frozen as the regression floor.
