# 2026-12-03 — Is a lexical candidate a prose core?

## Question
Should `rheo --core` keep a lexical candidate sheet (term-roster definitions +
normative cues), or refuse the "core" claim until a distinction/derivation graph
is measured?

## Evidence
- Undivided Universe: **8,318** sentences, **2,546** essential (admitted
  claim/event/number), **188** claims with `pattern=definition`.
- Spot check: roughly **one third** of those definitions are genuine term
  definitions; the rest are parse artifacts (`nor`, `important`, `first`, `2.5`)
  or copular classifications.
- Term-roster + framing filter: **36** sentences / **5,359** chars (**99.4%**
  reduction), but the kept set still contains fragments ("While the atoms are
  flying apart the wave function is given by (7.20a)") and weak claims ("Each
  phenomenon is an abstraction").
- The condensation (all admitted claims) is sound and clean: **921,801 ->
  331,801 chars (64.0%)**, lossless witness sound.
- The code core (`receipt --assess --core`) is **93.7%** on `ops.rs`, 81
  functions, 0 refused — a contract/mechanism summary, not a rewrite.
- The engine has claims, terms with counts, entities, and sparse entailments
  (identity, definitional subsumption; 1 in 40 docs). There is no reliable
  definitional parser on OCR equations.

## Constraints
- A core is always `lossy`; never `sound`.
- A kept claim keeps its page/line citation.
- No second reader; the core is a projection of the claim ledger.
- A 99% reduction with fragments is worse than a 64% reduction that is clean.
- The product path is `--condense`; `--core` is experimental.

## Voices

### Carmack
The 36-sentence sheet has no consumer and no measurable win over the 64%
condensation. Ship the condensation. If a core is worth building, make the
smallest version that can be measured: a term-coverage table, one claim per
central term, with a coverage receipt. Delete the cue table if it does not beat
coverage on a gold sample. Falsifier: no user reads the core, or the coverage
table scores no better than the cue list.

### Hiley
A list of sentences is a shadow, not the whole. The core is the **generative set
of distinctions**: definitions introduce terms, laws constrain them, and the
rest is derived or about those terms. A term-coverage graph is the minimal
representation that preserves the relation; a cue list replaces the relation
with a word. The core must be closed under definitional support, not merely
cover terms. Falsifier: a term with no incoming definition is called fundamental,
or a real law is dropped because it has no cue.

### Data
The current selector is a plausible completion, not a supported claim. The
evidence shows 22 of 36 kept definitions are fragments or classifications. The
checkable claims are the condensation and the code core; the law core is
`Unknown`. A refusal is more truthful than a fluent 99% sheet. Falsifier: a gold
sample shows the core keeps the laws with ≤20% false positives, with citations.

## Dialectic
All three agree the lexical sheet is not the dream. Carmack and Data agree the
condensation should ship; Hiley and Carmack disagree on whether a term-coverage
graph is enough or is another shadow. The missing evidence is a **hand-labelled
gold**: 30 claims from the Undivided Universe marked law/definition or not.

## Critique
The unexamined assumption is that a "law" is a sentence. In this book the laws
are often equations, and the claim parser does not read OCR equations reliably.
A core built on sentence selection may be the wrong object entirely; the honest
unit may be the **term + its defining/constraining claims**, with equations
kept as spans even when unparsed.

## Decision
Accept a **term-coverage core candidate** as the next measured experiment; keep
`--core` labelled `candidate` and `lossy`; do **not** claim a Golden core until
the gold gate passes. Keep `--condense` as the product.

## Tasks
- [ ] Write a 30-claim gold from the Undivided Universe: law/definition vs
      illustrative/artifact, with page and sentence.
- [ ] Implement the term-coverage candidate: top-K terms, one definition and one
      constraint per term, closed under definitional support; emit a coverage
      receipt (terms covered, claims kept, citations).
- [ ] Gate the candidate on the gold: precision and recall; a core that drops a
      law or keeps a fragment fails.
- [ ] Keep `--core` experimental; the condensation and code core remain the
      shipped products.

## Falsifier
The term-coverage candidate does not beat the lexical candidate on the gold
(precision/recall), or a real law is dropped. Then the core is a named refusal:
`a core requires a derivation graph`.

## Neon second opinion (2026-12-03)
Neon's verdict sharpens the decision:
- A top-K term-coverage graph is **not** a core; it ranks by magnitude, and a
  definition covers terms (0-cells), not derivations (1-cells).
- Split the object: a **Deductive Core** is `Unknown` until a checked derivation
  relation `R` exists; a **Definitional Term Basis** is computable today, but it
  must be labelled `kind: term_basis`, `derives_claims: false`, `lossy: true`.
- Gates: unwitnessed drop rate `0`, closure coverage reported against the
  admitted denominator, artifact rate `0`, support completeness `1`, and the
  unparsed/OCR law frontier surfaced, never silently dropped.
- Falsifiers: a `core` label with `UDR > 0`; a selector that changes when a
  decoy paragraph is duplicated (magnitude, not form); an OCR law disappearing
  without a frontier; a copular artifact surviving into the basis.

Decision amended: `--core` ships as a **term basis candidate**, never a
deductive core. The core itself is a named `Unknown` until `R` is measured.

## Sources
`crates/rheo-read/src/ops.rs` (`--core`, `definitional_relation`, `is_framing`),
`tmpagent/undivided.core.md`, `tmpagent/undivided.condensed.md`,
`tmpagent/rheo-read-ops.core.txt`, `docs/whitepaper.md`,
`docs/brainstorming/2026-12-03-prose-core-neon-prompt.md`,
`docs/brainstorming/2026-12-03-prose-core-neon-reply.md`.
