# 2026-12-03 — Does v2 reach the super compiler?

## Question

Does v2, completed as written, **exhibit** the north star — one `Spec` over
prose and code, a fold to the essential operation, and a prose compaction that
rewrites a document — or does it ship three well-tested neighbors?

## Evidence

All figures are from the shared tree at `84188c6`; the read binary was rebuilt
from that tree.

- **The 40-doc corpus exists.** `crates/rheo-read/tests/gold/prose-docs/`:
  40 `doc-NNN.md` + `manifest.tsv`, tracked since `db9f5705`, mapped to the
  project's own `docs/**/*.md`. `prose_half` prints
  `docs=40 claims=2258 skips=1758 render_exact=2258 binding_on_line=2258`
  (5/5 pass). The v2/`tasks.md` note that the set is absent is false.
- **The 40-doc entailment yield is 1.** The compact graph admits **1081**
  claims (a different stage from the 2258 gate claims): **1 `identity` pair,
  0 `and-elimination`, 0 sentences removed, 133 `prose_gap` candidates**,
  0 non-sound docs. Per doc: `doc-028` is the only pair.
- **A real prose soundness bug.** `../The_Undivided_universe.md`: **2976
  claims, 12 `identity`, 0 removed, 677 `prose_gap`**, but
  `invariance.sound=false`, exit 1, **3 numbers lost** in `number_diff`. The
  log records the same document as sound; this is a regression or a
  metric-path drift. A lost number is a wrong claim, not a style issue.
- **No paired-spec gate.** `crates/rheo-rust/tests/spec_transfer.rs` is
  `#[ignore]`, one-way (prose → code), and over HTML5.
  `crates/rheo-rust/tests/round_trip.rs` is code → prose → code. A search for
  a test asserting `spec(prose) == spec(code)` on a paired fixture finds none.
- **No goal oracle in the repo.** `[frozen] goals` appears only in the
  proposal; `FrozenGoal`/`goal_violation` have no producer. A goal with no
  oracle refuses, so `goal_violation = 0` can be vacuous.
- **The ledger container exists.** `evidence::Ledger`/`Step`/`Observation`
  (`crates/rheo-reason/src/evidence.rs`) already holds rule, premises,
  conclusion, observations, tier; `repair/v1` and `repair-plan/v1` are two
  packs over it. `Move`/`Frozen`/`Witness` and a ledger verifier are missing,
  and `check-ledger` was removed while `experiments/repair/README.md` still
  claims it verifies.
- **Thinness is a review rule, not a gate.** `adapter_ratchet.rs` checks
  imports only. `Language::Go` has a lexer; there is no Go emitter and no test
  that a shared law contains no language branch.
- **The line seam is closed.** `LineSyntax` holds only `language`; gate 528 is
  green, `round_trip exact=4606, wrong=0`. This is the strongest part of the
  current state and is not in question.

## Constraints

- `wrong = 0`; a named refusal or `Unknown` beats a guess.
- One law, many projections; adapters own syntax; no per-language law.
- No model in the answer path; no second ledger, algebra, or execution model.
- A claim and a move carry a span; a cut carries a derivation.
- No new corpus, no download; the 40 docs and the 5 books are the measurement.
- A measured figure names its corpus, tree, and percentile.

## Voices

### Carmack

The plan is a trust substrate plus a small exact rewrite set, and the trust
substrate is good engineering. But R1's central promise — "prove you didn't
cheat" — is not yet sound: freezing the test hash proves the test was not
edited, not that the test can see the bug. A test that never failed greens a
wrong repair. The live-test witness (red before, mutant killed after) is the
smallest missing proof.

The fold needs a denominator. `op_coverage = bodies with a canonical Body /
bodies the reader accepts` is one number and one table; without it "most
direct fold" can be 3% and the gate still green. Cut R5: a bounded self-rewrite
is a demo of checks that already exist (`contract_preserved`,
`law_count`/`residue`, `test_green`), not a capability on the critical path.
Ship it after R6 or not at all.

Falsifier: a vacuous test greens a bad repair; a fold gate is green below 5%
coverage; R4 is green with 0 cuts.

### Hiley

The whole is the `Spec`. v2 has three projections and no measured identity.
P5.5 says the extraction is a canonical sentence **or** the shared `Spec`; that
"or" makes the one-complex claim optional, and an optional whole is not a
whole. The paired spec gate is the whole exhibiting itself on one fixture at a
time.

The operation vocabulary is a shadow manifold. A coverage census is not a
vanity metric; it is how you see what the shadow loses. Likewise, the prose
normal form as a graph is honest but not the artifact a reader holds. A graph
that cannot render a document is an analyzer. Render only by deletion —
duplicate and entailed spans, never paraphrase — and the render becomes the
witness. The document, not the sentence, is the prose whole; cross-document
contradiction is where the relation actually lives.

Falsifier: a prose sentence and its code body with different keys and no named
gap; a "compaction" that is a graph with no document.

### Data

Evidence, not fluency. On the 40 docs the system finds **one** entailment in
1081 compact-admitted claims (2258 gate claims) and removes **zero**
sentences. That is a precision result on a
tiny fragment, not recall of the vision. `prose_gap` is labelled `suggested`;
R4 must not count it. The Undivided Universe loses three numbers and reports
`unsound`; until that is fixed, no prose cut on a technical document is
trustworthy.

The receipt is checkable only if the ledger is typed and the verifier is
offline. `check-ledger` is gone; the README says otherwise. A vision claim
without a denominator, a corpus, and a tree is a summary, and a summary is not
a result. `wrong = 0` is good; it does not imply the north star.

Falsifier: any vision metric reported without a denominator; a cut without a
derivation; a number lost in re-extraction.

## Dialectic

**Agreement.** The foundation is right: one token seam, exact refusals, one
ledger container, one `Body` vocabulary. The prose corpus is present, so R4 is
measurable now. The "unbuilt ledger" is smaller than feared — the container
exists; the typed row and verifier are missing.

**Disagreement.** Carmack would ship R1 and defer the vision; Hiley and Data
will not let R1/R3/R4 pass without the paired spec, the coverage denominator,
and the live test. The resolution is not to reorder the phases; it is to make
each phase's acceptance carry the proof of the thing it claims.

**What all three missed.** The plan measures the repair path's *honesty* and
the fold's *local correctness*, but never the compiler's *semantics*: what
fraction of real bodies it can name, and whether the prose projection and the
code projection are the same object. Those are different denominators, and
neither is in the current gates.

**A correction to the earlier review.** The one-ledger concern was overstated.
`evidence::Ledger` is the container and the repair packs already use it. The
hole is the typed `Move` projection and the verifier, not a missing ledger.

## Critique

The plan's own honesty is its strength and its trap. It says "name the gap" and
"a zero is recorded", but a gate that passes at 1/1081 compact claims with zero cuts is still
a green gate. The missing piece is a **coverage obligation**: every phase must
report the denominator it operates on and the refusal causes it did not cover.
Without that, each row adds precision while the claim grows.

The second trap is the **optional shared `Spec`**. As long as prose may extract
"to a sentence or to the Spec", the strongest claim is untested. The paired
fixture is cheap: the 20 construction cases, the argmin index/element pair, the
filter+map+join pair, the boolean quantifier, the fallback, the count, the list
join, the quotient/remainder, and the guard chain already have both surfaces.

The third trap is **R5 before R6**. The plan calls R5 the capstone and then says
to ship R6–R7 first if the year is tight. A capstone that can be dropped is a
demo. Move it out of the critical path.

## Decision

Accept **A7 — the super-compiler acceptance**, in four P0 gates, three P1
items, one deletion, and two corrections.

### P0 — before the named phase's acceptance

1. **C7.1 paired spec gate.** For each row of a paired fixture table (prose
   sentence, code body, language), `project_prose("body", sentence)` and the
   adapter's body projection return the **same `Body::key()`/`Spec`**, and both
   directions re-read. A mismatch is a named missing law, not a test skip.
   Initial rows: argmin index/element, filter+map+join, boolean quantifier,
   fallback, digit count, list join, quotient/remainder, guard chain, filter
   emptiness. Gate R3 adds `N/N equal, 0 wrong`; a pair with different keys and
   no gap is the falsifier.
2. **C7.2 operation coverage census.** Per tree (rheo, dzglang2d, dzog3d,
   tmpagent), every accepted body gets either a canonical operation or a named
   refusal cause (`effectful`, `multi_write`, `external_call`, `unknown_type`,
   `no_operation_row`, …). Publish `op_coverage` and the top causes in
   `tasks.md`. The first census sets the floor; later runs may not lower it. A
   fold gate without the table is the falsifier.
3. **C7.3 live-test witness.** R1's frozen repro must be **red on the
   pre-move tree** (digest recorded) and, after the move, the covering test
   must either name the changed function or kill a seeded mutant of the changed
   operation. If neither holds, the witness is `Unknown`, not accepted.
   `Witness::LiveTest { red_before, mutant_killed }`. A green test that never
   failed is the falsifier.
4. **C7.4 prose yield, render, and numeric invariance.** R4 reports
   `entailed_claim_pairs` **and** a law-coverage table by connective
   (conjunction, implication, comparative, quantifier, temporal, causal), with
   the refusal cause for each uncovered class. P5.5 must render a **document**
   (kept claims, cuts with derivation footnotes, `Unknown` kept) and the
   witness is `re-extract(rendered) == ledger` **and** every source number
   preserved except inside a cut sentence. The 40-doc baseline is 1 identity
   pair / 0 removals; a zero is a named gap, not a pass. The Undivided Universe
   `number_diff` is the first falsifier.

### P1 — trigger-gated

5. **C7.5 document-set fold.** The 40 docs are a set, not one document: same
   claim key across docs, cross-doc contradiction with two citations, and the
   same interval rule. Trigger: R4 single-doc render lands.
6. **C7.6 counterexample corpus + adapter-thinness gate.** One named fixture
   per measured wrong rewrite (`f"{n:x}"`, `f"{x=}"`, `f"{item!r}"`, NaN
   argmin, `-0.0`, overflow `+INF`, `x = a or f()` precedence, Go `=` vs `:=`,
   TS ASI, Rust `format!`); the gate runs them and a bug adds a row. A source
   scan requires every `Language::` branch in a shared law to be a proof
   predicate or a spelling-table row; a Go lexer + statement table + one
   emitter must work with zero engine-law edits. Trigger: the first new
   language surface.
7. **C7.7 the vertical slice.** One real artifact (a file, not a fixture) gets
   a finding (contract or dead arm), a fold, a prose update, and one receipt;
   the three views agree. This is R3's acceptance, not a new phase.

### Deletion

8. **R5 is removed from the critical path.** It becomes a demo after R6, with
   the existing predicate. A phase whose benefit can be dropped is not a phase.

### Corrections

9. **The 40-doc corpus is present**; update A3, tasks 10.3, and the baseline
   text. `docs=40 claims=2258` is the gate; 1081 is the compact stage.
10. **The Undivided Universe invariance bug is P0** (tasks 10.7): a real
    document loses three numbers and exits 1. It blocks any prose cut on a
    technical document until fixed.

## Tasks

- [ ] **C7.1** `crates/rheo-reason/tests/paired_spec.rs`: a table of
      `(sentence, body, language)`; assert equal `Body::key()` and both
      re-reads. First rows from 4.23/8-B7..B16. Gate R3.
- [ ] **C7.2** A census binary in `rheo-read`/`rheo-cli`: per tree, canonical
      op or refusal cause; print the table; record in `tasks.md` with the tree.
- [ ] **C7.3** `Witness::LiveTest` in `evidence.rs`; `fix` records the red
      digest and the mutant result; the receipt prints `live: red→green`.
- [ ] **C7.4** `ops::entailments` coverage by connective; `render_compacted`
      in `rheo-read`; `prose_half` gains the number-preservation assertion.
- [ ] **C7.5** `query/multidoc.rs`: shared claim key, cross-doc pair, two
      citations.
- [ ] **C7.6** `tests/rewrite_counterexamples.rs` + a `Language::` scan in
      `adapter_ratchet.rs`.
- [ ] **C7.7** One real file end-to-end in the receipt.

## Falsifier

A7 is rejected if any of these holds:

1. the paired spec gate needs a per-language `Spec` (a second IR);
2. the coverage census cannot name a refusal cause for ≥ 90% of accepted
   bodies;
3. the live-test witness kills no mutant on a real repair, or cannot record a
   red-before digest;
4. the rendered document adds a sentence, paraphrases, or loses a number;
5. a Go surface needs a branch in a shared law.

## Losers

- **"The 40-doc corpus is absent."** Falsified: it is the project's own docs,
  tracked since `db9f5705`.
- **"The one ledger is unbuilt."** Corrected: `evidence::Ledger` exists; the
  typed `Move` and the verifier are missing.
- **"Zero cuts is a pass."** Rejected: a zero is a named gap with a connective
  table.
- **"R5 is a phase."** Deleted to a demo.

## Sources

- `crates/rheo-read/tests/gold/prose-docs/` (40 docs); `prose_half`.
- `rheo-read --compact --text <doc> --json` over the 40 docs, 2026-12-03:
  1081 admitted claims, 1 `identity`, 0 removed, 133 `prose_gap`.
- `../The_Undivided_universe.md`, same binary: exit 1, `number_diff` length 3.
- `crates/rheo-reason/src/evidence.rs`; `crates/rheo-cli/src/repair_ledger.rs`;
  `crates/rheo-repair/src/planner.rs`.
- `crates/rheo-reason/tests/adapter_ratchet.rs`;
  `crates/rheo-rust/tests/spec_transfer.rs`; `crates/rheo-rust/tests/round_trip.rs`.
- Method: [../brainstorming.md](../brainstorming.md).