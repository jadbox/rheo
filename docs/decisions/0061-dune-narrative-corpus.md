# 0061 — The full Dune narrative corpus in .rhl

**Status:** Accepted (L2 evidence, 2026-11-21). Extended by 0062 to 18 entities / 63 scenes / 7 role-aware events, 327 facts.
**Context:** L2 was a text reader plus TSV profile tables. The user asked for a
full narrative corpus in `.rhl` — entities, scenes/order, events/deaths, full
roster — and validation of the profile/ask output against it, including
end-scoped coverage.

## Corpus

`corpora/profiles/dune/narrative.rhl` — **312 facts**:

- **17 entities** (the full profile roster), with display names, aliases, and
  mention counts;
- **63 scenes** with order, start page, and end page;
- **6 explicit events** (deaths), each with entity, kind, page, scene, order,
  and quote;
- **coverage facts**: `entity=17`, `scene=63`, `event=6`.

The corpus is generated from the profile tables plus the ask reader's mention
counts. It is not a separate hand-copied source; the validator keeps the tables,
the ask output, and the `.rhl` corpus in agreement.

## Validation

The Dune profile declares:

```text
narrative	narrative.rhl
```

`rheo-llm ask` loads it automatically. `--against <file.rhl>` overrides it.
Validation checks:

- every profile entity has an `entity`, `display`, and `mention` fact;
- every mention count matches the ask reader;
- every scene has order and page bounds;
- every event has entity, kind, page, scene, order, and quote;
- coverage counts match the profile roster and the event set;
- the computed event rows equal the corpus rows within the requested scope.

```text
$ ./rheo-llm ask children-of-dune.pdf \
    "who are the main characters and who died by the end?"
...
validation: ok

$ ./rheo-llm ask children-of-dune.pdf "who died by the end?" --through-page 160
...
validation: ok

$ ./rheo-llm ask children-of-dune.pdf "who died by the end?" --through-scope s55
...
validation: ok
```

A mismatch refuses. Example: changing the corpus mention for Alia to 99 gives
`mention mismatch for 'alia'` and exit 3.

```text
$ cargo test --test dune_narrative -- --nocapture
dune narrative: entities=17 scenes=63 events=6 facts=312
$ cargo test --test ask
17 passed
$ cargo test --workspace
273 passed
```

## Gate

- full profile roster: 17/17 entities;
- 63/63 scenes with order and page bounds;
- 6/6 explicit events with all fields;
- coverage facts match;
- ask output validates against the corpus, including page and scene scope;
- a mismatch refuses.

## Falsifier

A profile entity is missing from the `.rhl`; a mention count differs; a scene
loses order/pages; an event loses a field or quote; a scoped ask row differs
from the corpus; validation passes with a tampered corpus.

## Boundary

- “Full roster” means the **profile roster** (17 entities), not every named
  person in the novel. The roster is explicit in `characters.tsv`.
- “Full events” means the **explicit attested events** in `deaths.tsv` (6
  deaths). It is not a closed-world claim that no other character died.
- The `.rhl` is derived from the profile tables and mention counts; the ask
  reader still computes mentions from the document text.
- K2–K6 remain open in the historical record. 0063 adds cue expansion, pattern
  grammar, and the review loop; K2, K4, and K6 remain open or deferred.

## Consequences

- L2 now has a real `.rhl` narrative corpus and a validator, not only six TSV
  rows.
- End-scoped coverage is checked against the corpus, not just printed.
- The corpus is a measurable artifact: 312 facts, 17 entities, 63 scenes, 6
  events.
