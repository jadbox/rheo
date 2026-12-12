# Neon prompt — the intention capability's decision rule

Read `tasks.md` (Status), `docs/decisions/0208-intention-witness.md`,
`docs/decisions/0206-silent-value-contract.md`, `docs/whitepaper.md`, and
`docs/philosophy.md` first. Advisory only; do not write code. Two questions.

## Measured state (2026-12-10)

`rheo` checks code/docs against a narrow, sound fragment. The ledger over 1,316
public functions: 70 judged, 8 independent, 37 echo, 0 contradicted, 11
refused, 1,192 silent. The silent class is job labels ("Parse a feasibility
prompt"), not propositions. Docs as a literal witness are exhausted: every
attempt to guess a contract from them (effect class, body-derived docs,
interprocedural effect summary) was refused on measurement.

The intention model (decision 0208) is now the direction:

- an intention is a **cited set of witnesses**: exact call-site usage
  (condition/value/discard/unwrap), body kind, covering-test assertions, doc,
  role, name;
- it is `Observed` only when an authoritative witness asserts it (a test, an
  authored surface row, a caller contract); otherwise a `Hypothesis`;
- a **test is authoritative for its examples, not for a universal**;
- scope matters: function (purpose/contract), file (module purpose/exports),
  program (architecture invariants), each with its own oracle; a repair is
  admitted only by that scope's oracle.

First census: 1,614 exact uses (condition 403, value 603, discard 90, unwrap 4,
other 514), 11 reviews (a bool contract discarded), 4 predicate candidates
(job label, condition-only exact uses, bool body); one candidate (`is_echo`)
has 3 observed test examples, the others 0. No candidate has a body the
worded comparison can prove non-echo (0 of 4). The census caught a false
finding in a new law: the doc *quoted* `` `Returns true when <body>` `` and the
return-type law read the mention as a claim; it now ignores a cue inside a
fenced span.

## Questions

1. What is the soundest **decision rule** for an intention capability that must
   choose among *complete the contract*, *repair the code*, or *refuse*, using
   usage/test/name/role as witnesses with no LLM in the answer path? Name the
   witnesses that may be authoritative per decision, the exact threshold for
   "act", and the one falsifier that would kill the rule.

2. At function, file, and program scope, what is the smallest witness set that
   lets a **repair** be admitted, and where is the boundary between "infer and
   act" and "ask the human"? In particular: is a failing covering test plus an
   inferred usage-intention enough, or does a repair always need an authored
   contract or a second independent witness? Say plainly if the honest answer
   is "refuse until a human authors the intention".

Constraints: no LLM in the answer path; every claim two citations and a named
refusal; a proof that cannot be refused is not a judgment.
