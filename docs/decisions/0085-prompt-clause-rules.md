# 0085 — Prompt clause rules

**Status:** Accepted (2026-11-22).
**Context:** `2026-11-22-model-parser-prompts.md` measured three false answers in
ten natural prompts. The first fixes were rules, not a model. This note records
the rules, the 30-prompt gold, and the model-parser boundary.

## What changed

Four deterministic rules in `rheo-read/src/query`:

1. **Last interrogative.** A multi-sentence prompt answers its last
   interrogative. The earlier sentence is context the reader does not merge.
   `Stilgar killed Agarves. Who did he serve?` no longer answers the first
   event; the pronoun has no antecedent in its sentence, so it refuses.
2. **Matrix verb.** A verb preceded by an infinitive `to`, or by a relative
   marker after the question word, is embedded and is not the kind. A mention
   inside a relative clause is not the matrix subject or object; if no mention
   is outside, the question refuses. `Who did Stilgar tell to kill Agarves?`
   selects `tell`; `Who did Stilgar, who killed Agarves, send?` selects `send`.
3. **Possessive.** `X's` matches `X` for admission, but the possessor is not
   the head of the phrase. `Who did Jessica's mother fear?` refuses: Jessica is
   the possessor and `mother` is not an entity.
4. **Coordination.** Two entities joined by `and` in one slot compile once per
   entity and intersect the answers. A coordinated yes/no checks each entity
   and cites every witness. Two coordinated slots, or a coordinated subject
   with no explicit object, refuse.

A subject pronoun with no antecedent in the sentence also refuses
(`who did he serve`). The profile path strips `'s` in the foreign-name check and
in entity suggestions, so a possessive falls back to discovery instead of a
hard "foreign name" refusal.

## Gate

`rheo-read/tests/prompts.rs` runs the real `query::reply_with_text` path over
`tests/gold/dune-role-prompts.tsv`: 30 prompts authored from the novel and the
ledger, 18 answer, 6 unknown, 6 refused.

```text
rows=30 exact=30 (1.00) answer=18 unknown=6 refused=6 false_answers=0
```

A non-answer that prints rows is a **false answer**, not a near miss. The test
fails on one. Before the rules the same class produced three false answers in
ten prompts; after the rules, zero. Full gate: **369 tests**, daily 25/25,
agent 32/32 citations, 0 false confirmations.

## What a model parser would and would not fix

It would propose a clause tree: matrix subject, object, quote boundary, gerund
subject, relative attachment. That covers nested relatives with a named matrix
entity, control, coordination, and quote boundaries when the rules run out.

It would not fix:

- **Short names.** `Gurney`, `Paul`, `Baron` are near misses for `Gurney
  Halleck`, `Paul Atreides`, `Baron Vladimir Harkonnen`. That is identity
  admission, not clause structure; the reader refuses with a suggestion.
- **Coreference.** `Who did he serve?` needs an antecedent across sentences.
  A separate model; the 0.45 pronoun resolver in `0079` is the evidence.
- **Quantifiers, negation, mood.** The engine has stratified negation and
  branches; a parser labels them, it does not decide them.
- **Role semantics.** Recipient versus patient is a frame question, not syntax.

## Decision

**No model parser now.** The four rules remove the measured false answers, and
the residual is identity or coreference, which a parser cannot fix. The default
path stays model-free (`0069`).

The trigger for revisiting is a **measured wrong-answer class** that the rules
cannot remove after a real fix attempt: a prompt gold below 0.90 exact with a
residual that is syntactic, or a corpus cluster of such rows. A model parser is
then opt-in, with the same 30-prompt gold plus its own held-out set.

**Update (`0086`).** The held-out 46-prompt gold on Atiyoga and HTML5 is
**31/46 (0.67), 0 false answers**. The residual is mostly evidence/definition
selection, identity, and morphology, not the four clause rules. The model parser
is P2, after the deterministic evidence/identity fixes; it is an opt-in UD
sidecar, no ONNX.

## Residual

- Coordination is pairwise. A three-entity list is not split; the first two are
  compiled and the third stays in the question.
- A possessive with an event-nominal head (`Paul's death`) is refused, not
  mapped to the patient. No kinship or nominalization table exists.
- A subject pronoun is never resolved, even when an antecedent is in the same
  sentence. The rule refuses rather than guess.

## Falsifiers

- A prompt in the gold answers the wrong event.
- A non-answer prints rows.
- A correct answer is lost to a rule (the gold's answer rows regress).
- The rules change a fact: the table, roles, or certificate differ.

## Losers

- **A model parser now.** The first fixes were four rules; the false answers
  went to zero.
- **Merging short names by prefix.** A suggestion is not a merge; `Gurney` and
  `Gurney Halleck` stay distinct until an attested identity gate admits them.
- **A joint-agency role.** The role map is single-valued; coordinated subjects
  are checked separately and labelled as such, not upgraded to a joint event.
- **Answering a possessive head by kinship.** No kinship table; the head noun
  is not an entity, so the question refuses.
