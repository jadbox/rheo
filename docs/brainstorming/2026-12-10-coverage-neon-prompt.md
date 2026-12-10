# Neon prompt — the next engine primitive (coverage without false proofs)

Read `tasks.md` (Status section), `docs/whitepaper.md`, `docs/philosophy.md`,
`docs/testing.md`, and `docs/decisions/0206-silent-value-contract.md` first.
You are advising a soundness-first reasoner, not writing code. One reply, two
questions, no more.

## Measured state (2026-12-10)

`rheo` checks a doc against a body. Ledger over 1,316 public functions:

```
68 judged · 10 independent · 36 echo · 0 contradicted · 11 refused · 1,191 silent
```

The fragment proves a doc only when it states a narrow checkable condition:
a boolean return predicate compared to the body's condition, an `Option`
presence conjunction, a value fold (`sum`/`count`/`product`/min/max over a
place), a `#Panics`/`#Safety` guard, or a return-type. It refuses everything
else by name.

Recent measured facts:

- The derived-doc pass wrote **20** `Returns \`true\` when …` sentences onto
  non-boolean returns (`Vec`, `Document`, `PathBuf`); the loose comparator
  "proved" 19 of them by matching the doc expression to the body's default.
  A return-type law now makes that a two-citation finding; the sentences were
  deleted.
- **1,195** silent docs are plain descriptions ("Parse a feasibility prompt").
  **219** state an effect verb. Of those: **38** have the effect directly in
  the body, **189** delegate to a call, **13** do not parse, and **0** are
  refutable leaves. A class-only effect proof would prove "writes the report"
  from a body that writes a different file; the object is unchecked, so the
  law was refused.
- A value-sentence writer proves **15 of 20** undocumented value-shape bodies,
  but **8** are `len` methods whose doc restates the name; the other 7 name a
  value the method name does not (`arms`, `arity`, `proof_len`, `params`,
  `signed_claims`, `operation_count`).
- Natural prose entailment is **0.7%**; authored closed taxonomies reach
  41–45%. No natural text shortens with every removed sentence derived.
- No product with a green suite and a redundant feature exists in the scanned
  set; the external graphics repo is read-only.

## Questions

1. What single new **engine primitive** would raise judged coverage the most
   without admitting tautologies or false proofs? Candidates: an
   interprocedural effect summary with target identity; deriving the contract
   from the body as a candidate with a separate acceptance criterion; or
   something else. Name the smallest sound law, the exact thing it proves, and
   its falsifier. Say plainly if the honest answer is "stop; this fragment is
   at its boundary".

2. On the prose side: what is the smallest sound step from an authored
   taxonomy (41%) toward natural prose (0.7%) that keeps the LLM out of the
   answer path? Is a sentence-local derivation (same subject, one connective)
   the right fragment, or is the natural-prose floor a boundary to publish?

Constraints: no LLM in the answer path; every claim needs two citations and a
named refusal; a proof that cannot be refused is not a judgment.
