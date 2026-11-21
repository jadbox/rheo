# 0030 — Translator admission

**Status:** Accepted (translator ledger, 2026-11-21).
**Context:** The translator produced admitted `Clauses` directly. A definitional
proposal was checked inside the translation pass, so a candidate never had an
explicit epistemic state: it was either a clause or a refusal. The definitional
gate was a hidden condition, not a proof obligation on a visible candidate.

## Rule

A clause has a provenance tier and a basis:

```text
Tier  = Observed | Inferred | Predicted | Hypothesized | Hypothetical
Basis = Lexicon
      | Definitional { pred, constant, evidence }
```

1. **Translation proposes candidates.** `translate_candidates`,
   `translate_open_candidates`, and `translate_with_proposer_candidates` return
   `Translation::Candidates`. Every candidate is `Tier::Hypothesized` and carries
   its span and basis. An exact lexicon hit has `ClauseBasis::Lexicon`; a
   normalization or model proposal has `ClauseBasis::Definitional` with the
   proposed `(predicate, constant)` and the gate's evidence string.
2. **Admission decides.** `admit(schema, lexicon, gate, translation)` validates
   the predicate, arity, constants, and subject against the schema/lexicon. A
   `Definitional` candidate is admitted only when a gate is present, the gate
   attests the same `(predicate, constant)`, and the evidence string is non-empty.
   Anything else refuses with `RefusalReason::GateRefused { pred, constant }` at
   the candidate's span. An accepted clause is promoted to `Tier::Observed`.
3. **Direct translation admits.** `translate`, `translate_open`, and
   `translate_with_proposer` compose translation and admission, so their public
   result remains `Translation::Clauses`. A caller that wants the candidate stage
   uses a `*_candidates` helper and calls `admit` explicitly.
4. **Refusal is a result.** A rejected candidate leaves no clause. The gate is
   the authority; the proposer, deterministic or model, never is.

`Clause::new` remains the admitted constructor (`Observed`, `Lexicon`), so gold
clauses and direct programs are unchanged.

## Evidence

`cargo test --test translator_admission -- --nocapture`:

```text
running 4 tests
test direct_translation_still_returns_admitted_observed_clauses ... ok
test an_unsupported_proposal_is_refused_at_admission ... ok
test exact_lexicon_candidate_is_hypothesized_until_admitted ... ok
test proposal_is_a_candidate_and_the_gate_admits_it ... ok
```

- An exact lexicon candidate is `Hypothesized` with `Lexicon` basis; `admit`
  returns an `Observed` clause with the same basis.
- A `Definitional` candidate for `category(canvas, embedded_content)` carries
  evidence `html5:p34:canvas:Categories`; the gate admits it as `Observed`.
- The same candidate against a gate without that row refuses with
  `GateRefused { pred: "category", constant: "embedded_content" }` and the
  `html5:p34` span.
- Direct `translate` still returns `Observed` `Translation::Clauses`.

Full suite: **64 unit + 98 integration = 162 tests**, `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, and `cargo test` green.

## Boundary

- Admission is a translator-stage ledger operation; it does not run the engine
  closure. Callers that materialize `.rhl` facts pass admitted clauses onward.
- `Lexicon` candidates are exact evidence and need no gate. Only
  `Definitional` candidates carry a proof obligation.
- Direct `translate_open`/`translate_with_proposer` refuse an unsupported
  proposal at proposal time with `UnknownConstant`; the `*_candidates` forms
  defer it to `admit`, which reports `GateRefused`. Both are refusals; neither
  emits a clause.
- The gate checks membership and a non-empty evidence string. It does not
  re-read the book at admission; the source-attested TSV is the evidence
  artifact (`0012`).
- The R6.1 closed lexicon and R6.2 proposer gates are unchanged; their tests run
  through the admitting wrappers.

## Falsifiers

- A candidate clause labelled `Observed` before admission.
- A `Definitional` candidate admitted without its `(predicate, constant)` row or
  without evidence.
- An unsupported proposal that still returns a clause.
- A direct `translate`/`translate_open` call that returns `Candidates` instead of
  `Clauses`.
- An admitted clause that loses its span or basis.
- `admit` changing the closure, tiers, or proof of an existing program.

## Consequences

- The fourth proposed semantic gate in
  `docs/brainstorming/2026-11-21-logic-llm-review.md` is met.
- The translator's refusal and its proposal obligation are now as inspectable as
  an engine proof.
- Remaining proposed work: the 30–50 record argument/abduction corpus (claim,
  reason, scope, omission, refutation) before the full Dzogchen OCR window.
