# 2026-12-05 — major wins beyond peephole line rewrites

## Voices

### Carmack (reconstructed builder)
**Position:** Pick **(c) — generalized S4.2 `Join` over `CoreIR`, NOT another text splicer in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs) — paired with turning peephole previews off by default**, followed strictly by a time-boxed measurement on **(d)**. The only real external wins today are asymptotic ($O(kN)\to O(N)$ on `signature` and `spans_all_grades`), and `discovery/mod.rs:107 analyze_constraints` is an $O(N\cdot M)\to O(N+M)$ equi-join sitting right in front of us, blocked only because [cegis.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/cegis.rs#L224-L250) hardcodes `JoinBody::{Count, Push}` (with `Push` still uncertified) instead of guarded multi-arm record emits. Meanwhile, **29/29** remaining Clifford previews are peephole single-use de-bindings (14 untested, 3 grow after `rustfmt`), and landing `spans_all_grades` cost **+293 lines** in `optimize.rs`. Adding another 300-line text splicer per site is a linear treadmill; generalizing one `cegis.rs` theory + silencing peephole noise + adding a `const_fn` guard (for `grade_start_index`) is load-bearing engineering. **(a)** has zero measured waste in `traits.rs` and demands a `quote!` meta-compiler; **(b)** just printed `0 operations` and 22 false-positive trait seams (`as_inner`/`as_ref`, `distance`).
**Cost:** ~150–250 LOC across `cegis.rs`, `rheo-rust::oracle`, and `rheo-host/src/update.rs`, zero new `optimize.rs` splicers, fast feedback on Clifford's existing 50-test discovery suite.
**Falsifier:** Generalized `Join` fails to fire on `analyze_constraints` through `cegis.rs` with 100% mutant kill, requires a new `optimize.rs` text splicer, or shows no measurable wall-time speedup at $N=1{,}000$–$5{,}000$.

### Hiley (reconstructed process physicist)
**Position:** Challenge **(c)** on form, then force the ordered pair **(c) → (d)**. Generated code (`traits.rs`, 202k lines) is an explicate shadow manifold of `clifford-codegen` — editing the shadow is unlawful, and rewriting the generator before the generator's algebra lives in the Complex is premature. Likewise, Clifford's 22 "duplicate groups" (`as_inner`/`as_ref`, `norm`/`norm_squared`, cross-dim `distance`) are distinct relations sharing a syntactic shadow; merging them destroys real distinctions. The real structural disease is visible on **both** projections at once: on code, `0 / 522` lifted operations and another 293-line text recognizer in `optimize.rs` slip back into Cartesian atomism (one law per spelling); on prose, **0.7%** core coverage (`18 / 2,533` on *The Undivided Universe*) leaves the prose projection as a flat bag of unlinked atoms (`identity 18`, every relational law `0`). If **(c)** lands strictly as a relational `CoreIR` law in `cegis.rs` (one equi-join relation across Rust/TS, never a spelling splicer), it restores symmetry on code; then **(d)** must test whether adding **term-alias spiders** (`AGENTS.md` Rule 3: definitional equivalence unifying entity wires) and **structural clause projection** inside ONE `Complex` lifts natural prose entailment by an order of magnitude — or proves that expository prose genuinely sits near its irreducible basis.
**Whole/relation:** One relational law per projection: equi-join over `CoreIR` on code; term-spider + compositional entailment over `Complex` on prose.
**Falsifier:** Either (1) `(c)` adds a Rust-only spelling law instead of a language-neutral `CoreIR` relation, or (2) `(d)` requires ad-hoc English heuristics in [ops.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs) outside `Complex`.

### Data (reconstructed grounded android)
**Position:** Audit the four claims strictly by observed evidence and abstention boundaries:
- **(a) Generator rewrites:** **Unverified premise (confabulation risk).** Evidence shows `traits.rs` has 202k lines / 3,605 fns, skipped. Evidence shows **0** measured algorithmic or algebraic inefficiencies inside those 3,605 fns. Size is not proof of redundancy. Abstain/defer until a sample audit measures actual waste.
- **(b) LGG / duplicate-merge consumer:** **Falsified on current corpora.** Clifford reports `522 accepted, 0 operations, 22 duplicate groups, 24 redundant`, and **22/22** are trait/API seams — a reporting false positive, not mergeable redundancy. Canonical crates have 0 duplicates; `dzog3d` guard merges were net `+12`/`+92` line losers.
- **(c) Generalized S4.2 `Join`:** **Strongest observed evidence**, with two mandatory soundness fixes already proven by the scan: (i) `grade_start_index` proves a missing `const_fn` refusal obligation; (ii) 29/29 default previews being untested/growing peepholes violates signal discipline. `analyze_constraints` is an observed, external, tested equi-join site.
- **(d) Prose entailment/core coverage:** **Unmeasured hypothesis.** `claim-combined.md` (`41.9%`, UDR 0) vs *The Undivided Universe* (`0.7%`, UDR 0) leaves the true sound ceiling on natural prose **unknown**. Before coding prose inference rules, a 100-sentence stratified gold audit (`50` [docs/whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md), `50` *The Undivided Universe*) is required to separate genuine independent claims from missed sound derivations at `UDR = 0`.
**Falsifier:** Any proposal accepted with a surviving mutant, an uncertified `Push` join, a `const fn` rewritten to a non-`const` iterator, or a prose cut with `UDR > 0` or missing two-span citations.

---

## Dialectic

- **Where they agree:**
  1. **(a) and (b) are the losers right now.** Neither has measured reducible redundancy on the observed corpus: `(a)` has 0 measured inefficiencies in `traits.rs` and lacks staged-codegen IR; `(b)` is blinded by `0/522` lifted operations and 22/22 false-positive trait seams.
  2. **Stop growing `optimize.rs` text splicers and silence default peephole noise.** Another ~300-line Rust pattern splicer per site is linear busywork; 29/29 untested/expanding peephole previews bury real wins.
  3. **An external, tested $O(N\cdot M)\to O(N+M)$ site (`analyze_constraints`) and a soundness boundary (`const_fn` on `grade_start_index`) are already observed and actionable.**
- **Where they disagree:**
  - **Carmack** wants to stay on code synthesis (`(c)`), skeptical that natural books have more than ~1–2% true sound deductive closure.
  - **Hiley** argues code-only synthesis leaves half the north star stuck at `0.7%` and risks drifting back into a Rust optimizer unless **(d)** is tested inside `Complex` (Decision [0191](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0191-s5.2-gate.md)).
- **What evidence settles it:**
  1. Landing `analyze_constraints` cleanly through `cegis::Theory::Join` (0 new `optimize.rs` splicer lines, 100% mutant kill, Clifford 50/50 tests green, $O(N^2)\to O(N)$ benchmark).
  2. Running a **100-sentence stratified audit** on `whitepaper.md` and *The Undivided Universe* to measure the *actual* `UDR = 0` deductive ceiling before writing prose rules.

---

## Critique (Unexamined Assumption)

All three voices risk treating **"order of magnitude"** as a single axis (either "% of lines cut" or "% of sentences cut"). On **canonical** artifacts (Denominator A: Clifford, `dzog3d`, *The Undivided Universe*), line/sentence counts are already near their irreducible basis — the real order-of-magnitude leverage is **asymptotic work reduction** ($10\times$–$1000\times$ runtime on hot loops) on code, and **cross-projection / term-linked derivation** (code/manifest $\leftrightarrow$ spec claims, plus definitional spiders) on prose, NOT compressing hand-crafted Rust or Bohm's chapters by 40%.

---

## Decision

**Accept a strictly ordered pair: `(c) → (d)` (with a hard audit stop-loss on `(d)`). Defer `(a)` and `(b)` as recorded losers.**

1. **First — `(c)` Generalize S4.2 `Join` in [cegis.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/cegis.rs) + gate peepholes off by default + add `const_fn` obligation:**
   - Extend `JoinBody`/`JoinShape` to guarded multi-arm record emits (`Vec<JoinEmitArm>`) and certify `Push`/multi-arm emit via `DifferentialOracle` (5 mutants killed).
   - Gate single-use de-bindings behind `--peephole` (default off) and exclude `impl Trait`/accessor seams from [census.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L352) `duplicate_groups` (hygiene fix only).
   - **First concrete measurement:** Scan Clifford core (59 files / ~13s): default previews drop **29 peephole → 0 peephole**; false `duplicate_groups` drop **22 → 0**; `grade_start_index` refuses with `const_fn`; `discovery/mod.rs:107 analyze_constraints` synthesizes an indexed equi-join with `Verdict::Live` (50/50 Clifford discovery tests green, `rheo check` exact, $O(N^2)\to O(N)$ speedup measured at $N=100, 1000, 5000$), with **0 new lines of text-splicing in `optimize.rs`**.
2. **Second — `(d)` Measure-first `Complex`-level prose entailment (hard stop-loss):**
   - Hand-audit 100 stratified sentences (`50` `docs/whitepaper.md`, `50` *The Undivided Universe*) for true `UDR = 0` entailment ceiling.
   - Only if the audited ceiling is $\ge 5\%$, implement **definitional term-alias spiders** (`def_eq`) and **structural conjunction/modifier projection** inside [project_complex.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/project_complex.rs) (target: $\ge 5\times$ lift over `0.7%` on the book or $\ge 10\%$ on `whitepaper.md` at `UDR = 0`, `claim-combined.md` $\ge 41.9\%$). If the audit ceiling is $< 5\%$, freeze natural-book core coverage as a measured ontological floor (parallel to Decisions [0183](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0183-coverage-gate.md) & [0185](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0185-s2-closure.md)) and focus prose entailment exclusively on prose↔code/manifest specs.
3. **Recorded Losers:**
   - **Loser 1 — `(a)` Generator-level rewrites:** Deferred. Zero measured waste in `traits.rs`; no staged-codegen IR. *Trigger:* a read-only sample audit of 20 generated functions in `traits.rs` proves a repeatable algorithmic/algebraic inefficiency tracing to one generator template.
   - **Loser 2 — `(b)` Real LGG / duplicate-merge consumer:** Deferred. `0/522` lifted operations and 22/22 trait seams on Clifford; canonical crates have 0% mergeable duplicates. *Trigger:* a pinned external Denominator-B repo with frozen tests plus non-trivial AST operation lifting above 0%.
   - **Loser 3 — New text splicers in `optimize.rs` & default peephole previews:** Frozen/demoted.

---

## Tasks

- [ ] **C1 (Join theory):** Generalize `JoinBody`/`JoinShape` in [cegis.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/cegis.rs) to guarded multi-arm emits, certify `Push`/`EmitArms` via [oracle.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/oracle.rs) (225-case grid, 5/5 mutants killed), and land Clifford `discovery/mod.rs:107 analyze_constraints` (50/50 tests green, `rheo check` exact, $N=100..5000$ scaling measured, 0 new splicer lines in `optimize.rs`).
- [ ] **C2 (Soundness & signal):** Add `const_fn` refusal obligation (witnessed on Clifford `basis/index.rs:152 grade_start_index`), gate peephole de-bindings behind `--peephole` (default off; Clifford noise previews `29 → 0`), and exclude trait/API seams from `census::duplicate_groups` (Clifford false groups `22 → 0`).
- [ ] **D1 (Stop-loss audit):** Audit 100 stratified sentences (`50` `docs/whitepaper.md`, `50` *The Undivided Universe*) for true `UDR = 0` derivability before writing any prose inference code; commit the ledger under `crates/rheo-read/tests/gold/`.
- [ ] **D2 (Conditional `Complex` closure):** If D1 ceiling $\ge 5\%$, add `def_eq` term-alias spiders + structural clause projection in [project_complex.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/project_complex.rs) and measure lift on `whitepaper.md`, *The Undivided Universe*, `claim-combined.md`, and 40-doc gold (`UDR = 0`). Otherwise record the natural-prose floor decision and stop.
- [ ] **Gate:** Clean-checkout `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` + `cargo clippy --workspace --all-targets` (0 warnings).

---

## Falsifier

The decision is overturned if any of the following is observed:
1. `analyze_constraints` cannot be lowered and certified through `cegis::Theory::Join` without adding a Rust-specific text splicer to `optimize.rs`, or its compiled oracle lets a seeded mutant survive, or its Clifford benchmark fails to show $O(N^2)\to O(N)$ scaling.
2. A `pub const fn` still receives an iterator-chain proposal, or default Clifford previews still emit untested/rustfmt-growing peepholes.
3. The D1 100-sentence audit finds $\ge 15\%$ sound derivable claims missed by `Complex` **while** `cegis::Join` finds no second external site beyond `analyze_constraints` (which would invert the priority to `(d) → (c)`).
4. Any prose entailment addition produces `UDR > 0`, drops a candidate sentence (violating Rule 29), or emits a cut without two retained premise spans.

---

The detailed file-by-file execution and verification plan is saved at [2026-12-05-major-wins-plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/fa5504cf-0461-403a-b6b7-912e12fc95cd/2026-12-05-major-wins-plan.md). Approve the plan (or let me know any scope adjustments) before I make any repository changes.
