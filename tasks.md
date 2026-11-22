# Tasks — live plan (2026-11-22)

**Archived ledgers:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md),
[`docs/archive/tasks-2026-11-22-qualifications.md`](./docs/archive/tasks-2026-11-22-qualifications.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md),
[`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md).

**Plan state:** no active item. 355 tests, strict-green; daily 25/25; agent
27/27 citations, 0 false confirmations. The five items of the recurrence and
closure ledger are done; the interval state model is implemented (`0080`). The
three DisCoCirc probes are measured (`0079`): two dropped, one already
satisfied. The 48-row Dune role gold is supplied (`0081`); the K2 head rule is
in, and K4 is a project-boundary decision.

## Deferred

- **K4 parser — blocked on a project decision.** The 30+ gold is supplied:
  `tests/gold/dune-role-gold.tsv`, 48 hand-checked rows (`0081`). The K2 head
  rule moves patient binding **0.08 → 0.79** and exact **0.06 → 0.69**. The
  residual 15 rows are agent NP heads (`her Bene Gesserit knowledge`), clause
  objects (`said Halleck was loyal`), and passive inversions (`brought … by the
  Tleilaxu`). These need a syntactic parser. The default path is model-free and
  `anno` was removed (`0069`); the user must choose: a deterministic rule-based
  parser, a model parser outside the default path, or accept the residual.
  Gate: `dune_role_gold_measures_binding` (found ≥45, patient ≥0.70).

## What was worth borrowing (DisCoCirc; measured, not adopted)

Source: *Talking quantum circuits* and
[`2301.10595`](https://arxiv.org/abs/2301.10595). The circuit/vector algebra is
not adopted; the engine stays symbolic. All three probes were run; full
evidence, wrong-binding examples, and falsifiers are in
[`docs/decisions/0079-discocirc-review.md`](./docs/decisions/0079-discocirc-review.md).

1. **Discourse-reference resolver — dropped.** The Dune ledger has 11,099
   pronoun rows; a number/kind filter resolves 3,397 to one candidate. A
   100-row hand-check is **45 correct / 55 wrong** (precision 0.45; gate 0.95).
   “Who possessed **her**?” has no antecedent in the question. Keep abstention;
   revisit only with a real 100-pronoun gold at ≥0.95 and zero wrong bindings.
2. **Narrative projection — dropped.** The Dune `--overview` is 345 B; the
   lossless `events.tsv` is 66,159 B (192×). A projection that preserves every
   event, role, page, and span cannot fit the ≤2× overview gate. The event table
   is already the lossless projection. Revisit with a sensible bound and a
   demonstrated continuity error the table hides.
3. **Circuit normal form — already satisfied.** `tests/gold/html5-paraphrase.rhl`
   plus `tests/html5_compaction.rs` already quotient body order, alpha-renaming,
   duplicate literals/facts, and subsumed rules: **2.16× clauses**, state and
   pointwise hashes equal. A surface sentence split is the translator’s exact
   mapping; the event id keeps the sentence hash by design. No new normal form.

## Done

- Closure on term answers, later activity on both paths, temporal profile from
  the schema, and a 48-query QA ledger over four documents (`0077`, `0078`).
- Profile interval state model: `state` relations and `--as-of`; the synthetic
  `alive → dead → alive` corpus answers p1 alive, p2 dead, p3 alive, with the
  interval derived from the event table (`0080`). Gate:
  `profile_state_interval_answers_as_of`.
- Dune relation/role gold: 48 hand-checked rows, a head-of-phrase patient rule,
  and a measured patient improvement 0.08 → 0.79 (`0081`). Gate:
  `dune_role_gold_measures_binding`; 355 tests.
- Document reference is a no-op; a foreign document refuses; a profile falls
  back to discovery for a shape it cannot express.
- LLM tool contract: [`rheo.tools.md`](./rheo.tools.md).

## Guardrails

- One document per question; one ledger.
- Every answer keeps rows, spans, and the proof obligation.
- No model in the default path; no summary, no paraphrase.
- A caveat is a fact about the answer, not a mood: it must be derivable from the
  ledger.
- No per-kind code branch outside the declared schema.

## Falsifier

A reader takes an answer as final or as world-complete when the qualifications
say otherwise; or a foreign document is answered from this ledger. A natural
question is answered wrongly, or refused where the document attests it.

## Definition of done

A user asks a question about one document, gets rows with pages and quotes, and
sees (a) what the cue matched, (b) what the set excludes by label, (c) whether
the fact is an event or a state, (d) later activity in scope, and (e) the page
boundary — or `unknown` with the missing link.
