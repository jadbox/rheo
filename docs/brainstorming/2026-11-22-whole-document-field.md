# 2026-11-22 — Whole-document field or model parser?

**Status:** accepted and measured (`0094`): field in; parser deferred.
Held-out 46/46 (1.00), blind Rust 20/20 (1.00), 0 false.

## Question

Should the next layer be a deterministic **whole-document field** (a per-region
enfolded view of the ledger, with counterfactual answers as its first consumer),
or the **P2 model parser**?

## Evidence

**Current gates.** Held-out 46: **43/46 (0.93), 0 false** (`0090`, `0091`).
Blind Rust definitions: **19/20 (0.95), 0 false** (`0093`). Dune 30/30. Daily
25/25. Agent 33/33 citations, 0 false confirmations. 372 tests, strict-green.

**The residual is not syntax.**

- Held-out: 2 definitions (`basis that is primordially pure`, `Primordial
  Basis's essence`, both p42) and 1 yes/no phrase grouping (`Did Mipham
  summarize the Dzogpa Chenpo meditation?` sees a `Meditation` entity in the
  phrase).
- Blind Rust: 1 row, `trait`; the gold expects the chapter analogy at p250 and
  the reader picks an attested contextual sentence. That is section selection,
  not a parse.
- P1.4 and the short-name bridge already moved the syntactic/identity classes.
  The remaining classes are *which* attested sentence, *which* entity span, and
  *what the whole document says*, not *what the words are*.

**The reader is Cartesian where it matters.** The engine is one complex with
exact spans, a materialized table, intervals, branches, certificates (`0083`,
`0084`), and a proof-carrying optimizer (`0051`, `0052`). But the answer path is
still local: page-local cues, a per-question `Selection`, a global `overview`.
`structure.rs` detects chapters/sections and `EntityView` holds mentions; there
is no per-region projection that says what the whole document enfolds at that
region. That is exactly where the residual lives: a definition is chosen by a
local cue, not by the chapter that introduces it; a yes/no groups a noun phrase
without the roster of the region.

**P2 cost.** UDPipe 1 English is ~15 MB, CC BY-NC-SA 4.0, downloaded not
committed; the base install stays model-free; the model is a proposer behind the
same gate. It is feasible, but the prior design (`2026-11-22-two-tier-proposer`)
already says: if the parser moves no gate, it is not load-bearing and is
deleted. The residual above is not a parser residual.

**The LLM comparison, honestly.**

| axis | LLM | `rheo-llm` today | next |
|---|---|---|---|
| open-domain breadth | high (weights) | only the supplied corpus | not the fight |
| paraphrase / syntax | high | deterministic rules, gold-tuned | P2 only on a syntax residual |
| whole-document context | implicit in attention | page-local cues + overview | **field** |
| citation / proof | weak, post-hoc | span + checkable certificate | **field + certificate** |
| retraction / what-if | none | branch view, retraction, proof upgrade | **product surface** |
| determinism | no | yes | keep |

The tool does not win a breadth or fluency race. It wins where an LLM cannot
follow: an answer that carries its span, a refusal that names the missing link,
a state that can be retracted, and a counterfactual that can be checked.

## Constraints

- One complex, one ledger; the field is a projection, not a second store.
- Every accepted claim has a span and a checkable proof; a field row that cannot
  be rebuilt from the ledger is confabulation.
- The base install stays model-free; no ONNX.
- The field may rank attested rows; it may not invent a binding.
- A gate must move a measured gold row or be deleted.
- Do not let a metaphor justify a runtime cost.

## Voices

### Carmack

Build the smallest thing that has a consumer and can be measured. The field is
that thing: one pass over `IndexReport` + `GraphReport` + `DocScope`, producing
a `FieldReport` per region (roster, event kinds, claims, definition candidates,
role envelope). It answers exactly the two residual classes: definition scope
and phrase grouping. Cost is one pass over data already in memory; no model, no
license, no 15 MB download, no parser-version certificate. The falsifier is
brutal and cheap: if the field does not move the 46 or the blind gold, delete it.
The parser is a dependency with a license and a hash; it earns its place only
after the field shows a *syntax* residual, and the current residual is not one.

### Hiley

The implicate order is the right constraint, not a decoration. In the hologram
each region makes an image of the whole; the whole object is enfolded in each
part, and the image appears only when the region is illuminated (Bohm & Hiley,
pp. 353–355). The Green's function says the same formally: the value at a point
is a sum of contributions from the whole of the earlier region, and each region
unfolds back into the whole (p. 355). The reader today is the lens: point-to-point
correspondence, local cues. The field is the hologram: each region carries a
compact, derived view of the whole. A query is an unfoldment; the answer and the
proof are the explicate shadow. But a projection is a shadow manifold: it shows
some aspects at the expense of others. The field must remain a view over the
same ledger, never a second ontology, or the one complex splits.

### Data

A field that asserts a "definition site" without a span is a plausible
completion, not an answer. Every field row must carry the ledger ids and spans
that derive it; `check-reader --rebuild` must reconstruct it. The field may
*rank* attested candidates, never add a role or an entity that the sentence does
not contain. A disagreement between the field and the local cue is `unknown`,
not a tie broken by a score. A refusal is a valid result. The falsifier: one
field-selected row without a span, or a resealed certificate that passes with a
different field.

## Dialectic

**Agreement.** No model in the base install. The field is a derived projection
over the existing ledger. The gate is measured on the same golds. The
counterfactual surface is the differentiator because the LLM has no retraction
story.

**Disagreement.** Carmack treats the field as a reranker with a memory cost;
Hiley treats it as the missing whole-document order. Data accepts it only if it
is provably derived and never invents. The evidence that settles it is a
measured gold move plus a certificate rebuild, not the metaphor.

**What would settle it.** The field moves the two p42 definitions and the
`trait` row, keeps 0 false, and `--rebuild` reconstructs every field row. If it
moves nothing, the field is a cache and is deleted; the parser stays P2.

## Critique

- Both voices can miss the **interface**. An LLM competes on a conversational,
  low-friction surface as much as on accuracy. A perfect proof behind a flag is
  not a product. The counterfactual surface must be a first-class command
  (`ask --what-if`), not a library call.
- The field can become a second store by accident. The rule must be: a
  `FieldReport` is recomputed from `IndexReport` + `GraphReport` + `DocScope`,
  never persisted as truth.
- The LLM is not the only baseline. The honest baseline is the current reader
  plus a search engine; an LLM that cites the same passage is a strong baseline
  for the *interface*, not for the proof.
- A counterfactual answer is only lawful if the branch certificate is checked;
  otherwise it is a fluent guess with extra steps.

## Decision

**Accept the whole-document field as P1.5; defer the P2 parser.** The first
consumer is definition scope, then phrase grouping, then counterfactual answers.
The field is a derived `FieldReport`, never a store. The parser is triggered only
if a measured syntax residual remains after P1.5.

**First slice.** `FieldReport` per `DocScope`/page: entity roster with role
counts, event kinds, claims, definition candidates, and the enclosing scope
title. Definition ranking: a candidate whose enclosing scope title names the
term outranks a later contextual usage. This targets `trait` and the p42
definitions.

**Second slice.** Phrase grouping: the field roster keeps `Dzogpa Chenpo
meditation` as one mention in the yes/no path. This targets the last held-out
row.

**Third slice.** Counterfactual surface: `ask --what-if <atom>=false` returns the
retracted closure, the answers that change, and a branch certificate. This is the
wedge an LLM cannot copy: a checked what-if over the same ledger.

## Tasks

- [x] P1.5a `FieldReport` projection: per region, roster + kinds + claims +
      definition candidates + scope; derived on demand; no persistence.
      Two field tests; rebuild equals the first build.
- [x] P1.5b Definition scope rank: a scope title that names the term outranks a
      later contextual usage. Blind 19/20 -> 20/20 (`trait`), and the p42
      definitions; 0 false.
- [x] P1.5c Phrase grouping from the roster: `Dzogpa Chenpo meditation` is one
      mention in yes/no. Held-out 43/46 -> 46/46; no new false.
- [x] P1.5d Counterfactual surface: `ask --what-if` plus prompt-derived
      `if`/`suppose`/`had`/`what if`/`without`; retracted row, changed answers,
      branch certificate. 12-row gold, 12 changed, 0 unsupported (`0095`).
- [ ] P2 parser: deferred. Trigger: a measured syntax residual after P1.5, or
      held-out stuck at 45/46 with a parser-only class.

## Falsifier

- The field moves no gold row, or a field answer lacks a span/proof.
- `--rebuild` cannot reconstruct a field row, or a resealed certificate passes
  with a different field.
- The field needs a manual sync hook with the graph; that is a second store.
- The counterfactual changes a fact without a branch certificate.
- p95 or peak RSS regresses beyond the recorded budget.

## Losers

- **Open-domain breadth and fluency.** Not the fight; the corpus is the world.
- **The P2 parser now.** No measured syntax residual; it would add a license,
  a hash, and a sidecar for no gold.
- **A persisted field store.** Derived, or deleted.
- **A chat UI before an auditable surface.** `--json` and the certificate first.
- **The hologram as a cost justification.** The metaphor is a constraint; the
  gate is the proof.

## Sources

- Bohm, D. & Hiley, B. J., *The Undivided Universe*: the hologram and
  enfoldment, pp. 353–355; the implicate order and the holomovement, pp. 392–393;
  the music example, pp. 392–393. Extracted text:
  `/mnt/storage/jdunlap/.cache/rheo-llm/The_Undivided_universe-7100ab56e935feb9.txt`,
  lines 16845–16940 and 18050–18110.
- `docs/decisions/0086-heldout-generalization.md`, `0090`, `0091`, `0092`,
  `0093` — the residual classes and the current gates.
- `docs/decisions/0011-lazy-branch-view.md`, `0024-shared-branch-pages.md`,
  `0029-hypothesis-labels.md`, `0044-death-boundary.md`, `0051`,
  `0052` — branches, retraction, and the proof-carrying table.
- `docs/decisions/0083-reader-certificate.md`, `0084` — the certificate and
  `--rebuild`.
- `rheo-read/src/structure.rs`, `rheo-read/src/graph.rs`,
  `rheo-read/src/query/reply.rs` — `DocScope`, `GraphReport`, `EntityView`.
- `docs/brainstorming/2026-11-22-two-tier-proposer.md` — the parser boundary.
