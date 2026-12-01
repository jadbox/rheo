# 2026-11-21 — An end-user ask surface

## Question

Should the end-user product be one command — `rheo-llm ask <document> "<question>"` —
that compiles the question into a typed plan, reads the document into admitted
facts, reasons over them, and returns cited rows plus explicit unknown, instead
of exposing the `rheo-read`/`rheo-llm` pipeline as the interface?

## Evidence

- `rheo-agent ask` is a ten-phrasing project-setup intent parser, not book Q&A
  (`rheo-agent/src/intent.rs`).
- `rheo-llm` answers **ground queries** over `.rhl`; it does not parse English
  questions or retrieve passages.
- `src/retrieval.rs` is BM25/BFS over *clauses*, not raw book text; R4.1 keeps
  retrieval lab-only for exact queries.
- `rheo-llm pdf` now produces page-marked text; `rheo-read` is a planned
  candidate stage. The developer flow is:
  `pdf → text → candidates → gate → .rhl → ground query`.
- The user’s example: *Children of Dune* is narrative prose. Page 1 introduces
  Leto, Ghanima, Stilgar, Jessica, Alia, and the dead Paul/Muad’Dib; it does not
  provide a “main characters” list. Deaths require reading to the end.
- 249 workspace tests pass; there is no narrative schema, no question compiler,
  and no answer/coverage contract.

## The real question shape

The example is not one query. It is two:

```text
1. list characters where main(character), scope = whole book
2. list characters where dies(character, event), event <= end
```

Each has a different burden:

- “main” is **salience**, not a fact unless the text says so.
- “died by the end” is **event extraction + temporal order + coverage**.
- Fiction is **open-world**: absence of a death is not proof of survival.
- The answer needs citations, a method, and a coverage statement.

A single model answer can be fluent and wrong. A logical interface must expose
the plan and the evidence.

## Constraints

- One command for the user; explicit stages internally.
- No free-form model answer without a proof/row and a span.
- No closed-world assumption for narrative unless the text supplies a complete
  list.
- Every row carries a citation; every missing link is `Unknown`.
- The engine stays exact; the reader stays pre-admission.
- The interface must refuse unsupported question shapes instead of guessing.
- The first slice must be measured on a fixed question set.

## Voices

### Carmack

Ship one command, one cache, one answer path. Do not expose the six-stage
developer pipeline. But do not build a general question-answerer either: support
a small set of question templates, measure them, and refuse the rest. The
smallest useful slice is a manual/book claims pilot (Hiley pages 1–10) where the
schema is explicit. Narrative is a second product with a narrative schema; it
is not a flag on the first. Falsifier: an unsupported question receives a
fluent answer.

### Hiley

A book is a whole; a question is a cut. “Main” is a relation of salience,
“by the end” is an order, and a character is an invariant across scenes. Do not
flatten the novel into a bag of triples or a vector index. Preserve chapters,
scenes, order, aliases, and the difference between what is stated, implied, and
unknown. The answer is a projection; it must say what it loses. Falsifier: a
main-character list with no method, or a death list that loses temporal order.

### Data

A claim without a citation is not an answer. “Main” must be defined by the text
or by a declared proxy; “died by the end” must be an explicit event with a
chapter/page and an order. A complete-sounding list without coverage is
confabulation. The reader can propose; the gate and the evidence decide. The
gold must not be authored by the same reader that is being tested. Falsifier: a
death without a span, a missing character presented as complete, or a model
paragraph containing a claim absent from the rows.

## Dialectic

They agree: one command is the product; the stages are internal; answers are
cited rows plus unknown, not free prose. Carmack wants the manual/book pilot
first; Hiley insists narrative is a lawful whole but needs its own schema;
Data requires open-world coverage and independent gold. The disagreement is
scope, not architecture.

Decision: build the **ask contract** now, ship **document claims** first, and
treat the *Children of Dune* example as the **narrative pilot** with a declared
salience rule and open-world death list — not as a general chatbot.

## Critique

The previous “concrete flow” was a developer pipeline, not a product. It asked
the user to choose a schema, lexicon, WordNet path, and gate file. That is the
wrong interface.

The second mistake is treating “main characters” as a logical predicate. It is
an editorial judgment. The honest answers are:

1. the book explicitly lists main characters; cite it;
2. a declared proxy (POV chapters, scene appearances, mention count); state it;
3. refuse because the text does not define “main.”

The third mistake is closed-world death. In a novel, “not mentioned” is not
“survived.” The engine has closed predicates for specs; narrative must stay
open-world unless the book supplies a complete roster.

## Decision

**Accept a one-command ask surface with a typed plan and a cited answer
contract.** Ship manual/book claims first; build the narrative pilot second.
Do not ship a free-form RAG/LLM answer.

## The model

```text
PDF
 → cached page-marked text
 → document complex: chapters, scenes, spans, entities, events
 → question compiler: typed QuestionPlan
 → candidate reader (Phase K): facts/events with sources
 → exact gate: schema, sort/arity, source attestation
 → closure/proofs + bounded enumeration
 → answer rows: entity, relation, value, evidence, tier
 → renderer: cited table/prose + coverage + unknown
```

### QuestionPlan

```text
intent:      define | claim | list | relation | event | count
target:      entity sort or predicate
filter:      main | dies | appears | ...
scope:       document | chapter range | whole book
time:        at | before | by the end | interval
aggregation: one | list | count
world:       open | closed (with a declared complete source)
evidence:    required spans / definitions / attestations
```

The plan is shown by `rheo-llm ask --explain`. If it cannot be compiled, the CLI
prints the supported shapes and refuses.

### Answer contract

```text
Answer {
  question,
  plan,
  rows: [{ entity, relation, value, evidence, tier }],
  coverage: { extracted, expected?, unknown },
  caveats: ["main is a proxy: POV chapters", "open-world deaths"],
  refusals: [...]
}
```

The text renderer only realizes rows and caveats; it does not add claims.

## What “main” means

Three lawful answers, in order:

1. **Text-attested:** the book calls them main/protagonist; cite the passage.
2. **Declared proxy:** POV chapters, scene appearances, or mention count; state
   the rule and the count. “Main by POV chapters” is a measured answer, not an
   objective one.
3. **Refuse:** no definition and no proxy accepted by the user.

For *Children of Dune*, the pilot can answer “characters with the most POV
chapters/scene appearances” and label it a proxy. It must not claim “the main
characters” as a fact.

## What “died by the end” means

- Extract explicit death events with a chapter/scene and a span.
- Order events by chapter/scene.
- “By the end” means event order ≤ the final extracted scene.
- Distinguish stated, presumed, reported, and metaphorical death.
- List only explicit positives; leave absent characters `Unknown`.
- Do not close the character roster unless the book provides one.

The answer is a table:

```text
character | death event | chapter | evidence | status
```

with `Unknown` for characters whose fate is not explicit.

## Plan

### L0 — ask contract

- `rheo-llm ask <document> "<question>"` with `--explain`, `--json`, `--cite`,
  `--review`, `--cache`.
- `QuestionPlan` types, supported intents, refusal messages.
- Cache extracted text/index by content hash; index once, ask many.
- No model-written answer.

### L1 — manual/book claims pilot

- Hiley paper pages 1–10; definitions, claims, relations, lists.
- Uses Phase K candidates + exact gate.
- Gold: source-attested questions; measure answer rows, citations, refusal,
  coverage.

### L2 — narrative pilot

- *Children of Dune*; narrative schema: `character`, `alias`, `scene`,
  `chapter`, `appears`, `speaks`, `dies`, `death_event`, `order`.
- Fixed question set, including the user’s example.
- Open-world death list; explicit positives + unknown.

### L3 — salience view

- POV/scene/mention proxy as a declared view, not a fact.
- Report the method and counts.
- Refuse “main” when no proxy is accepted.

### L4 — temporal/coverage

- Chapter/scene order; “by the end”; extract coverage; unknown roster.
- No closed-world roster without an explicit source.

### L5 — renderer

- Cited table + short prose; `--json` for machines.
- “I found X; I did not find Y; the book does not define Z.”
- No free-form model paragraph.

### L6 — evaluation

- Fixed question set per book; citation accuracy; row precision/recall;
  false-completeness rate; refusal quality; review cost.
- Independent gold; no reader-authored gold.

## Falsifier

- An unsupported question receives a fluent answer.
- A death row lacks a chapter/page citation.
- A “main” list lacks a method or caveat.
- A complete-sounding list hides missing coverage.
- The answer text contains a claim absent from the rows.
- A closed-world narrative answer is produced without a complete roster.
- The reader grades its own gold.

## Losers

- The six-command developer flow as the end-user interface.
- A single LLM/RAG answer with no rows or citations.
- “Main” as an objective predicate without a definition.
- Closed-world death in fiction.
- A universal question parser that never refuses.

## Sources

- `rheo-agent/src/intent.rs`; `src/bin/rheo-llm.rs`; `src/retrieval.rs`;
  `src/translator.rs`; `tasks.md` Phase K.
- `~/Downloads/books/Frank Herbert.-.Children of Dune.pdf` (text layer).
- `~/Downloads/books/procress clifford algebra-hiley-paper.pdf`.
- `docs/brainstorming/2026-11-21-fuzzy-reader.md`,
  `docs/decisions/0058-cli.md`.
- Profiles: `docs/brainstorming.md`; Data is a fictional-character
  reconstruction, not a quotation.

**Uncertainty: high for the narrative pilot.** Character salience, death event
extraction, aliases, and coverage are unmeasured; the manual/book claims pilot
is the lower-risk first ship.

## Outcome

Implemented as a pilot. `./rheo-llm ask` reads a document profile: the Dune
profile declares entities, events, scopes, labels, salience, intents, and event
cues; the CLI has no `--characters`, `--deaths`, or `--top`. The Dune answer
cites pages, maps events to ordered scopes, and states the proxy/open-world
caveats. The candidate gate admits only source-attested events. The Hiley claims
pilot has 13 source-attested claims. 17 ask tests, 3 candidate-gate tests, and
273 workspace tests pass. The WordNet/VerbNet reader (K1) is measured in `0060`.
Record:
[`decisions/0059-end-user-ask.md`](../decisions/0059-end-user-ask.md).
