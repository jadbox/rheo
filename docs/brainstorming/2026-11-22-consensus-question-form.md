# 2026-11-22 — An elegant answer to misparse and multilingual, without a big parser decision

## Question

When a question may be parsed more than one way, should the reader commit to
one parse, or should it **answer only when the plausible readings agree** — and
can that same form carry multilingual later without adopting a model parser now?

## Evidence

- The held-out 46-prompt gold is **31/46 (0.67), 0 false answers** (`0086`).
  The residual is 6 evidence/definition selection, 3 identity, 2 morphology,
  2 possessive/relative definition, 1 definition phrase, 1 query slot. The
  clause rules are not the main gap, but a misparse can still return a
  source-attested event that answers a different question.
- The original Dune false answers were exactly this: `who did the man who killed
  Agarves serve` returned the embedded `kill`. The four rules fixed the known
  surfaces; a new document can have a new surface.
- `compile` picks **one** kind by a score (`kind_of_question`), **one** entity
  (`entity_match`), and **one** answer slot (`answer_slot`). A tie or a wrong
  score silently commits. `select` then returns every event of that kind that
  matches the chosen slot; a wrong binding is a wrong answer, not an unknown.
- The `Selection` is already a proto-form: kind, mention, answer, passive. It
  does not represent a relative clause, coordination, quantifiers, or scope.
- The English surface data is hard-coded across `reader.rs`, `closure.rs`,
  `clause.rs`, and `mod.rs`: question words, auxiliaries, relative markers,
  possessives, coordination. A second language is currently a code fork.
- The current `unknown` path is the safety valve, but the parser commits before
  it can use it.
- The two-tier design (`2026-11-22-two-tier-proposer.md`) makes the model a
  proposer; it does not yet say how to keep a wrong proposal from answering.

## Constraints

- Observed never upgrades; unknown abstains.
- One ledger; one complex; no second store or sync hook.
- No model in the default answer path; no ONNX; no new dependency without a
  decision.
- Multilingual is future; design it, do not implement it now.
- Every gate is measured; a wrong answer is worse than an abstention.
- The user wants no rushed big decision.

## Voices

### Carmack

The smallest thing that prevents a wrong answer is not a better parser; it is
**refusing to commit when the plausible readings disagree**. Enumerate the
plausible forms already implicit in the rules — candidate kinds, entity spans,
slot assignments, matrix vs. embedded verb — compute the answer set for each,
and answer only when the sets agree. If they disagree, return `unknown` with the
competing readings. Cost: a generator and an answer-set comparison over a short
question; no dependency. Falsifier: the gate abstains on questions the
deterministic parser answers correctly without preventing a wrong answer, or it
does not reduce wrong answers on the held-out set.

### Hiley

A question is an **observer** that selects a projection of the event complex. A
misparse is a projection that cuts the whole at the wrong boundary. If two
projections disagree, the complex is not determined by the question; the
truthful answer is `unknown`. That is not a failure of the engine; it is the
correct abstention. The invariant is the **form** (kind, slots, scope), not the
English sentence. A language pack is a lawful mapping from a surface to the same
form; a model parser is another mapping. Do not let either become a second
ontology. Falsifier: the form cannot represent a relative/coordination/scope
question without a second parser, or a language pack changes the form's meaning.

### Data

A wrong answer is worse than an unknown. The answer should carry its **binding**:
which tokens filled which slot, which clause was the matrix, which reading was
chosen. If the binding is wrong, the user or agent can see it; if it is
ambiguous, the system must say so. The model is not evidence; it is a proposal.
A model that changes the binding on the same input is not reproducible; pin the
model, hash it, and require the gate. Falsifier: a form is admitted that the
cited row cannot support, or a model tie-breaker changes an answer without a
recorded model hash.

## Dialectic

**Agreement.** The parser should not be trusted to commit. The gate is the
safety layer; the model is a proposal source; multilingual is a mapping to the
same form. The answer should expose its binding.

**Disagreement.** Whether the model is needed now or only after the ambiguity is
measured. Carmack and Data say measure the plausible-form set first; Hiley says
the form is the invariant and the model is one projection, but does not require
it now.

**What settles it.** The number of held-out questions with competing forms, the
wrong answers the consensus gate prevents, the correct answers it loses, and the
abstention rate. A model tie-breaker pays only if the ambiguous set is material
and the gate stays exact.

## Critique

- The gate can be too conservative if the generator is too broad. It must
  generate only **plausible** forms: a kind attested in the ledger, an entity in
  the alias set, a verb form in the lexicon. The current scoring is a filter,
  not a truth.
- The gate compares **answers**, not parses. Two different parses that select the
  same facts are a consensus; the reader need not decide which parse is "right".
  This is the elegant part.
- A model tie-breaker must not override the gate. It reduces abstentions; the
  gate still checks the cited row and the binding. A model that picks one
  reading and answers without agreement is not admissible.
- The binding is transparency, not a correctness proof. It lets the user detect a
  misparse; it does not make one impossible.
- A language pack can drift. Each added language needs its own gold and a
  form-neutral check.

## Decision

**Defer the model parser. Build a language-neutral `QuestionForm` and a
consensus/abstention gate first.** Multilingual is a language pack (data) that
maps a surface to the same form; a model parser is an optional tie-breaker for
the ambiguous set or a language without a pack.

1. **`QuestionForm`**: kind, slots (agent/patient/recipient/scope), spans,
   matrix marker, relative/coordination/scope annotations. The current
   `Selection` is the seed.
2. **Enumerate forms**: the deterministic rules return **all plausible forms**,
   filtered to source-attested kinds, aliases, and verb forms.
3. **Consensus gate**: compute the answer set for each form. If the non-empty
   sets agree, answer. If they disagree, or one is empty, return `unknown` with
   the competing readings. If all are empty, `unknown`.
4. **Binding**: the reply and `reader 1` certificate record the chosen form,
   token spans, and matrix clause; the answer is auditable.
5. **Language packs**: move English question words, auxiliaries, relative
   markers, possessives, and coordination into `lang/en`; the form is
   language-neutral. A second language is a pack plus a gold, not a code fork.
6. **Model tie-breaker**: only if the ambiguous set is material. It proposes
   forms for the ambiguous cases (or a language without a pack); the gate still
   answers. Measure the abstention reduction at equal or better precision; if it
   does not pay, delete it.
7. **No default dependency**: the base path stays deterministic; `--no-model`
   remains; the sidecar is downloaded and gated, not bundled.

This is a measurement, not a big decision. The first slice is the form and the
consensus gate; the model stays a hypothesis.

## Tasks

- [ ] Define `QuestionForm` (`kind`, slots, spans, `matrix`, `relative`,
      `coordination`, `scope`) and a `Binding` in the reply and certificate.
- [ ] Generate all plausible forms from the current rules: candidate kinds,
      entity spans, both slot assignments; filter to attested kinds, aliases,
      and verb forms.
- [ ] Consensus gate: compare answer sets; agreement → answer; disagreement →
      `unknown` with the readings; empty → `unknown`.
- [ ] Measure on the Dune 30 and held-out 46: forms per question, abstentions,
      wrong answers prevented, correct answers lost.
- [ ] Expose the binding in `--json` and in the answer notes; no certificate
      format change until the gate is measured.
- [ ] Extract the English surface data into `lang/en` with no behavior change;
      add a second pack only with a gold and a form-neutral check.
- [ ] Model tie-breaker: only if the ambiguous set is material; shadow, gated,
      UDPipe 1 English (~15 MB, CC BY-NC-SA, downloaded, not committed); measure
      abstention reduction and wrong answers.
- [ ] Multilingual plan: a 20-prompt gold for one language; the form must be
      language-neutral; per-language predicate frames.

## Result (`0087`)

The first slice is in at the `Selection` level: top-score kinds, the primary and
opposite-side entities, and a no-mention form only when no entity is present.
The gate answers only when every non-empty reading selects the same answer slot
and the same entities.

- Dune 30/30 and held-out 31/46 unchanged; 0 false answers.
- 3 ambiguous prompts the single parse answered now return `unknown` with the
  competing readings; 4 controls still answer.
- 369 tests; daily 25/25; agent 32/32 citations, 0 false confirmations.

The full `QuestionForm`/`Binding`, the language packs, and the model tie-breaker
remain.

## Falsifier

- The consensus gate abstains on questions the deterministic parser answers
  correctly, without preventing a wrong answer: the generator is too broad.
- The gate does not reduce wrong answers on the held-out set: the wrong answers
  are not from parse ambiguity; look elsewhere.
- A form cannot represent a relative/coordination question without a second
  parser: the form is too weak.
- A language pack changes the form's meaning or the answer: the mapping is not
  lawful.
- A model tie-breaker reduces abstentions but introduces a wrong answer: it is
  not admissible.

## Losers

- **A model parser now.** The first fix is the consensus gate; the model is a
  tie-breaker only if the ambiguity measurement justifies it.
- **A single committed parse.** Committing before the gate is the wrong-answer
  risk.
- **A second engine per language.** Language packs are data; the form is the
  invariant.
- **A model that answers.** It proposes forms; the gate decides.
- **A confidence score.** The gate uses agreement/disagreement, not a learned
  score.

## Sources

- `rheo-read/src/query/clause.rs` — `Selection`, `kind_of_question`,
  `entity_match`, `select`.
- `rheo-read/src/query/mod.rs` — handlers, `last_interrogative`, `coordinated`,
  `yes_no`.
- `rheo-read/src/reader.rs`, `closure.rs` — English function words and
  auxiliaries.
- `docs/decisions/0086-heldout-generalization.md` — 31/46, 0 false; residual.
- `docs/brainstorming/2026-11-22-two-tier-proposer.md` — the proposer/gate
  design.
- `docs/decisions/0079-discocirc-review.md` — abstention vs. resolution.
- `docs/decisions/0069-anno-removed.md` — model-free default.
