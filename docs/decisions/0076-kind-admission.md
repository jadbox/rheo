# 0076 — Kind admission

**Status:** Accepted (2026-11-22).
**Context:** the no-profile path took every WordNet verb as an event kind. Dune
produced 640 kinds for 1,432 events, 390 of them singletons; `out` (20), `back`
(13), `up` (11), `house` (18), and `time` (11) were predicates. The hint list
was the top of a lexicon dump, not a description of the document.

This violates `0002`: a predicate is schema-defined, and an unknown term
refuses. The profile path already obeys it; discovery did not.

## Decision

`rheo-read/src/schema.rs` declares the default event and relation kinds
(`say`, `see`, `feel`, `want`, `know`, `kill`, `possess`, technical relations
such as `define` and `represent`, and common actions). `graph::build` admits an
event only when its kind is in the set. `RHEO_KINDS=a,b` extends the set for a
document that needs a domain verb; it never restores the whole verb inventory.

A question about an undeclared kind refuses and names the attested declared
kinds. `--overview` lists them. The profile path is unchanged: it already
declares relations per document.

## Measured

| | before | after |
|---|---:|---:|
| Dune events | 1,432 | 366 |
| Dune kinds | 640 | 71 |
| Dune singleton kinds | 390 | 19 |
| HTML5 events | 880 | 171 |
| HTML5 kinds | 324 | 43 |

Real kinds keep their counts (`say` 32, `feel` 13, `use` 1, `kill` 1). The
difference is the tail: `how many out events` was 14, now `unknown`; `back` was
10, `up` 7. No attested event of a declared kind was lost in the sampled
corpora.

The daily trial was re-derived to 25/25 with six status changes, each checked by
inspection: `type`, `view`, `wave` are nouns used as verbs and now refuse;
`geocoder` and `atiyoga` answer as known entities (`0072`-era entity intent);
`Bohr` is a partial alias of `Niels Bohr` and now abstains. The agent trial holds
23/23 verified citations and zero false confirmations.

## Losers

- **`seed_verbs` as the schema.** It is a cue list, not an event vocabulary:
  it put `let` (92) at the top of a book.
- **A frequency threshold** (≥3 events). It hides the tail rather than declaring
  a schema, and loses a real rare kind (`fear`, 2).
- **VerbNet classes as kinds.** Semantically appealing and already a dependency,
  but opaque and uneven; deferred until the declared list fails on a real corpus.

## Falsifier

A verified event whose kind is absent from the list. Extend the list by evidence;
if it ever needs hundreds of rows to pass, the approach is wrong and VerbNet
classes are the next measurement.
