# 0068 — Closed-class vocabulary as data, and script-aware tokens

**Status:** Accepted (2026-11-22).
**Context:** the "how / many / much / when / where / why / whose" fix looked
brittle, and it was: one word list in the query compiler, another in the pattern
parser, a third in the reader, none sharing.

## What was wrong

Three overlapping hand-written vocabularies:

| Site | Held |
|---|---|
| `query/clause.rs` | wh-words, articles, `by` |
| `patterns.rs` | auxiliaries, determiners, possessives |
| `reader.rs` (`stopword`) | 100+ words including content words |

Adding a wh-word meant editing a `matches!` arm in one file and hoping the
others agreed. `is_question_word("was")` was true in one sense and false in
another.

**The list is not load-bearing for correctness.** `kind_of_question` already
requires a token to match an *attested event kind*, so `how` can never win as a
kind even if it is not skipped. The vocabulary shapes refusals, hints, and role
detection, not answers. That is why the list can be data without risk.

## Decisions

**One closed-class module.** `rheo-read/src/closure.rs` holds interrogatives,
determiners, prepositions, and auxiliaries as `&[&str]` tables with predicates.
`query/clause.rs` and `patterns.rs` both use it. `reader::stopword` stays where
it is, documented as a heuristic rather than a closed class — it contains
`note`, `consider`, and `two`.

**Script-aware tokenization.** `split_words` now uses UAX #29 word segmentation
(`unicode-segmentation`, already in the tree via `anno`) instead of splitting on
non-alphanumerics. Measured before: a Japanese sentence was **one token**,
because every character is alphanumeric and the script has no spaces. After:
one unit per character. English is unchanged on the cases that matter
(`don't`, `Alia's`, `state-of-the-art`, `3.5`).

**Not a multilingual feature, and not sold as one.** Question words were the
smallest part of the gap. WordNet and VerbNet are English; a second language is
a lexicon bundle and a cue set, not a word list. The tables make that a data
change when it comes; they do not deliver it.

**Recorded loser: a neural parser or multilingual model.** `anno` was already
measured against the deterministic reader and lost on precision (`0066`:
one false merge against zero). A parser would also have to produce something
the exact gate can admit. It would be a second parser, a model dependency, and
no measurable gain.

**Recorded correction.** The binary-ledger task is removed. Warm queries were
attributed to ledger load; measured directly, a cached ledger adds almost
nothing next to lexicon loading:

```text
--index, no WordNet        4 ms
--index, +WordNet       1147 ms
--index, +WordNet+NLP   1133 ms
```

The fixed cost is WordNet parsing, per invocation, on every document size. The
absolute number moved between sessions on this machine (0.3–1.2 s), so the
target is the *share*, not the second: re-measure on a quiet machine before
optimising it.

## Gate

325 tests. Trial 12/12. `words_follow_script_boundaries` and
`closed_classes_are_disjoint_from_content_words` pin the two behaviours;
`tests/ledger.rs` pins the field round-trip that the alias bug broke.

## Falsifier

If a closed-class word ever changes an *answer* rather than a refusal, the
"not load-bearing" claim is false and the tables need a gate of their own.
