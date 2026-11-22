# 0092 — Event-set consensus for first, aggregate, and kind gates

**Status:** Accepted (2026-11-22, measured).
**Context:** `0087` added the answer-entity consensus to `intersection`. A count
or a first page depends on the **event set**, not only the answer entities; a
yes/no or a comparison needs a kind tie gate.

## Mechanism

- `select_consensus_events(index, graph, selections)`: for each non-empty
  reading, compare the **event ids** as a set. Identical sets answer; a
  disagreement is `unknown` with the readings; all empty is the existing empty
  path. The chosen reading supplies the events. Used by `first` and `aggregate`.
- `competing_kinds(tokens, graph, wordnet)`: the distinct kinds that tie at the
  top score. `yes_no` and `comparison` refuse such a tie with `competing
  readings`; the event-set path already compares alternatives.
- `first` and `aggregate` now compile `compile_alternatives` and use the
  event-set consensus; `NoKind` stays `unknown` for a count.
- A correct single-kind count/first is unchanged; the gate only fires when two
  plausible kinds select different events.

## Measurement

No gold movement, by design: the gate is a safety completion, not a new answer.

| gate | result |
|---|---|
| held-out 46 | 43/46 (0.93), 0 false |
| Dune 30 | 30/30 |
| blind Rust | 19/20 (0.95) after the sentence-boundary rules (`0093`) |
| daily | 25/25 |
| agent | 33/33 citations, 0 false |
| suite | 372 tests |

## Residual

- `comparison` refuses a kind tie; it does not compare the canonical sets per
  kind. A per-kind comparison is a later refinement.
- The event-set consensus is strict: a reading whose event set is a proper
  superset of another abstains, even if the smaller set is a subset.
- `yes_no` refuses a kind tie rather than distributing across the tying kinds;
  a correct tie loses rather than risks a false confirmation.

## Falsifiers

- A first/count with two competing event sets answers one.
- A correct single-kind count/first is lost or its page/count changes.
- A kind tie in a correct yes/no or comparison refuses a valid answer.
- The chosen reading's events differ from the certified rows.

## Losers

- **The answer-entity consensus for counts.** A count is an event set.
- **The single parse for first/aggregate.** The event set is the answer.
- **A per-kind comparison now.** A kind refusal is the safe first slice.
- **A kind tie in yes/no.** Refuse rather than confirm one reading.

## Sources

- `rheo-read/src/query/clause.rs` — `select_consensus_events`,
  `competing_kinds`.
- `rheo-read/src/query/mod.rs` — `first`, `aggregate`, `yes_no`, `comparison`.
- `docs/decisions/0087-consensus-question-form.md` — the answer-entity gate.
