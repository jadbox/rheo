# 0087 — Consensus question form

**Status:** Accepted (2026-11-22, measured).
**Context:** `2026-11-22-consensus-question-form.md` proposed answering only when
the plausible readings agree. This note records the first slice and its
measurement.

## Mechanism

`compile_alternatives` returns every plausible `Selection`:

- every attested kind at the **top score** (`kinds_of_question`);
- the primary entity outside a relative clause, plus the nearest entity on the
  opposite side of the verb when it is not the object of a preposition;
- no-mention only when no entity is present;
- possessive/relative/pronoun refusals are preserved.

`select_consensus` computes the answer set for each reading. It accepts when
every **non-empty** reading has the same answer slot and the same entity set;
otherwise it returns `unknown` with the competing readings. The chosen reading
supplies the rows and proof. The gate is used by `intersection` (the `who`
answer path); `first`, `aggregate`, `yes_no`, and `comparison` still use the
single parse. Applying the gate there is the next slice, because a count or a
first page depends on the **event set**, not only the answer entities.

## Measurement

| set | before | after |
|---|---|---|
| Dune 30 clause gold | 30/30, 0 false | 30/30, 0 false |
| held-out 46 (Atiyoga + HTML5) | 31/46, 0 false | 31/46, 0 false |
| ambiguous prompts the single parse answered | 3/3 answered | **3/3 unknown** with competing readings |
| controls (same surface, one reading) | 4/4 | **4/4 correct** |
| suite | 368 | **369** |

Ambiguous and now refused: `Who did Stilgar kill Agarves?`,
`Who did Jessica see Alia with?`, `Who did Jessica tell Javid about?`.
Controls still answer: `Who did Stilgar kill?`, `Who killed Agarves?`,
`Who did Jessica see?`, `Who did Stilgar send?`.

**Update (`0088`/`0090`).** The hyphen normalization and the additive
definition claim, P1.4, and the role bridge raise the held-out gold to
43/46 (0.93); the
consensus gate
itself is unchanged.

Daily 25/25; agent 33/33 citations, 0 false confirmations.

## What changed

- A wrong or ambiguous committed parse no longer answers silently; the reply is
  `unknown` with the readings and a note.
- An agreeing consensus adds a note (`N plausible readings agreed`).
- No gold answer was lost; no false answer was introduced.
- No model, dependency, or certificate format change.

## Residual

- `first`, `aggregate`, `yes_no`, and `comparison` still use one parse. A count
  or a first page depends on the event set, so the gate needs an event-set
  consensus there, not the answer-entity consensus used by `intersection`.
- A prepositional phrase **after** the object can still be read as the object:
  `Who did Jessica see with Alia?` answers the object (Alia), not the companion.
  The gate catches the post-object form (`see Alia with`), not this one.
- The gate compares non-empty readings; an empty wrong reading does not block a
  non-empty wrong reading.
- A fronted PP can add a conservative alternative and cause an abstention.
- The binding is a note, not yet a `reader 1` field.

## Falsifiers

- A correct control answer is lost by the gate.
- An ambiguous prompt still answers one reading.
- The gate hides a wrong answer behind a consensus of wrong readings.
- A certified fact differs from the chosen reading's rows.

## Losers

- **A single committed parse.** The source of the silent wrong answer.
- **A model parser now.** The gate is deterministic and fixes the measured
  ambiguity class; the parser remains a tie-breaker for the residual.
- **A confidence score.** Agreement, not a score, decides.
- **A certificate binding now.** The note is enough for this slice; a `reader 2`
  field would be a format change without a consumer yet.

## Sources

- `rheo-read/src/query/clause.rs` — `kinds_of_question`, `compile_alternatives`,
  `select_consensus`.
- `rheo-read/src/query/mod.rs` — `intersection`, `first`, `aggregate`.
- `rheo-read/tests/consensus.rs` — the ambiguity and control gold.
- `docs/brainstorming/2026-11-22-consensus-question-form.md` — the design.
- `docs/decisions/0086-heldout-generalization.md` — 31/46, 0 false.
