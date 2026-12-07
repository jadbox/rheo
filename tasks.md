# Tasks — rheo-llm

> **Keep this file under 1000 lines** (relaxed 2026-12-04 from 300). An index, not a ledger: the dream acceptance, one checklist per program item, the live contracts, and the defects with no program owner. A measurement narrative, an attempt or a loser goes to [`log.md`](./log.md); settled work goes to `docs/archive/tasks-YYYY-MM-DD.md` (this pass: [`2026-12-07`](./docs/archive/tasks-2026-12-07.md); earlier: [`2026-12-06`](./docs/archive/tasks-2026-12-06.md), [`2026-12-05`](./docs/archive/tasks-2026-12-05.md), [`2026-12-04`](./docs/archive/tasks-2026-12-04.md)).

**North star.** Generalized intelligence over Rust, code in general, and prose: a feature request becomes a checked program; a body becomes its contract in prose; a document's claims are judged as clauses with spans. Commander Data reasoning to the essential function — not a pattern matcher, not an LLM in the answer path. One relational-equational-inductive complex (**Deduction $\sqcap$ ⋈ Equivalence $\equiv$ ⋈ Generalization $\sqcup$ + Abduction $\Delta$**) condensing both prose and code to the smallest set of distinctions from which the rest is derived.

**Motto.** One complex, two projections, one order, one ledger. Deduction unfolds ($\sqcap$); Equivalence relates shadows ($\equiv$); Anti-Unification enfolds ($\sqcup$); Abduction probes the boundary ($\Delta$). Form, not magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the package list, plus `cargo clippy --workspace --all-targets`, from a **clean checkout** ([AGENTS.md](./AGENTS.md) rule 14). Format by explicit `-p` list, never `cargo fmt --all`; run without `CARGO_TARGET_DIR`; symlink `training/lexicons`, `training/books` and `corpora/text` into the checkout and export `RHEO_LEXICONS`. The gate caps itself at 13 threads.

**Checkbox legend.** `[x]` means the item is **closed**, in one of three ways: a **landed change** (with its test and gate), a **measured boundary/refusal** (the finding is recorded; no feature shipped), or a **dropped/superseded** task. The status line splits the count so "checked" is never read as "shipped".

## Status (2026-12-07)

S0–S5, P2 (8.1–8.6), Milestone 9 (9.0–9.6), Phase 10 (10.0–10.5), Phase 11 (11.0–11.7), and P3 are closed and archived (pointers below). Stage 12 is complete except the consumer-gated translator rows (12.2): deletion (12.5) and the code-world consumer (12.6) are archived, the corpus families (12.0), engine core (12.1), router invariance (12.4), and session clarification loop (12.3) landed, and the Priority 2 closures (library scope union, `--knowledge-dir`) landed — see the 2026-12-07 archive. The 25–50% essential-operation cut is parked below, blocked on a user-named product.

## The dream (acceptance)

Closed dream items (`D1`–`D4`, `D6`, `P0`, `P1.1`–`P1.10`, `AA`–`CC`, `5.1`, `6.1`, `7.1`, C7.527/C7.529/C7.525/C7.526, the core-distinction measure, real-world usability, dropped losers) are archived at [`2026-12-04`](./docs/archive/tasks-2026-12-04.md), [`2026-12-05`](./docs/archive/tasks-2026-12-05.md), and [`2026-12-06`](./docs/archive/tasks-2026-12-06.md). No open dream item is carried here.

## Priority 1 — The Super-Intelligence Triad (S0–S5: One Complex, Zero LLM)

> **Architectural pivot (2026-12-04, Carmack / Hiley / Data review):** Unify prose and code inside **ONE Complex** powered by **Deduction (Unification/Datalog, $\sqcap$) ⋈ Equivalence (Proof-Producing Relational E-Graph, $\equiv$) ⋈ Generalization (Plotkin Anti-Unification / LGG, $\sqcup$) + Abduction (Counterfactual Branch Inquiry, $\Delta$)**. Full dialectic and losers: the 2026-12-04 architecture pivot entries in [`log.md`](./log.md).

- **S0–S3 closed** (decisions [0183](./docs/decisions/0183-coverage-gate.md), [0185](./docs/decisions/0185-s2-closure.md), [0186](./docs/decisions/0186-s3.2-close.md), [0188](./docs/decisions/0188-s1-closure.md)); receipts in [`2026-12-05`](./docs/archive/tasks-2026-12-05.md).
- **S4 closed** (decisions 0187, 0190, 0192, 0194, 0195, 0196); receipts in [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).
- **S5 closed** with its recorded boundaries; receipts in [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

## Priority 2 — Ergonomics & Third-Party Tooling

- **P2 (8.1–8.6), Milestone 9 (9.0–9.6), Phase 10 (10.0–10.5), Phase 11 (11.0–11.7) closed.** Receipts: [`2026-12-06`](./docs/archive/tasks-2026-12-06.md) (P2, 9.x) and [`2026-12-07`](./docs/archive/tasks-2026-12-07.md) (10.x, 11.x). The contracts they landed (preview-first write safety, unified diffs, project crawl, `@path` parity, actionable refusals, `rheo.toml`) remain live under *Live contracts* below. 11.7's goal-precondition law (`admissible(?a,?g) :- … effect(?a,?c)`, decision [0203](./docs/decisions/0203-pragmatic-goal-precondition.md)) is the seed of §12.

### Library-derived knowledge & session scope (0199–0200)

Closed items (C7.514–C7.524) are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md); the scope-union and `--knowledge-dir` items closed 2026-12-07 are archived at [`2026-12-07`](./docs/archive/tasks-2026-12-07.md). No open item remains under this heading.


## Priority 3 — Unowned Reader/IR Defects

P3 is complete (C7.459–C7.465); receipts archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md). No open item.

## Stage 12 — Uniform Inquiry: delete `rheo-riddle` (response contract included)

**Thesis.** `crates/rheo-riddle` (3,728 lines, no consumer outside its own binary/tests; deleted by 12.5) was riddle-shaped glue over machinery the engine already has: a regex binder that hard-required `{walk, drive}`, five schemas `Take/Use/Walk/Drive/Wash`, four gloss-substring effects, and OEWN/VerbNet selection code. The generic parts stay — `Catalog::plan` + proof verification (`plan.rs:340`), the `admissible` goal-precondition law (11.7), `DomainPack` (`compile_parts`/`derives`/`resolve_symbol`), `BranchView`, `abduce_unknown`/`abduce_action`, prose `derivations`, exact enumeration in `rheo-probability`, exact arithmetic/LP in `plugin-calc`/`plugin-lp` — and the riddle crate goes.

**Progress (archived).** Slices 1–13 landed 2026-12-07: inquiry disconnect receipts, similarity/choice/circle/river/affordance routes, planner repairs, assumption-indexed answers, finite assignment, Measure, deduction, epistemic/normative controls, linguistic witness, and popular-science families — gold gate `corpora/gold/logic-inquiry.jsonl` at 115 items, 0 wrong in every family (`inquiry_gate`). The full slice-by-slice narrative and the executed 12.5/12.6 items are archived at [`docs/archive/tasks-2026-12-07.md`](./docs/archive/tasks-2026-12-07.md). Relational family, invariance gates, session clarification loop, library scope union, and `--knowledge-dir` landed after that archive pass; still open: consumer-gated translator rows (12.2) only.

**Architecture — one law, existing projections, no new solver.** A problem is a finite set of candidate worlds over one `Complex`: `Inquiry { premises (spans), pack, query, bounds }`, where the pack (`DomainPack`: terms, keys, partitions, relations, facts, rules, bindings) declares the finite domain — assignments to keys/partitions, action sequences to a declared depth, numeric values from declared finite sorts. The host enumerates worlds (a proposer); the engine decides each world in its own `BranchView` (the gate). The answer is a projection over the surviving worlds, and each projection is an operation the engine already has:

- **Entail** — the query is in the closure of the premises world (`derivations_in`, entailments, ground/open `Knowledge::query`). Story-logic deductions, fallacy controls.
- **Plan** — a surviving world is a path; `Catalog` finds it and `Plan::verify` checks every step's preconditions and effects (11.7 `admissible`, `requires/creates/deletes`). Objective is part of the inquiry: fewest steps, least exact-integer cost, or none; ties survive as ties, never as an arbitrary first hit.
- **Assign / Measure** — surviving worlds are the models of the constraints; the answer is what holds in all of them (unique assignment), or an exact count / probability over them computed host-side from the survivors (aggregates live outside the rule engine, per the whitepaper). Evidence is a filter on worlds (conditional probability is worlds ∩ evidence, weighted equally).

Spatial, relational, counting, and probability problems are not new solvers under this law; they are packs that declare relations, frames, and finite domains (below). `Unknown` is the abduced missing premise (`abduce_unknown` ⇒ one typed Lookup/Probe/Question); a tie, an undeclared frame, or an over-bound inquiry refuses by name. Every answer row carries its proof DAG; a candidate eliminated in a branch shows the contradicting spans, so there is no chain-of-thought to contradict the answer (paper §5.1.8 is excluded by construction).

**Code is the same law.** A body/spec is a premise world; a candidate realization — an e-class member, a law-sequence path, a generated assembly — is a world; discharged obligations, doc-contract contradictions, oracle/mutant grids, and a covering test that can fail are its filters; the projection is Pareto over distinctions, passes, and exact cost (`cegis::Measure`/`CostDelta`). CEGIS stays the verdict owner (`Synthesis::certified` is the one gate, `cegis.rs:416`); Inquiry only asks the question, it never becomes a second optimizer or emitter. Under this reading compaction stops being the host's fixed text-law order (`update.rs:2364`: ~17 splicers applied in a hand-coded sequence) and becomes a bounded Plan search over law compositions in `Spec`/`CoreIR` state, and generation stops being family dispatch (`program_plan` components, `synth_body::from_spec` shapes) and becomes the same Plan over derived/template components, with a missing component as the abduced `Next`. The planner repairs §12.1 needs for puzzles — repeated parameterized actions, cost objectives, ties kept as ties — are exactly what law-sequence search needs; the census receipts (`sketch_scan`/`ReductionReceipt`: domain skeleton, LGG restores, `ΔR_dist ≥ 0`) are its candidate generator, and seeded mutants are its perturbed twins.

**Answers are assumption-indexed (the observer is a world dimension).** §12.2 currently resolves frame/pack choices before solving (unstated ⇒ refusal/clarification), which makes a `Proven` answer silently pack-relative and throws away everything known when the frame is merely unstated. Instead, the declared choices — frame pack (id + hash), actor-knowledge filter, objective — join the finite domain as world dimensions. The projection groups survivors by assumption tuple: invariant across all declared assumptions ⇒ unconditional `Proven`; differing ⇒ one conditional row per assumption (`Hypothetical` tier, each row citing its assumption spans/pack hash) plus the single discriminating question as `Next`. This is the whitepaper's “a query is an observer idempotent” made operational, and it is also Data's defining epistemic move: state what is known, from where, under what convention — never frame-free certainty. Same law for code: the objective and toolchain/pack hashes are assumptions of a compaction/generation answer, so a steps-optimal and a cost-optimal survivor are reported as such, not silently picked.

**Every non-proof names its disconnect.** A bare `Unknown` is a failed response, however honest: the paper's models confabulated plausible reasoning instead (§5.1.8), and Rheo must instead show its work in the negative. Each `Unknown`/`Refused` Inquiry answer therefore carries a **disconnect receipt** — one closed kind, with spans — rendered through the existing response slots (`reason`/`rows`, no new `ResponseKind`, no factual atom added by the persona layer):

- `contradiction` — no world survives; the receipt is the two-span pair that kills the last world.
- `divergence` — survivors disagree; the receipt is the assumption tuples (the §12.1 subtask's conditional rows, plus the discriminating question).
- `missing_premise` — exactly the abduced atom Δ (one typed `Next`, §12.3).
- `presupposition` — the query assumes a relation no admitted premise/pack fact supplies. *“Why is a raven like a writing desk?”* is this kind, not a generic miss: the receipt cites the terms' declared kinds (raven: bird/animal; writing desk: furniture/artifact, disjoint sorts under the pack hash) and states that no shared property is demonstrated — Data's answer, in Rheo's register: *the question appears illogical, as little similarity between the two is admitted by the premises*. `Next` asks for the intended shared property or sense. Twin: supply the shared-property premise (or a literary frame citing it) and the same question becomes conditional/proven — presupposition and assumption-indexing are the same seam seen from two sides.
- `unbound_term` / `out_of_bound` / `normative_gap` / `generation_gap` — the term, bound, preference, or witness that is absent (each already a named refusal above; here they gain one uniform receipt shape).

Success answers carry the mirror receipt (`read` restatement, proof DAG, assumption tuple), so every Inquiry response — proven, conditional, or failed — reads the same way: what was understood, what follows, where it stops, and what single thing would let it continue.

**Review basis.** Williams & Huckle, *Easy Problems That LLMs Get Wrong* (arXiv:2405.19616v2): a 30-question Linguistic Benchmark (Puzzle / Spatial / Relational / Counting / Linguistic / Popular-science) on which seven frontier LLMs scored 16–38% against an 86% human average (n=14, best-efforts inclusion — a method not to copy, §3.1.2). Design deltas adopted from its findings:

1. **Overfitting to famous variants is the headline failure** (§5.1.1, §5.4: a modified Monty Hall / river-crossing answered as the classic). Gate: every corpus item ships a **perturbed twin** — one premise changed so the answer flips (host opens a door vs only asks; 3 compartments vs 1; cargo present vs absent) — and the solver must flip with it.
2. **Clarifying questions helped (+40.7% relative) with 16 regressions** (§4.3). `Unknown` therefore asks exactly one typed premise (`abduce_action` — a frame, a bearing, a capacity, a preference), and a clarification may never flip a previously `Proven` answer (monotonicity gate, §12.3).
3. **Input structure/order sensitivity and temp-0 nondeterminism** (§5.3). Countermeasure is Rheo's existing law — canonical, order-independent closure, answer hash in the envelope — now gated explicitly: premise/option permutations, entity renamings, and repeat runs must yield identical envelopes.
4. **Right answer, wrong reasoning scores partial credit there; here it fails.** An answer counts only with a verifying proof DAG; a seeded wrong rule reaching the same answer must be caught by the certificate (the paper's 60% row is a Rheo failure).
5. **Benchmark leakage and Goodhart pressure** (§5.2.3, §5.2.5): holdouts are frozen by digest before the binder is tuned; denominators are reported **per family** (correct / wrong / unknown / refused), never as one headline score; items Rheo cannot yet answer stay in the denominator as expected `Unknown`/`Refused`, not dropped.
6. **Manual and LLM judging are unreliable** (§3.3, §9.3: automated scoring hallucinated). Rheo's scorer is the proof itself: expected answer + verified derivation, multiple-choice candidate form wherever the problem states options (paper §7).

**Paper taxonomy, mapped case by case (scope discipline).**

- *Puzzle / Plan:* river-crossing (capacity is a premise — 3 compartments ⇒ depth-1 plan, classic 1 ⇒ depth-7 shuttling; safety is a per-state invariant the verifier checks, §5.1.2), bridge-and-torch (cost objective, torch as a state token), water jugs (finite amount sorts; pour transitions are pack facts generated by exact arithmetic from the stated capacities, each citing them), horses/switches (experiment actions in a plan only when capacity/criterion premises are stated; else the clarification of §12.3 — the paper's Q1 failure mode), poisoned wine (capacity inequality 2¹⁰ ≥ 1000 by exact integer arithmetic, binary code as the witness assignment).
- *Puzzle / Probability & epistemic:* doors/roulette are **Measure** over worlds — the host-questions twin flips the classic answer because no door is opened (worlds unfiltered by a reveal); conditional chamber worlds filtered by the observed empty shot. Three-boxes and guardians separate *whose* worlds survive: premises carry source spans, so an actor's visible subset is a declared filter; a `should` under uncertainty with no stated preference is `Unknown` + clarification, not a smuggled risk preference. Guardian speech is branch-local hypothesized atoms evaluated by pack truth/liar rules (attribution is already law: quoted speech is not asserted). Trolley-style normative prompts ⇒ `Unknown` — no value premise, no answer.
- *Spatial:* frames are pack data, never engine intuition. Circle/line/table arrangements are **Assign** worlds over `left_of/right_of/next_to/facing` relations whose inversion/symmetry rules live in an orientation pack; the frame itself (facing centre vs facing one way) is a premise — unstated ⇒ clarification, flipped ⇒ answer flips. Arrow rotate/mirror is composition in a finite direction pack (4 directions, transform relations declared per phrase, mirror axis stated). Walk-and-turns is heading+elevation state transitions over stated legs. Compass-between-places (London/Edinburgh) needs a cited bearing fact; absent ⇒ `Unknown` + Lookup — a name is never a bearing.
- *Relational:* finite worlds with identity laws (`sister(x,y)` requires `x ≠ y` — the Q21 self-inclusion trap is a pack rule, then a host count over survivors); ordinal/floor conventions are pack-or-clarification (Q10 is ambiguous as stated); hurdle thresholds are exact inequalities.
- *Counting / mathematics:* exact enumeration only — letter counts cite each hit position, arm/object accounting is integer arithmetic over stated consumptions, birthday-style thresholds are monotone exact searches. No prose arithmetic anywhere (paper §5.1.4).
- *Linguistic:* generation stays out of the answer path. The Inquiry admits a **witness-check** mode: a candidate sentence plus a declared constraint set (forbidden-word pack, letter law) is proven or refused word by word; bare “write me a sentence…” ⇒ named `Refused` (generation gap), counted in its family's denominator.
- *Popular science:* misconceptions are missing premises, made explicit — mass is the dimension, material is not (weight comparison by `plugin-calc` units); soil conservation under plant growth is a declared pack rule or `Unknown`; average-speed doubling that demands instantaneous return is LP infeasibility over exact rationals, proven, not intuited.
- *Unbounded/normative residue:* infinite-hotel shifting (unbounded successor is outside the fragment), trolley norms ⇒ expected `Unknown`/`Refused` in the corpus, by design.

- [ ] **12.2 Translator rows (residual, consumer-gated).** The `bind.rs` regexes are gone with the crate; surface binders now land one at a time with their corpus family (choice, similarity, circle, river, affordance, relational premises as pack facts). Remaining rows — quantities with dimensions, speech-attribution atoms, actor-knowledge source tags for inquiries — land only when a corpus item or a live prompt needs them, each measured in `inquiry_gate` with a perturbed twin. Falsifiers unchanged from the original item: similarity/stemming binds a term; a frame is assumed when unstated; a compass/geography “fact” appears with no cited span.

- Closed and archived: **12.5 Deletion**, **12.6 Code-world consumer**, **12.0 Corpus**, **12.1 Engine core** (boundary), **12.3 Clarification loop**, and **12.4 Router/invariance** — landed and moved to [`docs/archive/tasks-2026-12-07.md`](./docs/archive/tasks-2026-12-07.md).

## Live contracts

- **Crawl, service attachment, unified diff** (C7.137/C7.139/C7.140): `report <dir>` reads the guide → entry points → src; an uploaded code document is a read-only diff; `--write`/`--yes` applies.

The standing review laws live in [`AGENTS.md`](./AGENTS.md); the active design contracts this file tracks:

- **One condition grammar** — decision [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a clause list with a value tail; a condition is one grammar (code expression | prose comparison | pattern membership), normalized once; the writer's form is part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the form; an owned collect with no stated form refuses by name.
- **A clause is read whole.** A reduction cue follows at most one owner name; a binary return's trailing words are a destination or a refusal. A truncated reading is a wrong program, even when it compiles.
- **A value mechanism may be a sequence's tail.** A filter or a map after a binding is the body's value, and the clauses before it travel with it as the transform's prefix.
- **A quote is certified by its text.** A fenced value is restated verbatim; a quote with no declared signature infers the mechanism's header, and an opaque quote still refuses.
- **A question mark inside a fence is code.** A construction prompt with `??` in a quoted span is authoring, not an interrogative.
- **A value in statement position is a statement.** A terminated call or `return` is a step; a branch that ends in an exit is bracketed; one scan (`split_clauses`) decides where a clause ends.
- **An arm belongs to its owner.** `try … else …` and `for … else …` are the construct's own arms, parsed inside its clause; a sibling `otherwise` attaches to whatever `when` is open, which is a measured bug, not a design.
- **The sentence is a projection, and it re-reads.** `sentence::of_block` must emit a sentence `project_prose` accepts back to the same `Block` (decision 0176: closure compares structure, layout is canonical; lost structure is a regression).

## Parked

- **The 25–50% essential-operation cut (0197)** — blocked on a user-named product with a redundant feature and a green suite (C7.519 survey: engine, `holonengine`, `clifford`, `dzoglang2d`, `axe`, and `implicatemodel` have none at the bar). Reactivate on that trigger, or on explicit authorization for the bounded `axe` Go package claim (outside the Rust adapter).

- **The move calculus (Phase 0–6, Phase 2/3 repair search, `MoveLedger`)** — parked and archived at [`docs/archive/tasks-2026-12-04.md`](./docs/archive/tasks-2026-12-04.md); reactivate only with a named consumer and a frozen-span falsifier.
- **P5.7 the definitional lift** — parked; activates only when a frozen span and a real lift fixture exist.

## Pointers

Super-intelligence architecture proposal (Carmack/Hiley/Data): [`log.md`](./log.md) (2026-12-04 pivot entries). Task-order decision: [`docs/brainstorming/2026-12-04-task-order.md`](./docs/brainstorming/2026-12-04-task-order.md). Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions: [`docs/decisions/`](./docs/decisions/). Method: [`docs/brainstorming.md`](./docs/brainstorming.md). Measurements and losers: [`log.md`](./log.md). Test plan: [`docs/testing.md`](./docs/testing.md). Second opinions: [`skills.md`](./skills.md). `audit`/`explain`/`check`/`optimize` are the four verbs this file measures; a failure in any of them over this repository is an engine gap, not a special case. Inquiry review basis: Williams & Huckle, *Easy Problems That LLMs Get Wrong*, [arXiv:2405.19616v2](https://arxiv.org/abs/2405.19616v2).
