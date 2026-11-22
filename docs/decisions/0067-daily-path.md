# 0067 — The daily path

**Status:** Accepted (2026-11-21).
**Context:** [`brainstorming/2026-11-21-daily-use.md`](../brainstorming/2026-11-21-daily-use.md).

The engine was fast and exact, and the first command a user typed failed:

```text
$ rheo-llm ask book.pdf "who died?"
rheo-llm: no profile matched this document; pass `--profile <dir>`

$ rheo-llm ask book.pdf "who died?" --discover
rheo-read: `--ask` requires `--wordnet`
```

Four flags, one a checkout-relative lexicon path. Daily use is fewer steps, not
more question shapes.

## Decisions

**Zero flags.** `ask` falls back to discovery when no profile matches, saying so
once on stderr. Discovery resolves `--wordnet`/`--verbnet` from `RHEO_LEXICONS`,
then the working directory, then the checkout above the binary, and enables
`--nlp`. An explicit `--profile` never falls back; a missing profile directory is
still an error. Multiple title matches still refuse.

**Refusal names a next step.** Every `unknown:` in the discover path carries a
`hint:` line naming the attested kinds by frequency (first five) and the shapes
the grammar answers. The hint is deterministic: frequency and name order, never
a fuzzy or embedding match. A guess in a refusal is the failure mode the
project exists to prevent.

**Refused is not unknown.** A `Verdict::Refused` is a malformed question
(negation, division by zero, ambiguous entity, unknown capitalised entity); an
`Unknown` is a well-formed question the ledger cannot settle. Exit code 1 for
both; `--json` `status` distinguishes them.

**`--overview`.** A projection of the same complex: pages, sentences, entities,
events, claims, attested kinds, and the shapes the grammar answers. No prose, no
summary. It forces the discover path so the projection exists for any document.

**The ledger is cached; an answer is not.** A rendered answer is a cut through
the ledger that belongs to the moment it was asked, and its key cannot be
derived from content — only from a version string someone must remember to bump.
The answer cache is deleted. The PDF text and ledger caches remain; both are
keyed by content hashes of immutable inputs, and a ledger that exists but cannot
be read now reports `ledger: rebuild (<reason>)` instead of rebuilding in
silence. See `brainstorming/2026-11-21-cache.md`.

**`-p` is repeatable on `ask`.** Questions are answered one at a time; any
failure makes the exit code 1.

**OCR reports and refuses.** `pdf` prints `ocr N/total page P` per page. A run
that yields whitespace after the page markers dies with
`no text extracted: pages A..B produced whitespace only` rather than writing an
empty document.

## Measurements

| Case | Time |
|---|---:|
| 13-page text, cold discovery | 41 ms |
| same, warm | 32 ms |
| 191-page PDF, cold (extract + index) | 561 ms |
| OCR, 20 pages at 300 dpi | 27.7 s (1.4 s/page) |

## Losers

- **Chat/REPL surface.** Rejected: a conversation replaces the relation between
  question and evidence with fluency, and the shell has better history.
- **Summariser.** Rejected: an uncited summary is a plausible completion.
- **Retrieval ("where does it say X").** Deferred, not accepted. R4.1 measured
  BM25/BFS losing to the table; that is a decision about the query path, not
  about the user's need. The tool now says what it can answer; it does not
  pretend `what is` is retrieval when it matches only a `definition` claim.

## Falsifier

Five documents the maintainer did not author, five questions each, one command
each. If the bare command already answers, the zero-flag default was
unnecessary. If nobody gets further with a hint than without, the hint is
decoration.
