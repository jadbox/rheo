> **Archived 2026-11-21.** Pre-agent ledger, preserved for history.
> Current ledger: [`../../tasks.md`](../../tasks.md).

# Tasks — fresh ledger (2026-11-21)

**Archived ledger:** [`docs/archive/tasks-2026-11-21.md`](tasks-2026-11-21.md).
The archive carries the full R0–R7 history, the Dzogchen corpus, scope
composition, P1 model rejection, P2 proof-to-text, and P3 death boundary.

**Status:** v0.1 measured baseline. **202 tests** (66 unit + 136 integration),
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and
`cargo test` green. The whitepaper is the design authority; this file is
status and evidence.

**Plan state:** Phase 1, 2, 4, 5, 7, 8, 9 done; Phase 3 (GA) and Phase 6
(Rust parser) deferred with named triggers. No open checkboxes.

| Phase | Status | Trigger / record |
|---|---|---|
| 1 Rust ownership | Done | 13/13 rustc; `0045` |
| 2 Two domains | Done | 0 cross-derivations; `0046` |
| 4 Rust boundary | Done | 7/7 rustc; `0047` |
| 5 Voice coverage | Done | 95/95 + 36/36 + 20/20; `0048` |
| 7 FizzBuzz | Done | dead naive branch; 30 vs 47; `0050` |
| 8 Table optimizer | Done | 30 checks with proof; `0051` |
| 9 Fold/unfold | Done | 8 folds/21 nodes, 3.28× smaller; `0052` |
| 6 Rust parser | Deferred | real user snippet; `0049` |
| 3 GA projection | Deferred | named geometric consumer; `0004` |

## Recommendation: one experiment, two conditional branches

**Start with the Rust ownership probe.** Not training, not geometric algebra,
not a Rust parser. It is the smallest test of the claim that matters: *can the
symbolic engine capture a law with a few cited rules instead of memorizing
patterns?*

Rust is the right second domain because it has an external oracle — rustc — and
a small, explicit law. Dzogchen has no oracle; GA has no current consumer.

### Phase 1 (done) — Rust ownership probe

**Deliverables**

- [x] `tests/gold/rust-ownership.rhl` — 10 cited principles in 8 general rule
  clauses, 13 hand-lowered snippets (8 dev, 5 held-out).
- [x] `tests/gold/rust-ownership.tsv` — snippet, rustc result, expected error,
  dev/held-out, note.
- [x] `tests/rust_ownership.rs` — exact agreement with rustc, citation checks,
  no contradictions.
- [x] One `rejected(snippet, error)` sentence through the P2 realizer, with a
  `rust:p…` span; all 7 rejections realize.
- [x] `corpora/lexicon/rust-ownership.lex` — phrases for snippets and errors.

**Principles (10, each cited; encoded in 8 general rule clauses)**

1. Each value has one owner — `rust:p84`.
2. A move transfers ownership and invalidates the source — `rust:p84`.
3. A value is dropped when its owner leaves scope — `rust:p84`.
4. A shared reference borrows without taking ownership — `rust:p97`.
5. At any time: one mutable reference XOR many immutable references —
   `rust:p100`–`p105`.
6. A reference must not outlive its referent — `rust:p206`.
7. Use after move is invalid.
8. Mutation through a shared reference is invalid.
9. Returning a reference to a local is invalid.
10. Non-overlapping borrows are allowed.

**Snippets (13: 8 dev, 5 held-out)**

- move then use — reject `use_after_move`;
- clone then use both — accept;
- shared borrow and read — accept;
- mutable + immutable overlap — reject `aliasing_mut`;
- two mutable overlaps — reject `aliasing_mut`;
- sequential mutable borrows — accept;
- return reference to local — reject `return_local`;
- borrow outlives owner — reject `outlives`;
- function takes `&String` and returns `len` — accept;
- move into function then use — reject `use_after_move`;
- clone into function then use original — accept;
- mutate while shared borrow live — reject `aliasing_mut`;
- shared borrow after mutable borrow ends — accept.

**Gate**

- **13/13** exact accept/reject agreement with rustc (8 dev + 5 held-out);
- **10 principles, 8 general rule clauses, 0 per-snippet rules**;
- **39/39** fact/rule spans are `rust:p…` citations;
- one cited explanation per rejection, with a proof node and span;
- no contradiction; `Unknown` for any query the model cannot answer.

**Falsifier**

A new snippet needs a new rule, the engine disagrees with rustc, a citation does
not state the rule, or the explanation is only rustc's error text.

**Evidence (2026-11-21).** `cargo test --test rust_ownership`:

```text
rust ownership: snippets=13 dev=8/8 heldout=5/5 agreement=13/13
  facts=31 rules=8 spans=39 contradictions=0
```

`scripts/rust-ownership-oracle.py` confirms the manifest with rustc:
6 accepted, 7 rejected (E0382, E0502, E0499, E0515, E0597). Every rejection
realizes a cited sentence, e.g.
`Snippet move then use is rejected for use after move. [@src("rust:p84")]`.
Record: `docs/decisions/0045-rust-ownership-probe.md`.

**If Phase 1 fails:** stop. Do not add a parser, training, or GA to rescue it.
Record the loser in `docs/decisions/`.

### Phase 2 (done) — two lawful domains

Phase 1 passed, so the conditional branch ran:

- [x] compose Rust ownership and the Dzogchen slices in one complex;
- [x] prove no predicate or constant collision;
- [x] prove no cross-domain derivation;
- [x] run the same closure path on both.

```text
two-domain composition: declared_facts=331 facts=490 observed=331 inferred=159
  raw_rules=29 canonical_rules=11 contradictions=0 cross_derivations=0
```

`tests/two_domain_composition.rs`; record
`docs/decisions/0046-two-domain-composition.md`. This tests namespace isolation,
not analogy. Do not merge “continuum” and “lifetime” because the words rhyme.

### Phase 4 (done) — Rust fragment boundary

The 13/13 probe was hand-authored with its rules. The next falsifier was a
seven-snippet adversarial batch using combinations the first rules did not see:

- move while a shared borrow is live — rustc E0505;
- move out of a field while another field is borrowed — E0505;
- disjoint mutable field borrows — accept;
- non-lexical shared borrow ends before mutation — accept;
- `Copy` assignment (`i32`) — accept;
- return a reference to a field of a local — E0515;
- disjoint shared and mutable field borrows — accept.

**Before:** 5/7. The engine accepted s14 and s18 because no rule connected a
move to a live borrow.

**After:** one general rule, not one per snippet:

```text
rule rejected(?s, e_move_while_borrowed) :-
    moved_from(?s, ?b), borrow_live(?s, ?b).
```

```text
rust boundary: snippets=7 agreement=7/7 accepted=4 rejected=3
  facts=20 rules=9 spans=29 contradictions=0
```

The rustc oracle confirms 4 accepted, 3 rejected (E0505, E0505, E0515). Record:
`docs/decisions/0047-rust-boundary.md`. The rule count grew by **one** for seven
new combinations; 0 per-snippet rules.

### Phase 5 (done) — Data voice coverage

The P2 realizer was tested on eight queries. The Data gate walks the whole
Dzogchen corpus:

```text
voice coverage: slices=6 proven=95/95 unknown_silent=36/36
```

Every proven public answer has a proof root and a `dz:p…` sentence; every
unknown stays silent. The Rust probes add **20/20** public verdicts
(10 accepted, 10 rejected) with `rust:p…` spans:

```text
rust voice: fixtures=2 accepted=10 rejected=10 spoken=20/20
```

`tests/voice_coverage.rs`, `tests/rust_voice_coverage.rs`; record
`docs/decisions/0048-voice-coverage.md`. This is a coverage gate, not a prose
quality claim.

### Phase 7 (done) — FizzBuzz decision logic

A naive Rust FizzBuzz is hand-lowered to 15 residue classes. The engine proves:

```text
fizzbuzz: residues=15 naive_total=41 reordered_total=47 nested_total=30
  dead_naive_fizzbuzz=yes equivalent=15/15 contradictions=0
```

The naive `%15` branch is dead; the flat reorder is correct but costs **47**
checks; nesting `%5` inside `%3` is correct and costs **30**. This is decision
logic, not code rewriting. `tests/gold/fizzbuzz.rhl`, `tests/fizzbuzz.rs`; record
`docs/decisions/0050-fizzbuzz.md`.

### Phase 8 (done) — decision-table optimizer

The next consumer is a proof-carrying optimizer for pure finite decision tables,
not a Rust parser. FizzBuzz is the existence proof; the optimizer must propose a
better table, not just check one.

**Input:** classes, condition truth values, outputs, unit check cost.
**Search:** bounded ordered lists and binary decision trees for 3 conditions.
**Proof:** same output on every class, no dead branch, measured check count.
**Refusal:** incomplete classes, impure/unknown conditions, or search beyond the
bound.

- [x] Define the table format: classes, conditions, outputs, cost.
- [x] Implement bounded candidate search for 3 conditions.
- [x] Prove equivalence over every class; reject dead branches.
- [x] Reproduce FizzBuzz: optimizer returns **30** checks with a proof;
      naive flat 41, reordered 47.
- [x] Add a second table (4 conditions, 16 classes) and measure search growth:
      **8** candidates FizzBuzz, **282** access.
- [x] Refuse incomplete classes and search-bound overflow.
- [x] Revisit the Rust parser as a front-end to the optimizer: **deferred**
      to Phase 6. Trigger: a real user table outside the hand-lowered fragment;
      then evaluate a lowering against the 20-snippet probe. Recorded in
      `docs/decisions/0049-rust-lowering-deferred.md`.

```text
table optimizer: fizzbuzz classes=15 total=30 max=2 candidates=8
  decision=c3?(c15?(fizzbuzz:fizz):c5?(buzz:number))
table optimizer: access classes=16 total=30 max=4 candidates=282
  decision=banned?(deny:admin?(allow:member?(allow:owner?(allow:deny))))
```

`tests/gold/fizzbuzz.table`, `tests/gold/access.table`,
`tests/table_optimizer.rs`; record
`docs/decisions/0051-decision-table-optimizer.md`.

Falsifier: no candidate beats the hand-written nested table; the optimizer
returns a table that disagrees on a class; the proof is larger than the benefit;
or search explodes beyond four conditions. Record:
`docs/brainstorming/2026-11-21-decision-table-optimizer.md`.

### Phase 6 (deferred, closed) — real Rust lowering

The hand-lowered fragment passed 13/13 and 7/7, with one general rule added for
the boundary. A real AST-to-facts lowering is a separate front-end: `syn` or a
rustc front-end, fields, `Copy`, liveness, macros, generics, traits, and unsafe.

**Deferred** until a real user snippet outside the fragment makes the
hand-lowered explanation useful enough to justify the cost. At that point,
evaluate the lowering against the 20-snippet probe before adding it.
`docs/decisions/0049-rust-lowering-deferred.md`.

### Phase 3 (deferred, closed) — geometric consumer

GA returns only with a **named geometric consumer**: a query where the symbolic
engine is wrong or materially worse. Candidates: spatial layout, incidence,
containment, orientation. Not ownership, not doctrine.

**No consumer is named.** The branch stays deferred; R5 remains the reference:
`docs/decisions/0004-geometric-bridge-falsified.md`. If a consumer appears,
measure correctness, p50/p95, peak memory, proof size, and citation quality
against the symbolic baseline; if GA does not win, delete it and record the
loser.

## Data check

Every accepted answer must have:

- a proven atom;
- a lexicon phrase;
- a proof node;
- a source span.

A missing phrase or rule refuses. `Unknown` produces no sentence. This is
implemented in `src/realize.rs`; the Rust probe extends it to `rejected/2`.

## Current evidence

| Area | Evidence |
|---|---|
| Engine | 188 tests; 100k parse 144.8 ms, closure 960.8 ms, open p95 249 ns, point p95 426 ns, peak RSS 477,252 KB |
| Composition | 300 declared facts, 439 total, 3 canonical rules, 0 contradictions, 0 leaks, 2 framing claims unscoped |
| Translator | All Dzogchen golds P=R=F1=1.0000 at current counts; ablation 49/49 restored |
| P1 model | 15/63 atoms vs 53/63 control; 4/4 probes refused; model not default |
| P2 voice | Eight cited sentences; missing phrase/span refuses; `Unknown` silent |
| P3 time | Death boundary 6 facts + 1 rule; 0 contradictions; certificate keeps interval |
| Rust probe | 31 facts, 8 rules, 39/39 spans; 13/13 rustc agreement, 8/8 dev, 5/5 held-out; 7/7 cited rejections |
| Two domains | 331 declared facts, 490 total, 11 canonical rules, 0 contradictions, 0 cross-derivations |
| Rust boundary | 20 facts, 9 rules, 29/29 spans; 7/7 rustc agreement (4 accept, 3 reject); one new general rule; 0 per-snippet rules |
| Voice coverage | 6 slices, 95/95 proven answers speak, 36/36 unknown silent; Rust 20/20 verdicts speak; every sentence has a proof root and page span |
| FizzBuzz | 91 facts, 19 rules, 16 queries; naive dead 15 branch; checks naive 41, flat 47, nested 30; 15/15 equivalence |
| Table optimizer | FizzBuzz **30** checks (8 candidates); access **30** (282 candidates); proof verifies every class and branch; incomplete and bounded inputs refuse |
| Fold/unfold | Rust **8** folds/21 nodes, **1280** vs **4201** render bytes; Dzogchen **3** folds/23 nodes; 10k chain **9999** instances in **1.8 ms**; cuts verify |

## Phase 9 — fold/unfold proof projection

A rule schema is the implicate fold; the ground proof DAG is the explicate view;
a predicate/query is the cut. `src/fold.rs` is read-only: no closure, hash,
proof, or certificate change.

- [x] Build `FoldView` from every `Support::Rule` node; each node in exactly one
      fold.
- [x] Record schema, head predicate, instances, substitutions, and spans.
- [x] `CutView` by predicate or query; verify roots, premises, reachability.
- [x] Render folded vs ground; measure bytes and fold time.
- [x] Run Rust, Dzogchen paths, and a 10k chain.
- [x] Add `rheo-llm fold <file> [--predicate P]`.
- **Deferred:** folded `.rheom` section — no format change. Trigger: a real
  explanation that needs the folded form in the certificate.
- **Deferred:** model-proposed folds — trigger: the read-only view is used on a
  real table, and a model can propose one schema whose instances the gate can
  check individually.

```text
fold view: rust folds=8 rule_nodes=21 ground_bytes=4201 folded_bytes=1280
  cut_nodes=2
fold view: dzogchen folds=3 rule_nodes=23 cut_nodes=4
fold view: 10k facts folds=1 instances=9999 build_ms=1.811
```

`src/fold.rs`, `tests/fold_view.rs`; record
`docs/decisions/0052-fold-unfold-projection.md`. The design argument is
`docs/brainstorming/2026-11-21-fold-unfold-projection.md`.

## Candidate next phases (not started)

Two book proposals are ready for selection; neither is active.

- **Proposal A — bash quoting and expansion.** *Learning the bash Shell*, 3rd
  ed., 823 pp.; 12 cases across command argument, assignment, `[[ ]]`, `case`,
  here-document, and `for`. Bash itself is the oracle; low cost; reuses the
  decision-table and realizer layers. User value: “do I need quotes here?” and
  “why did this split on spaces?”
- **Proposal B — HTML5 Cookbook recipe planner.** *HTML5 Cookbook*, 252 pp.;
  six recipes from one chapter; new plan/effect schema; browser support is
  cited, not universally verified. User value: cited how-to plans for web
  developers; higher cost, weaker oracle.

**Recommendation:** Proposal A first. The oracle is exact and the slice is small;
the planning layer in B is a larger build.

Full argument and gates:
`docs/brainstorming/2026-11-21-next-book-proposals.md`.

## Do not

- Train the default model on more books.
- Add a second execution model or a GA path without a measured consumer.
- Add a Rust parser before the hand-lowered probe passes.
- Replace rustc, or claim the fragment is a compiler.
- Commit corpora, model weights, or OCR text.
- Let a fluent sentence exist without a proof and a span.

## Working method

- The whitepaper is the source of truth; update it when a design changes.
- Every gate needs a corpus, machine, percentile, and falsifier.
- Record the loser.
- Ask Data: what is the evidence, what is the proof, what is unknown?
