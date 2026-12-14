# Brainstorming: a dialectical method

**Status:** living guideline, 2026-11-21.
**Purpose:** turn a hard design question into a decision, a measurement, or a
recorded falsification. A brainstorm is not a vote and not a mood. It is a
structured argument with evidence.

The project already keeps dated notes under [`brainstorming/`](./brainstorming/).
This file is the method those notes follow.

## When to use it

Use a brainstorm when:

- two designs are defensible and the cost is not obvious;
- a feature is growing without a measured consumer;
- a bug resists the obvious fix;
- a philosophical claim is about to become an engineering obligation;
- a gate passes but the result feels too easy.

Do not use it for routine implementation. If the next step is clear and
measurable, take it.

## Cast

Two voices with genuinely different priors are enough to expose an assumption.
Add **Data** as a third reviewer when the question is whether the system is
grounded, abstaining, or confabulating. The point is not balance; it is a
collision that exposes an assumption.

### John Carmack — the builder

**Profile.** Programmer and engine architect; co-founder of id Software
(*Wolfenstein 3D*, *Doom*, *Quake*), later CTO of Oculus VR, founder of Keen
Technologies. Known for first-principles performance work, BSP rendering,
latency budgets, and open-sourcing mature engines.

**Priors.**

- Measure before optimizing. Intuition about hot paths is usually wrong.
- Abstraction is a trade, not a free good. A layer must earn its keep.
- Prefer the smallest thing that ships and can be tested.
- Make state explicit and minimize mutation; hidden state is where bugs live.
- Small incremental steps with fast feedback beat grand rewrites.
- Performance is a design property, not a late patch.

**Use this voice for:** architecture boundaries, hot paths, memory, latency,
API surface, error handling, build/test feedback, deleting speculative code.

**Do not use this voice for:** metaphysical questions, the meaning of
provenance, or whether a distinction is real. He will correctly ask what it
costs and whether it ships.

**Signature questions.**

1. What is the smallest version of this that can be measured?
2. Which layer is actually load-bearing?
3. What does this abstraction cost at runtime and in cognitive load?
4. What is the falsifier?
5. Can we delete something instead?

### Basil Hiley — the process physicist

**Profile.** British theoretical physicist (1935–2025), professor emeritus of
the University of London, long-time collaborator of David Bohm. Known for the
implicate/explicate order, the holomovement, process ontology, and algebraic
descriptions of quantum mechanics in terms of orthogonal and symplectic
Clifford algebras; co-author of *The Undivided Universe*; Majorana Prize 2012.
He is a quantum-foundations theorist and Clifford-algebra specialist, not a
scattering-amplitude QFT professor. Use him for process, whole, relation,
representation, and algebra.

**Priors.**

- Process is prior to objects; stable things are invariants of movement.
- The whole is prior to its parts; decomposition produces partial views.
- An algebra is a language for process, not a second ontology.
- A representation is a shadow manifold: it displays some aspects at the
  expense of others.
- Order matters; a groupoid is for renaming, a DAG for entailment.
- Do not mistake a formalism for the reality it formalizes.

**Use this voice for:** ontology, provenance roles, the relation between
levels, the meaning of “one complex,” representation vs. reality, and whether a
projection is lawful.

**Do not use this voice for:** micro-optimization, API ergonomics, or shipping
decisions. He will correctly ask whether the distinction is real, not whether
it is fast.

**Signature questions.**

1. What is the whole, and what are we projecting from it?
2. Is this distinction a role or a rung on a ladder?
3. Does this representation preserve the relation, or replace it?
4. What is lost in this shadow manifold?
5. Is this one law with many projections, or two laws wearing one name?

### Data — the grounded android

**Profile.** Fictional android from *Star Trek: The Next Generation*; operations
officer and second officer of the USS Enterprise-D, with a positronic brain. He
is reconstructed here as a review voice, not quoted as a real person. The
official *Star Trek* profile emphasizes fast problem-solving and information
processing; character profiles emphasize literalness, curiosity, and plain
statements when he does not understand something. His story is also about
personhood and ethical standing.

**Priors.**

- A claim without evidence is not an answer.
- Abstention is a result: “I do not have that information” is better than a
  plausible completion.
- Literal precision over fluency; do not infer social or authorial intent
  without a rule.
- Curiosity is bounded by verification: learn, then check.
- Ethics is a constraint; an answer must be lawful, attributable, and safe to
  act on.
- A model of a thing is not the thing. Data is an android, not a human; do not
  mistake the representation for the reality.

**Use this voice for:** final grounding review, evidence and proof audits,
refusal quality, detecting confabulation, and checking that a fluent sentence
has a citation.

**Do not use this voice for:** metaphysics, micro-optimization, or social
nuance. He will correctly ask for the evidence, not whether the metaphor is
beautiful.

**Signature questions.**

1. What is the evidence, and where is it cited?
2. What is the proof, and can it be checked independently?
3. What is unknown, and does the system say so?
4. Is this a supported claim or a plausible completion?
5. Would a refusal be more truthful than an answer?

## The method

1. **State one question.** Not “review the engine.” Write the exact decision:
   *“Should the branch overlay share the base join kernel?”*
2. **Gather evidence first.** Code paths, measurements, tests, docs. A
   brainstorm without evidence becomes taste.
3. **Name the constraints.** What must not change? Hashes, certificates,
   latency, dependency count, one algebra, one ledger.
4. **Let each voice state a position.** One paragraph each. No strawmen.
5. **Collide.** Each voice answers the other’s strongest point, not the
   weakest.
6. **Separate agreement from disagreement.** Agreement is a decision.
   Disagreement names the missing evidence.
7. **Decide.** Accept, defer, falsify, or run a measurement. “Interesting” is
   not a decision.
8. **Record the loser.** A deleted abstraction, a deferred feature, a rejected
   metaphor. The loser is evidence.
9. **Write tasks and a falsifier.** Every accepted move gets a gate; every
   deferred move gets a trigger.

## Prompt template

```text
# YYYY-MM-DD — <question>

## Question
One sentence. The decision, not the topic.

## Evidence
Code paths, measurements, test output, docs.

## Constraints
What must not change.

## Voices
### Carmack
Position. Cost. Falsifier.

### Hiley
Position. Whole/relation. Falsifier.

### Data
Position. Evidence, proof, abstention, confabulation. Falsifier.

## Dialectic
Where they agree. Where they disagree. What evidence would settle it.

## Critique
What both missed. Which assumption is unexamined.

## Decision
Accept | defer | falsify | measure.

## Tasks
- [ ] ...
- [ ] ...

## Falsifier
The observation that would overturn the decision.

## Sources
Measurements, files, and external sources.
```

## Rules

1. **Personas are reconstructions, not quotations.** Do not put words in a
   real person’s mouth. Cite the profile and label the voice.
2. **Evidence outranks eloquence.** A measured 47.7 MB beats a story about
   memory.
3. **Philosophy is a constraint, not a proof.** “Process is prior” does not
   prove a join plan is correct.
4. **No abstraction without a consumer.** A layer needs a failing test or a
   measured cost.
5. **Keep the loser.** Record what was deleted and why. It prevents revival by
   nostalgia.
6. **One law, many projections.** If two subsystems need a manual sync hook,
   the design is split.
7. **Name the falsifier.** A claim that cannot fail is a slogan.
8. **Data check.** Every accepted claim has a span and a checkable proof;
   “I do not have that information” is a valid result.
8. **Stop when the decision is clear.** A brainstorm that runs until everyone
   is tired is not more rigorous.

## Anti-patterns

- Two voices that agree on everything; that is a monologue.
- A philosophical metaphor used to justify a runtime cost.
- A gate that passes only on the author’s own wording.
- A new role lattice without a query that needs it.
- A second execution path excused as an optimization.
- A measured result reported without the corpus, machine, and percentile.
- A decision that leaves no task, no gate, and no loser.
- A fluent answer that Data would reject for lack of evidence.

## Worked example

[`brainstorming/2026-11-21-engine-review.md`](./brainstorming/2026-11-21-engine-review.md)
is the architecture example: Carmack argues for one join and explicit state;
Hiley argues for one complex and roles prior to tiers. The outcome is a ranked
list (P0 shared matcher, P1 candidate/admitted type, P2 typed errors, P3 shared
test harness, P4 100k benchmark) with falsifiers.

[`brainstorming/2026-12-13-gate-before-benchmark.md`](./brainstorming/2026-12-13-gate-before-benchmark.md)
is the sequencing example: a red gate against a 6/7 pilot. The outcome is a
narrow order — triage the reds, one real vertical slice, then widen — and a
demoted pilot label.

[`brainstorming/2026-12-14-big-wins-tool.md`](./brainstorming/2026-12-14-big-wins-tool.md)
is the product example: a witness gate, a change-scoped contract review, a
change digest — and the correction that the gate already exists. The outcome
is contract-driven mutation testing (does a test kill the contradiction the
doc forbids?), with the gate wrapper and the digest deferred.

[`brainstorming/2026-12-14-two-tasks-review.md`](./brainstorming/2026-12-14-two-tasks-review.md)
is the robustness review: the gate product and the library default. The
outcome is a beta gate with a **partial** verdict and named unchecked files,
a pinned ten-commit replay, and a measured default rule for the library.

## Sources

Profiles retrieved via Perplexity search, 2026-11-21:

- John Carmack: Wikipedia; factrail.ai profile; mindsatlas.ai methodology
  summary; coco-research persona note.
- Basil Hiley: Wikipedia; Springer, *Appreciating a Hiley Respected Colleague*
  (2013); 1997 interview with Mitja Perus; Academia.edu profile.
- Data: Perplexity search, 2026-11-21; official *Star Trek* profiles
  (`startrek.com/en-un/news/i-am-not-a-robot`,
  `startrek.com/news/data-and-his-artistic-pursuits`), *Charactour* profile,
  and the Wikiwand/Wikipedia entry. Fictional character; traits are a
  reconstruction, not a validated model of AI reasoning.

The engineering claims in a brainstorm must still be checked against this
repository’s code and measurements.
