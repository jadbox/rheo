I'll read the required project documents and brainstorming guidelines in full before starting the analysis.
I'm reading `tasks.md`, `docs/demo.md`, `training/README.md`, `skills.md`, and the recent decision papers (0185–0193) and brainstorming notes to gather the exact measured evidence.
I'm reading the D1 prose audit, the major-wins note, and decisions 0185–0190 to verify the exact gaps in code lifting, synthesis, and prose derivations.
I'm checking the latest brainstorming files and inspecting the crate structure and `CoreIR` / `Complex` / `optimize` / `rheo-read` code to ground our analysis in exact codebase state.
I'll inspect the core IR, anti-unification, CEGIS, and prose projection modules alongside the largest source files (`spec.rs`, `code_ts.rs`, `optimize.rs`, `consistency.rs`) to see where real structural redundancy and lifting bottlenecks live.
I'm inspecting `measure.rs`, `factoring.rs`, `domain_pack.rs`, and `crates/rheo-rust/src/` to verify why `op_coverage` is 0.68% while syntax reading is 5298/5298 exact, and what `DomainPack` / `factoring` currently cover.
I'll read `census.rs` and `core_ast.rs` in `rheo-rust`, and inspect the derivation logic in `rheo-read/src/query/consistency.rs` and `rheo-reason/src/spec.rs` to pin down the exact mechanisms behind both questions.
I'll check the rest of `census.rs` to see the exact breakdown of non-operations in `rheo-llm`, and check where the 20 derivations (1 modus tollens + 19 stated-implication chains) are computed in `rheo-reason`/`rheo-read`.
I'm running a quick read-only measurement of lines per crate and test vs. production code in `rheo-llm` so the dialectic cites exact workspace figures.
I'm running a quick read-only structural census of `rheo-llm`'s own 164k prod LOC (function shapes, branch/match density, repeated structural skeletons, and adapter overlap) to measure where ≥25% real reduction could actually come from rather than guessing.
I'm running a quick read-only structural-skeleton audit on `rheo-llm`'s prod code to measure two concrete quantities: (1) intra-function repetitive `if`/`match` ladders (imperative code hiding a data table), and (2) inter-function structural clones invisible to the current 0.68% `op_coverage` lens.
I'm inspecting `spec.rs:project_sentence` and `synth_body.rs:body_from_spec` directly to see what actually makes up the 1,616-line and 519-line functions in `rheo-llm`.
I'm running a quick read-only audit of `match` arms and sequential `if`-chains in `spec.rs`, `synth_body.rs`, `spec_rust.rs`, and `code_ts.rs` to measure the real upper bound of arm-level LGG / table-inversion before advocating for it.
I'm running a quick read-only measurement of `match` arm repetition and large multi-arm dispatchers across `rheo-llm` to complete our structural evidence before running the Carmack/Hiley/Data dialectic.
I'm inspecting three of the largest real `match` dispatchers in `rheo-llm` (`code_eval.rs:1288`, `synth_body.rs:2892`, `rheo-read.rs:686`) to verify with real source lines whether arm-level Law+Table inversion actually clears ≥25% after `rustfmt`.
I'm checking the enclosing function signature around `rheo-read.rs:686` and its test coverage so every code citation in the plan is exact.
I've finished the source measurements and am writing the Carmack / Hiley / Data dialectic and implementation plan to the plan artifact for your review.
The full Carmack / Hiley / Data dialectic, fresh workspace measurements, falsifications, and implementation plan are in [implementation_plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/a66b924f-0697-47c0-834f-a1af530e6e1a/implementation_plan.md).

### Key Decisions for Your Sign-Off

1. **Question 1 — Falsification + Winning Slice (`Relational Table Inversion`):**
   - Measuring `rheo-llm`'s own 164,018 prod LOC falsified **(a)** (zero-LLM prose-doc re-synthesis), **(b)** (single-body canonicalization/closure: exact-skeleton cross-fn clones cap at **0.88%** even at 100% `op_coverage`), standalone **(c)** (manual `DomainPack`), and any whole-repo ≥25% claim on canonical Denominator-A crates.
   - Where ≥25% *does* exist without a private user-named repo: **20.4% of `rheo-llm` prod LOC (33,492 lines)** sits in `match` dispatchers (e.g., [rheo-read.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/bin/rheo-read.rs#L645-L780) `parse_args`: 401 LOC, 61 arms, ~50–72% reducible via 2 arm templates).
   - **Proposed capability:** **Multi-Arm Relational Table Inversion** (`anti_unify::cluster_arms` → `Complex` relation & disjointness/purity check → existing S4.2 `cegis` driver + `DifferentialOracle` + 100% live mutant-kill) — the exact code dual of [factoring.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/factoring.rs).
   - **Phase 0 stop-loss:** Run a read-only arm-LGG census across `rheo-llm`'s 147 large `match` blocks first; only proceed to emitters if ≥3 real production dispatchers project ≥25% post-`rustfmt` reduction with `ΔR_dist > 0` and 0 false positives on the heterogeneous controls (`code_eval.rs:1288`, `synth_body.rs:2892`).

2. **Question 2 — Corpus Boundary + Honest Prose Claim:**
   - The natural-prose derived core (~0–1%) is recorded as an **ontological/corpus boundary** (expository books are already-compressed implicate generators; closures live in compliance specs, logic corpora, and prose↔code/manifest pairs).
   - Freeze natural-book deductive-core heuristics, ship the four-part honest prose claim in [README.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/README.md), and add **Enthymeme Abduction ($\Delta$)** (`EnthymemeGap` audit receipts for `P; therefore Q` with no stated bridge — always `Unknown`/`Hypothesized`, never a cut, `UDR = 0`).

### Open Question Before Starting
- Should Phase 0 run **offline on `rheo-llm` alone first** (recommended for fast, reproducible stop-loss), and only pull 2–3 pinned public OSS crates/packages if Phase 0 clears the bar?

Let me know if you approve the plan (or want any adjustments) and I'll execute Phase 0 first.
