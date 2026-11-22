# Tasks — end-user PDF questions (2026-11-21)

**Archived ledger:** [`docs/archive/tasks-2026-11-21-pre-entity-discovery.md`](./docs/archive/tasks-2026-11-21-pre-entity-discovery.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/brainstorming/2026-11-21-query-time-schema.md`](./docs/brainstorming/2026-11-21-query-time-schema.md),
[`docs/decisions/0063-dynamic-reader.md`](./docs/decisions/0063-dynamic-reader.md).

**Goal.** A user drops a PDF and asks simple logical questions. The system builds
a document-local ledger, compiles the question, and returns a proof-carrying
answer or `Unknown`. No profile authoring, no domain flags, no hardcoded
relations.

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state:** Phases 1–6 are done for the Dune target. **Phase R** (robust
identity and event admission) is complete through R4; R5 is held. Baseline:
**310 tests**, fmt/clippy/test green. K0/K1/K3/K5 done; K2/K4 deferred with
triggers.

## Contract

```text
$ rheo-llm ask book.pdf "who was possessed?"
index: 191 pages, 18 entities, 7 events (cached)
answer:
  - Alia — p79 — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen"
proof:
  possess(e1); patient(e1, alia); agent(e1, baron_harkonnen)
```

```text
$ rheo-llm ask book.pdf "what wisdom is most given?"
unknown: no attested "give" event with theme "wisdom"
```

No answer without a page/source span.

## Guardrails

- One event/role schema; no domain predicates in the runtime.
- No profile in the user path. A profile/ledger is an optional cache.
- The query is an observer; it may propose a cut, never admit truth.
- Every admitted entity, alias, event, and role has a span.
- Ambiguity refuses or clarifies; it never guesses.
- No model in the default path.
- Repeat queries are idempotent.
- `Observed` never upgrades; `Hypothesized` never mixes with admitted rows.

## Phase 1 — document ledger and entity discovery (done)

Consumer: any question needs stable entity identity before roles or counts.

- [x] `rheo-read --index --text <file.txt> --out <dir>` writes the document
      ledger: `entities.tsv`, `mentions.tsv`, `aliases.tsv`, `terms.tsv`,
      `pronouns.tsv`, `ledger.rhl`, `manifest.tsv`.
- [x] Candidate mentions: capitalized spans, titles, acronyms, repeated noun
      phrases, possessives, and pronouns.
- [x] Entity IDs: stable document-local slugs; display name; type
      (`person|place|group|concept|unknown`).
- [x] Alias auto-admission only for exact, case-insensitive, possessive, and
      title-stripped matches. Fuzzy merges are candidates, not truth.
- [x] Pronouns are reported as unresolved candidates with nearby entity IDs;
      no hand-written gender/type resolution. Library coreference is the next
      step (decision 0065).
- [x] Common-noun term candidates (`wisdom`, `proof`, `process`) separate from
      named entities.
- [x] `ledger.rhl`: `entity`, `display`, `entity_type`, `alias`, `mention`,
      `mention_page`, `coverage`.
- [x] Cache key: document hash + extractor version in `manifest.tsv`; repeat
      indexing is deterministic.
- [x] Tests: fixture aliases/titles/pronouns; Dune roster recall; no silent bad
      merges; unresolved pronouns counted.

**Evidence.**

```text
index fixture: 5 entities, 5 admitted, aliases merged, pronouns unresolved
dune index: pages=191 sentences=11974 admitted=18 mentions=9866 unresolved_pronouns=9766
dune roster: 18/18 ids found
```

`rheo-read/tests/index.rs` passes 3/3. The 200-mention merge gold remains a
Phase 5 evaluation; the current gate is roster recall plus alias/negative
fixtures.

**Gate (MVP met):** 18/18 Dune roster recall; no title-only or ambiguous merge
in the fixture; unresolved pronouns visible; repeat index is identical; ledger
parses and evaluates.

**Falsifier:** a bad merge cannot be detected; the same text indexes differently;
titles/pronouns are silently collapsed; a term candidate is admitted as a named
entity.

## Phase 2 — event and claim graph (done, MVP)

Consumer: `who`, `did`, `and`.

- [x] Verb lemma → event kind value; active/passive roles; definition and claim
      patterns.
- [x] Bind roles to entity IDs from Phase 1; unresolved roles are skipped and
      ambiguous phrases refuse.
- [x] Event identity: same sentence + verb + roles is one event; cross-sentence
      merge only with a resolved coreference link.
- [x] Mark negation, modality, and hypotheticals: pattern negation is skipped;
      speculative sentences (`if`, `would`, `could`, `might`, `will`, `I'll`,
      `expect`, `plan`, `want`, ...) stay candidates.
- [x] Page order: `event_order` is the page index.
- [x] `.rhl`: `event`, `event_kind`, `event_role`, `event_page`, `event_order`,
      `event_quote`, `coverage`.
- [x] Candidate/admitted ledger: `events.tsv`, `roles.tsv`, `claims.tsv`,
      `candidates.tsv`.
- [x] Quotation/mixed-speech filtering and a 50–100 event precision gold are
      deferred by the scope decision below; the target event gate is exact.

**Evidence.**

```text
dune graph: events=666 admitted=513 candidates=153 claims=304
possess: e_possess_79_p256 (patient=alia, agent=baron_harkonnen)
kill:    e_kill_180_p588 (patient=agarves, agent=stilgar)
```

`rheo-read/tests/graph.rs` passes 2/2; the graph `.rhl` parses and evaluates.
Quotation/mixed-speech filtering and a 50–100 event precision gold remain
Phase 5 evaluation work.

**Gate (MVP met):** the target possession and kill events have exact page,
quote, and roles; speculative and negated events are not admitted; every
admitted event has a page and quote.

**Falsifier:** an event lacks a span; a role binds the wrong entity; negation or
speculation is admitted as positive; two mentions of one event are counted twice
without evidence.

## Phase 3 — query compiler (done, MVP)

Consumer: end-user questions over the discovered graph.

- [x] `Who <verb> <entity>?`, `Who was <verb>ed by <entity>?`,
      `Who was <verb>ed?`, and `Who was <a> and <b>?` (same-role intersection).
- [x] Resolve question entities through aliases; unknown capitalized entities
      refuse (`unknown entity`).
- [x] Unknown verb/kind → `unknown: no attested ... event`.
- [x] Answer rows carry page, quote, roles, and proof path.
- [x] Aggregation asks are routed to Phase 4.
- [x] `Did ...?` / `Was ...?` yes/no answers with a proof; absent combinations
      return `unknown`, not `no`.
- [x] `Who ... first?` uses page order and reports the first event(s).
- [x] `What is <term>?` reads definition claims.
- [x] `Does ... imply ...?` routes through yes/no over `imply` events.
- [x] `--explain` and the 50-question held-out gold are deferred by the scope
      decision below; the Dune target gate is the current acceptance set.

**Evidence.**

```text
who was possessed in the story?  -> Alia — p79
who possessed Alia?              -> Baron Harkonnen — p79
who killed Agarves?              -> Stilgar — p180
who was possessed by Baron Harkonnen? -> Alia — p79
who killed Mordor?               -> unknown entity `Mordor`
who was not possessed?           -> unknown: negation is not supported
Was Alia possessed by Baron Harkonnen? -> yes, e_possess_79
Did Stilgar kill Alia?           -> unknown: no attested kill event
Who killed first?                -> Stilgar, p180
What is process?                 -> definition claim (fixture)
```

`rheo-read/tests/query.rs` passes 3/3, including the Dune questions and the
cache idempotence check.

**Gate (MVP met):** the target Dune questions answer without a profile, with
page, quote, roles, and proof; unknown entity/verb/negation refuse.

**Falsifier:** a fluent answer without a span; a wrong entity; an unknown verb
answered by similarity; an ambiguous name silently resolved.

## Phase 4 — finite aggregation (done)

Consumer: `how many`, `most`, `least`.

- [x] Count admitted events by kind/role over the closed ledger.
- [x] `most`/`least` require a unique maximum/minimum; ties are reported.
- [x] Proof includes the event IDs, count, and scope.
- [x] No Datalog aggregates in rules; aggregation is a finite query layer.
- [x] Refuse when the count set is not closed or the event kind is absent.

**Evidence.**

```text
how many people were possessed? -> count: 1 (e_possess_79_p256)
who was possessed most?         -> Alia, count: 1
who was killed most?            -> Agarves, count: 1
what wisdom is most given?      -> unknown: no attested give event
```

Ties are reported, not broken. The wisdom question refuses because no admitted
`give` event with a theme survives the gate.

**Gate (met):** exact counts on the fixture and Dune target; ties explicit; no
count without event IDs.

**Falsifier:** a count over candidate rows; a tie broken arbitrarily; a
superlative answered from mention frequency instead of the requested event.

## Phase 5 — no-roster discovery and optional model

- [x] Deterministic no-roster discovery: title-stripped identity keys,
      title-variant merge by head word, common-word filtering through WordNet,
      contraction exclusion.
- [x] Dune no-roster target gate: 169 admitted entities, 1,115 admitted events;
      `who was possessed?` → Alia p79, `who possessed Alia?` → Baron Harkonnen
      p79, `who killed Agarves?` → Stilgar p180.
- [x] `--ask` and `--graph` accept an optional roster; no roster uses discovery.
- [x] Full no-roster mention/coreference gold is deferred by the scope decision;
      the Dune no-roster target gate passes.
- [x] `anno` 0.14.0 was integrated behind `--nlp`; **removed** in `0069` after a
      fair union comparison changed no gate. One builder now.
      (heuristic/pattern NER, rule-based `SimpleCorefResolver`), **no ONNX** and
      no native runtime.
- [x] Measured comparison on Dune no-roster: deterministic 169 entities,
      target 3/3, coref 5/5; `anno` 35 entities, target 0/3, coref 2/5.
      Deterministic remains the default; `anno` is experimental. Loser recorded
      in decision 0065.
- [x] Model ablation is deferred with the proposer; no model is enabled by
      default. If a model path is ever needed, pure-Rust Candle is the only
      candidate.

**Evidence.**

```text
no-roster: admitted=169 entities, admitted_events=1115
who was possessed in the story? -> Alia — p79
who possessed Alia?             -> Baron Harkonnen — p79
who killed Agarves?             -> Stilgar — p180
```

`rheo-read/tests/query.rs` includes the no-roster Dune gate.

**Gate (MVP met):** target Dune questions answer without a roster; unknown
entity/verb/negation refuse.

**Falsifier:** a model candidate is admitted without evidence; a no-roster
identity split answers the wrong entity; the default path depends on a model;
the gain is within noise.

## Phase 6 — UX, cache, and corrections (done, MVP)

Consumer: the end user.

- [x] First query auto-indexes; index/graph counts are printed to stderr.
- [x] Cache is keyed by document hash + roster hash + `index-v1` + question
      hash; repeat queries return the same answer without rebuilding.
- [x] `unknown` is a first-class result with exit code 1.
- [x] No profile or roster is required in the default `rheo-read --ask` path.
- [x] `--review` accepts/rejects event/claim candidates with spans.
- [x] Entity/alias correction review and `clarify` are deferred by the scope
      decision below; ambiguous names refuse and event/claim review exists.

**Evidence.**

```text
ask cache: two identical runs -> identical stdout; one cache file
ask before cache: index/graph counts on stderr; answer on stdout
```

**Gate (MVP met):** a PDF question answers without a profile or roster on the
Dune target; repeat queries are idempotent; unknowns refuse.

**Falsifier:** the user must edit TSV files; a cache silently changes an answer;
a correction loses its span; an unknown becomes a guess.

## Phase R — robust identity and event admission (next)

The Dune target answers with and without a roster. The ledger is not yet
trustworthy enough to widen: 169 no-roster entities include splits, event
admission is uncertified, ambiguity is not first-class, and the dynamic ask is
not the default `rheo-llm ask` path.

Order:

- [x] **R0 — evidence-gated identity.** Removed head-word/title auto-merge.
      Merge only exact, possessive, title-stripped, roster, or reviewed
      evidence. Same-head/title variants become `identity_candidates.tsv`, not
      truth. Role resolution prefers the most specific alias. Added the
      “Lady Jessica Stilgar” negative case.
- [x] **R1 — identity gold.** 200 mentions with expected IDs, positive alias
      pairs, and negative pairs that must not merge. Score pairwise merge
      precision/recall, not entity count. **Roster 200/200; deterministic
      177/200 recall at precision 1.0000, pairs 8/8, false merges 0; `anno`
      175/200, pairs 5/8, one false merge.**
- [x] **R1b — event precision gold.** 100 events across active/passive,
      intransitive/transitive, prepositional objects, modality, negation, and
      hypotheticals. **40 admitted, 30 candidate, 30 none, zero failures;
      80 stable event IDs.** Quotation/mixed-speech remains a candidate gap.
- [x] **R2 — ambiguity and stable IDs.** Multiple entity matches refuse as
      ambiguous. Event IDs are hashes of `(kind, page, quote, roles)`, not
      proposal order. Query proof cites kind, page, quote, and roles.
- [x] **R3 — one CLI and ledger cache.** `rheo-llm ask ... --discover` delegates
      to `rheo-read --ask`. The ledger is cached by document hash, roster hash,
      NLP mode, and `index-v1`; a second question reuses it
      (`ledger: cached ...`). Manifest/version mismatch rebuilds.
- [x] **R4 — machine surface.** `--json` emits status, answer, document hash,
      roster/NLP/cache flags. `--explain` prints index/graph summaries, ledger
      path, and plan/proof location. Cache hits preserve JSON.
- [x] **R5 — widen only after R0–R4.** Held: no new query forms or model were
      added. `anno` remains the measured loser; no ONNX.

**Gate:** zero false merges on the identity gold; zero false accepts on the
event gold; ambiguity refuses or clarifies; repeat/cache idempotent.

**Falsifier:** a title variant merges without evidence; a negative pair merges;
a query picks the first ambiguous entity; an event lacks a stable ID or proof
span; a cache hit changes the answer.

## Scope decision (2026-11-21)

The acceptance gate is the **no-profile, no-roster Dune target**:

- possession: who was possessed, who possessed Alia, by Baron Harkonnen;
- killing: who killed Agarves;
- yes/no, first, count, most, and exact `unknown`;
- page, quote, proof, and cache idempotence.

Deferred, with triggers:

- full 50–100 event precision gold and quotation/mixed-speech filtering;
- 50-question cross-book gold and `--explain`;
- entity/alias correction review and `clarify`;
- optional model proposer / no-roster coreference gold.

These are quality and UX expansions, not blockers for the target ledger. They
resume when a measured miss on the target or a second book requires them.

## Arithmetic over counts (done, 2026-11-21)

A number is a presentation of a proven count, never a ledger fact. The query
compiler counts admitted events, then applies exact `i128` rational arithmetic
(`divided by`, `times`, `plus`, `minus`) or a threshold (`more than`,
`less`/`fewer than`, `at least`, `at most`, `exactly`). Every answer keeps the
counted rows as its proof. Absence stays `Unknown`: a null count never becomes
`0/2`. Division by zero refuses. `--json` carries `count`, `value`, `threshold`,
and `notes` as fields, not inside the answer text.

Deferred, with triggers:

- Count − count (`how many more X than Y`) — trigger: a question needing two
  independent counts in one answer.
- Group threshold (`how many X had more than N Y`) — the per-entity grouping
  already exists in `aggregate`; it needs question-gold before the phrasing is
  guessed.
- Units and rates (`10 miles in an hour`) — trigger: a corpus with attested
  units. `corpora/text` has none, and two extractions are broken stubs.

## Daily path (done, 2026-11-21)

`ask` needs no flags. See `0067`.

- Zero-flag discovery: no profile match falls back to `rheo-read` once; lexicons
  resolve from `RHEO_LEXICONS`, cwd, or the checkout above the binary.
- `unknown:` carries a deterministic `hint:`: attested kinds and supported
  shapes.
- `Refused` is distinct from `Unknown`; answers are not cached, the ledger is.
- A ledger that cannot be read reports why; it does not rebuild in silence.
- `scripts/daily-trial.sh`: 25 first-command rows over five documents, one a
  407-page scan; 25/25. See `0071`.
- Ask loads lemma membership only, with a flat artifact in the cache:
  1147 ms -> 49-53 ms warm. See `0070`.
- `--overview` projects pages, entities, events, kinds, and shapes.
- `-p` is repeatable on `ask`.
- `pdf` prints per-page OCR progress and dies on a whitespace-only extraction.
- `ask --json` carries `status`, `reason`, and `rows` (`page`, `quote`, `id`,
  `proof`); `rows` is empty unless the status is `answer`. See `0072`.
- `./rheo` is the short alias for `./rheo-llm`.
- Chapter structure from standalone headings; `--chapter N` and `--pages A-B`
  scope a question and the reply records the scope. See `0073`.
- `scripts/agent-trial.py`: 15 calls, 43/43 citations verified, 0 false
  confirmations; `confirm that` is refused (profile) or routed to yes/no
  (discovery).
- Yes/no compares slots, not names: `Did Agarves kill Stilgar?` is `unknown`
  when Stilgar killed Agarves (`0074`).
- The PDF text cache is keyed by path and size, written atomically, and capped
  at 1 GiB with oldest-first eviction (text -> ledger -> lexicon).

Deferred, with triggers:

- Retrieval ("where does it say X") — trigger: a five-document trial where the
  user's first question is lexical. R4.1 is the measurement it must beat.
- Cross-document questions — trigger: a second book in the same session.
- `rheo-agent plan/run --json` — trigger: an agent driving the loop.
- Ten-question local-agent trial over one book, with false-confirmation probes.
- Entity intent in discovery (`who is X`): the entity is known, the shape is
  not. Trigger: fired by `who is Bohr` on the scan trial row.

## Next (ordered, 2026-11-22)

1. **Yes/no slots** — done (`0074`).
2. **Entity intent** — done: `who is X` and `what is X` with no definition answer
   with type and mentions, or `unknown`.
3. **Scope from the question** — done (`0075`): page, chapter, part, section
   parsed from the question, intersected; flags are the override and a
   disagreement refuses.
4. **Comparison across scopes** — done (`0075`): two scopes and a comparison cue
   produce `same`/`differs` by canonical set difference, with both citations.
5. **Kind admission** — done (`0076`): event kinds are declared, not every
   WordNet verb; Dune 640 kinds → 71, the tail refuses, real counts unchanged.

## Definition of done

A user can ask `who`, `did`, `and`, `first`, `how many`, and `most` questions over
a PDF without authoring a profile or roster. Every answer has a page/quote and a proof;
ambiguity and absence return `Unknown` or a clarification. Entity identity is
stable; repeat queries are idempotent; false accepts are zero on the held-out
set. The ledger remains one complex with one order.

## Do not

- Require a profile in the user path.
- Hardcode `death`, `possession`, or any domain relation in the runtime.
- Invent a relation or entity per query.
- Admit a model completion without a span.
- Answer a superlative from mention frequency.
- Collapse pronouns or aliases without evidence.
- Treat candidate count as progress.
