# 0064 — No-profile Dune questions from a document ledger

**Status:** Accepted (Phase 1–6 MVP, 2026-11-21).
**Context:** `ask` required a profile relation, cue, and event table. K2.0/K3/K5
added cue expansion, patterns, and review, but the user still had to author a
domain profile. This work moves the schema into a document-local ledger:
entity discovery, event graph, and query compiler.

## Pipeline

```text
PDF text
→ rheo-read --index   entities, aliases, terms, mentions, pronouns, ledger.rhl
→ rheo-read --graph   events, roles, claims, candidates, graph.rhl
→ rheo-read --ask     question → graph query → cited rows + proof | unknown
```

No domain relation is hardcoded. Event kinds are verb lemmas; roles come from
active/passive patterns and document-local entity identity. A roster is
optional; without it, title-stripped keys, common-word filtering, and
title-variant merging provide identity.

## Entity ledger

- Roster path: 18/18 Dune roster entities found; 9,866 mentions.
- No-roster path: 169 admitted entities, 9,977 mentions; title variants merge
  (`Baron Harkonnen` / `Baron Vladimir Harkonnen`), common words are filtered,
  and contractions are excluded.
- Aliases: exact, possessive, case-insensitive, title-stripped. Title-only and
  ambiguous surfaces do not merge.
- Terms (`wisdom`, `proof`, ...) are separate from named entities.
- `index.manifest.tsv` / `graph.manifest.tsv` record document hash and extractor version; repeat indexes are
  identical.

## Event graph

```text
roster graph:    events=666 admitted=513 candidates=153 claims=304
no-roster graph: entities=169 admitted_events=1115
possess: e_possess_79_p561  patient=alia, agent=harkonnen
kill:    e_kill_180_...     patient=agarves, agent=stilgar
```

- Active/passive patterns; definition/claim patterns.
- Roles bind to admitted entity IDs; ambiguous/unresolved roles are skipped.
- Negation is skipped; speculation (`if`, `would`, `could`, `might`, `will`,
  `I'll`, `expect`, `plan`, `want`, ...) stays candidate.
- `graph.rhl`: `event`, `event_kind`, `event_role`, `event_page`,
  `event_order`, `event_quote`, `coverage`; parses and evaluates.

## Query results

```text
who was possessed in the story?        -> Alia — p79
who possessed Alia?                    -> Baron Harkonnen — p79
who was possessed by Baron Harkonnen?  -> Alia — p79
who killed Agarves?                    -> Stilgar — p180
Was Alia possessed by Baron Harkonnen? -> yes, e_possess_79_p256
Did Stilgar kill Alia?                 -> unknown: no attested kill event

# Same questions without a roster:
who was possessed in the story?        -> Alia — p79
who possessed Alia?                    -> Baron Harkonnen — p79
who killed Agarves?                    -> Stilgar — p180
Who killed first?                      -> Stilgar, p180
who killed Mordor?                     -> unknown entity `Mordor`
who was not possessed?                 -> unknown: negation is not supported
how many people were possessed?        -> count: 1, e_possess_79_p256
who was possessed most?                -> Alia, count: 1
who was killed most?                   -> Agarves, count: 1
what wisdom is most given?             -> unknown: no attested give event
```

The wisdom question refuses because no admitted `give` event with a theme
survives the gate. The system does not substitute mention frequency.

## Cache

`rheo-read --ask` caches by `(document hash, index-v1, question hash)`.
Two identical runs return identical stdout and one cache file. First run prints
index/graph counts to stderr; answers stay on stdout.

## Limits

- A roster is optional. No-roster discovery works for the Dune target questions
  (169 admitted entities), but a full no-roster mention/coreference gold is
  still missing.
- The optional model proposer is deferred. `anno` (Rust, dual MIT/Apache-2.0)
  is the recommended candidate if a measured recall gap appears (heuristic NER
  + `SimpleCorefResolver`; optional ONNX/Candle).
- Quotation/mixed-speech filtering and a 50–100 event precision gold remain.
- `does imply`, `--explain`, and a 50–100 held-out question set remain deferred.
- Entity/alias correction review is not wired into the cache.
- The Dune graph admits 513 events; the target possess/kill events are exact,
  but the full event set is not certified.

## Gate

- target questions answer without a profile, with page/quote/proof;
- target questions answer without a roster on Dune;
- unknown entity/verb/negation refuse;
- counts and most/least carry event IDs; ties are reported;
- cache is idempotent;
- 310 workspace tests, fmt/clippy clean.

## Falsifier

A target answer lacks a page or proof; an unknown entity/verb is answered; a
negated or speculative event is admitted; a count lacks event IDs; a cache
changes an answer; a title-only/ambiguous entity merges silently.

## Sources

- `rheo-read/src/index.rs`, `graph.rs`, `query.rs`, `patterns.rs`,
  `review.rs`
- `tests/gold/dune-dynamic-questions.tsv`
- `corpora/profiles/dune/characters.tsv`
- `tasks.md` Phases 1–6
- `docs/brainstorming/2026-11-21-query-time-schema.md`
