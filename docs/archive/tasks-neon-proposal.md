# Tasks Proposal — Toward a True Super-Intelligent Unification Reasoner & Super-Compiler

**Date:** 2026-12-04  
**Method:** Dialectical review per [`docs/brainstorming.md`](./docs/brainstorming.md) over [`docs/whitepaper.md`](./docs/whitepaper.md), [`docs/philosophy.md`](./docs/philosophy.md), [`tasks.md`](./tasks.md), and direct inspection of `HEAD` (`f838f17b`, gate 697).  
**Target:** Proposed architectural pivot and drop-in task ladder for [`tasks.md`](./tasks.md) — **zero LLM/transformer in the answer path**, CPU-only, provenance-native, checkable.

---

# Part I — Dialectical Meeting (`docs/brainstorming.md`)

> *Per [`docs/brainstorming.md`](./docs/brainstorming.md) Rule 1: John Carmack, Basil Hiley, and Data are labelled reconstructions of their documented engineering, ontological, and epistemic priors — not quotations of real people.*

## Question

Why has `rheo-llm` reached **82,000+ lines** across its engine, adapters, and prose reader — and **4,628 lines (301 KB)** in [`docs/whitepaper.md`](./docs/whitepaper.md) — while remaining at **0.68% code operation coverage** (`30/4394`), **0.71% prose deductive core** (*The Undivided Universe*), and **0.137–0.176 fresh-wording contradiction recall**; and what exact architectural pivot in [`tasks.md`](./tasks.md) turns Rheo from a hand-coded rule catalog into a **domain-adaptive, unification-driven super-intelligent reasoner and super-compiler** over both prose and code without using an LLM or transformer?

## Evidence

Measured directly against `HEAD` (`f838f17b`, gate 697: **696 tests, 283 binaries, exit 0, clippy 0**):

### 1. The Split-Brain Engine (Code Audit)

| Subsystem | Files | Lines | Calls `Knowledge` / `Complex` / `ProofGraph` / `FoldView` / `Table` / `Trace`? |
|---|---:|---:|---|
| **Symbolic Datalog Core** (`complex.rs`, `reason.rs`, `proof.rs`, `compaction.rs`, `fold.rs`, `term.rs`, `refine.rs`, `table.rs`, `trace.rs`) | 9 | **6,356** | **IS** the formal engine |
| **Code/Prose Spec, IR, Optimizer, Contracts** (`spec.rs` 7,804L, `optimize.rs` 5,187L, `synth_body.rs` 4,250L, `contract.rs` 3,634L, `code_eval.rs` 2,394L, `code_source.rs` 2,311L, `sequence.rs` 2,045L, `block.rs` 1,462L) | 8 | **29,087** | **0 calls** to `Knowledge`/`Complex`/`ProofGraph`/`FoldView`/`Table`/`Trace`; **`SpannedTerm` called 2 times** (`spec.rs:4289, 4682`); `refine::*` called 2 times (`optimize.rs:2384, 2541`) |
| **Prose Reader Core** (`crates/rheo-read/src/ops.rs`) | 1 | **5,453** | **0 calls** to `Knowledge`/`Complex`/`ProofGraph`/`Table`/`Trace` |
| **Language Adapters** (`rheo-rust` 10,248L, `rheo-ts` 8,579L, `rheo-py` 4,957L) | 10 | **23,784** | Despite Decision [`0163`](./docs/decisions/0163-one-adaptation-fold.md) ("thin tables"), three adapters total **23.8K lines** |
| **Authoritative Whitepaper & Standing Rules** (`docs/whitepaper.md` 4,628L, `AGENTS.md` 1,799L / 153 rules) | 2 | **6,427** | Linearly growing catalog of per-case prose/code laws |

### 2. Variant Explosion & String-Held IR (`crates/rheo-reason/src/synth_body.rs:798-1021`)

`pub enum Body` has grown to **32 variants** holding raw `String` expressions (`condition: String`, `value: String`, `tail: Option<String>`), including domain- and benchmark-specific leaf shapes baked into the core engine enum:
- Ad-hoc leaves: `LastSegment`, `PathTail`, `GuardedJoin`, `JsonPairs`, `EmptyDefault`, `Utf8Slice`, `WriteBackwards`, `Scan`, `DigitCount`, `QuotientRemainder`.
- Fragmented families: **4** join variants (`Join`, `ListJoin`, `Render`, `FilterJoin`), **4** accumulation variants (`Fold`, `FoldBy`, `Reduce`, `LoopThen`), **3** conditional variants (`Guards`, `ValueReturn`, `ValueDispatch`), **3** sequence variants (`Sequence`, `SequenceBody`, `Restate`).
- Meanwhile, `optimize.rs` (5,187L) implements `sort_then_first`, `argmin_loop`, `rescan_to_histogram`, and `fused_sums` as **Rust-only source-text line splicers**, bypassing `Body`/`Spec` and adapters completely.

### 3. Measured Intelligence Boundaries (`tasks.md`, `tasks.md`, `2026-12-04-*.md`)

| Metric | Current Measured Reality | Why It Plateaus |
|---|---|---|
| One-order code coverage (`op_coverage`) | **30 / 4,394 (0.68%)** on `rheo`; **6 / 1,865 (0.32%)** on `dzog3d`; **124 / 880 (14.09%)** on `tmpagent` | Only bodies matching the 32 hand-coded `Body` shapes enter the IR; the rest fall into `quote`/`sequence`/`loop`. |
| Semantic guide↔body frontier (`condense ./`) | **0 checked operations**, 14 derived compositions, **19 body-only laws**, 17 body gaps, **1 claim finding**, 16 quote/empty | Guide prose states architectural laws; code implements multi-function dataflows. Matching backticked names to single-function guards misses whole-program semantics. |
| Lossless distinction reduction (`R_dist`) | **0.00%** on `rheo-reason`/`dzog3d`; **~6%** on `dzoglang2d`; **0.71%** on *The Undivided Universe* | Engine only collapses *exact* `Body::key()` duplicates or pure forwarders; it cannot discover *parametric* shared laws (like `ProofGraph` + `OverlayProofs` → `ProofGraph<base>`, `-203` lines, which a human had to notice by hand in `12.6`). |
| Fresh-wording prose reasoning | **7 / 51 (0.137)** held-out contradiction recall (`0.875` precision); **0.71%** deductive core on *Undivided* | Surface string heuristics in `ops.rs` cannot unify paraphrases, compose definitions with conditional/modal rules, or induce higher rules from repeated ground facts. |
| Algorithmic synthesis / optimization | **2** derived algorithms (`rescan_to_histogram`, `fused_sums`) + `sort_then_first` | Each algorithmic law is ~160–250 lines of brittle Rust string splicing in `optimize.rs`, not a declarative equational axiom + Datalog proof obligation. |

## Constraints

What **must not** change:
1. **No LLM / no transformer / no learned weights in the answer path.** External models may propose offline behind a checked gate, never decide truth or emit unverified code.
2. **One complex, one algebra, one ledger.** CPU-only; `rheo-algebra` (`../dzog3d`) stays strictly read-only; no `wgpu`/`bevy`.
3. **Form, not magnitude.** Repetition never upgrades truth; `Observed` never downgrades; `Unknown` abstains with a named reason; `wrong == 0`.
4. **Every cut and every rewrite carries a checkable witness.** `.rheom` verifies offline; code rewrites require `Pi(render(B_irred)) == Pi(A)` plus a **100% live mutant-kill oracle** (`UnknownWeakOracle` refuses).
5. **Language and domain neutrality (Rule 13, Decision `0163`).** Laws live in the engine; adapters own syntax tables and AST lowering/emission only.
6. **Clean-checkout gate (Rule 14).** Every stage lands incrementally with red-before/green-after tests and zero clippy warnings.

---

## Voices

### John Carmack — the builder

**Position.** Look at the file sizes before talking about "super-intelligence." You have a **6,356-line** formal engine (`complex.rs`, `reason.rs`, `proof.rs`, `table.rs`, `trace.rs`, `refine.rs`) that is fast, tested, and **completely unused** by **34,500 lines** of string parsers and text splicers (`spec.rs`, `optimize.rs`, `synth_body.rs`, `contract.rs`, `ops.rs`), plus **23,800 lines** of adapters that were supposed to be thin tables. Adding 20 more `Body` variants (`WriteBackwards`, `JsonPairs`, `PathTail`) and 10 more 200-line string splicers in `optimize.rs` is not scaling toward general intelligence — it is an $O(N)$ death march where every new program idiom requires hand-coding a new compiler pass in Rust. **Delete before you build.** Replace the 32-variant string-held `Body` with a tiny, orthogonal **8-primitive algebraic IR (`CoreIR`)** backed by real AST lowering (`tree-sitter` is already in `rheo-ts`; add `tree-sitter-rust` / `tree-sitter-python` in the adapters, keeping `rheo-reason` dependency-free). Then replace `optimize.rs`'s string splicers with **one ~500-line proof-producing congruence/e-graph engine** inside `rheo-reason` that runs declarative rewrite axioms with fuel caps and Pareto `ResourceProfile` extraction. Measure wall-time, binary size, and **net lines deleted** from `rheo-reason` at every stage.

**Cost.** High upfront discipline: refactoring `Body` and retiring `optimize.rs` text splicers touches the `round_trip` corpus and `paired_spec`, so it must run behind a strict dual-path ratchet until the new IR matches `wrong = 0` and strictly beats the old coverage.

**Falsifier.** If the 8-primitive `CoreIR` + congruence rewriter cannot reproduce all 16 `paired_spec` rows plus `sort_then_first`, `rescan_to_histogram`, and `fused_sums` with **fewer lines, equal or faster p95, and zero new Rust-only splicers**, delete it.

### Basil Hiley — the process physicist

**Position.** The whitepaper proclaims *"One complex, two projections, one order, one ledger,"* yet the repository has quietly succumbed to **Cartesian atomism**. You separated **truth** (the Datalog complex of facts, rules, and intervals) from **equivalence** (how two expressions or processes are different explicate shadows of one implicate operation) and **generalization** (how many scattered instances fold into one invariant law). Look at why humans and LLMs overcomplexify code and prose: they work exclusively in the *explicate order* — writing separate branches, separate helper copies, and separate prose paragraphs for every local case — instead of ascending to the *implicate invariant* from which those cases unfold!

In mathematics, there is one exact triad of dual operators on a single relational-algebraic complex:
1. **Unification (Meet / Deduction — Datalog):** unfolds consequences from laws (`Law + Context ⊢ Instance`) and proves side conditions (purity, scope, intervals, contracts, contradictions).
2. **Equivalence (Congruence / Implicate Superposition — Relational E-Graph):** holds all lawful explicate realizations of an operation enfolded in one equivalence class (`SortThenFirst ≡ SingleScanMin`, `TwoPass ≡ FusedOnePass`, `ForLoop ≡ Reduce`, `ActiveVoice ≡ PassiveVoice`), with Pareto extraction acting as the **observer projection** to the optimal explicate form.
3. **Anti-Unification (Join / Law Discovery — Plotkin LGG):** the exact dual of unification! Given $k$ explicate instances (e.g., `ProofGraph` and `OverlayProofs`, or 3 JSON writers, or 10 repetitive spec paragraphs), anti-unification ascends to their **Least General Generalization** — the single highest common law — and factors the whole into **1 law + $k$ minimal distinctions**!

That triad is not three bolt-on tools. It is **one algebraic process**: Deduction unfolds, Equivalence relates shadow manifolds, and Anti-Unification enfolds back to the minimal generating basis. Prose and code are literally two projections of that exact same triad.

**Cost.** If congruence rules fire without Datalog side-conditions, or if anti-unification invents laws that over-generalize beyond attested evidence, the formalism will replace reality instead of preserving it.

**Falsifier.** A law discovered by anti-unification or a rewrite in the e-graph that only makes sense for one language or only for code (no paired prose projection), or that loses a real distinction to chase a shorter surface string.

### Data — the grounded android

**Position.** Both proposals identify a genuine structural failure, which the repository's own numbers confirm: **0** calls to `Knowledge` in 29,087 lines of code/spec modules, **0.68%** operation coverage, **0** checked guide-to-operation laws in `condense ./`, and **0.137** recall on fresh-wording prose contradictions. However, I must enter **three strict epistemic objections** before any task is accepted:

1. **Anti-unification produces *hypotheses*, never *truth*.** If Rheo observes three facts `adapter(rust) ∧ owns_syntax(rust)`, `adapter(ts) ∧ owns_syntax(ts)`, `adapter(py) ∧ owns_syntax(py)` and induces `owns_syntax(?x) :- adapter(?x)`, that induced rule is **`Tier::Hypothesized`**, NOT `Observed`. In prose, promoting an induced generalization without an explicit closed-world check or user/source attestation is **confabulation** — the exact failure mode of an LLM. In code, factoring two functions `f` and `g` via anti-unification is sound **only** when substituting the extracted generic `h(p)` reproduces `f` and `g` extensionally and **100% of seeded behavioral mutants die** under a live test oracle (`UnknownWeakOracle` must refuse, as proven on `dzog3d::mean_iou`).
2. **Domain adaptation cannot rely on unattested lexical guessing.** To adapt across arbitrary domains (graphics, compilers, biology, finance, law) without an LLM, Rheo must **bootstrap a `DomainPack` strictly from the domain's own source artifacts** — its type definitions, trait/interface laws, doc glossaries, uniqueness/partition sentences, and property-tested algebraic invariants — with every admitted axiom carrying a source span or executable test witness. Anything unattested stays `Unknown`.
3. **The "condense code from its whitepaper" dream has an empirical prerequisite.** Gate 697 measured that `docs/whitepaper.md` itself is mostly design prose, yielding **0 claim laws** against `rheo`'s own code. Super-compilation from prose+code will succeed only when Rheo checks **whole-program relational invariants** (imports, call-graph effects, type/dataflow contracts, finite decision tables, algebraic specs) — NOT single-sentence surface heuristics.

**Falsifier.** Any induced law promoted to `Observed` without source attestation or exhaustive proof; any code condensation accepted with `<100%` mutant kill rate; any domain adaptation that falls back to string similarity or embedding proximity.

---

## Dialectic (Collision)

### Where they agree
1. **The current trajectory has hit a wall.** Adding variant #33 to `Body`, parser #200 to `spec.rs`, and text-splicer #5 to `optimize.rs` can never produce general intelligence or domain adaptability. It builds a larger monument to the exact "divide-and-conquer" sprawl the Dream rejects.
2. **The Datalog engine must become the actual brain of code and prose reasoning**, not an isolated `.rhl` demo sitting beside 34K lines of string manipulation.
3. **Every condensation must be measured by the Irreducible Distinction Tuple (D7)** + **4-Tuple Super-Compiler Measure (Rule 139)** — never raw line count, and always gated by invariance + live mutant-killing tests.

### Where they collide — and what settles it

1. **Collision A — E-Graphs (`egg`) vs. Decision `0001` ("No second execution model"):**
   - *Carmack & Data* cite Decision [`0001`](./docs/decisions/0001-logic-and-tooling.md): *"egg preserves equality, not truth; do not add a second execution model."*
   - *Hiley* counters: Decision `0001` rejected replacing *Datalog deduction* with a standalone e-graph! A **Relational E-Graph (Egglog architecture: Datalog + Congruence Closure in ONE fixpoint loop)** is NOT a second execution model — congruence closure *is* just Datalog extended with functional dependencies + union-find on canonical term IDs (which `rheo-reason` **already has** in `aliases.rs::TermAliases`!).
   - *Resolution (settled by evidence):* Implement **proof-producing congruence closure + bounded equational rewriting natively inside `rheo-reason`** (zero new external crate dependencies — pure Rust, ~500 lines, reusing `ProofGraph` / `evidence::Ledger` and `TermAliases`-style union-find!), where every rewrite rule is a **Horn-guarded equation** (`LHS = RHS :- dlog_obligations(...)`). One fixpoint, one proof DAG, one ledger!

2. **Collision B — Anti-Unification in Prose vs. Confabulation:**
   - *Hiley* wants Rheo to compress prose by inducing higher universal laws (`P(?x) :- Q(?x)`).
   - *Data* blocks: in open-world prose, inducing a universal law from 3 examples is induction, not deduction — it can silently invent false claims about a 4th unseen entity!
   - *Resolution:* Split Anti-Unification into **two strictly typed outcomes**:
     - **Lossless Parametric Factoring (Exact — `Observed`/`Inferred`):** Factoring a set of repeated *explicit* structures over a **finite declared domain** (e.g., a 10-row matrix of sentences "Rust adapter owns syntax, TS adapter owns syntax, ..." → `∀x ∈ {Rust, TS, Py}: owns_syntax(x)` with zero semantic widening, OR refactoring $k$ code functions into 1 generic function + $k$ call sites). **Zero generalization risk; 100% invariance-preserving!**
     - **Inductive Law Proposal (`Tier::Hypothesized` — Never Auto-Admitted):** Proposing an open-world universal law (`∀?x: adapter(?x) → owns_syntax(?x)`) or a new algebraic law (e.g. "this domain operator looks associative") — strictly labelled `Hypothesized`, accompanied by **counterexample search** across the complex and **test-oracle / user-approval discharge** before promotion!

3. **Collision C — Scope of Code Super-Compilation (Rewrite vs. Re-Synthesize from Goal):**
   - *Carmack* warns against boiling the ocean with general Turing-complete program synthesis ("you will build a slow, brittle academic toy that times out on 10 lines of Rust").
   - *Hiley & the Dream* insist that local algebraic rewrites alone cannot condense a 200-line LLM-bloated state machine or hand-rolled join into a 20-line optimal law.
   - *Resolution:* **Targeted Deductive Synthesis over Decidable Sub-Theories Rheo ALREADY Owns!** Do not build unbounded search. Connect the **four exact, terminating decision/synthesis engines already inside the workspace** directly to `CoreIR`:
     1. **Finite Decision Logic (`table.rs`)**: Extract any messy nested `if`/`match`/guard cascade over finite predicates into a truth `Table` → synthesize the **provably minimal-check decision tree**!
     2. **Collection & Loop Algebra (`CoreIR` + Relational E-Graph)**: Bird-Meertens / Catamorphism-Hylomorphism fusion, deforestation, `sort_then_first → argmin`, `rescan → histogram`, `two_pass → fused_pass`, `nested_contains → hash_probe`!
     3. **Relational / Query Logic (`reason.rs` Datalog)**: Lower multi-loop relational filtering/joining code into Datalog/relational algebra → join-order & unit-propagation optimization!
     4. **Numeric / Resource Constraints (`rheo-math` Exact MILP + `BigRational`)**: Simplify affine bounds, prove infeasible/dead branches (`x > 10 && x < 5`), and synthesize exact constraint checks!

---

## Critique (What All Three Voices Almost Missed)

1. **Unexamined assumption in `docs/whitepaper.md`:** The whitepaper's §4 ("function-free v0.1: constants and variables only, no nested terms") is the **exact reason** `spec.rs`, `synth_body.rs`, and `block.rs` evolved as a disconnected shadow universe! You cannot represent programs, arithmetic, lambdas, or compositional prose clauses without **structured terms** (`Term::App`), so the engine's Datalog core stayed trapped in flat ground atoms while 34K lines of ad-hoc string IR grew outside it. **Fix:** Keep Datalog *rules* terminating (bounded term depth / stratified constructors / fuel-capped congruence classes — exactly like Egglog's semi-naive relational e-matching), so structured `CoreIR` terms live *inside* the `Complex` without sacrificing decidability or proof certificates!
2. **Unexamined assumption in the Dream:** *"Condense code from its documentation/whitepaper"* fails if treated as English-to-Rust translation of prose essays. Real whitepapers state **invariants, domain ontologies, and architectural laws**; real test suites state **extensional I/O contracts**; real source code states **operational mechanisms**. Super-intelligence happens at the **three-way intersection** (`Whitepaper Laws ∩ Code Dataflow/IR ∩ Executable Oracle`):
   - Whitepaper/docs supply **domain laws, invariants, and architectural constraints** (and flag where code violates them).
   - Code supplies **concrete mechanisms** (which E-Graph + Anti-Unification fold into the minimal orthogonal basis).
   - Executable tests + differential/property fuzzing supply the **ground-truth behavioral oracle** (killing weak/broken rewrites).
3. **The Ultimate Blind Spot — Rheo Never Eats Its Own Overcomplexity:** Rheo's own `docs/whitepaper.md` (4,628 lines), `synth_body.rs` (32 `Body` variants), and `rheo-rust`/`rheo-ts`/`rheo-py` (23.8K lines) are the **single best non-synthetic bloated codebase + whitepaper pair on this machine**. If our super-intelligence ladder cannot measurably collapse Rheo's own `Body` sprawl, `optimize.rs` splicers, and whitepaper redundancy, it has no business claiming generality on other domains!

---

## Decision

**ACCEPT a fundamental architectural pivot in [`tasks.md`](./tasks.md):**

Move from **incremental hand-coded `Body` variants & surface string rules** to **ONE Unified Relational-Equational-Inductive Complex** built in **6 gated stages (`S0`–`S5`)**:

1. **`S0` — Unified `CoreIR` & Relational Program/Prose Lowering:** Collapse the 32-variant string-held `Body` + `Block` split into an **8-primitive algebraic `CoreIR`** and lower **both** code (via real ASTs in thin adapters) and prose clauses directly into **ONE `Complex`** (facts + spans + typed terms).
2. **`S1` — Proof-Producing Relational E-Graph inside `rheo-reason`:** Native, dependency-free, fuel-bounded congruence closure + Horn-guarded equational rewrite rules (`LHS = RHS :- dlog_obligations`) + Pareto `ResourceProfile` extraction + 100% Live Mutant-Kill Oracle. **Retires `optimize.rs`'s imperative text splicers.**
3. **`S2` — Plotkin Anti-Unification (LGG) & Higher-Law Discovery (Code & Prose):** Unify the dual of unification! Discover parametric abstractions across code (`CoreIR`/E-graph LGG — Stitch/Babble style) and universal/table-factored laws across prose (Horn-clause LGG + finite-domain lossless factoring + `Hypothesized` rule induction with counterexample check).
4. **`S3` — Self-Bootstrapping Domain Packs & Compositional Prose Semantics:** Replace hand-coded English/domain heuristics with a provenance-checked `DomainPack` compiler that extracts a domain's own ontology (types, definitions, exclusives, functional relations, algebraic operator laws verified by property probes or doc spans) + compositional clause/quantifier/conditional projection so Rheo adapts to **any** domain without weights.
5. **`S4` — Whole-Project Whitepaper↔Code Goal Super-Compiler:** Join whitepaper architectural invariants, whole-program Datalog effect/contract propagation, and the **four decidable synthesis engines** (`table.rs` decision-tree minimization, `CoreIR` E-graph fusion/deforestation, Datalog relational optimization, `rheo-math` affine/MILP simplification) behind a unified Differential + Mutant-Kill Oracle (`CEGIS` without an LLM).
6. **`S5` — Self-Hosting Gödel Capstone:** Run Rheo on **its own 53K-line engine and 301 KB whitepaper** — plus 5 external Denominator B bloated codebases and 2 real normative RFC/spec corpora — proving measurable Distinction Reduction ($R_{\text{dist}}$), Algorithmic Resource Dominance, and Whitepaper↔Code alignment with `wrong = 0`.

---

## Recorded Losers (Do NOT Build — Delete or Park)

1. **Adding more ad-hoc leaf variants to `synth_body::Body`** (`LastSegment`, `PathTail`, `JsonPairs`, `WriteBackwards`, etc.) — **LOSER.** Every leaf idiom must be expressed as a composition of the 8 `CoreIR` primitives (or a `DomainPack` definition), never a new engine enum arm.
2. **Adding more imperative Rust text-line splicers to `optimize.rs`** — **LOSER.** Every new optimization (including `4.20 two_pass_same_collection` and `4.18 identical_arms`) MUST be a declarative Horn-guarded equation in `S1`, never a 200-line string matcher.
3. **Chasing `dzog3d`'s 544 nested 3D physics/voxel loops with ad-hoc loop string parsers** — **LOSER** (already falsified in `2026-12-04-super-compiler-neon-plan.md`: max lift 0.3% → 1.5%, 0 rewrites).
4. **Bolting on an external opaque `egg` / SMT / LLM solver as the answer authority** — **LOSER.** External SMT/Prolog remain differential test oracles only; congruence closure, anti-unification, and Datalog obligations live natively in `rheo-reason` with full span/proof certificates.
5. **Unbounded Turing-complete program synthesis / neural code generation** — **LOSER.** Synthesis stays strictly within terminating, verifiable sub-theories (e-graph equational refinement, `table.rs` decision trees, anti-unification refactoring, Datalog/MILP).
6. **Promoting open-world induced prose rules to `Observed` without attestation** — **LOSER.** Induced rules are `Tier::Hypothesized` until discharged; only lossless finite-domain factoring and source-attested rules enter the deductive core.
7. **Expanding hand-crafted English surface regexes in `rheo-read/src/ops.rs` (5,453 lines)** — **LOSER.** Invest in compositional clause/quantifier/conditional projection + optional pinned UD structural sidecar (`--with-parser`, hash-verified, gate-admitted) rather than case-by-case English string patches.

---

# Part II — Surgical Review & Required Amendments to [`docs/whitepaper.md`](./docs/whitepaper.md)

Per [`AGENTS.md`](./AGENTS.md) (*"If code and the whitepaper disagree, fix the whitepaper first"*), the whitepaper needs **five targeted structural amendments** — and should itself be compacted by moving ~3,000 lines of per-case implementation rules into a concise law table (a direct deliverable of `S5`):

| Whitepaper Section | Current Limit / Drift | Required Amendment |
|---|---|---|
| **§2 One complex** ([L119–149](./docs/whitepaper.md#L119-L149)) | Defines `C = (T, F, R, ∂)` with flat 0-cell constants only; `Spec`/`Body` lives outside `C`. | Extend `C = (T, F, E, R, ∂)` where **0-cells** include bounded structured `CoreIR` terms (`Term::App`), **`E`** is the congruence equivalence relation (e-classes) over terms with proof-carrying rewrite edges, and **2-cells `R`** include both **Deductive Horn Steps** (unification/meet) and **Equational / Inductive Factoring Steps** (congruence & anti-unification/join). |
| **§4 The fragment** ([L177–225](./docs/whitepaper.md#L177-L225)) | Forbids structured terms and equality axioms outright in v0.1, forcing all code/prose IR out of the engine into string-matching modules. | Keep **ground Datalog rules** range-restricted and terminating, while admitting **bounded-depth algebraic terms (`CoreIR`)** and **Horn-guarded equational laws** (`lhs = rhs :- obligations`) evaluated under a deterministic fuel/node cap (guaranteed termination, deterministic canonical hashes, checkable `.rheom` v4 certificates). |
| **§5 Why Datalog** ([L226–288](./docs/whitepaper.md#L226-L288)) | Treats Datalog and Equality Saturation (`egg`) as mutually exclusive ("preserves equality, not truth"). | Record the **Relational E-Graph (Egglog) synthesis**: Datalog decides **truth and side-condition obligations** (purity, types, intervals, aliasing, doc contracts); Congruence Closure decides **operational equivalence** (implicate superposition of realizations). One fixpoint, one proof DAG, zero external runtime. |
| **§8–9 Translator, Reader & Shared IR** ([L452–3611](./docs/whitepaper.md#L452-L3611)) | **3,150 lines** of accumulated single-case rules and 32 `Body` variants; `ops.rs` and `spec.rs` bypass the Datalog complex completely. | State the **8-Primitive `CoreIR`**, the **Anti-Unification (LGG) Law** (lossless parametric factoring vs. `Hypothesized` rule induction), the **DomainPack Bootstrapper** (source-attested domain schemas/laws), and the **Three-Way Project Complex** (`Whitepaper ⋈ Code ⋈ Live Oracle`). Move individual surface spellings to adapter tables (`0163`). |
| **§14 Non-goals** ([L4567–4575](./docs/whitepaper.md#L4567-L4575)) | Lists "function symbols; equality axioms" as flat non-goals without distinguishing unbounded Herbrand terms from bounded algebraic e-classes. | Narrow the non-goal to *"unbounded recursive function symbols, undecidable first-order equality, and unverified neural generation."* Bounded algebraic `CoreIR` terms, Horn-guarded congruence, and anti-unification are **core goals**. |

---

# Part III — The Unified Super-Intelligence Architecture

## One Relational-Equational-Inductive Complex

```mermaid
flowchart TB
    subgraph Surfaces ["Thin Adapters (Syntax & AST Lowering ONLY — Decision 0163)"]
        P["Prose Docs / Whitepapers / RFCs<br/>(Compositional Clause Reader + Optional Pinned UD)"]
        R["Rust Adapter<br/>(tree-sitter / AST ↔ CoreIR)"]
        T["TypeScript Adapter<br/>(tree-sitter ↔ CoreIR)"]
        Y["Python Adapter<br/>(tree-sitter ↔ CoreIR)"]
        O["Live Executable Oracles<br/>(Tests, Differential Grid, Mutant-Kill)"]
    end

    subgraph Core ["rheo-reason: ONE Complex C = (T, F, E, R, ∂) — CPU-only, Zero LLM"]
        IR["8-Primitive Algebraic CoreIR<br/>(Lit/Var, App, Let, Branch, Fold, Map/Filter, Effect, Call)<br/>+ Spans + Typed Schemas"]
        DL["1. DEDUCTION (Unification / Meet)<br/>Stratified Datalog + Intervals + Proof DAG<br/>Proves: Purity, Aliasing, Scope, Types,<br/>Doc↔Code Contracts, Contradictions"]
        EG["2. EQUIVALENCE (Congruence / Implicate Order)<br/>Proof-Producing Relational E-Graph<br/>Horn-Guarded Axioms: LHS = RHS :- Obligations<br/>(Fusion, Deforestation, ArgMin, Histogram, Table)"]
        AU["3. GENERALIZATION (Anti-Unification / Join)<br/>Plotkin LGG over E-Graph & Horn Clauses<br/>Discovers: Parametric Code Laws, Table-Driven<br/>Factoring, Candidate Prose Rules (Hypothesized)"]
        DP["4. DOMAIN PACK BOOTSTRAPPER<br/>Compiles Domain Definitions, Exclusives,<br/>Functional Keys & Verified Algebraic Laws"]
    end

    subgraph Synthesis ["5. DECIDABLE EXPLICATE PROJECTIONS (Checked Witnesses)"]
        EX["Pareto ResourceProfile Extractor<br/>(Optimal Code Realization)"]
        TB["Decision-Tree Synthesizer (table.rs)<br/>& Exact Numeric Solver (rheo-math)"]
        PR["Irreducible Prose / Doc Core Renderer<br/>(Axioms + Data Tables + Two-Span Receipts)"]
        CERT["Offline Verifier (.rheom v4 + LiveTest Ledger)"]
    end

    P & R & T & Y --> IR
    IR --> DL
    IR --> EG
    DP --> DL
    DP --> EG
    DL <-->|"Obligations proved ↔<br/>Equalities merged"| EG
    DL & EG --> AU
    AU -->|"R_dist > 0<br/>Lossless Factoring /<br/>Hypothesized Laws"| EG
    EG --> EX
    DL & EG --> TB
    DL & AU --> PR
    EX & TB & PR --> CERT
    O -->|"100% Mutant-Kill Gate<br/>(else UnknownWeakOracle)"| CERT
```

## Exact Prose ↔ Code Duality (How Every Prose Gain Translates 1-to-1 to Code)

Every super-intelligence primitive below operates on **both** projections simultaneously — zero prose-only hacks, zero code-only hacks:

| Mathematical Operator | Prose Projection (Docs, Specs, Whitepapers) | Code Projection (Rust, TS, Python, Any Language) | Invariance Gate |
|---|---|---|---|
| **1. Relational Lowering (`S0`)** | Claims, definitions, quantifiers, conditionals, modals, intervals, & entity aliases lowered to `Complex` facts + spans. | Types, call graph, CFG/SSA dataflow, effects, doc contracts, & `CoreIR` terms lowered to the *same* `Complex` facts + spans. | Canonical `state_hash` & lossless round-trip. |
| **2. Deduction / Unification (`S0`–`S1`)** | Chains `A is B` + `when B, must not C` ⇒ `A must not C`; detects contradictions & revision candidates across docs. | Propagates `pure`, `panics`, `allocates`, `order_unobserved`, `total_order` across whole-program call graph; flags whitepaper↔code violations with 2 spans. | `.rheom` proof verification; `wrong == 0`. |
| **3. Congruence / E-Graph (`S1`)** | Unifies paraphrases & syntactic alternations (active↔passive, `X means Y` definitional aliases, unit conversions, quantifier duals `No A is B ≡ Every A is not B`) into one canonical e-class. | Unifies imperative loops, iterator chains, `sort_then_first`, `rescan`, `two_pass`, `identical_arms` into one e-class; **Pareto-extracts** the asymptotically optimal realization (`O(n log n)→O(n)`, `O(Cn)→O(n+C)`). | Zero claim/number diff (prose); Differential + 100% Mutant-Kill + `Body::key()` equality (code). |
| **4. Anti-Unification / LGG (`S2`)** | Takes $N$ repetitive prose rules/paragraphs → factors into **1 universal law + 1 data table** (lossless on finite sets) or proposes a `Hypothesized` general rule (checked for 0 counterexamples). | Takes $k$ copy-pasted / "divide-and-conquer" functions (like `ProofGraph` vs `OverlayProofs`, or 5 CRUD handlers) → discovers the **single parametric abstraction / trait / table** (`R_dist > 0`). | Zero ledger diff (prose); live suite + 100% Mutant-Kill + `R_dist > 0` (code). |
| **5. Domain Bootstrapping (`S3`)** | Extracts domain definitions, exclusive partitions, functional nouns, & scoped rules from any new technical book/RFC/manual into a span-attested `DomainPack`. | Extracts domain traits/types, algebraic operator laws (identity, associativity, commutativity, idempotence — verified via doc spans or property probes), & API contracts into the *same* `DomainPack`. | Held-out domain transfer gate (`P = 1.0`, zero string-similarity fallback). |
| **6. Decidable Synthesis (`S4`)** | Synthesizes minimal, non-redundant specification tables & contradiction-free contract matrices from tangled policy prose. | Synthesizes provably minimal decision trees (`table.rs`), fused single-pass pipelines (`CoreIR`), optimal relational joins (`reason.rs`), and simplified exact numeric guards (`rheo-math`) directly from Spec + Whitepaper + Tests. | Frozen external acceptance suite + 100% Mutant-Kill + `Refinement::accepted()`. |

---

# Part IV — Drop-In Proposal for [`tasks.md`](./tasks.md)

## A. Disposition of Existing Open Items in [`tasks.md`](./tasks.md)

To keep [`tasks.md`](./tasks.md) sharp and prevent parallel backlogs from drifting, every current open item maps cleanly into the new ladder:

| Current `tasks.md` Item | Disposition | Exact Mapping |
|---|---|---|
| **D7** (Irreducible-basis measure) | **KEEP & ELEVATE** | Primary scorecard for all of `S0`–`S5` alongside the 4-tuple super-compiler measure (Rule 139). |
| **D5** (Real-world usage) | **KEEP (Priority 3)** | Operational polish after `S1`–`S2` prove the core pivot. |
| **P1.3, P1.4, P1.7, P1.10** (Post-state, quote/empty, domain lexicon, paired table) | **ABSORB into `S0` & `S3`** | `P1.3`/`P1.4` dissolve into `CoreIR` + relational lowering (`S0.1`–`S0.2`); `P1.7` becomes `DomainPack` (`S3.1`); `P1.10` becomes the `S1.3` paired equational table. |
| **P1.5** (TS/Python basis) | **ABSORB into `S0.3`** | Real AST→`CoreIR` lowering makes Rust, TS, and Python share one basis automatically instead of maintaining 23.8K lines of divergent readers. |
| **P1.6** (Read-only project cut proposal) | **UPGRADE into `S2.2` & `S4.3`** | Upgraded from duplicate-only cutting to **Anti-Unification Higher-Law Refactoring + E-Graph Algorithmic Cuts** on real Denominator B bloated repos. |
| **10.1, 10.5, 10.115** (Prose noun-phrase skip, contract pairs, closed factual corpus) | **ABSORB into `S0.4`, `S3.2`, `S4.1`** | `10.1` fixes claim hygiene in `S0.4`; `10.5` becomes whole-program Datalog contract conflict in `S4.1`; `10.115` becomes the real normative RFC/spec benchmark in `S3.2`. |
| **4.1, 4.18, 4.20** (Refusal tables, identical arms, two-pass fusion) | **UPGRADE into `S1.2`–`S1.3`** | Implemented as **3-line declarative Horn-guarded e-graph axioms** in `S1`, NOT 200-line Rust text splicers in `optimize.rs`! |
| **7.1** (Remove second tree `Body` vs `Block`) | **SUPERSEDED & COMPLETED by `S0.1`** | Both `Body` (32 variants) and `Block` collapse into ONE `CoreIR`. |
| **5.1, 6.1** (Fresh holdout, `mentions` falsifier) | **KEEP as guardrails under `S0`/`S3`** | Folded into the `S0.4`/`S3.3` verification gates. |
| **8-A8..A10, 9.0..9.7** (Ergonomics & Plantools) | **KEEP in Priority 3 (Deferred)** | Explicitly gated behind `S0`–`S2` so UI/harness work never starves the reasoning core. |
| **Priority 4 defects** (4 parser/terminator bugs) | **ABSORB into `S0.3`** | All 4 defects are artifacts of hand-rolled string slicing; real AST (`tree-sitter`) lowering eliminates the entire defect class at the root. |

---

## B. Proposed Construction Ladder (`S0` → `S5`)

### Stage S0 — Unify the Split Brain: 8-Primitive `CoreIR` & Relational Lowering

**Goal:** Eliminate the split between the 6.4K-line formal Datalog core and the 29K-line ad-hoc string IR. Lower both code and prose into **ONE `Complex`** over an orthogonal algebraic representation.

- [ ] **S0.1 Define the 8-Primitive Algebraic `CoreIR` (replaces 32-variant `Body` + `Block`).**
  - **Design:** In `crates/rheo-reason/src/core_ir.rs`, define a small, closed, span-carrying algebraic term language unifying `term.rs`, `block.rs`, and `synth_body.rs`:
    1. `Atom(Lit | Var | Place)` — constants, bound variables (de Bruijn / alpha-canonicalized in keys), and places (`x`, `x.f`, `x[i]`).
    2. `App(Op, Vec<CoreId>)` — pure algebraic/primitive operations (arithmetic, boolean, comparison, tuple/struct construct, field/index, closed string/option ops, opaque pure `Call`).
    3. `Let(Binder, CoreId, CoreId)` — scoped binding (carries surface declaration spelling metadata separately from semantic key).
    4. `Branch(Cond, Then, Else)` — unified total/partial conditional & pattern dispatch (`Guards`, `ValueReturn`, `ValueDispatch`, `When`, `Match` become projections of one `Branch` tree).
    5. `Fold { iter, init, acc, elem, step }` — universal catamorphism over collections/ranges (subsumes `Reduce`, `Fold`, `FoldBy`, `LoopThen`, `Quantify`, `First`, `FirstIndex`, `ArgMin`, `Join`, `Render`, `FilterJoin`, `Map`, `Filter` via standard algebraic definitions!).
    6. `Unfold { state, step }` / `Loop { cond, body }` — general bounded/imperative state transition when a loop is not yet proven to be a catamorphism.
    7. `Seq(Vec<CoreId>)` & `Effect(EffectKind, CoreId)` — explicit sequencing, mutation (`Store`/`Append`/`Drop`), `Return`, `Recover(Try/Catch)`, and opaque `Opaque(Span)` (for unprojected syntax, never silently dropped).
    8. `FnSpec { params, ret_type, pre, post, body }` — uniform callable/contract unit.
  - **Deletion target:** Collapse all 10 ad-hoc leaf variants (`LastSegment`, `PathTail`, `GuardedJoin`, `JsonPairs`, `EmptyDefault`, `Utf8Slice`, `WriteBackwards`, `Scan`, `DigitCount`, `QuotientRemainder`) into compositions of `CoreIR` or `DomainPack` definitions; eliminate the `Block` vs `Body` double-tree (`7.1`).
  - **Gate:** All **16/16** `paired_spec` rows lower to `CoreIR` with `CoreIR::key(prose) == CoreIR::key(code)` and `round_trip wrong == 0`.
  - **Falsifier:** A new language idiom requires adding a 9th primitive to `CoreIR` instead of composing the 8 primitives; or `CoreIR` stores unparsed compound expressions as raw `String`s.

- [ ] **S0.2 Lower Code & Prose into ONE `Complex` (Relational Facts + Proof DAG).**
  - **Design:** Add `crates/rheo-reason/src/project_complex.rs` so both a codebase (modules, functions, types, call edges, `CoreIR` node structure, effects, doc claims) and a document set (sentences, clauses, definitions, modals, intervals, quantities, citations) emit typed ground facts into **the exact same `Complex` (`Knowledge`)**.
  - **Immediate payoff:** Whole-program static facts (`calls(f, g)`, `mutates(f, p)`, `reads(f, v)`, `panics(f)`, `pure(f)`, `order_observed(f, coll)`, `doc_claims(f, pred, val)`) are computed by **15–30 lines of stratified `.rhl` Datalog rules** with `.rheom` proof certificates — replacing brittle ad-hoc traversals in `contract.rs` (3,634L) and `code_source.rs`!
  - **Paired prose+code gate:** One `.rhl` rule pack verifies BOTH a prose entailment chain (`A is B`, `when B, must not C` ⇒ `A must not C`) AND a code contract propagation (`calls(f, g)`, `panics(g)` ⇒ `panics(f)`) inside the same `Knowledge` instance with zero cross-domain leakage.
  - **Falsifier:** Code analysis or prose entailment bypasses `Knowledge::evaluate` with a parallel Rust graph walker.

- [ ] **S0.3 Real AST-to-`CoreIR` Lowering in Thin Adapters (Rust, TS, Python).**
  - **Design:** Keep `rheo-reason` dependency-free (`rheo-algebra` + `unicode-segmentation` only). In the adapter crates (`rheo-rust`, `rheo-ts`, `rheo-py`), lower real parse trees (`tree-sitter-rust`, `tree-sitter-typescript`, `tree-sitter-python` — `rheo-ts` already uses `tree-sitter`) directly into `CoreIR` + source-span tables.
  - **Fixes & deletion target:** Automatically closes all 4 open Priority 4 syntax/terminator defects (triple-quoted Python strings, Rust braced struct-literal `;`, statement terminators, expression-bodied arrows), unifies `P1.5` (TS/Python basis), and sets a ratchet to **cut adapter LOC by ≥40%** over `S0`–`S1` (from 23,784L toward thin tables per Decision `0163`).
  - **Gate:** Operation-bearing coverage (`op_coverage`, excluding trivial accessors) jumps from **0.68% → ≥25%** on `rheo-llm` and **≥35%** on `tmpagent` + a real TS and Python repo, with `wrong == 0` and 0 adapter-mechanism leaks (`adapter_ratchet`).
  - **Falsifier:** A syntactic corner case (nested block, comment, brace-literal, f-string) fails to round-trip or requires a regex workaround inside `rheo-reason`.

- [ ] **S0.4 Claim Hygiene & Unified Prose-Clause Lowering (`10.1` + Signed Claims).**
  - **Design:** Project prose declarative clauses (positive & negative polarity, quantifier `All`/`Some`/`None`, modality `Must`/`May`/`MustNot`, condition `When/If`, validity interval) directly into signed `Complex` facts + `CoreIR` predicates; refuse noun phrases as named `Skip` (`10.1`).
  - **Gate:** `prose_half` & 40-doc gold stay render-exact with 0 false contradictions; signed claims unify `polar verb`, `copula`, and `universal negative` under ONE Datalog representation.
  - **Falsifier:** A noun phrase enters as a claim, or a negated clause requires a separate sentence-scope code path outside `Complex`.

---

### Stage S1 — Proof-Producing Relational E-Graph (`Egglog`-Style) + Live Mutant-Kill Oracle

**Goal:** Replace 5,187 lines of imperative text-line splicers in `optimize.rs` with **ONE declarative, proof-producing congruence/e-graph engine** coupled directly to Datalog obligations inside `rheo-reason`.

- [ ] **S1.1 Native Proof-Producing Relational E-Graph (`crates/rheo-reason/src/egraph.rs`).**
  - **Design:** Pure-Rust, deterministic, fuel- and node-capped E-Graph (~500–700 lines, zero external crates) over `CoreIR` node IDs (`EClassId`), with:
    - **Congruence closure** (hash-consing + canonical union-find with explicit proof-forest edges so **every equivalence `A ≡ B` extracts a minimal equational proof chain** compatible with `evidence::Ledger` and `.rheom`!).
    - **Horn-Guarded Equational Axioms:** `RewriteRule { lhs: Pattern, rhs: Pattern, obligations: Vec<Atom>, span: Span }`. A rule fires **if and only if** the Datalog `Complex` proves every obligation in `obligations` (e.g., `pure(?f)`, `total_order(?k)`, `exact_int(?t)`, `order_unobserved(?xs)`, `associative(?op)`).
    - **Relational Feedback (Egglog loop):** Merging two e-classes updates canonical term IDs in `Complex`, unlocking further Datalog deductions (e.g., proving two differently-written guards equal unlocks dead-branch elimination!), iterating to a deterministic bounded fixpoint.
  - **Gate:** Deterministic hashes independent of insertion order; every extracted equivalence carries a verifiable step-by-step equational + Datalog proof; fuel cap guarantees termination on associative-commutative loops.
  - **Falsifier:** Any e-graph proof fails offline verification, non-deterministically depends on hash-map order, or fires an axiom without a Datalog-discharged obligation (e.g., reorders IEEE-754 floats or mutating calls).

- [ ] **S1.2 Core Algebraic & Algorithmic Axiom Library (Declarative, Language-Neutral).**
  - **Design:** Express algorithmic super-optimization as a small, inspectable table of **~25 proven equational axioms** over `CoreIR`, covering both code and prose:
    - *Catamorphism / Loop Fusion & Deforestation:* `map(f, map(g, xs)) = map(f∘g, xs)`, `filter(p, filter(q, xs)) = filter(p∧q, xs)`, `fold(op, id, map(f, xs)) = fold(op∘f, id, xs)`, **Banana-Split / Multi-Pass Fusion (`4.20` & `fused_sums`)**: `(fold(f, a, xs), fold(g, b, xs)) = fold((f,g), (a,b), xs)`.
    - *Asymptotic Reductions:* `first(sort_by(k, xs)) = argmin(k, xs)` (when `stable ∧ pure(k) ∧ total_order(k) ∧ order_unobserved(xs)`), **Per-Class Rescan → Histogram (`rescan_to_histogram`)**, **Nested `contains` → Indexed/Set Probe (`4.20`)** (when `hashable ∧ eq_total ∧ n_outer*n_inner` cost dominates).
    - *Control & Logic Reductions:* **Identical Arms (`4.18`)**: `branch(c, a, a) = a` (when `pure(c)`), **Dead Branch**: `branch(c, a, b) = a` (when Datalog/interval/MILP proves `c` holds), **Boolean & Quantifier Duals** (shared with prose!): `¬∃x. P(x) ≡ ∀x. ¬P(x)`, `No A is B ≡ Every A is not B`.
    - *Prose Equivalence Axioms:* Definitional unfolding (`X is_a Y` + `Y must_not Z` ⇒ `X must_not Z`), active↔passive voice normalization, exact dimensional unit canonicalization (`5 weeks + 3 days ≡ 38/7 weeks`).
  - **Deletion target:** Retire `optimize.rs`'s bespoke Rust text splicers for `sort_then_first`, `argmin_loop`, `fold_loops`, `rescan_to_histogram`, and `fused_sums` — target **-2,500+ net lines** deleted from `optimize.rs`!
  - **Gate:** Paired prose + Rust + TypeScript fixtures (`paired_spec` expands to **≥22 equal, 0 gaps**) prove every axiom operates identically across Rust, TS, Python, and prose; `choose_action`, `first`, `dzog3d::mean_iou` (shadow), and `combined_gate` all derive automatically from the E-graph with **>60% measured work/wall-time reduction at N=10,000**.
  - **Falsifier:** Any algorithmic rewrite bypasses `CoreIR` + `egraph.rs` via string splicing, or fires on `sort_unstable_by_key` / `f64` NaN / order-observed collections.

- [ ] **S1.3 Pareto `ResourceProfile` Extraction + Live Mutant-Kill Oracle (`OracleVerdict`).**
  - **Design:** Extract optimal realizations from each e-class via `refine::ResourceProfile` Pareto dominance (`passes`, `comparisons`, `allocs`, `extra_space`) plus canonical rank tie-breaking; gate every code emission with `OracleVerdict::Live` (**existing suite + deterministic differential equivalence grid + 100% seeded mutant kill** — otherwise refuse as `UnknownWeakOracle`, per Rule 139).
  - **Gate:** `dzog3d::mean_iou` basic test returns `UnknownWeakOracle` (refused); differential grid kills 100% of mutants and returns `Live` (accepted, 6.6× speedup verified).
  - **Falsifier:** A rewrite is accepted when any seeded behavioral mutant survives the test suite.

---

### Stage S2 — Plotkin Anti-Unification (LGG) & Higher-Law Discovery

**Goal:** Give Rheo the **mathematical dual of unification** so it can *actively discover* the hidden higher laws that humans and LLMs miss when they "divide and conquer."

- [ ] **S2.1 Core Anti-Unification Engine over `CoreIR` & Horn Clauses (`crates/rheo-reason/src/anti_unify.rs`).**
  - **Design:** Implement deterministic Plotkin Least General Generalization (LGG) with **E-Graph-Aware Anti-Unification** (anti-unifying across *e-classes*, not just raw surface ASTs — so two functions written differently, e.g. a `for`-loop and an iterator chain, STILL unify to their common higher law!):
    - `lgg_term(e1, e2) -> (Template, Subst1, Subst2)` — finds the most specific common `CoreIR` template plus minimal parameter substitutions.
    - `lgg_clause(c1, c2) -> RuleTemplate` — finds the most specific common Horn rule across ground facts or proof sub-DAGs (generalizing `trace.rs::learn` from shell strings to the entire `Complex`!).
    - **Distinction-Reduction Scorer (D7):** Computes exact `ΔR_dist` (net reduction in irreducible distinctions after factoring out the abstraction + call sites / data rows). **Strict anti-over-abstraction guard (Rule 131):** refuse factoring when the LGG collapses to a trivial variable or requires more parameter wiring than the bodies it replaces (`ΔR_dist ≤ 0`).
  - **Gate:** Pure unit + property tests verifying `apply(lgg(A, B), θ1) ≡ A`, `apply(lgg(A, B), θ2) ≡ B`, idempotence, commutativity, and `ΔR_dist ≤ 0` refusal on unrelated functions.
  - **Falsifier:** Anti-unification proposes a vacuous abstraction (`fn apply(f, x) { f(x) }`), drops a real distinction, or produces a template whose instantiations are not e-graph equivalent to the originals.

- [ ] **S2.2 Code Higher-Law Refactoring (Parametric & Table-Driven Folding).**
  - **Design:** Run `anti_unify` over a project's e-graph to automatically discover:
    1. **Parametric Abstractions:** $k \ge 2$ functions/structs/methods sharing a large `CoreIR` skeleton differing in 1–3 typed parameters/predicates (e.g., **automatically rediscovering `ProofGraph` + `OverlayProofs` → `ProofGraph<base>`** and **3 JSON writers → `Json::render`** without human hints!).
    2. **Table-Driven Folding:** $k \ge 3$ repetitive branch/handler functions differing only in literal keys/outputs → fold into **1 dispatch law + 1 data table**.
  - **Gate:** On a frozen snapshot of `rheo-reason` *before* `12.5`/`12.6` (pinned test fixture), Rheo **autonomously proposes** both the `Json::render` fold and the `ProofGraph<base>` fold with `R_dist > 0` and 100% live mutant-kill pass; PLUS run on **≥3 external Denominator B bloated codebases** (e.g. real multi-handler CRUD/CLI apps with frozen tests) achieving **≥25% lossless `R_dist` and `R_surf`**.
  - **Falsifier:** On the pre-`12.6` fixture, Rheo fails to discover the `ProofGraph<base>` parameterization, OR proposes an unsound merge that breaks tests or loses a distinction (like merging two semantically distinct `new` constructors).

- [ ] **S2.3 Prose Higher-Law Factoring & Hypothesis Induction.**
  - **Design:** Apply the exact same `anti_unify` engine to prose claims in `Complex`:
    1. **Lossless Finite-Domain Factoring (`Observed`/`Inferred`):** When $k \ge 3$ admitted clauses share a common template over a declared finite set (`{a_1, ..., a_k}`), emit the **compact table/law normal form** (`For every X in {a_1..a_k}, P(X)` + span citations), proven lossless by re-expanding to the exact original claim ledger (`zero diff`).
    2. **Inductive Rule Proposal (`Tier::Hypothesized`, never auto-admitted):** When $k \ge 3$ ground claims share a predicate pattern `P(x_i)` and all `x_i` share a declared class `C(x_i)`, propose `P(?x) :- C(?x)` as `Hypothesized`, **run a counterexample scan** over every other `y` with `C(y)` (refusing immediately if `!P(y)` is observed, and listing unattested `C(y)` as explicit `Unknown` verification queries for the user/oracle!).
  - **Gate:** On a real normative/technical spec corpus (`10.115`, e.g., W3C/IETF RFC sections + `docs/whitepaper.md`), lossless factoring reduces prose distinction count with **0 ledger diff**, and every induced rule with a counterexample is **100% rejected** while clean candidates surface strictly as `Hypothesized` with explicit missing witnesses.
  - **Falsifier:** An induced open-world rule is ever upgraded to `Observed` or used to delete an attested sentence without source attestation.

---

### Stage S3 — Self-Bootstrapping Domain Packs & Compositional Prose Semantics

**Goal:** Achieve true **cross-domain adaptability** without hardcoded per-domain Rust branches or neural weights. Any new domain (graphics, compilers, finance, medicine, law, web protocols) compiles its own laws into a checked `DomainPack`.

- [ ] **S3.1 `DomainPack` Schema & Source-Attested Bootstrapper (`crates/rheo-reason/src/domain_pack.rs`).**
  - **Design:** Define a declarative, content-addressed `DomainPack` artifact (`.rhp` / `.rhl` bundle with source hashes and spans) containing:
    - Sorts, predicate vocabulary, and definitional aliases (`X is/means Y`).
    - Exclusive partitions (`one of: A, B, C`) and functional uniqueness keys (`each X has one Y`).
    - **Domain Algebraic Laws** (e.g., `rotor_compose` is associative, `clamp` is idempotent, `normalize` is idempotent, `add_money` is exact-decimal commutative) — **admitted ONLY via (a) explicit doc/whitepaper attestation with span, OR (b) executable property-test witness (`Tier::Hypothesized` until verified over the domain's oracle)**.
    - Adapter binding table (mapping domain prose concepts like `"identifier"` ↔ code symbol `is_ident` — closing `P1.7` cleanly with zero string similarity!).
  - **Gate:** Bootstrap a `DomainPack` automatically from **two completely distinct unseen domains** (e.g., (1) a financial/accounting spec + Rust/TS crate, (2) a geometric/graphics spec + `dzog3d` read-only shadow) with **zero engine code edits**; verify every admitted law carries a source span or test digest, and tampering invalidates the pack.
  - **Falsifier:** Adapting to a new domain requires editing `rheo-reason` Rust code or uses string similarity / embedding fallback.

- [ ] **S3.2 Compositional Prose-to-Complex Projector (Definitions + Conditionals + Modals + Quantifiers).**
  - **Design:** Replace ad-hoc surface heuristics in `rheo-read/src/ops.rs` with a **compositional semantic projector** mapping syntactic clause trees (deterministic core + optional hash-pinned UD structural proposer `--with-parser`, per [`README.md`](./README.md#L335-L347)) into `Complex` Horn rules & `CoreIR` terms:
    - **Definitional + Normative Chaining:** `X is_a Y` + `when Y, must/must_not Z` ⇒ `X must/must_not Z` (bringing the `docs/demo.md` `<a>` compliance power to arbitrary unseen normative specs & RFCs!).
    - **Scope & Comparison-Class Preservation:** Fixes the `Napoleon was short for his period` false positive by attaching comparison-class modifiers (`for_class`) directly to predicate arguments.
    - **Cross-Document Entailment & Contradiction:** Unifies `C7.5` and `8-A8` natively inside `Complex` (multi-doc spans + intervals).
  - **Gate:** On **two pinned real normative corpora** (`10.115`: e.g., HTML5/HTTP RFC normative sections + Rust Reference / Policy docs), deductive core coverage rises cleanly above the flat-book 0.71% floor with **0 false contradictions**; held-out fresh-wording contradiction recall improves materially over the **0.137** baseline while restoring **precision = 1.000** (fixing the 0.875 comparison-class leak).
  - **Falsifier:** Any false positive on the comparison-class / scoped near-miss holdouts, or unparsed prose silently dropped instead of labelled `Unknown`.

- [ ] **S3.3 Freeze Fresh Held-Out Generalization Suites (`5.1` + Cross-Domain Transfer).**
  - **Design:** Commit frozen, never-tuned held-out sets for (a) prose→code (`5.1`), (b) cross-domain prose contradictions & normative chains, and (c) multi-language code condensation (Rust, TS, Python). Run once per stage milestone; never tune against them.
  - **Gate:** `wrong == 0` across every frozen holdout; refusal causes explicitly partitioned (`Rule 31`).
  - **Falsifier:** Tuning a rule directly against a frozen holdout or reporting an aggregate score without the refusal denominator.

---

### Stage S4 — Whole-Project Whitepaper↔Code Goal Super-Compiler

**Goal:** Realize the capstone capability of the Dream: **reason jointly over a codebase, its whitepaper/documentation, and its tests to verify architectural laws and condense/re-synthesize code to its purest optimal form for its intended goal.**

- [ ] **S4.1 Whitepaper ↔ Code Whole-Program Proof & Contradiction Engine (`10.5` + `P1.9` Upgraded).**
  - **Design:** Load a project's `README.md` / `docs/whitepaper.md` (as prose `Complex` rules + invariants) AND its entire workspace (`CoreIR` + types + imports + call graph + effects + doc comments) into **ONE unified `Complex`**:
    - **Architectural Invariant Verification:** Whitepaper laws (*"the engine never links a plugin"*, *"every public function has a test"*, *"adapters contain no mechanism branches"*, *"every rewrite preserves `CoreIR::key()`"*) evaluate as **Datalog queries over the workspace facts** — returning exact `Proven` certificates or two-span `Contradiction` receipts (`whitepaper:line` vs `src/file.rs:line`).
    - **Behavioral Contract Verification (`10.5`):** Cross-check documented pre/post-conditions, numeric thresholds, error/panic obligations, and pairwise function contracts (`contract_pair`) across call boundaries via Datalog fixpoint.
  - **Gate:** On `rheo-llm` itself, automatically verify ≥5 real whitepaper architectural laws (including catching a seeded violation of each with a 2-span receipt!) and catch the seeded `fracture.rs` (1.8 vs 1.75) threshold contradiction through the exact same unified query path.
  - **Falsifier:** A whitepaper invariant requires bespoke Rust scanner code instead of a declarative `.rhl` query over `Complex`, or a finding cites only one side.

- [ ] **S4.2 Connect the Four Decidable Synthesis Engines to `CoreIR` (Goal-Directed Super-Compilation, Zero LLM).**
  - **Design:** Wire `CoreIR` + `Complex` to the four exact, terminating synthesizers already inside the workspace so Rheo can **re-synthesize bloated implementations from their extracted Goal/Spec**, not merely peephole-edit lines:
    1. **Decision-Tree Super-Compilation (`table.rs`):** Detect functions whose `CoreIR` body is a finite-predicate branch cascade (`if`/`else if`/`match` over pure boolean/enum predicates) → extract its exact truth `Table` → run `table::optimize` to synthesize the **provably minimum-check, zero-dead-branch decision tree** → emit via target adapter!
    2. **Algebraic Pipeline & Loop Super-Compilation (`egraph.rs`):** Saturate loops, multi-pass scans, sorts, and allocations in the Relational E-Graph → Pareto-extract the optimal single-pass / zero-alloc / `O(n)` realization!
    3. **Relational Query Super-Compilation (`reason.rs`):** Recognize nested filter-join loops over collections → lower to relational join plans → reorder joins & lift unit-propagated guards!
    4. **Exact Numeric & Guard Simplification (`rheo-math` `BigRational`/MILP):** Prove redundant/contradictory linear guards (`if x > 10 && x < 5`, redundant threshold checks) dead and fold exact affine/unit expressions!
  - **Gate:** Demonstrate all 4 synthesizers end-to-end on real (and non-authored bloated) functions across Rust and TypeScript — every rewrite proven by **E-Graph / Table / MILP certificate + Differential Equivalence + 100% Mutant-Kill Oracle (`Live`)** with measurable asymptotic or check-count wins.
  - **Falsifier:** Any synthesized body fails `rustc`/`tsc`, changes observable behavior on an edge case (ties, empty input, overflow, NaN), or passes a weak test suite without killing 100% of seeded mutants.

- [ ] **S4.3 Unified Project-Level Super-Compiler Command (`rheo ask "condense <dir>"` / `"optimize <dir>"`).**
  - **Design:** One read-only project report (and `--write`/`--yes` unified diff apply behind backup + suite + mutant-kill) combining all three folds in one ledger:
    1. **Whitepaper ↔ Code Findings** (2-span invariant/contract contradictions).
    2. **Algorithmic & Decision-Tree Super-Compilations** (`Refinement` Pareto certificates + N=10,000 speedup).
    3. **Higher-Law Anti-Unification Refactorings** (parametric & table-driven folds with `R_dist` & `R_surf`).
  - **Gate:** Run on **Denominator A** (`rheo-llm`, `semver`, `ryu`, `dzog3d` shadow — verifying 0 false cuts and honest 0–15% lossless bounds on already-clean code) AND **Denominator B** (**≥5 real, non-authored, LLM-generated / bloated multi-file Rust/TS/Python projects with frozen external test suites** — targeting **≥25% first milestone, >60% north-star test** on `R_dist` and `R_surf` with 100% live mutant kill!).
  - **Falsifier:** Any unverified cut applied, any false cut on Denominator A, or any Denominator B win achieved by dropping unparsed code or weakening frozen tests.

---

### Stage S5 — The Self-Hosting Gödel Capstone (Rheo Optimizes Rheo)

**Goal:** The ultimate, non-authored, zero-excuse proof of Rheo's super-intelligence: **run Rheo on its own 301 KB whitepaper and its own 53K-line engine.**

- [ ] **S5.1 Dogfood Code Super-Compilation on `rheo-llm` Itself.**
  - **Design:** Run `S1` (E-graph) + `S2` (Anti-Unification) + `S4` (Decision-Tree + Whitepaper Check) over `crates/rheo-reason`, `crates/rheo-rust`, `crates/rheo-ts`, `crates/rheo-py`, and `crates/rheo-read`.
  - **Concrete Measurable Target:**
    - Retire legacy `Body` leaf variants and `optimize.rs` string splicers; factor duplicated reader/emitter tables discovered by `anti_unify` across `rheo-rust`/`rheo-ts`/`rheo-py`.
    - Achieve **≥30% net line reduction across the 82K-line engine+adapter+reader stack** while **increasing** `op_coverage` (from 0.68% → ≥35%), maintaining **696+ tests green**, **clippy 0**, and **`wrong == 0`**.
  - **Falsifier:** Rheo cannot find real, test-verified higher-law folds in its own 82K-line codebase, or the refactored engine regresses on any gold gate or p95 latency.

- [ ] **S5.2 Dogfood Whitepaper Condensation on `docs/whitepaper.md` (4,628 lines → Irreducible Core + Law Tables).**
  - **Design:** Run `S2.3` (Prose Higher-Law Factoring) + `S3.2` (Compositional Entailment) + `S4.1` (Whitepaper↔Code Alignment) over `docs/whitepaper.md` and `AGENTS.md`.
  - **Concrete Measurable Target:**
    - Produce a checked, citation-preserving condensation separating **Core Axioms**, **Declarative Law Tables**, **Derived Corollaries**, and **Stale/Drifted Claims** (flagging every paragraph in `docs/whitepaper.md` that contradicts the actual codebase!).
    - Achieve **≥40% lossless structural condensation** of repetitive single-case prose paragraphs into axioms + tables with **0 lost distinctions** on the verified claim ledger.
  - **Falsifier:** A whitepaper condensation drops a load-bearing architectural invariant or fails to detect a seeded whitepaper↔code contradiction.

---

# Part V — Master Falsifiers & Sources

## Master Falsifiers (Any One Halts or Reverses the Proposal)

1. **Split-Brain Survival:** After `S0`–`S1`, any new optimization or prose entailment law still bypasses `Complex` / `CoreIR` / `egraph.rs` via bespoke string matching.
2. **LLM Creep:** Any neural model enters the truth, proof, or unverified synthesis path.
3. **Confabulated Induction:** Any `anti_unify` open-world prose generalization is labelled `Observed` or deletes a source sentence without source attestation or finite-domain proof.
4. **Vacuous Oracle Acceptance:** Any code rewrite or anti-unification refactoring is accepted with `<100%` seeded mutant kill rate (`UnknownWeakOracle` must refuse).
5. **Divide-and-Conquer Regrowth:** `CoreIR` exceeds 8–10 orthogonal primitives, or total engine+adapter LOC grows instead of shrinking as higher laws replace ad-hoc variants (`S0`–`S5` must be net-subtractive on boilerplate!).
6. **Single-Surface Illusion:** Any stage `S0`–`S4` lands for code only or prose only without its paired dual projection gate.
7. **Workspace Boundary Violation:** `git -C ../dzog3d status --porcelain` is non-empty, or a clean-checkout gate (`RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` + `cargo clippy --workspace --all-targets`) fails.

## Sources & Verified Evidence

- [`docs/brainstorming.md`](./docs/brainstorming.md) — Dialectical method, cast profiles, rules, and anti-patterns.
- [`docs/whitepaper.md`](./docs/whitepaper.md) (4,628 lines, 301 KB) — Authoritative architecture, §2–5, §8–10, §13–14.
- [`docs/philosophy.md`](./docs/philosophy.md) — Process ontology, implicate/explicate order, active information, explanatory economy.
- [`tasks.md`](./tasks.md) (165 lines; gate 697 at `f838f17b`) — Current construction ladder and measured status table.
- [`AGENTS.md`](./AGENTS.md) (1,799 lines; rules 1–153) — Standing engineering laws and measured failure history.
- [`docs/decisions/0001-logic-and-tooling.md`](./docs/decisions/0001-logic-and-tooling.md) & [`docs/decisions/0163-one-adaptation-fold.md`](./docs/decisions/0163-one-adaptation-fold.md) — Datalog/egg boundary and adapter thinness test.
- [`docs/brainstorming/2026-12-04-intelligence-next-neon-plan.md`](./docs/brainstorming/2026-12-04-intelligence-next-neon-plan.md), [`2026-12-04-super-compiler-neon-plan.md`](./docs/brainstorming/2026-12-04-super-compiler-neon-plan.md), & [`2026-12-04-task-review.md`](./docs/brainstorming/2026-12-04-task-review.md) — Prior D7 irreducible-basis definition, 4-tuple super-compiler measure, and `dzog3d` 544-loop audit.
- Direct source audit of `crates/rheo-reason/src/` (52,958L: `spec.rs`, `optimize.rs`, `synth_body.rs` L798–1021, `block.rs`, `refine.rs`, `term.rs`, `table.rs`, `trace.rs`, `fold.rs`, `complex.rs`, `evidence.rs`), `crates/rheo-rust/src/` (10,248L), `crates/rheo-ts/src/` (8,579L), `crates/rheo-py/src/` (4,957L), and `crates/rheo-read/src/ops.rs` (5,453L).
