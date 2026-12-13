# Brainstorm & Plan: The Next General Capability (Rheo)

**Date:** 2026-12-05  
**Method:** [`docs/brainstorming.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/brainstorming.md) & [`../dzog3d/docs/brainstorming.md`](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/docs/brainstorming.md) — John Carmack (builder), Basil Hiley (process/whole-prior physicist), Data (grounded observer).  
**Status:** Proposed decision & implementation plan (awaiting approval before any repo edits).

---

## Executive Summary

Two hard decisions, settled by direct codebase measurements rather than intuition:

1. **Question 1 (Next ≥25% general code capability without a user-named repo):**
   - **Measured falsification:** Candidates **(a)** (zero-LLM prose-doc behavioral re-synthesis), **(b)** (codebase-wide single-body canonicalization/closure), and **(c)** (manual `DomainPack` alone) **cannot** reach ≥25% on dense human codebases. Fresh workspace measurement over `rheo-llm`'s **164,018 prod LOC (4,726 prod fns)** proves that even at 100% `op_coverage`, exact-skeleton cross-function clones cap at **0.88%** (1,444 gross lines), exact-skeleton repeated `if`-blocks cap at **1.7%–5.3%**, and peepholes are **0.18%** (-243 lines). Meanwhile, **20.4% of all prod LOC (33,492 lines)** sits inside `match` dispatchers (**147 large `match` blocks = 15,837 lines**), where single real functions like [`rheo-read.rs:parse_args`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/bin/rheo-read.rs#L645-L780) (**401 LOC, 61 arms**) hide a compact finite table inside imperative control flow (**~50–72% reducible**).
   - **Accepted Decision — Candidate (d): Multi-Arm Relational Table Inversion (`Enfold ⊔ → Minimize ⊓/≡ → Re-Synthesize`) inside the ONE Complex**, gated by a **mandatory read-only census stop-loss (Phase 0)** before writing any emitter. It is the exact code dual of [`factoring.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/factoring.rs): Plotkin LGG (`anti_unify.rs`) over sibling `match` arms / early-return guard ladders extracts **one parametric `CoreIR` law + one finite `Complex` relation table**, Datalog proves disjointness/shadowing/purity, and the existing S4.2 `cegis` driver emits and certifies the folded realization behind a compiled differential + **100% live mutant-kill**.
   - **Denominator honesty:** On whole **Denominator-A** canonical crates (`semver`, `heck`, `zoxide`, `sd`, `human-panic`), ≥25% is mathematically impossible without breaking semantics (honest bound: 0–10%). ≥25% applies to **unfolded dispatch/router/codec/CLI subsystems** (starting right inside `rheo-llm` itself) and **pinned public Denominator-B repos** (no private user-named repo required).

2. **Question 2 (Natural-prose derived core: corpus boundary or engine gap?):**
   - **Accepted Decision — Recorded Corpus / Ontological Boundary (with one narrow, honest Abduction extension).** Natural expository books obey Gricean compression and enthymematic omission: they are *already* implicate generators, not unfolded closures. The D1 audit (**0/100**, 12 close-misses, 1/100 with modus tollens) and full-book run (**20 / 2,731 = 0.73%** = 1 modus tollens + 19 `This implies` chains) establish that standalone natural books have a **~0–1% UDR=0 internal derived core**. No single sound zero-LLM law can turn unstated physics/math bridges into 40% UDR=0 deletions.
   - **Honest prose claim to ship:** Freeze natural-book deductive core at the measured floor; ship **(1) cited ledger + exact Q&A with `Unknown`**, **(2) two-span contradiction & prose↔code/manifest drift auditing**, **(3) proven lossless span-cut floor (layout/duplicate)** separate from labelled `lossy: true` reading condensation, and **(4) exact deductive core on *closure-stating* corpora** (policy/compliance specs + case ledgers, logic corpora, prose↔code contracts: 36.8%–41.9%, UDR=0). Where natural prose writes `P; therefore/this implies Q` without a stated bridge, apply **Abduction ($\Delta$)** to emit a **typed `MissingPremise` (`Unknown`) receipt** — auditing unstated assumptions rather than falsely deleting text.

---

## Measured Evidence (Grounded in Codebase & Decisions)

### Codebase Measurements (2026-12-05)

| Metric | Measured Value | Source |
|---|---:|---|
| `rheo-llm` workspace `src/` total | **209,672 LOC** (`164,018` prod + `45,654` inline tests, 245 files, 4,888 prod fns) | Workspace audit (2026-12-05) |
| Current `simplify` preview (`@crates`) | **-243 net lines (0.18%)** across 184 peephole proposals | [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L67) |
| Current `op_coverage` (`CoreIR` ops) | **31 / 4,523 (0.68%)** sentence-first; **32 / 4,523 (0.70%)** AST-first | [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L20), [`census.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L1-L130) |
| Upper bound: exact-skeleton cross-fn clones (all 4,726 parsed prod fns, ≥6 LOC) | **93 clusters, 235 fns, 1,444 gross duplicate lines (0.88% of prod LOC)** | Workspace structural audit (2026-12-05) |
| Upper bound: exact-skeleton repeated `if`-blocks (≥3) across 6 largest files | **1.7% – 5.3%** (`spec.rs` 5.3%, `code_ts.rs` 3.6%, `synth_body.rs` 3.3%, `rheo-py` 2.9%, `spec_rust.rs` 1.9%, `ask.rs` 1.7%) | Workspace structural audit (2026-12-05) |
| `match` expression footprint across `rheo-llm` prod | **33,492 lines (20.4% of prod LOC)** across 1,800 `match` blocks (6,375 arms) | Workspace structural audit (2026-12-05) |
| Large `match` blocks (≥25 LOC, ≥6 arms) | **147 blocks, 15,837 lines (9.7% of prod LOC)** | Workspace structural audit (2026-12-05) |
| Real uniform-arm witness: `rheo-read.rs:parse_args` | **401 LOC, 61 arms** (2 dominant skeletons: value-flag ~8L × ~25 arms, bool-flag ~4L × ~25 arms → ~50–72% reducible) | [`rheo-read.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/bin/rheo-read.rs#L645-L780) |
| Real heterogeneous negative controls | [`code_eval.rs:1288`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_eval.rs#L1287-L1375) (259L, 70 arms), [`synth_body.rs:2892`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs#L2892-L2985) (284L, 63 arms) | Workspace audit (2026-12-05) |
| Canonical public crates (`semver`, `heck`, `zoxide`, `sd`, `human-panic`) | **0 dead prod fns, 0 duplicate bodies** | [`0185-s2-closure.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0185-s2-closure.md#L18) |
| Generated-code wins (Clifford) | Sandwich dedup **-15.8%**, wrapper delegation **-20,581 lines (-5.4% bytes)**, Sandwich/Antisandwich **-169 lines**; residual waste **0** | [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L62) |
| True equi-join sites over Rheo | **0 / 4,748 bodies** (count/push certified on 169-case differential; `analyze_constraints` refused as diagonal pair scan) | [`0192-major-wins.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0192-major-wins.md#L31-L41) |

### Prose Measurements (2026-12-05)

| Corpus | Derived Core | Notes | Source |
|---|---:|---|---|
| D1 stratified audit (50 whitepaper + 50 *Undivided Universe*) | **0 / 100 (0.0%)** | 12 close-misses (5 unstated physics/math, 3 stance/normative, 2 non-asserted/fallacy, 1 quote, 1 modus tollens = 1%) | [`2026-12-05-d1-prose-audit.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/brainstorming/2026-12-05-d1-prose-audit.md#L12-L55) |
| *The Undivided Universe* full book | **20 / 2,731 (0.73%)** | 1 modus tollens (B29) + 19 demonstrative-implication chains; earlier 18 were identity duplicates | [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md#L25-L28) |
| Nine books (30,154 specs) | **45 derivations (0.15%)** | Book 20, implicate 19, bash 4, rust 2; whitepaper/html5/dzogchen 0 | `tasks.md` (2026-12-05) |
| Rust Reference (`expressions.md` + `boolean.md`) | **1 / 83 (1.20%)** | `boolean.md` 0/17 (states rule schemata, not ground closures) | [`0186-s3.2-close.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0186-s3.2-close.md#L16-L27) |
| Closed corpora (`claim-combined.md`, syllogism, `forallx`) | **41.9%**, **36.8%**, **3/10** | UDR = 0; `forallx` elliptical disjunctions are a named boundary | [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md#L27-L28) |
| Prose ↔ code / manifest (`report ./crates`, Clifford) | **5 proven pairs, 7 `# Safety` findings, 1 arch contradiction, 490 missing public tests** | Real two-span findings where the closure *is* unfolded across projections | [`0187-s4.1-contract-witness.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0187-s4.1-contract-witness.md#L15-L22) |

---

## Constraints (Must Not Change)

1. **One complex, two projections, one order, one ledger** — no second execution runtime, no fifth synthesis pipeline, no manual sync hooks between subsystems ([`0190-s4.2-plan.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0190-s4.2-plan.md#L8-L17)).
2. **No LLM in the answer path.** Deterministic symbolic reasoning only; `Unknown` or named refusal over any guess.
3. **Engine stays CPU-only and process-free.** Compiled differential oracles live behind `DifferentialOracle` at the adapter boundary (`rheo-rust`, `rheo-ts`, `rheo-py`).
4. **Adapter thinness ([`AGENTS.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/AGENTS.md) Rule 13):** adapters own lexing/AST/syntax emission; `rheo-reason` owns LGG, relation lowering, disjointness/purity proofs, and certificates.
5. **Every code cut demands `ΔR_dist > 0`, post-formatter net-negative LOC, re-read exactness, and 100% live mutant-kill (`OracleVerdict::Live`).** Never weaken a test.
6. **Every prose cut demands `UDR = 0` and two-span citation.** Candidate/hedged claims stay visible, never cut (Rule 29).
7. **Never modify `../dzog3d`.**

---

## Part I — Question 1: Highest-Leverage General Capability for a Real ≥25% Code Reduction

### Question 1
> What is the single highest-leverage general capability that can produce a real (≥25%) reduction on a human codebase without a user-named repo, built on the one Complex, with a measured gate?

### Voices

#### John Carmack — the builder
Look at the numbers we just measured on our own 164k-line tree before proposing a single abstraction. Peepholes yielded **0.18%** (-243 lines). Exact-skeleton cross-function clones across all 4,726 functions yield **0.88%** (1,444 gross lines). Even if you spent three months raising `op_coverage` from 0.68% to 100%, Candidate **(b)** (codebase-wide operation canonicalization/closure) hits a hard ceiling below 5% on human code. Candidate **(a)** (free prose-doc re-synthesis) is fantasy without an LLM: human docstrings omit error messages, edge cases, and ownership signatures; you will refuse 98% of functions or break tests. Candidate **(c)** (a hand-written `DomainPack`) is not a compiler pass — it is a programmer manually writing a DSL.

Now look at where lines *actually* live in `rheo-llm`: **33,492 lines (20.4%)** are inside `match` blocks, and **15,837 lines** are in 147 large `match` dispatchers. Look at [`rheo-read.rs:parse_args`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/bin/rheo-read.rs#L645-L780): **401 lines, 61 arms**, where ~50 arms are just two 4–8 line templates repeated with different flag strings, slots, and error messages. Folding those arms into two parameterized helpers / tables cuts that single function by **50–72%** with zero semantic change. That pattern — imperative `match` / `if-else` dispatchers hiding a finite data table — recurs in every human CLI, router, codec, parser, and validator across Rust, TS, and Python.

**Cost & Stop-Loss:** Do NOT build a multi-language emitter first. Step 1 is a **read-only AST arm-LGG census** over all 147 large `match` blocks in `rheo-llm` plus 3 pinned public OSS repos (no private repo needed). Price: ~300 LOC in `rheo-reason` + ~250 LOC in `rheo-rust`. **Falsifier:** If the read-only census cannot find ≥3 real modules with ≥25% projected post-`rustfmt` reduction (or if `code_eval.rs:1288` / `synth_body.rs:2892` get false-positive folds), stop before building emitters.

#### Basil Hiley — the process physicist
Every single double-digit reduction Rheo has ever achieved — Clifford's `-15.8%` sandwich dedup and `-20,581`-line wrapper delegation, and the closed-prose `41.9%` / `36.8%` cores — came from the **same underlying movement**: recognizing that many explicate surface forms are projections of **one implicate law acting over a finite domain**.

Why did `rheo-reason` miss `parse_args` (and 99.32% of `rheo-llm`)? Because we committed a subtle Cartesian atomism: we treated the *function* as the atomic unit of generalization (`generalize(fn_a, fn_b)`), while the actual unfolded repetition lives **inside** functions across sibling arms of a `Branch`/`Match` or early-return `Seq`! Notice the deep symmetry across the two projections of our **one Complex**:
- In **prose** ([`factoring.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/factoring.rs)), finite-domain factoring enfolds $k$ ground clauses `P(x_i, v_i)` into **1 quantified Law + 1 member Table**, and Datalog verifies zero ledger diff.
- In **code**, **Relational Table Inversion** is the *exact same operation*: Plotkin Anti-Unification ($\sqcup$) over $k$ sibling arms `pat_i => template(v_{i,1}, ..., v_{i,r})` enfolds them into **1 parametric `CoreIR` Law + 1 finite `Complex` Relation Table**. Datalog ($\sqcap$) then judges the table as a single whole — proving pattern disjointness (order-invariance vs. priority-order), catching shadowed/duplicate rows, and verifying guard purity.

Once `Complex` owns the `(Law, Table) ↔ Code` projection, Candidate **(c)** (`DomainPack`) is no longer a separate manual generator — a user-authored `DomainPack` relation and an extracted code table become **the exact same object** in `Complex`. One law, two directions (extraction *and* derivation). **Falsifier:** If the extracted `(Law, Table)` representation cannot be expressed as `CoreIR` + `.rhl` facts in the existing `Complex` without inventing a second IR or manual sync hook, the design is split and fails our ontology.

#### Data — the grounded android
I must challenge one unstated premise in Question 1 before concurring with the architecture.

The question asks for a capability producing **≥25% reduction on "a human codebase."** The evidence establishes a sharp denominator split (already recorded in [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L39) and [`0185-s2-closure.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0185-s2-closure.md)):
1. On **Denominator A** (canonical, already-factored human crates: `semver`, `heck`, `zoxide`, `sd`, `human-panic`), measured dead code and duplicate bodies are **0%**. On `rheo-llm` as a whole (164k prod LOC), even if 100% of all 147 large `match` blocks shrank by 50%, that is **~4.8% of the whole workspace**, not 25%. Claiming a universal ≥25% whole-repo reduction on arbitrary dense human codebases would be confabulation.
2. On **subsystem/module targets** (imperative dispatchers, CLI parsers, routers, codecs, error/config tables — e.g., `rheo-read.rs:parse_args`, 401 LOC) and on **Denominator B** (real public unfolded/CRUD/LLM-authored repos with frozen tests), **≥25% lossless reduction is empirically falsifiable and achievable** via Relational Table Inversion.

Furthermore, [`rheo-read.rs:parse_args`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/bin/rheo-read.rs#L645-L780) has an important oracle obligation: **does the existing test suite cover all 61 flags?** If a flag row is mutated or dropped and no test fails, the verdict **must** be `Unknown { reason: "weak oracle: surviving mutant on flag --X" }`, never `Live`. Either a **compiled differential** over the extracted `parse_args` vs. rewritten `parse_args` (testing every row key + missing-value error + unknown-flag fallback) discharges every mutant, or uncovered rows refuse. **Falsifier:** Any reduction reported as `Live` while a single dropped-row, swapped-order, or altered-message mutant survives; or any subsystem-only percentage reported as a whole-repo percentage.

### Dialectic & Collisions (Question 1)

| Collision | Resolution |
|---|---|
| **Carmack vs. Hiley on scope:** Hiley wants `(Law, Table)` unified with `DomainPack` immediately; Carmack refuses to build a `DomainPack` code generator until real code extraction proves ≥25% on real modules. | **Agreed:** Build **extraction → `Complex` relation → `cegis` synthesis** first (Phase 0 census + Phase 1 slice). `DomainPack` forward synthesis is Phase 2, triggered *only* if Phase 1 passes its ≥25% subsystem gate. |
| **Data vs. Question 1's premise:** Can *any* sound zero-LLM capability hit ≥25% on a *whole* Denominator-A repo like `semver` or `rheo-llm`? | **Agreed (Falsification recorded):** No. The honest, measurable target is **≥25% net post-formatter LOC on real human dispatch/codec/CLI/router modules** (including `rheo-llm` itself) AND **≥25% on pinned public Denominator-B repos** (frozen upstream tests, no private user-named repo required). |
| **Carmack vs. Data on the oracle for `parse_args`:** Existing integration tests only exercise a subset of the 61 CLI flags. | **Agreed:** Use the **S4.2 compiled differential** (`DifferentialOracle` in `rheo-rust`): generate an exhaustive per-row test grid from the extracted `Complex` table itself (every flag key × present/missing arg + unknown flag + multi-flag ordering), run both original and folded `parse_args`, and seed **per-cluster mutants** (drop row, alter error string, swap overlapping rows, drop wildcard arm). Every mutant must die! |

### Critique (What All Three Nearly Missed)
1. **Borrow-checker / mutable-slot aliasing in Rust (`parse_args` subtlety!):** Look closely at `rheo-read.rs:parse_args`: each arm mutates a *different local variable* (`text = Some(...)`, `scope = Some(...)`, `options.branch_mode = true`). In Rust, you **cannot** put `&mut text` and `&mut scope` into a `const` table cleanly unless the slots are fields of a single struct (`raw.text`, `raw.options.branch_mode`) — OR unless the folded form is a **local parameterized helper** (`fn take_arg(...) -> Result<String, String>`) plus compact 1-line arms!
   - **Critical insight:** Relational Table Inversion must support **two lawful realizations** chosen by **Pareto cost + language legality**:
     - **Form 1 — Pure Data Table + Generic Loop/Lookup** (when all arms are pure values/constructors or mutate fields of one `&mut State` via field pointers/setters/enum actions): `const TABLE: &[Row] = &[...]` + 5-line lookup.
     - **Form 2 — Extracted Parametric Helper + Compact Row Arms** (when arms bind distinct local `let mut` slots in Rust, avoiding borrow-checker fights while still factoring the 8-line error/increment skeleton into 1 helper + 1-line arms!): still cuts `parse_args` from **401 lines → ~130–160 lines (-60% to -67%)** and is 100% idiomatic, borrow-checker-safe Rust!
2. **Formatter expansion trap (Rule 225):** `rustfmt` wraps long 1-line arms across 3–5 lines. **Every projected line delta MUST be measured AFTER `rustfmt` (or Prettier/Ruff)**, never on unformatted strings.

### Decision (Question 1)
- **Accept Candidate (d) — Multi-Arm Relational Table Inversion (`Enfold ⊔ → Minimize ⊓/≡ → Re-Synthesize`)** inside the existing `CoreIR ⋈ Complex ⋈ cegis` architecture, gated by a **mandatory Phase 0 read-only census stop-loss**.
- **Record Losers (with revival triggers):**
  - **Candidate (a) — Prose-doc-driven behavioral re-synthesis (zero-LLM):** **Falsified / Rejected.** Prose docs omit edge cases, error formats, and types (`crates/` has 0 contract pairs). *Trigger:* only for formal, closed tabular/grammar specs (which unify under `(Law, Table)`).
  - **Candidate (b) — Codebase-wide single-body canonicalization/closure as a ≥25% lever:** **Falsified / Deferred.** Measured exact-skeleton cross-fn clone ceiling across all 4,726 prod fns in `rheo-llm` is **0.88%**; 5 canonical crates are **0%**. Single-body e-graph/join rewrites stay valuable for **asymptotic speedups** (6.6×, 66×), NOT ≥25% LOC reduction. *Trigger:* a Denominator-B repo where whole-fn clone census measures ≥15%.
  - **Candidate (c) — Standalone hand-authored `DomainPack` codegen:** **Deferred.** Without automated extraction from code, it is manual DSL migration. *Trigger:* activates as Phase 2 on top of the exact same `(Law, Table) → Code` synthesizer once Phase 1 clears its ≥25% gate.
  - **Whole-repo ≥25% on Denominator-A canonical crates:** **Falsified.** Recorded as an honest mathematical ceiling (0–10%).

---

## Part II — Question 2: Natural-Prose Derived Core — Corpus Boundary or Engine Gap?

### Question 2
> Is the natural-prose derived core (~0–1% on *The Undivided Universe* and `docs/whitepaper.md`) a corpus boundary or an engine gap? If a gap, what is the one law that raises it; if a boundary, what is the honest prose claim to ship?

### Voices

#### Basil Hiley — the process physicist
This is a **corpus and ontological boundary**, not a missing parser trick. Ask what an expository monograph *is*: when Bohm and I wrote *The Undivided Universe*, we did not unfold the deductive closure of physics onto 400 pages. Human discourse obeys Gricean economy — authors omit the major premise (shared physics, calculus, definitions) and **never** state both `A is B`, `X is A`, and `X is B` unless they are writing a logic textbook or a compliance checklist. The D1 audit confirmed this directly: the single closest definitional chain in the entire book (*"the quantum world is subtle"* + *"subtle means finely woven"*) **never states the conclusion**.

A natural book is already an **implicate generator**; its unfolded explicate shadow lives *outside* the book — in the code, manifests, tests, or compliance cases it governs. That is why prose→prose derivation on a standalone book is **0–1%**, while **closed specs** (`claim-combined.md` 41.9%, syllogism 36.8%) and **prose ↔ code/manifest** (`report ./crates`, Clifford contracts) fire cleanly! Treating an implicate book as if 40% of its sentences were deductively redundant explicate copies reverses Bohm's order. **Falsifier:** A non-textbook natural expository book where human annotators find ≥10% strictly two-premise `UDR = 0` entailed sentences without supplying external world knowledge.

#### John Carmack — the builder
Look at the ROI curve. We ran the D1 audit: **0 / 100** derivable across `docs/whitepaper.md` and *The Undivided Universe*. Adding modus tollens moved it to **1 / 100 (1%)**. Adding demonstrative implication (`This implies that S`) over 9 books / 30,154 specs moved it to **45 derivations (0.15%)**. Five of the 12 close-misses require unstated physics or calculus (`e^{-NF} -> 0`, transmissivity ratios, helical trajectories). You cannot get from 0.7% to 25% without smuggling in unstated background axioms (which is either an LLM or a hand-built physics encyclopedia — both violate the architecture).

Stop burning engineering cycles chasing natural-book deductive core ratios. Freeze natural-book deductive core at the measured floor. Put 100% of prose-reasoning effort where the ROI is real and measurable: **(1) prose ↔ code/manifest/test verification** (already finding real bugs: 1 arch contradiction, 7 `# Safety` findings, 5 contract pairs), and **(2) one small, general Abduction law ($\Delta$)** that turns `P; therefore/this implies Q` without a stated rule into an explicit **unstated-assumption receipt (`Unknown { missing: P -> Q }`)** — useful for auditing whitepapers, RFCs, and PRDs! **Falsifier:** A natural-book prose PR that adds >200 LOC of English heuristics while moving the book core by <2% or breaking `UDR = 0`.

#### Data — the grounded android
The measurements settle Question 2 with high confidence:
- **Closed corpora (closure stated):** `claim-combined.md` **41.9%**, syllogism **36.8%**, `forallx` **3/10** (all at `UDR = 0`, 0 invalid derivations; elliptical disjunctions named as a boundary).
- **Natural expository prose:** D1 **0 / 100** (95% upper bound ~3%), *The Undivided Universe* **20 / 2,731 (0.73%)**, 9 books **45 / 30,154 (0.15%)**, Rust Reference **1 / 83 (1.20%)**.
- **Cross-projection (prose ↔ code/manifest):** **5** proven Clifford contract pairs, **7** `# Safety`-on-safe-fn findings, **1** real architecture contradiction, **490** missing public tests.

Therefore, the natural-prose derived core is **a corpus boundary**, NOT a fixable zero-LLM engine gap. One caveat: if we add Abduction ($\Delta$) on enthymemes (`P; therefore Q` → `Unknown { missing_bridge }`), we must **never** count an abduced bridge as a derivation or a cut — it stays `Tier::Hypothesized` / `Unknown`, preserving `UDR = 0`. **Falsifier:** Any public doc, CLI output, or gate that presents the 45–61% *lossy* reading condensation as the deductive core, or claims ≥25% lossless deductive reduction on natural expository books.

### Decision (Question 2)
- **Record as an Ontological / Corpus Boundary** (affirming and closing [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md)). Freeze standalone natural-book deductive-core work; do **not** add new English pattern tables to chase book-core %.
- **Ship the Honest Four-Part Prose Claim** (update [`README.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/README.md) & [`docs/whitepaper.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md) bounds):
  1. **Cited ledger & exact Q&A with abstention (`Unknown`)** — zero confabulation, page spans, temporal intervals.
  2. **Two-span contradiction & cross-projection auditing** — intra-doc, cross-doc, and **prose ↔ code/manifest/test** verification with checkable proofs.
  3. **Proven lossless span-cut floor (scaffolding/duplicates)** — mean 8.18% across 40 docs (3.56% whitepaper), strictly separated from clearly labelled `lossy: true` reading condensation.
  4. **Exact deductive core (`UDR = 0`) on *closure-stating* corpora** (policy/compliance specs + case ledgers, logic corpora, prose↔code contracts: 36.8%–41.9%), plus **enthymeme abduction ($\Delta$)** on expository prose (`P; therefore Q` with no stated bridge → typed `MissingPremise` audit receipt, never a cut).

---

## Implementation Plan — Smallest Robust Slice

```mermaid
flowchart LR
    Src["Source AST (Rust / TS / Py)"] --> Lens["Thin Adapter AST Lens (match / guard ladder -> CoreIR Arms)"]
    Lens --> LGG["anti_unify::cluster_arms (Plotkin LGG -> Law + Rows)"]
    LGG --> Cpx["ONE Complex (Datalog: disjointness, shadowed/dup rows, guard purity)"]
    Cpx --> Gate{"ΔR_dist > 0 & post-fmt net_lines < 0?"}
    Gate -- No --> Ref["Named Refusal / Unchanged"]
    Gate -- Yes --> Synth["S4.2 cegis Driver (Form 1: const Table | Form 2: Parametric Helper)"]
    Synth --> Oracle["Adapter DifferentialOracle + Frozen Tests + 100% Mutant Kill"]
    Oracle -- "Surviving mutant" --> Unk["Unknown (WeakOracle)"]
    Oracle -- "All mutants killed + Re-read exact" --> Live["Live + SynthesisReceipt + Preview Diff"]
```

### User Review Required

> [!IMPORTANT]
> **Two design decisions need your sign-off before implementation:**
> 1. **Phase 0 Stop-Loss Gate:** Before writing any code emitter, we run a **read-only Arm-LGG Census** across `rheo-llm`'s 147 large `match` blocks (and 3 pinned public OSS repos: 1 Rust CLI/parser, 1 TS router/parser, 1 Python CLI/codec). If fewer than **3 real modules** show **≥25% projected post-formatter reduction** with `ΔR_dist > 0`, we stop and record the ceiling rather than building speculative emitters.
> 2. **Honest Denominator & Prose Claim:** Confirm you are aligned with (a) gating ≥25% on **dispatch/router/codec/CLI subsystems and pinned public Denominator-B repos** (not whole canonical crates like `semver`), and (b) freezing natural-book deductive core at the ~0–1% floor while adding **Enthymeme Abduction ($\Delta$)** (`MissingPremise` audit receipts) as the honest natural-prose reasoning upgrade.

### Open Questions

> [!NOTE]
> - **Pinned public Denominator-B benchmark repos (optional for Phase 0):** Do you want Phase 0 to run **offline on `rheo-llm` alone first** (zero network dependency, instant gate), and only pull 2–3 pinned public OSS crates/packages if Phase 0 passes on `rheo-llm`? *(Recommended: offline `rheo-llm` first, then pinned public OSS holdout.)*

---

### Proposed Changes

#### Component 1: Decision Record & Honest Claims (`docs/`, `README.md`, `tasks.md`)

##### [NEW] `docs/decisions/0194-table-inversion-and-prose-boundary.md`
- Record the Carmack/Hiley/Data dialectic, the workspace structural census numbers (0.88% exact-fn clones, 1.7–5.3% repeated `if`s, 20.4% `match` footprint, `rheo-read.rs:parse_args` 401L/61 arms), the falsified candidates ((a), (b), standalone (c), whole-repo ≥25% on Denominator A), the accepted Phase 0–1 slice, and the natural-prose boundary + honest 4-part prose claim.

##### [MODIFY] [`README.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/README.md) & [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md)
- Align the "Status and limits" prose claim in `README.md` with the four-part honest prose claim (removing any implication that standalone expository books have a 40% deductive core).
- Add `S4.5` (Relational Table Inversion: Phase 0 census stop-loss → Phase 1 certified Rust slice on `parse_args` + second real site) and `S4.6` (Enthymeme Abduction $\Delta$ `MissingPremise` receipt) to `tasks.md`.

---

#### Component 2: Engine — Arm-Level Anti-Unification & `Complex` Relation Lowering (`crates/rheo-reason`)

##### [MODIFY] [`crates/rheo-reason/src/anti_unify.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/anti_unify.rs)
Add multi-arm clustering on top of existing `generalize` (Plotkin LGG):
```rust
/// One arm of a match or sequential guard ladder lowered to CoreIR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmIR {
    pub index: usize,
    pub pattern: CoreIR,          // literal, enum tag, or pure guard
    pub body: CoreIR,             // lowered arm body
    pub source_lines: usize,
    pub has_guard: bool,
    pub literal_pattern: bool,    // true iff pattern is a ground literal/const
}

/// A cluster of sibling arms sharing one non-vacuous parametric CoreIR law.
#[derive(Debug, Clone)]
pub struct ArmCluster {
    pub template: CoreIR,         // LGG body with metavariables ?0..?r-1
    pub params: usize,            // r (bounded, e.g. r <= 4)
    pub rows: Vec<ArmRow>,        // each arm's pattern + concrete substitutions
    pub delta_r_dist_bps: i64,    // strictly > 0 required
}

pub struct ArmRow {
    pub index: usize,
    pub pattern: CoreIR,
    pub bindings: Subst,          // specialize(template, bindings) == arm.body
}

/// Partition arms into maximal non-vacuous LGG clusters.
/// Refuses vacuous LGGs (depth < 2 or bare Var), excess params (r > 4),
/// or clusters with delta_r_dist_bps <= 0.
pub fn cluster_arms(arms: &[ArmIR]) -> Vec<ArmCluster>;
```
- **Invariance check built into `cluster_arms`:** for every `row` in `cluster.rows`, assert `apply(&cluster.template, &row.bindings) == original_arm.body` (exact round-trip reconstruction).

##### [MODIFY] [`crates/rheo-reason/src/project_complex.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/project_complex.rs)
Lower extracted `ArmCluster`s into the **one `Complex`** (`.rhl` facts + 3 small Datalog rules):
- Facts: `arm_row(cluster, index, pattern_key)`, `arm_literal(cluster, index)`, `arm_pure(cluster, index)`, `arm_precedes(cluster, i, j)`.
- Datalog rules ($\sqcap$):
  - `duplicate_pattern(C, I, J) :- arm_row(C, I, P), arm_row(C, J, P), arm_precedes(C, I, J).` (flags dead/shadowed arm `J`!)
  - `order_sensitive(C) :- arm_row(C, I, _), !arm_literal(C, I)` (over declared `closed arm_literal/2`, forcing ordered table scan when any non-literal pattern participates).
- Returns typed `TableObligations { disjoint: bool, shadowed: Vec<(usize, usize)>, order_preserving: bool, pure_guards: bool }`.

##### [MODIFY] [`crates/rheo-reason/src/cegis.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/cegis.rs)
Plug Table Inversion into the **existing S4.2 `cegis` contract** (zero fifth pipeline):
- Extend `Certificate` with `TableFold(TableFoldWitness)` carrying:
  - `cluster_count`, `rows_total`, `params_per_cluster`, `distinctions_before`, `distinctions_after`, `obligations: TableObligations`, and `template_hashes`.
- `Certificate::verify` replays LGG reconstruction (`apply(template, row.bindings) == arm.body`) for every row and checks `delta_r_dist > 0` without re-running clustering.
- Extend `CostDelta` / `Measure` to report `distinctions_before` (total arm skeletons) → `distinctions_after` (templates + distinct param cols) alongside **post-formatter net line delta**.

---

#### Component 3: Thin Rust Adapter AST Lens, Census & Emitter (`crates/rheo-rust`)

##### [MODIFY] [`crates/rheo-rust/src/core_ast.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/core_ast.rs)
Add `match_arms(source: &str, name: &str) -> Result<Vec<MatchSite>, String>` using existing `tree-sitter-rust`:
- Lowers `match expr { pat => body, ... }` statements into `Vec<ArmIR>`:
  - Maps string/int/char/path patterns to `Atom::Lit` (`literal_pattern = true`), wildcard/binding/struct patterns to `App`/`Atom::Var` (`literal_pattern = false`).
  - Lowers arm body statements (assignments, `Some(...)`, `?.clone()`, `+=`, `return`, struct/enum constructors, method calls) into structured `CoreIR` (`Seq`, `App`, `Let`, `Atom`) — **never** flattening the whole arm into one opaque `Atom::Lit`!

##### [MODIFY] [`crates/rheo-rust/src/census.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs)
Add Phase 0 read-only `table_inversion_census(root: &Path) -> TableCensusReport`:
- Scans all non-test Rust `match` blocks (≥6 arms) across `root`.
- Runs `match_arms` → `anti_unify::cluster_arms` → `Complex` disjointness check.
- Prints per-site report: `file:fn`, `match_lines`, `arms`, `clusters`, `clustered_arms`, `delta_r_dist_bps`, `projected_lines_after`, `projected_reduction_pct`, and refusal cause for rejected sites.
- **Stop-loss gate:** verifies `rheo-read.rs:parse_args` projects ≥25% reduction AND `code_eval.rs:1288` / `synth_body.rs:2892` emit 0 vacuous clusters.

##### [NEW] `crates/rheo-rust/src/table_fold_emit.rs` (Phase 1 — only after Phase 0 passes!)
Thin Rust syntax emitter for certified `TableFold` proposals:
- **Form 1 (Pure / Single-State Table):** emits `const <NAME>_TABLE: &[(&str, ...)] = &[...];` + 5-line lookup when arms are pure values/constructors.
- **Form 2 (Local-Slot Parametric Helper):** emits one local `fn` / closure helper for each uniform side-effect cluster (e.g. `take_arg(&args, &mut index, msg)`) and rewrites each clustered arm to a single call line, keeping Rust borrow-checking 100% sound.
- Formats emitted Rust with `rustfmt` **before** evaluating `net_lines < 0`.
- Drives `rheo-rust`'s existing `DifferentialOracle` (`crates/rheo-rust/src/oracle.rs`) with an **exhaustive per-row grid** + **4 seeded mutant classes** (drop row, mutate row literal/message, swap adjacent non-disjoint rows, drop fallback arm), requiring `mutants_killed == mutants_total` for `OracleVerdict::Live`.

---

#### Component 4: Honest Natural-Prose Upgrade — Enthymeme Abduction ($\Delta$) (`crates/rheo-reason`, `crates/rheo-read`)

##### [MODIFY] [`crates/rheo-reason/src/abduction.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/abduction.rs) & [`crates/rheo-read/src/query/consistency.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/query/consistency.rs)
- When a document asserts a conclusion marker (`Therefore Q`, `This implies Q`, `So Q`) following premise `P`, and deduction (`⊓`) returns `Unknown` (no stated rule bridges `P` to `Q`), invoke `abduction` ($\Delta$) to emit a typed `EnthymemeGap { premise_span, conclusion_span, missing_bridge: String, tier: Tier::Hypothesized }`.
- **Hard invariant:** `EnthymemeGap` is an **audit finding**, NEVER an admitted fact and NEVER a compaction cut (`UDR` remains strictly `0`).

---

### Verification Plan

#### Phase 0 Gate (Read-Only Census & Stop-Loss)
```bash
cargo test -p rheo-reason --lib anti_unify
cargo test -p rheo-rust --test table_inversion_census -- --nocapture
```
- **Pass criteria:**
  1. `rheo-read.rs:parse_args` (401 LOC, 61 arms) clusters ≥45 arms into ≤3 non-vacuous templates with `ΔR_dist > 0` and ≥25% projected post-`rustfmt` reduction.
  2. Negative controls (`code_eval.rs:1288`, `synth_body.rs:2892`) produce **0** vacuous/net-negative clusters.
  3. Across `crates/`, at least **3 distinct real production modules/functions** cross the ≥25% projected reduction bar (if fewer than 3, trigger stop-loss and report exact numbers before writing emitters).

#### Phase 1 Gate (Certified End-to-End Slice + Live Mutant Kill)
```bash
cargo test -p rheo-rust --test table_fold_apply -- --nocapture
cargo test -p rheo-read --bin rheo-read
RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh
cargo clippy --workspace --all-targets
```
- **Pass criteria:**
  1. `rheo-read.rs:parse_args` rewrites cleanly via the S4.2 `cegis` driver, passes `rustfmt`, achieves **≥25% measured post-`rustfmt` net LOC reduction** on the function (target: ~401 → ≤175 LOC), passes `rheo` re-read exactness, and kills **100% of seeded mutants** (`OracleVerdict::Live`) on the compiled differential oracle.
  2. A **second real site** (separate file/crate in `rheo-llm` or a pinned public Rust crate) passes the exact same code path with zero site-specific branches in `rheo-reason`.
  3. **Tamper test:** mutating any row in `TableFoldWitness` causes `Certificate::verify` to fail.
  4. **Enthymeme abduction test:** on D1 close-miss fixtures (e.g., B10/B23 from *The Undivided Universe*), `consistency` emits typed `EnthymemeGap` (`Unknown` / `Hypothesized`) with both spans, **0 cuts**, and **UDR = 0**, while `claim-combined.md` stays at **41.9%, UDR = 0**.
  5. **Clean-checkout gate (Rule 14):** `RHEO_REQUIRE_INPUTS=1` workspace test suite + `cargo clippy --workspace --all-targets` with **0 warnings**.

### Falsifiers (What Overturns This Plan)
1. **Census falsifier (Phase 0 stop-loss):** Fewer than 3 real production dispatchers across `rheo-llm` (and pinned public OSS holdouts) clear ≥25% post-formatter reduction with `ΔR_dist > 0`.
2. **Soundness falsifier:** Any emitted rewrite fails `rustfmt`, grows in LOC after formatting, reorders a side-effecting non-disjoint arm, or returns `Live` with a surviving mutant.
3. **Ontology falsifier:** `TableFold` requires a second IR or bypasses `cegis` / `Complex` / `DifferentialOracle`.
4. **Prose falsifier:** Any `EnthymemeGap` is promoted to `Observed` or licenses a cut (`UDR > 0`), or `claim-combined.md` drops below 41.9%.
