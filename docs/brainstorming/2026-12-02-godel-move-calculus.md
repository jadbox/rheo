# 2026-12-02 — The bounded Gödel step: polishing v2 for coders, academics, and the public

## Question

Should `docs/proposal-gratification-v2.md` be polished into a general-purpose
tool for coders, academics, and the general public, and framed as a Gödel
Machine — and what is the smallest self-rewriting agent we can ship this year?

## Evidence

- v2 is 342 lines: a move calculus (M0–M6), three projections (repair, fold,
  prose), Phases 0–6, counters, gates, falsifiers.
- The whitepaper fixes the constraints: one complex, two projections, one
  ledger; exact compaction; no model in the answer path; `Unknown` is a result;
  a clause without a span refuses; form, not magnitude; no second algebra; no
  ZX; no prose generation.
- It also states the self-rewrite rule: *a self-rewrite is admitted by proof,
  not by score* — the laws' span diffs keep every named computation, every
  comment, the covering test, and an exact re-read.
- `tasks.md` measures: Rust 4347 / 0; Python 5739/5766; TSX 290/299; prose
  2258 claims over 40 docs, 0 contradictions over 252; optimizer 79+ proposals,
  170+ refusals, 0 failed; self-run on `rheo-rust/src` 3 proposed, 152
  unchanged, 15 refused.
- v1's mask was a recorded loser: the refusals are writer-side (bindings,
  borrows), not reader-side unknowns. The stop rule fired.
- The repair search is a DFS with `seen: HashSet<action-id>`, no frozen-path
  policy, no frontier, no form-based order.
- Schmidhuber's Gödel Machine rewrites any part of itself only after proving the
  rewrite increases expected utility. The proof search is the bottleneck; the
  global proof is usually infeasible.

## Constraints

- One logic, one algebra; no second execution model.
- No model in the answer path; no prose generation.
- A claim without a span is refused; `Unknown` is a first-class answer.
- Form, not magnitude; no scalar score.
- The one-year budget.
- The public surface must not overclaim; the academic surface must cite; the
  coder surface must diff.
- CPU-only; no heavy dependency.
- The clean corpus stays green.

## Voices

### Carmack — the builder

The Gödel Machine is a research brand, not a shippable feature. The smallest
thing that ships is a **receipt**: a rewrite that proves it erased no step,
kept the comment, preserved the contract, and passed the covering test. That is
one Gödel step, and it is testable.

The v2 plan is four products in one document. Cut Phase 3 (the frontier) and
Phase 6 (the lift) until a counter fires. The one-year slice is Phase 0
counters, Phase 1 move types, Phase 2 frozen repair, and a Rust fold slice with
termination, confluence, and extraction. The public surface is a renderer, not
a second engine: one JSON envelope, three views.

**Falsifier:** a self-rewrite that passes the test but changes the contract; a
public answer with no citation.

### Hiley — the process physicist

The whole is the ledger; the three audiences are projections, not three truths.
A public "summary" is a new artifact, not a compaction. If the public view
paraphrases, it has left the ledger.

The Gödel step is the whole reviewing its own shadow. It must preserve the
relation — contract, span, proof — not replace it with a shorter shadow. The
danger is optimizing the shadow: fewer laws, fewer bytes, and a changed
contract.

"General purpose" is a rung, not a ladder: the same law on code, prose, and the
public answer. If the public answer needs a new law, it is a second engine.

**Falsifier:** a fold that adds a law; a public answer that upgrades an
`Unknown` to a claim.

### Data — the grounded android

A Gödel Machine claim requires a proof of improvement. The proposal has a proof
of **no regression** plus a test. That is a bounded claim; label it a **bounded
Gödel step**, not a general Gödel Machine.

The public answer is a claim with a citation or it is `Unknown`. A fluent
paragraph with no span is a plausible completion; refuse it.

Every audience's answer must carry the same ledger: kept, moved, frozen,
refused. A public answer that omits the refused rows is a different, weaker
claim.

**Falsifier:** a public answer with no citation; a receipt that verifies after a
tampered step.

## Dialectic

They agree on the spine: one ledger, three projections; no second engine; the
public view must not paraphrase; the Gödel claim must be bounded; the plan must
be cut to a vertical slice.

They disagree on how much public surface is possible this year. Carmack wants
the receipt and the repair slice first; Hiley wants the public projection to be
a strict projection from day one; Data wants the proof label and the citation
before any public text.

The evidence that settles it: a 20-document public/academic test with citations,
and a self-rewrite receipt on `rheo-reason`. Neither exists yet, so the public
surface is a Q3 deliverable, not a Q1 promise.

## Critique

All three assume the public wants the same artifact as the coder. The public
wants a **decision**: *what does this say, is it consistent, what is unknown* —
not a diff. The proposal's `MoveLedger` is machine-facing; the public envelope
must be a renderer over the same ledger, not a new engine.

The Gödel Machine framing is a trap. It invites a global utility proof the
project cannot produce. The honest frame is a **bounded Gödel step**: a rewrite
proved to preserve the contract, erase no step, and reduce the law count, with a
test. "Whenever it can prove the rewrite will do better" becomes "whenever it
can prove the rewrite does not regress and is more concise in form."

The v2 plan is a program, not a quarter. Phases 0–6 in one year is how the
agent does not ship. The one-year deliverable is a vertical slice: repair +
Rust fold + one public/academic envelope. Defer the prose claim fold to a
measured slice, not a full phase.

"General purpose" needs a boundary: Rheo is a **cited reasoner** over a codebase
or a document, not a general chatbot. The public surface is *what does this say,
what contradicts, what is unknown*; it is not *write me anything*.

## Decision

Accept the polish, with the **bounded Gödel step** and the **one-year vertical
slice**. Defer the full Gödel Machine and the public generative surface.

## Plan for proposal improvements (before editing)

- [ ] **1. Add a scope section: "a bounded Gödel step."** Define `better`:
  `contract_preserved ∧ no_step_erased ∧ no_frozen_violation ∧
  law_count_after < law_count_before ∧ test_green`. A byte-shorter rewrite is
  not better unless the law count drops. State that global utility is out of
  scope.
- [ ] **2. Add "one ledger, three readers."** One machine envelope
  (`MoveLedger` JSON) and three renderers: coder (diff + test + law graph),
  academic (claim graph + citation + tier + contradiction pair + `Unknown`),
  public (kept / changed / unknown / why, with citations). No second engine.
- [ ] **3. Separate the three rewrites.** Artifact rewrite (local proof + test);
  law/table rewrite (a measured gate on ≥N real bodies, clean corpus
  unchanged); engine rewrite (a non-goal this year; it needs a semantic
  preservation proof the project does not have).
- [ ] **4. Add the Gödel-step admission law and receipt.** The receipt names the
  contract, the erased-step check, the frozen constraints, the law count
  before/after, the law graph, the covering test, and the re-read hash. A
  tampered receipt fails.
- [ ] **5. Add the self-application gate.** The agent runs on
  `rheo-reason`/`rheo-host`: a self-rewrite is admitted only with the receipt
  and a held-out check. This is the dogfood falsifier, not a demo.
- [ ] **6. Add the "no summary" guard.** The public and academic views quote or
  say `Unknown`; they never paraphrase. "Compaction is not summarization" is
  the law, not a note.
- [ ] **7. Add the academic citation shape.** A claim answer is
  `(claim, span, tier, contradiction pair)`; a missing support is `Unknown`
  with the missing link, never a plausible completion.
- [ ] **8. Add the best-bang phased plan.** Seven phases, one per month: (1) the
  repair receipt; (2) the frontier, only if `detour_needed > 0`; (3) the Rust
  fold and law graph; (4) the prose claim graph; (5) the bounded Gödel step on
  the engine's own source; (6) one ledger, three readers; (7) the last mile.
  Each phase has one benefit, one gate, and one falsifier; the full table is
  below.
- [ ] **9. Add the stop rules and the loser log.** No consumer, no build; a
  counter with no reproduced body closes the slice; a law that never fires is a
  loser.
- [ ] **10. Replace public jargon.** The public projection says kept / changed /
  unknown / reason; "frozen," "witness," "ledger," and "gratification" are
  internal names.
- [ ] **11. Add the held-out corpora.** A 20-document public/academic set with
  citations, and a Gödel-step set of rewrites that pass the test but change the
  contract (the falsifier).
- [ ] **12. Add the general-purpose boundary.** A cited reasoner over a codebase
  or document, not a general chatbot; the public surface is "what does this
  say, what contradicts, what is unknown," not "write me anything."

## Best-bang phased plan

The one-month slice is Phase 1, not the whole plan. Each later phase is scoped
to the smallest slice that produces one visible benefit, one gate, one
falsifier. Concrete examples for each phase are in
`docs/proposal-gratification-v2.md` §14.1; this note keeps the decision and the
benefit.

| phase | month | best-bang scope | benefit | gate |
| --- | --- | --- | --- | --- |
| **1. Repair receipt** | M1 | `FrozenPaths`, state hash, local witness, `MoveLedger`, `check --receipt` | “Fix this failing test and prove you didn't cheat.” | `frozen_violation = 0`; a seeded two-step detour greens; a tampered receipt fails. |
| **2. Frontier** | M2, **conditional** | partial order (frozen violations, distinct error classes, unresolved spans), state hash, adjacency | A repair that needs a temporary worsening finds the path, and the detour is explained. | `detour_needed > 0`; the seeded detour greens; `detour_without_frozen = 0`. |
| **3. Fold and law graph** | M3 | Rust only: termination, local confluence, canonical law graph + extraction, `use_coverage` | “The most direct fold” and “why it stopped”; the law graph is the explanation. | `project(fold(body)) == project(body)`; law count decreases; every critical pair joins or is named; test green. |
| **4. Prose claim graph** | M4 | the 40-doc / 2258-claim corpus: claim graph, order independence, re-extract witness, academic envelope | Claim graph + citations + contradiction pair + `Unknown`. | `prose_order_drift = 0`; re-extract zero diff; a paraphrase pair names the missing law. |
| **5. Bounded Gödel step** | M5 | the engine's own `rheo-reason`/`rheo-host`: the receipt, the `better` predicate, a held-out check | The agent reviews itself and proves the rewrite does not regress. | Contract preserved; no step erased; law count or residue improves; test green; a failed receipt reverts. |
| **6. One ledger, three readers** | M6 | coder diff + law graph; academic claims; public kept / changed / unknown / why | The same proof serves a coder, an academic, and the public. | The three views agree on the ledger; no public claim without a citation; the 20-doc held-out set. |
| **7. The last mile** | M7 | refusal `next`, one envelope, safe by default, doctor, policy file, timeout | The tool is usable by a new user without reading the docs. | A new user can install, run `doctor`, preview a fix, and gate CI with `--strict`; every refusal has a `next`; no write without `--write`. |

**Phase 1 — Repair receipt.** The month slice. It turns the DFS into a
proof-carrying repair: the test is frozen, the state is hashed, every edit has
a witness, and `check` verifies the ledger. Falsifier: a repair that greens by
editing the test; a receipt that verifies after a tampered move.

**Phase 2 — Frontier, only if measured.** The frontier is not built because it
is elegant; it is built only when `detour_needed > 0` on a clean corpus. If the
counter is zero, skip to Phase 3 and record the loser. The best-bang scope is
the partial order and adjacency, not a general planner. Falsifier: a frontier
that enters a frozen violation; a detour with no obstacle; a scalar weight.

**Phase 3 — Fold and law graph.** The coder's highest-value slice: a body is a
fold of laws, and the most direct fold is the shortest law sequence, not the
shortest byte string. Termination and local confluence make “most direct”
well-defined; the law graph is the explanation; `use_coverage` closes the
writer-side refusal class. Rust only; a second language is a later adapter.
Falsifier: a fold that changes the contract; a “concise” form that adds a law; a
non-joinable pair not named.

**Phase 4 — Prose claim graph.** The academic's highest-value slice: claims are
nodes, supports and contradictions are edges, and the ledger is the oracle. The
smallest scope is the 40-doc corpus, order independence, and the re-extract
witness. No general paraphrase. Falsifier: a summary counted as compaction; a
cut without a witness; a claim order that changes the verdict.

**Phase 5 — Bounded Gödel step.** The self-rewrite needs the receipt and the
fold. The proved predicate is `contract_preserved ∧ no_step_erased ∧
no_frozen_violation ∧ law_count_after < law_count_before ∧ test_green`. That is
a bounded Gödel step, not a global utility proof. Falsifier: a self-rewrite that
passes the test but changes the contract.

**Phase 6 — One ledger, three readers.** The envelope is last because it
depends on the fold and the prose graph. The coder gets the diff and the law
graph; the academic gets claims and citations; the public gets kept / changed /
unknown / why. No second engine, no summary, no claim without a citation.
Falsifier: a public answer with no citation; a public answer that omits a
refused row.

**Phase 7 — The last mile.** Not a new capability; the trust and polish around
R1–R6: refusal `next`, one envelope, safe by default, `doctor`, a minimal
policy file, and an external-oracle timeout. The plain views are acceptance
tests of R1 and R4, not R7. The academic export and workspace summary belong to
R4/R6 and R3/R6. It does not start until R1–R6 are green.

**Why this order.** The receipt is the admission predicate; the frontier is
worth building only if a detour is measured; the fold is the coder's slice; the
prose graph is the academic's; the self-rewrite needs the receipt and the fold;
the envelope depends on both graphs. Each phase reuses the one
`Move`/`Frozen`/`Witness`/`Ledger`.

**Best-bang rule.** One benefit, one gate, one falsifier per phase. No second
logic, no scalar score, no model in the answer path, no new retrieval path, no
phase that exists only because it is elegant.

## Falsifier

A self-rewrite that passes the test but changes the contract; a public answer
with no citation; a fold that adds a law; a public answer that omits a refused
row; a receipt that verifies after a tampered step.

## Sources

`docs/proposal-gratification-v2.md`; `docs/whitepaper.md`; `tasks.md`;
`crates/rheo-repair/src/planner.rs`; `crates/rheo-reason/src/optimize.rs`.
Schmidhuber's Gödel Machine (2003), cited as the contrast, not as a mechanism.
