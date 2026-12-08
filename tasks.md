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

**Status.** Stage 12 is closed except 12.2 below. The law — finite worlds over one Complex; frames and packs are data; measures host-side over engine-checked worlds; every non-proof a named disconnect — lives in [`docs/whitepaper.md`](./docs/whitepaper.md) (Uniform Inquiry). The full design narrative (thesis, projections, assumption-indexing, disconnect kinds, review basis, taxonomy mapping) is archived at [`docs/archive/tasks-2026-12-07.md`](./docs/archive/tasks-2026-12-07.md). Packs: `corpora/packs/*.rhl`; gold: `corpora/gold/logic-inquiry.jsonl` (115 items, `inquiry_gate`, 0 wrong in every family).

- [ ] **12.2 Translator rows (residual, consumer-gated).** The `bind.rs` regexes are gone with the crate; surface binders now land one at a time with their corpus family (choice, similarity, circle, river, affordance, relational premises as pack facts). Remaining rows — quantities with dimensions, speech-attribution atoms, actor-knowledge source tags for inquiries — land only when a corpus item or a live prompt needs them, each measured in `inquiry_gate` with a perturbed twin. Falsifiers unchanged from the original item: similarity/stemming binds a term; a frame is assumed when unstated; a compass/geography “fact” appears with no cited span.

- Closed and archived: **12.5 Deletion**, **12.6 Code-world consumer**, **12.0 Corpus**, **12.1 Engine core** (boundary), **12.3 Clarification loop**, and **12.4 Router/invariance** — landed and moved to [`docs/archive/tasks-2026-12-07.md`](./docs/archive/tasks-2026-12-07.md).

## Priority 4 — Verifier interactions & learning (cross-domain)

Learning here is **pack/rule accretion under proof obligations**, never weight drift: a learned fact or rule is a cited, hashed entry whose tier never upgrades (`Declared` stays `Declared`), and every admission gate is precision-measured with a named falsifier. Order is priority; each item is consumer-gated (rule 13).

- [x] **L4.1 Verifier-in-the-loop for agents (first).** Landed 2026-12-07: the `check <path>:<fn>` surface now prints **both** verdicts labelled (round-trip `exact` plus `contract: holds|violated|refused`, failure exit on a violated/refused contract, envelope `reason_code: contract_violated`) — the round-trip-only `exact` was being read as a contract pass. Serve chat delegates check prompts to the CLI checker (root-confined) and MCP gained `rheo_contract_check` (`rheo_check` remains certificate verification). Verified live on all three surfaces against the fracture-shaped fixture (doc `energy >= 1.8` vs body `1.75` → violated with both spans; `1.8` → holds). Receipts in [`log.md`](./log.md) (2026-12-07, verifier-in-the-loop entry). *Extension same day:* MCP gained `rheo_add_function` / `rheo_modify_function` (preview by default, `apply=true` through the same compile/test/revert gate; unsupported languages are tool errors naming the adapter table — Go verified live). *Gap-fixing same day:* TypeScript LSP resolves an explicit classic `tsserver.js` (`initializationOptions.tsserver.path`: `$RHEO_TSSERVER` → workspace → Bun/nvm globals; TS7 ships none — its dev-preview `tsgo` LSP stalls this client, recorded as the reactivation trigger), Python `def` joined the function-source table so replace prompts detect, quoted-body unescaping preserves regex escapes, the prose-transform path-shape guard yields to the planner, the spec route stands down for planner-detected prompts, and planner auto-tests now run the package test script / unittest discovery (breaking py/ts replaces revert with named diagnostics). Make the pre-write gate the default agent call shape over CLI, service, and MCP: `check <file>:<fn>` and `optimize` preview return proof-or-refusal receipts *before* any write, and `--yes` applies only through the test/oracle gate (revert + named diagnostic on failure). Acceptance: replay the dzog3d agent's flow (`check` exact → preview diff → apply-or-revert) end-to-end on each surface with envelope parity; seeded bad edits (wrong body, breaking removal) apply **zero** times. Falsifier: a preview writes without consent, an applied edit leaves a red suite, or a surface answers a check with plausible text instead of a verdict.
- [ ] **L4.2 Clarification chains (two premises).** Extend 12.3's one-premise session loop: a disconnect naming a *minimal missing set* (`abduce_set`) is asked one typed premise at a time (Lookup → Probe → Question), each answer re-entering as a cited session assertion, until the proof closes or the set exhausts. Acceptance: a two-premise fixture (the engine's `h(?x) :- q(?x), r(?x)` shape) resolves over two user turns on the service, each turn's basis citing both assertions; a contradicted candidate is skipped, never asked. Falsifier: the loop asks for a premise already attested, re-asks after the set is exhausted, or an assertion silently upgrades tier. *Progress 2026-12-07:* assertion accumulation landed — `clarification_continuation` now re-asks with every assertion since the original question (two-premise chain resolves live with both `session:prompt` spans cited); the typed Lookup→Probe→Question ordering and serve-level contradicted-candidate skipping remain.
- [ ] **L4.3 Rule discovery on closed specs (consumer-gated).** Run `factor`/`propose_rule` only where a closed spec or corpus states its closure (Koragraph is the first natural witness: 1 lossless group). Each discovered rule ships with its counterexample scan recorded; a single proven counter-instance rejects it by name. Acceptance: the next natural closed spec factors losslessly (`covered == rederived`, zero ledger diff) or refuses by name. Falsifiers: a fragment group counted as a law; a rule admitted over a counterexample; open-ended mining over natural prose (rule 34's precision collapse is the standing warning).
- [ ] **L4.4 Translator cue rows (partition-driven).** New lexicon rows enter only from the measured miss partition (rule 37: negative 158, copula 117, no-shape 112 sentences) and only the way the class-inclusion cue did (rule 341): one row, a corpus that needs it, negative rows stated, precision measured on an untouched corpus. Acceptance: the named cause's count falls with zero precision loss on the gold set. Falsifier: a row lands on a guessed cue with no corpus, or a gold regression is waved through as recall.
- [ ] **L4.6 Persistent dialogue packs.** Session assertions and user-confirmed rules export to a hashed pack file (provenance: asserting turn/session, tier `Declared`); import merges into CLI/serve/MCP reads with digest verification; removing one entry removes exactly its dependents' answers. Acceptance: a two-session fixture — session 1 teaches two premises (refusal converts), session 2 (fresh process) answers from the pack alone with both spans cited; a tampered pack refuses by digest. Falsifier: an answer depends on a learned premise without its citation, or conversion is claimed without the session-1 refusal denominator. (Design: [`docs/brainstorming/2026-12-07-rheo-evolution.md`](./docs/brainstorming/2026-12-07-rheo-evolution.md).)
- [ ] **Ledger layout split (L4.6 enabler).** Separate record metadata from embeddings so library paths stop parsing the 151MB single-file ledger to answer scope questions. Acceptance: warm `rheo ls` and library-scope resolution <300ms with ledger digest semantics unchanged.
- [ ] **L4.5 Automated CEGIS counterexample harvesting (parked).** Today the discipline is manual and works (seeded mutants per law; losers recorded with witnesses). Automate only the cheap half now: any mutant that survives a grid joins that grid permanently in the same commit. Full harvesting (mutant generation, counterexample corpora) waits until new laws land weekly. Reactivation trigger: the first surviving mutant whose case is not added the same day, or a law-addition cadence that makes manual seeding the bottleneck.

## Live contracts

- **Crawl, service attachment, unified diff** (C7.137/C7.139/C7.140): `report <dir>` reads the guide → entry points → src; an uploaded code document is a read-only diff; `--write`/`--yes` applies.

The standing review laws live in [`AGENTS.md`](./AGENTS.md); the active design contracts this file tracks:

- **One condition grammar** — decision [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a clause list with a value tail; a condition is one grammar (code expression | prose comparison | pattern membership), normalized once; the writer's form is part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the form; an owned collect with no stated form refuses by name.
- **A clause is read whole.** A reduction cue follows at most one owner name; a binary return's trailing words are a destination or a refusal. A truncated reading is a wrong program, even when it compiles.
- **A value mechanism may be a sequence's tail.** A filter or a map after a binding is the body's value, and the clauses before it travel with it as the transform's prefix.
- **A quote is certified by its text.** A fenced value is restated verbatim; a quote with no declared signature infers the mechanism's header, and an opaque quote still refuses.
- **A question mark inside a fence is code.** A construction prompt with `??` in a quoted span is authoring, not an interrogative.
- **Learned structure keeps its tier.** A user-taught fact or pack rule is `Declared` with its citation forever; a discovered rule carries its counterexample scan. No admission path upgrades provenance, and a tampered pack refuses by digest.
- **A value in statement position is a statement.** A terminated call or `return` is a step; a branch that ends in an exit is bracketed; one scan (`split_clauses`) decides where a clause ends.
- **An arm belongs to its owner.** `try … else …` and `for … else …` are the construct's own arms, parsed inside its clause; a sibling `otherwise` attaches to whatever `when` is open, which is a measured bug, not a design.
- **The sentence is a projection, and it re-reads.** `sentence::of_block` must emit a sentence `project_prose` accepts back to the same `Block` (decision 0176: closure compares structure, layout is canonical; lost structure is a regression).

## Parked

- **Cross-document identity joining (entity/pronoun resolution).** Deferred by the 2026-12-07 evolution brainstorm: identity candidates are 0 and pronouns unresolved are 2,239 in the Bohm book, but a wrong merge is worse than an honest NoWitness. Reactivates only behind an entity-precision gold at or above the claim gates' bar. Design: [`docs/brainstorming/2026-12-07-rheo-evolution.md`](./docs/brainstorming/2026-12-07-rheo-evolution.md).

- **Subterm fold beyond the probe (measured 2026-12-07, lens extended).** The AST lens now projects fold heads mid-block, and the scan finds three candidates (cross-artifact `any` ×5; two 2-body `plugin-lsp` filter/map pairs, ΔR=0) — all refused on landing economics (std combinators, one-line sites). Reactivate when a user product shows repeated domain subterms above the gates.

- **The 25–50% essential-operation cut (0197)** — blocked on a user-named product with a redundant feature and a green suite (C7.519 survey: engine, `holonengine`, `clifford`, `dzoglang2d`, `axe`, and `implicatemodel` have none at the bar). Reactivate on that trigger, or on explicit authorization for the bounded `axe` Go package claim (outside the Rust adapter).

- **The move calculus (Phase 0–6, Phase 2/3 repair search, `MoveLedger`)** — parked and archived at [`docs/archive/tasks-2026-12-04.md`](./docs/archive/tasks-2026-12-04.md); reactivate only with a named consumer and a frozen-span falsifier.
- **P5.7 the definitional lift** — parked; activates only when a frozen span and a real lift fixture exist.

## Pointers

Super-intelligence architecture proposal (Carmack/Hiley/Data): [`log.md`](./log.md) (2026-12-04 pivot entries). Task-order decision: [`docs/brainstorming/2026-12-04-task-order.md`](./docs/brainstorming/2026-12-04-task-order.md). Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions: [`docs/decisions/`](./docs/decisions/). Method: [`docs/brainstorming.md`](./docs/brainstorming.md). Measurements and losers: [`log.md`](./log.md). Test plan: [`docs/testing.md`](./docs/testing.md). Second opinions: [`skills.md`](./skills.md). `audit`/`explain`/`check`/`optimize` are the four verbs this file measures; a failure in any of them over this repository is an engine gap, not a special case. Inquiry review basis: Williams & Huckle, *Easy Problems That LLMs Get Wrong*, [arXiv:2405.19616v2](https://arxiv.org/abs/2405.19616v2).
