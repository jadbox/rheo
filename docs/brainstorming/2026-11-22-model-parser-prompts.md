# 2026-11-22 — Which user prompts would push us to a model parser?

## Question

Which user questions expose the deterministic NP/clause parser badly enough
that a model parser is worth its dependency?

## Evidence

The 48-row role gold is at **0.96 exact**; two structural rows remain (an
embedded gerund, a quote merge). Ten natural prompts over Children of Dune were
run through the real `ask` command:

| prompt | result |
|---|---|
| Who did the man who killed Agarves serve? | **wrong**: returns the kill row |
| Who did Stilgar tell to kill Agarves? | **wrong**: returns the kill row |
| Stilgar killed Agarves. Who did he serve? | **wrong**: returns the kill row |
| Who did Paul's mother fear? | **refused**: `Paul's` is not an entity |
| Did Stilgar and Gurney kill Agarves? | unknown: `Gurney` near-miss |
| Who killed the man that followed Paul? | unknown: `Paul` near-miss |
| Who did the Baron order Javid to kill? | unknown: `Baron` near-miss |
| Which of the twins did Alia fear? | unknown: no fear for Alia |
| What did Alia say to Stilgar? | unknown: no say event for Alia |
| Who did Jessica see with Alia? | answer: see rows, comitative ignored |

Three of ten are **false answers**, not refusals: a nested relative, a control
verb, and a multi-sentence prompt all answer the embedded `kill` instead of the
matrix question.

## Constraints

- The default path is model-free (`0069`); no second parser without a measured
  class.
- Observed never upgrades; a wrong role is worse than an unknown.
- One ledger; the prompt is an observer of the same facts.
- The certificate can attest a wrong fact; it cannot make it right.

## Voices

### Carmack

A prompt class earns a parser only when it produces a measured wrong-answer
rate. Three false answers in ten is already a signal. The smallest fixes are
not a model: (1) answer the last interrogative sentence in a multi-sentence
prompt, (2) detect a relative/control clause before the matrix verb, (3) strip
`'s` for entity matching, (4) split `A and B` subjects. Measure those first; a
model parser only if the class stays above ~5%.

### Hiley

The prompt is an observer; the answer is a projection. A nested relative is a
part-whole relation: the rules cut the sentence at the wrong boundary and
return a part as the whole. A parser restores the sentence's structure; it does
not replace the ledger. Do not let a model become a second ontology.

### Data

`Who did the man who killed Agarves serve?` answering the kill is a false
answer. A refusal would be more truthful. The prompt gold must record the
expected event and role, not just a status; the model parser must abstain when
the clause structure is not resolved.

## Prompt classes

| class | example | needs |
|---|---|---|
| nested relative | Who did the man who killed Agarves serve? | syntax |
| control/embedded infinitive | Who did Stilgar tell to kill Agarves? | syntax + frame |
| multi-sentence context | Stilgar killed Agarves. Who did he serve? | question segmentation |
| possessive NP | Who did Paul's mother fear? | syntax/alias |
| coordination | Did Stilgar and Gurney kill Agarves? | syntax |
| quoted/reported speech | What did Alia say to Stilgar? | syntax + frame |
| comitative PP | Who did Jessica see with Alia? | syntax/roles |
| cross-sentence pronoun | Alia feared the Baron. Who did she become? | coreference |
| quantifier/negation | Who did no one protect? | logic, not parser |
| conditional/counterfactual | If Stilgar had not killed Agarves, who would have? | mood, not parser |
| ellipsis | Who killed Agarves, and who Javid? | syntax |
| heading/epigraph | Who speaks in the epigraph on page 3? | structure |

## Dialectic

**Agreement.** Nested relatives, control verbs, coordination, possessives, and
question segmentation are the classes that produce false answers today. They
are syntax, not vocabulary. A model parser would cover them; a deterministic
clause parser can cover the first four.

**Disagreement.** Whether the wrong answers justify a model now or a
deterministic clause/control rule first. The evidence: three false answers in
ten, but each is a narrow pattern with a rule-shaped fix. Measure the prompt
gold after the rules; a model parser is justified only by the residual class,
not by the first failure.

## Decision

**Measure first; do not add a model parser yet.** Build a 30-prompt role gold
from the classes above. Add the deterministic fixes: last-interrogative
selection, relative/control clause detection, possessive aliases, coordinated
subjects. If the prompt gold stays below 0.90 exact, the residual class is the
model-parser case.

## Tasks

- [x] `tests/gold/dune-role-prompts.tsv`: 30 prompts, expected status and
      event ids; run the real `query::reply_with_text` path.
- [x] Multi-sentence prompts answer the last interrogative, not the first
      event; an ambiguous prompt refuses.
- [x] Relative/control: answer the matrix event, not the embedded `kill`.
- [x] Possessive: `X's` matches `X` for admission, but the possessor is not the
      head. `Jessica's mother` refuses because `mother` is not an entity.
- [x] Coordinated entities in one slot compile per entity and intersect; a
      coordinated yes/no checks each and cites every witness.
- [x] Re-measured: **30/30 exact, 0 false answers**. The residual is short-name
      admission (`Gurney` → `Gurney Halleck`) and coreference, which a parser
      does not fix.

## Result

`docs/decisions/0085-prompt-clause-rules.md`. The four rules removed the three
false answers; no model parser adopted. The trigger is a measured syntactic
wrong-answer class that the rules cannot remove after a real fix attempt.

## Falsifier

A prompt in the gold is answered with the wrong event or role and the
deterministic rules cannot fix it; then the model parser is justified. A model
parser that fixes the gold but adds a non-deterministic default path fails the
boundary.

## Losers

- **A model parser now.** Three false answers are real, but the first fixes are
  rules, not weights.
- **A model for pronoun coreference.** A separate decision; the 0.45 resolver
  in `0079` is the evidence that this is not a parser fix.
- **Quantifiers, negation, and mood in a parser.** These are logic/semantics;
  the engine already has stratified negation and branches.
