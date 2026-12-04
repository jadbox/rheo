# Neon reply — 2026-12-04

### Diagnosis before the three answers

Inspecting `HEAD` directly reveals why S1 feels stalled on "zero sites": **the bottleneck is not a missing bloated corpus — it is that `egraph.rs` is not yet wired into any real rewrite.**

- In [update.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-host/src/update.rs#L1982-L1985), `optimize::sort_then_first` (the 188-line text splicer in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2337-L2524)) still performs the rewrite, and `egraph::sort_then_first_certificate()` ([egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs#L510-L526)) takes **zero arguments**: it builds hardcoded constants (`candidates`, `|(_, length)| *length`) with hardcoded `guards_all()` and runs the hardcoded `oracle::argmin` closure ([oracle.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/oracle.rs#L42-L50)). Even its fixture test ([egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs#L816-L829)) runs `optimize::sort_then_first` and `EGraph` side-by-side without connecting them.
- `EGraph::add` ([egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs#L95-L110)) only opens `CoreNode::App`; `Fold`, `Let`, `Branch`, `Loop`, `Seq`, and `Law` collapse into opaque `ENode::Leaf(term.key())`.
- `rheo_rust::text_oracle` ([text_oracle.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/text_oracle.rs#L38-L131)) actually compiles and differentially tests emitted Rust bodies, but has **zero production callers** outside its own test.

Until the engine drives a real rewrite end-to-end and **deletes** its text splicer, finding another target corpus only feeds the splicer.

---

### 1. Smallest honest S1 acceptance (without a redundant corpus)

**Acceptance:** Retire **one** real text splicer completely — **`optimize::sort_then_first` ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2337-L2524), -188 lines)** — and replace it with one real, language-neutral end-to-end pipeline:

```text
Source (Rust or TS) ─▶ Adapter AST/reader ─▶ CoreIR
  ─▶ ComplexProgram (proves pure_key, stable_sort, order_unobserved on THIS body)
  ─▶ EGraph (structural Fold/App rewrite + Explain proof, no hardcoded terms)
  ─▶ Pareto ResourceProfile extract ─▶ Adapter writer (emits real Rust/TS)
  ─▶ Live differential oracle (compiles & runs emitted code + kills seeded mutants)
```

*(Immediate follow-on slice to prove S1 is a general engine, not a 1-axiom special case: delete `optimize::two_pass_counts` ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2938)) through the same table of Horn-guarded rules.)*

- **Artifact (no new/bloated corpus needed):**
  1. **Pinned pre-rewrite real witness** from this repo's own history (`repair.rs:choose_action` pre-C7.140, plus a second distinct variable/key shape so nothing can hardcode `candidates`) **paired with** its TypeScript realization and prose spec in `paired_spec`.
  2. **Engine upgrade in [egraph.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/egraph.rs):** represent `CoreIR::Fold`, `Let`, `Branch`, `App`, and `Atom` structurally (not as opaque leaves); replace `Guards` booleans with obligations queried from `ComplexProgram::evaluate()` ([project_complex.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/project_complex.rs#L387-L439)); delete zero-arg `sort_then_first_certificate()`.
  3. **Production cut in [update.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-host/src/update.rs#L1972-L2003):** `simplify` calls the `CoreIR → Complex → EGraph → Writer` path and attaches the site-specific `Certificate` (input/output `CoreIR` keys, Datalog obligation proof root, e-graph proof steps, and oracle case count). `optimize::sort_then_first` is **deleted**.
- **Oracle:**
  - Wire [text_oracle.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/text_oracle.rs#L38-L131) directly to the **actually emitted candidate source** vs. the input reference source over the deterministic grid (lengths `0..=4`, empty slice, duplicate-key ties) **plus 100% kill on ≥3 seeded behavioral mutants** of the candidate (last-tie, `max_by_key`, empty sentinel) — else refuse as `UnknownWeakOracle`.
  - Pair with a `node` differential check on the emitted TS realization (or explicit named refusal when absent).
  - Run offline `egraph.verify` + `.rheom` proof verification on the site's obligation proof without re-running saturation.
- **Falsifier:**
  - `optimize::sort_then_first` (or any string-splicing fallback for it) still exists, **or**
  - renaming the collection/key or adding a second read of the sorted collection (`order_observed`) does not change the certificate / refuse the rewrite, **or**
  - firing the same axiom on the paired TypeScript body requires a TS-specific branch inside `rheo-reason` (Rule 13 / Decision 0163).

---

### 2. Is the guide-composition claim the right metric for `condense`, or should effort move?

**No — stop chasing the guide-composition claim (`1/13` on `kind_rank`).** Look at [project.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-cli/src/project.rs#L687-L724): `guide_example_kinds` strips backticks and `…`, checks that the first token equals the function name, and tests whether `body_kinds ⊆ guide_kinds` (an unordered bag of coarse tags like `{"case", "default"}`). Pushing that from `1/13` to `13/13` has two fatal flaws:

1. **Wrong granularity:** A whitepaper/README states *architectural invariants, dependency boundaries, and system contracts* — not per-function clause listings.
2. **Bag-of-kinds ≠ soundness:** `kind_rank` would still pass `{"case", "default"}` if every return value were wrong. It is a lexical joiner wearing a `project_prose` hat.

**Nor should you pivot to flat-book prose condensation (`The Undivided Universe` 0.71% core).** Decision `10.62–10.66` and [2026-12-03-prose-core-neon-reply.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/brainstorming/2026-12-03-prose-core-neon-reply.md) already established the boundary: expository physics essays rarely state deductive closures. Normative/rule-bearing prose (`docs/whitepaper.md`, `AGENTS.md`, RFCs, HTML5 spec) *does*.

**What makes `condense` a genuine reasoning product (unifying prose + code inside ONE `Complex`):**

A live, unseeded bug sitting in this repository **today** demonstrates the exact missing product:
- [docs/whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L547-L549) (and table row [L529](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L529)) states explicitly:
  > *"The dependency rule is strict: **the engine does not link a plugin.** ... `rheo-read` does not build the LSP or bash clients."*
- [crates/rheo-read/Cargo.toml](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/Cargo.toml#L16) declares **`plugin-lsp = { path = "../plugin-lsp" }`**, and [crates/rheo-read/src/ops.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs#L1136) calls `plugin_lsp::scan_workspace(root)?`.
- Today, `condense ./` prints `0 checked operations`, `1 composition law (kind_rank)`, and **completely misses this live two-span whitepaper↔code contradiction**.

Three concrete moves turn `condense` into a reasoning product rather than a lexical joiner:

1. **Whole-project normative prose ↔ workspace invariant verification in `Complex` (pulls forward the smallest core of S4.1 using S0.2 + S0.4b):**
   - Lower signed normative statements from `README.md` / `docs/whitepaper.md` / `AGENTS.md` via S0.4b's `signed_law` / `add_signed_spec` ([project_complex.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/project_complex.rs#L271-L286)) **and** workspace facts (`depends_on(pkg, dep)` + transitive `links(pkg, dep)` from `Cargo.toml`/`package.json`, `calls`/`panics`/`pure` from `project_complex.rs`) into **one `Complex`**.
   - Emit **proven architectural laws** (e.g., `rheo-reason` links 0 `plugin-*` / `wgpu` / `bevy` crates, checked by `.rheom`) and **two-span `Contradiction` receipts** (catching `docs/whitepaper.md:549` vs. `crates/rheo-read/Cargo.toml:16` on an unmodified checkout).
2. **Connect S0.4b's signed `Complex` to the live prose reader (normative docs first):**
   - Today `claim_pack` ([prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/query/prose.rs#L363-L369)) is only called from its own test; it does not yet feed the reader's contradiction report or prose condensation. Wire `ComplexProgram::contradictions()` + `is_a` chaining into the live prose audit on **normative docs** (`docs/whitepaper.md`, `AGENTS.md`, HTML5/RFC), where `is_a` + `When/If` + `must-not` actually chain.
3. **Upgrade `condense`'s duplicate section ([project.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-cli/src/project.rs#L158-L174)) from exact-key equality to `anti_unify` LGG (`ΔR_dist > 0`):**
   - Exact `Body::key()` equality is `none` on canonical repos (`rheo-llm`). Running `anti_unify::generalize` ([anti_unify.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/anti_unify.rs#L38-L63)) over `CoreIR` (and eventually e-classes) with a strict `ΔR_dist > 0` threshold surfaces **parametric higher laws** (shared structure + minimal distinctions) rather than only copy-paste twins, and abstains cleanly when none exist.

---

### 3. Single falsifier so a green test is not groundwork

**The No-Bypass & Input-Sensitivity Falsifier:**

> **A stage fails if (a) its claimed rewrite/verdict can still be produced with the new symbolic module (`EGraph` / `Complex`) disabled or via a legacy splicer/scanner, OR (b) its certificate/verdict is invariant to mutating the actual input site's obligations or emitted code.**

Concretely, enforce this as **one non-negotiable gate check** on the next stage:

1. **For S1 (Code E-Graph):**
   - **Deletion check:** `optimize::sort_then_first` and zero-arg `egraph::sort_then_first_certificate()` are gone; no string splicer remains on that path.
   - **Live input-flip check:** Pass two real inputs through the **exact same `simplify` entry point** — one valid site (with non-`candidates` names) and one site with a flipped obligation (e.g., an added read of the sorted collection making `order_observed` true, or an impure key). The valid site must emit compiled, `text_oracle`-verified Rust **and** TS code whose `Certificate` embeds **that site's** `CoreIR` keys, Datalog proof root, and e-graph proof steps (and dies on ≥2 seeded mutants); the flipped site must refuse with the named failed obligation; tampering with either the Datalog proof or an e-graph step must fail `verify`.
2. **For `condense` / `Complex` (if sequenced next):**
   - **Unseeded-drift check:** Run `condense ./` on `rheo-llm` with **zero** bespoke Rust dependency scanners outside `.rhl` rules in `Complex`. It must (i) report `Proven` for `docs/whitepaper.md:547` (*"the engine does not link a plugin"*) against [crates/rheo-reason/Cargo.toml](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/Cargo.toml#L10-L15), (ii) flip that check to `Contradiction` under a `BranchView` assuming `depends_on("rheo-reason", "plugin-lsp")`, and (iii) catch the real unseeded drift between [docs/whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L549) and [crates/rheo-read/Cargo.toml](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/Cargo.toml#L16) with both spans and a verifiable `.rheom` proof.

**Recommended order:** Land **S1's single real deletion (`sort_then_first` → `CoreIR`/`Complex`/`EGraph`/`text_oracle` across Rust + TS)** first so S1 stops being a disconnected unit test, then immediately land the **unseeded whitepaper↔workspace `Complex` check** in `condense ./` (retiring the dead-end `guide_example_kinds` metric). Both advance the north star on real on-disk artifacts with zero synthetic or redundant corpora.
