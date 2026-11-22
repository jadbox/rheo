# Tasks — live plan (2026-11-22)

**Archived ledgers:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md),
[`docs/archive/tasks-2026-11-22-qualifications.md`](./docs/archive/tasks-2026-11-22-qualifications.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md),
[`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md).

**Plan state:** one active item: the **P0 held-out prompt gold** over Bohm and
HTML5, to test whether the clause rules generalize beyond Dune. 367 tests,
strict-green; daily 25/25; agent 32/32 citations, 0 false confirmations. The
five items of the recurrence and closure ledger are done; the interval state
model is implemented (`0080`). The three DisCoCirc probes are measured (`0079`):
two dropped, one already satisfied. The 48-row Dune role gold and the
deterministic NP/clause parser are in (`0081`): patient 0.98, exact 0.96. The
prompt clause rules are in (`0085`): a 30-prompt Dune gold is 30/30 exact with 0
false answers. The scientific Bohm QA is recorded (`0082`). The reader
certificate is implemented (`0083`) and its authenticity is closed (`0084`):
every answer row has a proof; `--cert`/`check-reader` verify it, and `--rebuild`
re-derives the facts.

## Robustness: held-out prompt gold (next, `2026-11-22-robustness-next-phase.md`)

**Question:** does the clause parser generalize beyond Dune, or is the 30/30 a
self-graded exam? The meeting is
[`docs/brainstorming/2026-11-22-robustness-next-phase.md`](./docs/brainstorming/2026-11-22-robustness-next-phase.md).

- [ ] `tests/gold/prompt-holdout-bohm.tsv`: 30 prompts from *The Undivided
      Universe*, authored blind from the source before running; definitions,
      relative/control, multi-sentence, possessive, coordination.
- [ ] `tests/gold/prompt-holdout-html5.tsv`: 20 prompts from the HTML5
      Cookbook, the same classes over technical terms, plus a scope and a
      definition.
- [ ] Judge status plus cited page and answer label, not a Dune event id; run
      the real `ask` path and record the false-answer count and residual class.
- [ ] Gate: exact ≥ 0.90, false answers = 0. If it fails, record the residual;
      do not edit the gold to pass.
- [ ] Only if the residual is identity: a conservative short-name gate with a
      positive/negative pair gold and 0 false merges; `Paul` refuses while it is
      ambiguous between `Paul Atreides` and `Paul Muad'Dib`.

**Falsifier:** a held-out prompt answers the wrong event, or a non-answer prints
rows; the rules do not generalize.
**Losers:** a short-name prefix merge now; a model parser now; cross-sentence
pronoun resolution now.

## Proof-carrying reader (done, `0083`)

**Question:** every reader answer should carry a source-attested certificate,
checked independently, instead of `proof: null` or an uncheckable trace string.
The meeting is
[`docs/brainstorming/2026-11-22-proof-carrying-reader.md`](./docs/brainstorming/2026-11-22-proof-carrying-reader.md).

- [x] Define the `reader 1` certificate: observed facts (`id`, `kind`, `page`,
      `roles`, `quote`), entities, and a text hash; quotes are checked against
      the text.
- [x] Emit from `rheo-read` and the profile path (`--cert`); the answer rows
      name fact ids or `src:pN:<hash>` proofs; no second store.
- [x] `check-reader <cert> --text <text>` verifies text hash, certificate hash,
      page, quote, role entity, and fact ids; a tampered quote/page/role/hash
      fails; unknown/refused carry no rows.
- [x] `ask --json` rows carry a non-null `proof` on both paths; the readable
      trace is retired.
- [x] Measured: Dune 1,094 facts / 166,599 B / 204 ms fast / 4.49 s rebuild;
      Bohm 130 facts / 40,167 B / 52 ms; certificate 0.72–0.75× `events.tsv`.
- [x] `check-reader --rebuild` re-runs the profile/reader extraction and
      compares every fact; a resealed role swap fails on both paths (`0084`).

**Gate:** tamper tests for quote, page, role, hashes, and text; **367 tests**;
daily 25/25; agent 32/32.
**Residual:** none for the local tamper model; the rebuild needs the same
roster/lexicon/profile settings, and there is no signature.
**Falsifier:** a resealed role swap passes the rebuild; an answer row has
`proof: null`; a proof-checked answer differs from the uncertified answer.

## Deferred

- **Same-prompt pronoun resolution** (P2): trigger is a frequent coreference
  residual in the held-out gold; its own pronoun gold, gate ≥ 0.95 and 0 wrong
  bindings. The 0.45 resolver in `0079` is the warning.
- **Opt-in model parser**: trigger is a measured syntactic residual class the
  deterministic rules cannot remove after a real attempt; same gold plus a
  held-out set.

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
- Dune relation/role gold: 48 hand-checked rows and a deterministic NP/clause
  parser; patient **0.08 → 0.98**, exact **0.06 → 0.96** (`0081`); two
  structural rows remain. Gate: `dune_role_gold_measures_binding`.
- Prompt clause rules (`0085`): a multi-sentence prompt answers its last
  interrogative; a relative or infinitive verb is not the matrix kind; a
  possessive names the possessor, not the head noun; coordinated entities
  compile per entity and intersect. 30-prompt Dune gold **30/30 exact, 0 false
  answers**. Gate: `dune_prompt_gold_answers_or_refuses`.
- Scientific/philosophical QA on *The Undivided Universe*: 22 questions; TOC and
  index passages filtered, term questions no longer refuse a capitalised term,
  “what does Bohm say about X” is an About query (`0082`). Gate: the ledger;
  daily 25/25; agent 32/32.
- Reader certificates: `reader 1`, `--cert`, `check-reader`, non-null row
  proofs; tamper gate; Dune 166 KB/204 ms fast, 4.49 s rebuild (`0083`,
  `0084`).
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
