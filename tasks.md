# Tasks — rheo-llm

> **Keep this file under 1000 lines** (relaxed 2026-12-04 from 300). An index, not a ledger: the dream acceptance, one checklist per program item, the live contracts, and the defects with no program owner. A measurement narrative, an attempt or a loser goes to [`log.md`](./log.md); settled work goes to `docs/archive/tasks-YYYY-MM-DD.md` (this pass: [`2026-12-06`](./docs/archive/tasks-2026-12-06.md); earlier: [`2026-12-05`](./docs/archive/tasks-2026-12-05.md), [`2026-12-04`](./docs/archive/tasks-2026-12-04.md)).

**North star.** Generalized intelligence over Rust, code in general, and prose: a feature request becomes a checked program; a body becomes its contract in prose; a document's claims are judged as clauses with spans. Commander Data reasoning to the essential function — not a pattern matcher, not an LLM in the answer path. One relational-equational-inductive complex (**Deduction $\sqcap$ ⋈ Equivalence $\equiv$ ⋈ Generalization $\sqcup$ + Abduction $\Delta$**) condensing both prose and code to the smallest set of distinctions from which the rest is derived.

**Motto.** One complex, two projections, one order, one ledger. Deduction unfolds ($\sqcap$); Equivalence relates shadows ($\equiv$); Anti-Unification enfolds ($\sqcup$); Abduction probes the boundary ($\Delta$). Form, not magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the package list, plus `cargo clippy --workspace --all-targets`, from a **clean checkout** ([AGENTS.md](./AGENTS.md) rule 14). Format by explicit `-p` list, never `cargo fmt --all`; run without `CARGO_TARGET_DIR`; symlink `training/lexicons`, `training/books` and `corpora/text` into the checkout and export `RHEO_LEXICONS`. The gate caps itself at 13 threads.

**Checkbox legend.** `[x]` means the item is **closed**, in one of three ways: a **landed change** (with its test and gate), a **measured boundary/refusal** (the finding is recorded; no feature shipped), or a **dropped/superseded** task. The status line splits the count so "checked" is never read as "shipped".

## Status (2026-12-06)

Milestone 9 is closed (9.0–9.6). The 25–50% essential-operation cut is blocked on a user-named product; three library/session items remain open. Phase 10’s plan and Neon review are complete; 10.1–10.5 are the implementation ladder. Phase 11 (Smart Personality) is planned. The closed phases and the 2026-12-04 status snapshot are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

## The dream (acceptance)

Closed dream items (C7.527, C7.529, C7.525/C7.526, the core-distinction measure, and real-world usability) are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

Closed dream & program items (`D1`–`D4`, `D6`, `P0`, `P1.1`–`P1.10`, `AA`–`CC`, `5.1`, `6.1`, `7.1`, and dropped losers) are archived at [`docs/archive/tasks-2026-12-04.md`](./docs/archive/tasks-2026-12-04.md); the 2026-12-05 checked items are at [`docs/archive/tasks-2026-12-05.md`](./docs/archive/tasks-2026-12-05.md).

## Priority 1 — The Super-Intelligence Triad (S0–S5: One Complex, Zero LLM)

> **Architectural pivot (2026-12-04, Carmack / Hiley / Data review):** Unify prose and code inside **ONE Complex** powered by **Deduction (Unification/Datalog, $\sqcap$) ⋈ Equivalence (Proof-Producing Relational E-Graph, $\equiv$) ⋈ Generalization (Plotkin Anti-Unification / LGG, $\sqcup$) + Abduction (Counterfactual Branch Inquiry, $\Delta$)**. Full dialectic and losers: [`docs/archive/tasks-neon-proposal.md`](./docs/archive/tasks-neon-proposal.md).

### S0–S3 — closed (2026-12-05)

S0–S3 are closed by decisions [0183](./docs/decisions/0183-coverage-gate.md), [0185](./docs/decisions/0185-s2-closure.md), [0186](./docs/decisions/0186-s3.2-close.md), and [0188](./docs/decisions/0188-s1-closure.md). Each item's gate, measured state, and falsifier is in [`docs/archive/tasks-2026-12-05.md`](./docs/archive/tasks-2026-12-05.md):

- **S0** — 8-primitive `CoreIR`, ten leaf variants retired, one `Complex` pack, `panics`/`pure` propagation, the AST lenses, and signed clauses.
- **S1** — proof-producing e-graph, four axioms with oracles and tested sites, Pareto extraction, and the text-law oracles.
- **S2** — Plotkin LGG, typed `ΔR_dist`, the typed near-duplicate quotient (fell 18 → 1), prose factoring, and typed abduction.
- **S3** — `DomainPack`, compositional prose projector, frozen prose/cross-domain/multi-language holdouts.

### S4 — Whole-Project Whitepaper↔Code Goal Super-Compiler

**S4.1 closed (decision 0187):** five laws on one `Complex` (no-link, CPU closed set, missing test, contract pair, workspace orphan), 2-span receipts, and the synthetic `fracture-site` witness; archived at [`2026-12-05`](./docs/archive/tasks-2026-12-05.md).

**S4.2–S4.4 closed** by decisions 0190, 0192, 0194, 0195, and 0196: the four CEGIS theories, the certified join/math/dead-guard appliers, the generated-code wins, and the super-compiler metric. Full receipts archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

### S5 — The Self-Hosting Gödel Capstone (Rheo Optimizes Rheo)

**S5.1/S5.2 closed** with the recorded boundaries: the controlled Denominator-B capability proof and the whitepaper condensation (the product-scale and natural-core claims are not met). Full receipts archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

## Priority 2 — Ergonomics & Third-Party Tooling

### Ergonomics — real-world daily usage (8.1–8.6)

**Acceptance.** A user can point Rheo at files (`@path`), get identical structured envelopes on CLI and service, never hang on a cold LSP or unlabeled library guess, see an actionable `next` command on every refusal, and configure project defaults once in `rheo.toml`.

**P2 is complete** (8.1–8.6): `@path` parity, actionable refusals, `rheo doctor`, `--timeout`, `rheo.toml`, multi-document comparison, library attribution, and TTY progress. Full receipts archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

Non-essential 8.x artifact/counter-removal items remain archived at [`docs/archive/tasks-2026-12-04.md`](./docs/archive/tasks-2026-12-04.md); reactivate only with a user report. Preview-first write safety, unified diffs, project crawl, and service code attachments are live contracts.

### Plantools — unified third-party tool harness (9.0–9.6) — closed

Milestone 9 is closed: the shared request/envelope seam, exact-name catalog, MCP client with `/mcp` aggregation, bounded planner and chain, the span-certified transform IR with the regex matcher, and the 9.6 clean gate. Full receipts are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

### Super-Compiler Codegen (10.0) — milestone 9 closed

**Activation.** Milestone 9 is closed. 10.0 (the research and plan) may start.

**Acceptance.** One request names a prose specification and a project root; the engine reads both and returns a **git-style changelog of proposed changes** — deletions, updates, and generated code — each with a two-citation receipt (spec span, code span or missing-body site). Nothing is written unless the request says `and save` or the CLI is started with `--yes`. The user can accept one change, a named set, or all.

The grammar must accept:
- `Using docs/whitepaper.md, suggest improvements to ./`
- `Does the code match whitepaper?` (`the code` = `./`; `whitepaper` resolves by a shallow, case-insensitive search for a document named `whitepaper`).
- `What can I delete in the code that doesn't follow the whitepaper?`
- `Generate code for whitepaper` (a spec claim with no code body).
- `Make a python script that calls llama.cpp Qwen3VL model to analyze an image contents.` (a prompt-only specification; no document).

- [x] **10.0 Research and plan Super-Compiler Codegen.** Decide the smallest product over the existing pieces: `report <dir>` (guide ↔ code findings), `rheo-read` (prose claims and spans), the code reader/`CoreIR` (contracts and bodies), and `rheo-code::transform` (span-certified edits). Deliverable: a decision paper and a task ladder covering (1) spec/root resolution (explicit path, or a shallow `whitepaper` search; `./`/“the code” as root; no document = prompt-only spec); (2) the proposal IR (stable change id, kind delete/update/generate, spec citation, code citation, unified diff, basis); (3) the matching laws (a missing body for a stated contract; a code guard outside a spec bound; a code symbol with no spec claim; a spec claim with no body; a duplicate or contradictory implementation); (4) the accept grammar (`and save`, `accept 3`, `accept all`, `--yes`) and the no-write default; (5) the oracle (a covering test or compiled differential for an update; a named refusal for an unproven generation); (6) the measurement corpus (this repo's whitepaper + `crates/`; a small Python/TS project; the generated-code case). Falsifiers: a proposal without a two-sided citation; a write without `--yes`/`and save`; an accepted change that fails its oracle; a spec-name search that reads a random document; a “does it match?” answer with no change list. Depends: milestone 9 (closed). **Executed (C7.539):** decision 0202 fixes the spec/root grammar, the proposal IR (`id`, `kind`, spec span, code span, unified diff, basis), the accept grammar (`and save`, `accept 3`, `accept all`, `--yes`), the oracle, and the falsifiers. The measured `report ./crates` changelog finds **5,126 bodies / 39 operations (0.76%)**, **1 architecture contradiction**, **168 missing tests**, **3 duplicate groups**. The first proposal executed is the byte-identical `agent::value`/`route::value` cut: `route::value` is `pub(crate)`, `agent.rs` calls it, the local copy is gone, `one_value` is the oracle, and the changelog falls **3 → 2** duplicate groups (the remaining two are named false positives). The architecture contradiction (`whitepaper.md:555` vs `rheo-read/Cargo.toml:16`) is resolved (C7.541): `plugin-lsp` left `rheo-read`, the reader’s `--public-tested` is a named refusal with a next, the CLI keeps the global 168 missing tests, and `report ./crates` prints `architecture: none`.

- [x] **10.0a Neon second opinion on the phase-10 plan.** Before implementation, ask Neon (`skills.md`: `agy -p "<one concrete question>" --model gemini-4-neon --mode plan`) for the best plan to address Phase 10 in the current Rheo project: the spec↔code proposal layer, the shallow `whitepaper` search, the accept grammar, and the preview-first write boundary. Supply [`docs/whitepaper.md`](docs/whitepaper.md), `docs/philosophy.md`, `docs/testing.md`, `docs/plantools.md`, and the 10.0 scope; save prompt/reply under `docs/brainstorming/2026-12-06-milestone-10-codegen-neon-{prompt,reply}.md`; accept or refuse the advice with a stated reason. Advisory only, confirmed against the source or a measured gate. Depends: 10.0. **Prompt saved** at `docs/brainstorming/2026-12-06-milestone-10-codegen-neon-prompt.md`; the reply is pending at `...-reply.md`. The two questions: the smallest sound `rheo-read -> plugin-lsp` fix, and whether the proposal IR needs a `Complex` pack from the start. **Closed (C7.540):** Neon chose **(b)**: move `public_tested` to the CLI/host and drop `plugin-lsp` from `rheo-read`; the exact spec sentence is `whitepaper.md:555` (“`rheo-read` does not build the LSP or bash clients”), and the architecture table lists no `plugin-lsp`. Option (a) would put a Rust-only, file-walking scanner into the language-neutral, I/O-free engine and add a `plugin-lsp -> rheo-reason` edge. The oracle is `cargo tree -p rheo-read` without `plugin-lsp`, 0 real architecture findings, the four relocated fixtures, and a named `rheo-read --public-tested` refusal. For the proposal IR, keep the flat row first with `before_hashes` and `oracle`, a deterministic id, and one atomic multi-file proposal; a `Complex` pack is forced only by the cross-proposal conflict/prerequisite falsifier.

- [x] **10.1 Proposal IR and preview-first accept grammar.** Add the `Change { id, kind, spec span, code span, diff, basis, before_hashes, oracle }` row and the `and save`/`accept 3`/`accept all`/`--yes` grammar. Gate: a proposal renders a git-style changelog; a write without an accept directive is impossible. Depends: 10.0. The id is deterministic from `(kind, spec citation, code citation)`; one logical fix that touches several files is one atomic multi-file proposal. **Closed (C7.542):** the flat `Change { id, kind, spec, code, diff, basis, before_hashes, oracle }` row is live in `rheo-code::proposal`; the id is deterministic from `(kind, spec, code)`; `Accept::parse` handles `accept 3`, `accept 1,3`, `accept all`, `and save`, and `--yes`; `certify` refuses a preview write (`no_accept`), a stale hash (`stale`), a generation over an existing file (`exists`), and a refused or failed oracle (`oracle`). The `./crates` changelog measures **0 delete/update proposals**: architecture none, 2 duplicate groups (both named false positives), 0 contract pairs/4 refusals, 168 missing tests (review items, not cuts). One real duplicate introduced by this module (the local `Refusal`) was caught and cut, **4 -> 2** groups. Tests: `rheo-code` **51 + 2 + 1**, workspace clippy 0. The 25–50% cut remains blocked on a user-named product.
- [x] **10.2 Spec/root resolution.** Explicit spec path; a shallow, case-insensitive document search for a named `whitepaper`; `./`/“the code” as root; a prompt-only spec. Gate: each example in decision 0202 resolves; an absent or ambiguous name refuses/clarifies by name. Depends: 10.0. **Closed (C7.544):** `rheo_effect::request::{SpecSource, SpecAction, SpecRequest, SpecResolution}` and `resolve_spec(prompt, root)` are the one resolver. It accepts an explicit `Using docs/whitepaper.md, ...`, a shallow case-insensitive search of the root and its immediate directories for `whitepaper`, the root cues `./`/`.`/“the code”/“the project”/“this repo”/`to <dir>`, and a prompt-only spec. Absent/ambiguous/root names refuse or clarify by name (`spec_not_found`, `spec_document`, `spec_root`, `spec_name`; `Clarify { candidates }`). The five decision-0202 examples and the absent/ambiguous/root cases pass; `the_cli_and_the_service_resolve_the_same_spec` compares every example on both surfaces. The `ask` changelog route is 10.3/10.4, not this resolver. Tests: `rheo-effect` **27**, `envelope_keys` **5**, workspace clippy 0.
- [x] **10.3 Delete/update/generate matching laws.** Contract/guard mismatches, a stated contract with no body, a code symbol with no spec claim, and a reported duplicate. Each row carries both citations. Gate: a one-sided row is a refusal; a missing test is a review item, not a deletion. Depends: 10.1, 10.2. **Closed (C7.545):** `rheo-cli::proposal` maps the report findings to flat `Change` rows. A missing test is a `Generate` with `Oracle::Refused` (a review item, never a deletion); a contract finding or architecture contradiction is an `Update`; a duplicate is a `Delete` only for a real operation — trait defaults, named constructors, quoted aliases, and private-state scaffolding are named refusals. The real `./crates` changelog is **0 delete, 0 update, 168 generate**; refusals are 4 contract sections, 2 duplicate false-positive classes, and 1 cross-owner alias. Every row carries both citations; a one-sided row is a refusal. The `report` prints the changelog; `rheo-cli` bin **106**, clippy 0.
- [ ] **10.4 Oracle and per-change apply.** A covering test or compiled differential for an update/delete; a named refusal for an unproven generation; `accept 3` applies only that row. Gate: an accepted change whose oracle fails is reverted; the unfrozen rows stay byte-identical. Depends: 10.3.
- [ ] **10.5 Changelog parity and phase gate.** The CLI and service emit the same changelog for a fixed spec/root fixture; the four falsifiers in 0202 fail by name. Gate: `RHEO_REQUIRE_INPUTS=1` + clippy from a clean checkout. Depends: 10.1–10.4. The multi-select falsifier: a delete of `foo` plus an added `tests_foo` on disjoint files both pass the hash check but fail to compile; when selective `accept 1, 3` or a persistent queue is supported, lift the proposals into a `Complex` pack (`proposes`, `deletes_symbol`, `requires`, `conflicts`).

### Smart Personality — Data-like responses (11.0–11.6) — milestone 9 closed

**Activation.** Milestone 9 is closed; milestone 11 may start. **11.0 (the plan) is the only item that lands early.** The shared envelope and tool harness from 9.x are its substrate.

**Acceptance.** Every answer is a deterministic projection of its `Envelope` (status, basis, rows, reason, `next`) plus a request context. The response may add **dialogue acts** and an optional declared **frame**; it may not add a factual atom. A solicitation renders only an existing `next`; an evaluation is a labelled stance, never evidence; no filler, no model call, and no second response table. Spec and falsifiers: [decision 0201](docs/decisions/0201-smart-personality.md).

- [x] **11.0 Plan Smart Personality from `personality.md`.** Assessment: the profile already specifies the right character (literal, exact, full forms, zero filler, clean termination). Gaps: it is a style spec rather than a response law; “exhaustive” must be bounded by intent; “no trailing prompts” must yield to a solicitation that renders a concrete `next`; and it has no no-new-claim or measurement gate. The plan is one response projection over the existing envelope, a `ResponseKind` catalog (act pattern + guard + typed slots), a total selector, and a no-new-claim/no-filler gate. Lands now; later tasks blocked on 9.2–9.5.
- [ ] **11.0a Neon second opinion on the response-law seam.** Before 11.1, ask Neon (`skills.md`: `agy -p "<one concrete question>" --model gemini-4-neon --mode plan`) whether the envelope-projected `ResponseKind` table is the right seam or whether the catalog should be a `Complex` pack from the start. Supply `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`, and decision 0201; save prompt/reply under `docs/brainstorming/2026-12-06-milestone-11-neon-{prompt,reply}.md`; accept or refuse the advice with a stated reason. Advisory only, confirmed against the source or a gate. Depends: 11.0.
- [ ] **11.1 `Response`/`Act`/`Stance` in `rheo-effect`.** The envelope carries a response projection: `Act::{Inform, Derive, Refuse, Clarify, Solicit, Acknowledge, Evaluate(Stance)}`, `Response { acts, text, cited, next }`. The CLI and service share it; `next` and the bases are unchanged from the answer. Gate: one answer renders one `Response` on both surfaces with byte-identical acts and `next`. Depends: milestone 9 (closed).
- [ ] **11.2 `ResponseKind` catalog and total selection (`rheo-persona`).** Each kind is a row: name, act pattern, guard over `(intent, status, basis, has_next, frame)`, and a slot template. Selection is deterministic and total; no match is `no_response_kind`. A new kind is a row, never a branch. Gate: the context grid selects exactly one kind or the named refusal; no guard reads a document type or entity name. Depends: 11.1.
- [ ] **11.3 No-new-claim and stance gate.** The renderer concatenates only typed slots from the envelope plus declared act tokens; a factual atom outside the slots fails. `Evaluate(Stance)` is tagged, excluded from the ledger, and absent from the default table. Gate: a seeded `$5`/name/number injection fails; a stance never enters the ledger. Depends: 11.2.
- [ ] **11.4 Data register renderer.** Full lexical forms, exact numerals and units, enumeration bounded by intent and requested scope, explicit signposts, clean termination. Gate: token check (no contractions, apologies, hedges, sycophancy, emotional words), exact numbers, byte-identical determinism; the renderer is measured, not called “instant”. Depends: 11.2.
- [ ] **11.5 Pragmatic frames.** `Frame::{Literal, Service, Document, Repair}`; a `Solicit` renders only a non-empty `Next`; an `Evaluate` requires a declared stance. Coffee fixture: literal `Inform` by default, `Inform + Solicit` only under the service frame with a concrete next action, promotion as `Evaluate(Cordial)` (never evidence). Gate: a solicitation without `Next` refuses by name; the stance is excluded from the fact set. Depends: 11.3, 11.4.
- [ ] **11.6 Personality gate and frozen corpus.** A prompt×context corpus (profile, literal lookup, inference, refusal, ambiguity, service frame, multi-part) pins expected kind, acts, bases, and `next`; a seeded filler and a seeded uncited claim both fail; no contradiction is introduced. `personality-plugin` profile answers render through `Inform` with `Basis::Declared`, not a second path. Gate: `RHEO_REQUIRE_INPUTS=1` + clippy from a clean checkout. Depends: 11.1–11.5.
- [ ] **11.7 Pragmatic goal-precondition plan (the car-wash falsifier).** The goal `wash(car)` requires `at(car, wash)`; `walk` moves the agent and `drive` moves the car, so `drive` is the only admissible action. The engine derives this from a closed domain pack (`goal`, `requires`, `action`, `effect`) or returns `Unknown` with the missing premise; a distance (`50 m`) is never a reason, and the car-wash lexicon is pack data, not an engine branch. Falsifiers: a coffee-shop prompt with the same distance does not borrow the rule; a pack without `at(car, wash)` abstains; a distance-only prompt is `Unknown`; a second domain is a second pack, not an engine edit. The same goal/context law governs the code-revision guard (C7.546): a revision verb and a prior artifact decide, not a keyword. Gate: the car-wash fixture derives `drive` with the goal/precondition/action/effect citations; the coffee, no-pack, and distance-only cases refuse or `Unknown`; the prose holdouts are unchanged. Design: [decision 0203](docs/decisions/0203-pragmatic-goal-precondition.md). Depends: 10.0; uses the `DomainPack` law.

### Library-derived knowledge & session scope (0199–0200)

Closed items (C7.514–C7.524) are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md). The open items follow.

- [ ] **The 25–50% essential-operation cut (0197) is blocked on a user product.** C7.519 survey: the engine, `holonengine`, `clifford`, `dzoglang2d`, `axe`, and `implicatemodel` have no feature-level redundancy at the bar. The best is `axe` (Go, green): provider send/codec unification ≈**−456 / 1,973 = 23% of the provider package**, 7% of the app, below the target and outside the Go adapter. Next trigger: a user-named product with a redundant feature and a green suite, or authorization to take the `axe` bounded package claim.
- [ ] **The global-library scope union (0200).** The session manifest lists attached documents; a library entry is a second scope. A pack-level union (library keys + session keys + `Declared`) is the next reader projection, not a second store. Gates: a shared content key is one derived body; a changed lexicon invalidates; an upload never enters `rheo ls` unless added.
- [ ] **Service `--knowledge-dir` / `RHEO_KNOWLEDGE_DIR`.** Name the sidecar root independently of `--state-dir` for operators who keep it beside `~/.config/rheo-llm/library`.

## Priority 3 — Unowned Reader/IR Defects

P3 is complete (C7.459–C7.465): the triple-quoted span law, the struct-literal terminator, the terminator IR, and the two-shape spelling. Full receipts are archived at [`2026-12-06`](./docs/archive/tasks-2026-12-06.md).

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

- **The move calculus (Phase 0–6, Phase 2/3 repair search, `MoveLedger`)** — parked and archived at [`docs/archive/tasks-2026-12-04.md`](./docs/archive/tasks-2026-12-04.md); reactivate only with a named consumer and a frozen-span falsifier.
- **P5.7 the definitional lift** — parked; activates only when a frozen span and a real lift fixture exist.

## Pointers

Super-intelligence architecture proposal (Carmack/Hiley/Data): [`docs/archive/tasks-neon-proposal.md`](./docs/archive/tasks-neon-proposal.md). Task-order decision: [`docs/brainstorming/2026-12-04-task-order.md`](./docs/brainstorming/2026-12-04-task-order.md). Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions: [`docs/decisions/`](./docs/decisions/). Method: [`docs/brainstorming.md`](./docs/brainstorming.md). Measurements and losers: [`log.md`](./log.md). Test plan: [`docs/testing.md`](./docs/testing.md). Second opinions: [`skills.md`](./skills.md). `audit`/`explain`/`check`/`optimize` are the four verbs this file measures; a failure in any of them over this repository is an engine gap, not a special case.
