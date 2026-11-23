# 0115 — Typo suggestions, conjoined questions, and the document-title cue

**Status:** Accepted (2026-11-23, measured).
**Context:** `How did Namri die and who killed Narmi in Dune?` refused with
`` `Narmi` is not an entity … cross-document …``. Three separate defects:
one sentence asked two questions, `Narmi` is a one-letter transposition of
`Namri`, and `in Dune` names the document, not an entity.

## Law

- **Conjoined questions split.** A single sentence splits at ` and ` / ` then `
  when the next word opens a question (`who`, `what`, `how`, `did`, …). A
  coordinated noun phrase (`Who are Namri and Duncan Idaho?`) stays one
  question. Each part is answered independently.
- **Adjacent transposition is a suggestion, not a merge** (`rheo-reason::typo`).
  Exactly two adjacent characters swapped (`Narmi`/`Namri`), case-insensitive;
  no stemming or edit-distance threshold. The profile path returns
  `unknown: no entity named `Narmi` in this document; did you mean Namri?`.
  The discovery reader has the same rule over admitted surfaces.
- **The document title is a scope cue.** A trailing ` in <Capitalised>` whose
  lower token is a token of the document's filename stem is stripped before the
  reader sees it (`who killed Namri in Dune?` → `who killed Namri?`). The
  profile title was already known to `foreign_name`; discovery was not.

## Measurement

| check | result |
|---|---|
| Dune, compound with typo | first question answers with manner context + origin; second `unknown: … did you mean Namri?`; no cross-document refusal |
| Dune, `who killed Namri in Dune?` | `unknown: no attested kill event for namri` (the profile binds only the patient); `Dune` no longer refused |
| `tests/ask.rs` | `a_transposed_name_suggests_and_a_conjoined_question_splits`, `a_coordinated_noun_phrase_is_not_split` |
| unit tests | `typo::adjacent_transposition`, `split_conjoined_questions`, `strip_document_title`, `transposed_entity` |
| workspace | strict-green; `daily-trial.sh` passing |

## Boundary and falsifiers

- A transposition is a spelling suggestion; it never merges the question onto
  the near entity.
- Only adjacent swaps count. Insertions, deletions, substitutions, and
  prefixes are not typos here.
- The title strip only removes a token that is in the document's own filename.

**Falsifiers:** `Narmi` answered as `Namri`; a coordinated noun phrase split;
`in <title>` passed to the reader as an entity; a near-miss merges identities.

## Sources

- `src/typo.rs` (`adjacent_transposition`).
- `src/bin/rheo-llm/ask.rs` (`split_conjoined_questions`,
  `strip_document_title`, `transposed_entity`, `PlanRefusal::unknown`).
- `crates/rheo-read/src/query/mod.rs` (`transposed_entity` suggestion).
- `tests/ask.rs`.
