# 0070 — The ask path loads lemma membership only

**Status:** Accepted (2026-11-22).
**Context:** a query on a one-page document cost the same as one on a 670-page
book. `WordNet::load` parsed the four WordNet data files and built the synonym
and synset maps on every invocation:

```text
--index, no WordNet        4 ms
--index, +WordNet       1147 ms
```

Per file: `data.noun` **683 ms**, `data.verb` 149 ms, `data.adj` 145 ms,
`data.adv` 23 ms. The noun file holds 117k synsets and 148k lemmas.

## What a query actually needs

| Consumer | Needs |
|---|---|
| `query` | `inflected_lemma`, `verb_forms`, `verb_lemmas` |
| `index` | `is_content` — lemma membership |
| `graph` | `verb_forms`, `verb_lemmas` |
| cues / review / seeds | synonyms, synsets — **not the ask path** |

So a query needs membership, exceptions, and the verb sets. It does not need
the 117k synset sets or the synonym adjacency.

## Decisions

**A membership view.** `WordNet` carries a sorted `lemmas: Vec<String>`; every
membership test is a binary search over it. The full loader fills it from the
synonym keys, so full and ask modes share one predicate.

**`load_ask`.** Parses only the words and verb sets. Measured at **~730 ms** —
better than 1147, still above the 100 ms gate.

**A flat artifact in the cache.** `load_ask(dir, cache)` writes
`<cache>/wordnet-ask-<hash>.lex`: a sorted lemma list, exceptions, and verb sets,
2.2 MB, keyed by the lexicon directory and invalidated by the data files' mtime.
The lexicon directory is never written.

| | |
|---|---:|
| first ask (parse + write artifact) | 796 ms |
| every ask after | **49–53 ms** |

**Scope.** Only the `ask` path uses `load_ask`. `--review`, `--seeds`, and
`--gold` keep the full loader because they expand cues through synonyms.

## Contract

In ask mode `synonyms()` returns empty and `synset_words()` returns `None`. The
ask path never calls them; the test `ask_lexicon_matches_the_full_loader` asserts
that membership, verb sets, `inflected_lemma`, `lemmatize`, and `is_content`
agree with the full loader on the cases the reader uses.

## Recorded losers

- **A binary or compressed artifact.** Not needed: a flat text file already
  loads in ~50 ms. A binary format would trade a dependency or a custom writer
  for milliseconds.
- **Rewriting `WordNet` as a service or an mmap.** Same answer; the measured
  gate is met.

## Falsifier

If the artifact and the full loader ever disagree on a lemma, `load_ask` is a
second reader and must be deleted. The test samples the morphology cases; a full
set comparison is the escalation if a disagreement is ever suspected.

## Sources

- `rheo-read/src/wordnet.rs` (`load`, `load_ask`, `read_ask`, `write_ask`).
- `rheo-read/tests/wordnet.rs`.
- Measured on this machine, 2026-11-22, warm page cache.
