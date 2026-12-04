# 2026-12-04 — Which task is next: the JSON writer, the closed corpus, or another law?

## Question

After the one-order paired table reaches **11 equal, 0 gaps**, what is the next
task order toward the dream — and is a new code task (one JSON writer) higher
value than the prose closed corpus or another line law?

## Evidence

- **P0.4 / C7.115**: `crates/rheo-rust/tests/paired_spec.rs` is **11 equal, 0
  named gaps**. The last gap (`sign + 2` vs `2 + sign`) is closed by a narrow,
  key-only law: an integer literal on the left of a bare name is the same
  addition as the name plus the literal. The emitted body keeps the source
  order; a float, a string, a call, or a longer expression is **not** reordered.
  Test: `an_integer_literal_added_to_a_name_is_one_key`.
- **One-order coverage** is still **29/4284 (0.67%)** on this repository; the
  table proves the rows, not coverage. C7.2.
- **P0.1/P0.2**: the 25–50% code criterion is a **named refusal** on rheo
  itself. The survey found no genuinely redundant feature: `rheo-riddle`
  (3,436 lines) is an experiment with a falsifier; `rheo-catalog` (340) is a
  foundation; `audit --dead-code` is 0 in `rheo-serve`/`rheo-cli`. The only
  real cut was the 96-line `rheo-repair` bin, **landed** (P0.5).
- **A measured duplicate operation**: the JSON renderer is implemented three
  times — `personality-plugin/src/lib.rs:199` (`render`, `escape`,
  `normalize`), `world-plugin/src/lib.rs:245` (the same three), and
  `rheo-probability/src/plugin.rs:156` (`render`, `escape`), byte-identical.
  All three depend on `plugin-api`, which owns `Json` but has no writer. The
  recommended cut is one `Json::render`/`escape` in `plugin-api`: **~-97
  lines**, with three consumers.
- **Prose core**: the Undivided is **18/2,533 (0.71%)** because it states no
  closure; the term basis is **52/535** with `derives_claims=false`. A closed
  factual corpus is absent locally; the Koragraph page is 1 chain (1.5%) and
  the authored combined corpus is 111 chains (41.9%).
- **Landed**: C7.108 wrapper/identity reduction, C7.112 composition core
  (94.1% on `ops.rs`, 21 compositions), C7.114 the repair-bin cut.

## Constraints

- One order, two projections: no second execution path or second ledger.
- A duplicate operation is one operation with one definition; the adapter is a
  caller, not a copy.
- A line/feature cut needs a red-before/green-after gate and a green suite.
- The 25–50% claim is a named refusal until a product has a redundant feature.
- No synthetic corpus may be called a natural one.

## Voices

### Carmack

Ship the smallest measurable thing. The JSON writer is three copies of one
operation, it has three real consumers, and the cut is a red-before/green-after
test with a green suite. **Do it next.** The closed corpus is a data fetch with
no local consumer; it is a measurement, not a shipping slice. Do not start the
`MoveLedger`/repair search: the one-order receipt is the load-bearing layer.
The 25–50% claim stays a named refusal; inventing an overcomplex feature to hit
the number would be the cart before the horse.

### Hiley

The JSON writer is a shadow manifold of one rendering operation: three copies
are three partial views that will drift. One definition is the whole. The
paired table is the proof of the one order; coverage is the next projection,
not another row. The closed corpus is the prose whole, but a corpus that states
its conclusions is the precondition; without it the 0.71% is the honest
boundary. The repair search is a second ontology (a frontier over moves) and
should stay parked while the one ledger is the acceptance.

### Data

The evidence is checkable. The P0.4 table is 11/0; the JSON copies are
byte-identical and have three callers; the 25–50% criterion has no redundant
feature and is a named refusal; the Undivided has no stated closure. A claim
without a citation is not an answer: the JSON cut cites the three copies and
the one-definition test. The closed corpus has no citation yet; it is `Unknown`
until a real corpus is loaded. The next task is the JSON cut, then a real
doc/body contract finding on a rheo file with an oracle.

## Dialectic

**Agreement.** The one-order table is the acceptance; the 25–50% claim is a
named refusal on rheo; the v2 repair search stays parked; a duplicate operation
should have one definition.

**Disagreement.** Carmack and Data put the JSON cut first and the corpus later;
Hiley puts the corpus (the prose whole) beside it but concedes the corpus is
absent. The collision resolves on evidence: the JSON cut has three consumers
and a green suite today; the corpus has no local fixture. The JSON cut is the
next **shipping** task; the corpus is the next **measurement** when a fixture
arrives.

**What would settle it.** A real closed corpus with stated conclusions that
changes the core above 0.71%, or a JSON cut that changes a plugin's bytes (a
failed red-before/green-after test).

## Critique

Both missed that the one-order **coverage** (0.67%) is the real distance from
the dream, not another table row. The JSON cut is a one-operation cleanup, not
coverage. The next coverage law needs a reader for the `quote`/`sequence` class
(C7.2: 29/4284), which is a larger task than either. Record it as P1, not P0:
the JSON cut is the smallest verified step; the coverage law is the next
measured target once the plugin surface is one operation.

## Decision

**Accept** the following order:

1. **C7.115**: land the P0.4 key law (11/0). **Done in this work.**
2. **C7.116 / 12.5**: the JSON writer is one operation in `plugin-api`
   (net ~-97; red-before/green-after one-definition test; three plugin
   consumers). **Next P0.**
3. **C7.117 / 10.6** returned a **named refusal**: rheo has **0** function-level checked doc sections; the external `fracture.rs` finding has no workspace oracle. The next shipping task is now **P0.7** (the one-order coverage law, 29/4284). Original: a real doc/body contract finding on a rheo file with a
   covering test and an oracle; a rewrite only red->green. **P1.**
4. **10.115 / P0.3**: the closed factual corpus is a **measurement** when a
   real corpus is available; keep the 0.71% boundary named until then.
5. The 25–50% criterion stays a **named refusal**; no synthetic feature.
6. The v2 repair search/`MoveLedger` stays parked.

**Defer** the `MoveLedger`, the repair frontier, and a general commutative law
(the narrow integer-literal key law is the accepted slice).

## Tasks

- [x] **C7.115** the integer-literal key law; `paired_spec` 11/0.
- [ ] **C7.116** one JSON writer in `plugin-api`; remove the three copies; one
  definition test.
- [ ] **C7.117** a real doc/body contract finding with an oracle.
- [ ] **10.115** the closed factual corpus (measurement, when available).

## Falsifier

A JSON cut changes a plugin's rendered bytes or one plugin still carries its own
`render`/`escape`; a closed corpus that states its conclusions leaves the core
at 0.71%; the one-order table regresses below 11/0.

## Sources

`crates/rheo-rust/tests/paired_spec.rs`; `crates/rheo-reason/src/synth_body.rs`
(`numeric_spelling`); `crates/plugin-api/src/json.rs`; the three plugin
`render`/`escape`/`normalize` copies; `tasks.md` P0/P1; the 2026-12-04 duplicate
scan (net ~-97); `log.md` C7.108–C7.114.
