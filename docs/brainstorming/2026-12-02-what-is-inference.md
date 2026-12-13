# 2026-12-02 — What would count as inference, and what falsifies it?

## Question

Is rheo a checked grammar or a reasoner, and what is the smallest measurement that
distinguishes them?

## Evidence

- `tasks.md` records the prose surface as **2258 claims render-exact, 0
  contradictions over 252 documents** (`audit`). A contradiction is a *derivation*
  (two attested clauses that cannot both hold), so the engine already derives
  something; the claim "no inference" in the session's own reports is about
  *new* inference added by the reader work, not about the absence of any.
- `check` on the Rust corpus: 4165 exact / 0 refused on a clean checkout. That is
  a *round-trip* metric: the reader re-states the body and the writer reproduces
  it. It says nothing about derivation.
- The optimizer is the closest thing to a Gödel machine in the tree: 3 proposals,
  15 refusals on `rheo-rust/src`, every refusal naming the binding it would erase,
  and no rewrite applied without a covering test. That is *proof before action*,
  which is the mechanism the aim wants, applied to code.
- `rheo-serve` and the `.rheom` certificate path check rule steps, supports, tiers
  and hashes without re-running the closure (`check`). A certificate is a proof
  object; whether a *new* clause can be derived from prose and certified is not
  shown anywhere in this session.

## Constraints

- A claim carries a span; an inference carries a proof; `Unknown` abstains.
- No LLM in the answer path.
- One law, many projections: the same derivation must apply to prose and code.

## Voices

### Carmack

Pick the smallest falsifier and run it. Two documents, one relation, one
contradiction: doc A says `p implies q` and `p`, doc B says `not q`. If `rheo ask`
reports the contradiction with a proof naming both spans, the engine reasons in a
bounded, checkable way and the aim is *demonstrated*, not asserted. If it reports
`Unknown`, the gap is the engine's and it is measurable. Everything else is
vocabulary.

### Hiley

A checker reproduces a clause; a reasoner *composes* one. The distinction is not
the number of rules but whether the new clause is a lawful projection of the
whole — the spans, the intervals, the provenance together. A contradiction is the
simplest such composition: it is the boundary of the complex, not a new atom. If
the engine can name that boundary and show its two supports, it reasons in the
only sense the ontology allows.

### Data

The claim "0 contradictions over 252 documents" is evidence of *abstention* as
much as of derivation: a checker that never fires also reports zero. The
falsifier must be a corpus where the contradiction is *known*, and the output must
cite the two spans. Without that, the number is unfalsifiable.

## Dialectic

All three agree the two-document probe is the right measurement and that a proof
object is the evidence. They disagree on the expected outcome: Carmack expects
the certificate path to carry it; Data suspects the prose path will abstain
because the relation `implies` is not in the closed lexicon.

## Decision

Measure the two-document contradiction probe before any engine change. Record the
exact output: derived with two spans, `Unknown` with the missing link, or a
refusal naming the relation. Each outcome is a real answer; only the first
supports the aim.

## Tasks

- [ ] write the two-document fixture (`p implies q`, `p`, `not q`) and run `audit`
      and `ask`; record the output verbatim
- [ ] if `implies` is outside the lexicon, record the missing relation as the
      bounded gap (a vocabulary row, not a new law)
- [ ] if the probe derives with spans, add it to `tasks.md` as the first
      inference evidence, with its falsifier

## Falsifier

The probe derives a contradiction but cannot cite both spans, or cites spans that
do not state the premises. Then the engine composes without attribution and the
claim of reasoning fails on provenance, not on logic.

## Sources

`tasks.md` (prose claims row, Rust corpus row); `docs/whitepaper.md` (proof and
retraction laws); `tasks.md` (optimizer runs); `crates/rheo-serve` (`check` of a
`.rheom` certificate).
