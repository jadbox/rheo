# 2026-11-21 — Geometric algebra as a projection, not a personality

## Question
Should the next reasoning layer add a geometric-algebra path from `rheo-algebra`
to the default engine, or keep the symbolic Datalog closure and require a
measured geometric consumer before reviving GA?

## Evidence

- R5 measured the geometric bridge and deleted it: 100k `inside` **341 µs PGA
  vs 158 µs numeric**; transport 20k **10.70 ms vs 39.96 µs**; the wrapper was
  not simpler. Decision `0004-geometric-bridge-falsified`.
- `rheo-algebra` is read-only from this project; `../dzog3d` must not change.
- The engine is exact: **188 tests**, one closure, one proof DAG, one
  certificate. No training loop, no weights, no GPU path.
- P1 rejected the frozen 8B proposer: **15/63** atoms versus **53/63** for the
  deterministic control, with 4/4 probes refused.
- The Rust ownership probe is symbolic: one owner, moves invalidate, aliasing
  XOR mutability, outlives. None of it is geometric.
- Data’s profile is a grounding analogy, not a geometric one: evidence,
  literalness, abstention, no confabulation.

## Constraints

- One logic, one algebra; no second execution model.
- A layer needs a failing query or a measured cost, not a metaphor.
- Every accepted claim has a span and a checkable proof; `Unknown` abstains.
- No change to `../dzog3d`; `rheo-algebra` is read-only.
- No heavy training in the default path; the model is a proposer only.
- The symbolic stratum remains the engine (whitepaper §4, reasoning rule 1).

## Voices

### Carmack

GA is not a feature; it is a cost. The symbolic engine already does the
reasoning, and R5 showed the geometric bridge was slower and more complex. Do
not add a second algebra because it sounds advanced.

The smallest thing: name one query the symbolic engine handles badly, write the
Datalog baseline, then a GA implementation, and measure correctness, p50/p95,
memory, and proof size. If GA does not win, delete it again. Rust ownership is
not that query; it is a symbolic law. The load-bearing layer is lowering and
schema, not blades.

### Hiley

GA is a language for process and relation, not a second ontology. It may
preserve invariants the symbolic projection flattens: incidence, orientation,
composition, containment. But a representation is a shadow manifold; R5 was a
shadow that cost more than it displayed.

The question is whether the symbolic projection loses a relation we need. If it
does, the geometric projection must be lawful and measured. If it does not, GA
is ornament. Do not force one algebra onto every domain; that is the Cartesian
mistake in reverse.

### Data

I do not have sufficient evidence that a geometric layer improves this system.
The available measurements are evidence against it. The Rust ownership law is
symbolic. The current answers are exact and cited. Adding GA to appear more
advanced would be a plausible completion, not a supported claim.

A Data-like system does not need to look impressive. It needs to say what it
knows, show the proof, and abstain when the evidence is missing. My review
question is not “is this geometrically elegant?” but “what query, what proof,
what measured win?”

## Dialectic

They agree: no heavy training, no second algebra without a consumer, and the
proof is the product. They agree that R5 is evidence against a general GA
bridge.

They disagree on possibility. Carmack and Data see no current geometric
consumer. Hiley allows that a relation may be missing from the symbolic
projection, but he does not name one.

The evidence that would settle it is a **single geometric query** with a
Datalog baseline and a GA implementation. If no such query exists, the GA path
stays deleted. If one exists, measure it; do not argue from “advanced.”

## Critique

The unexamined assumption is that “abstract reasoning” means “geometric
algebra.” It does not. Abstraction here is the symbolic closure, the scope
relation, the interval order, and the proof DAG. GA is one representation, not
the source of rigor. Data-like grounding is orthogonal to geometry: it is about
evidence and abstention.

The second unexamined assumption is that a new book should train the model. The
Rust book is better used as a second **lawful domain** with an oracle, not as
more weights.

## Decision

**Defer GA; keep the symbolic engine as the default.** Adopt Data as the
grounding review voice. Continue the Rust ownership probe as the next
second-domain measurement.

A GA path may return only with a named geometric consumer and a measured win.
The loser is the metaphor “advanced geometric algebra = better abstract
reasoning.”

## Tasks

- [x] Add Data to [`brainstorming.md`](../brainstorming.md) as a third review voice.
- [ ] Apply the Data check to accepted answers: span, proof, refusal quality.
- [ ] Run the Rust ownership probe: 10 cited rules, 8 snippets, rustc oracle.
- [ ] Name one geometric consumer query, or record that none exists.
- [ ] If a consumer exists, benchmark Datalog vs GA on correctness, p50/p95,
      memory, and proof size; keep the loser.

## Falsifier

A real query where the symbolic engine is wrong or materially worse than a GA
projection, with equal or better proof and citation. Without that query, GA
stays deleted.

## Sources

- `docs/decisions/0004-geometric-bridge-falsified.md`.
- `docs/whitepaper.md` §4 and §9; `docs/philosophy.md`.
- `tasks.md` P1 model and composition measurements.
- *The Rust Programming Language*, ownership p84, borrowing pp97–105,
  lifetimes p206.
- Data profile: Perplexity search, 2026-11-21; official *Star Trek* profiles and
  character summaries. Fictional character; traits are a reconstruction, not a
  validated model of AI reasoning.
