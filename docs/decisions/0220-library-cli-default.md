# 0220 — The CLI library default is the ranked entry

**Status:** Accepted (2026-12-14).
**Context:** The README and whitepaper said a normal prose question scopes
every readable text resource by default. The CLI `ask` resolver already ranked
the library and loaded one winner, so the claim and the code disagreed. A
four-book, 20-question measurement (`bench/library.py`) compared that default
with `--reader NAME`.

## Law

1. A prompt-only CLI `ask` ranks the searchable library entries and loads one
   winner. It is not an all-library answer.
2. `--reader NAME` narrows the pool to one entry (a book or folder). This is
   the supported scoped fallback.
3. `--all` is the explicit scope quantifier for a multi-document scope. It is
   not the library default.
4. `rheo serve` keeps decision 0134: without `--reader`, the service scopes
   every readable text resource with `--any`. The CLI and the service are
   different surfaces.

## Measurement

| run | correct | refused | wrong | p50 | p95 |
|---|---:|---:|---:|---:|---:|
| CLI ranked default | 18/20 | 0 | 2 | 0.76 s | 2.58 s |
| `--reader` (one book) | 18/20 | 2 | 0 | 1.4 s | 2.14 s |

The two ranked-default misses are terms another book also mentions
(`conceptualization`, `anuttaratantras`): label ambiguity, not a resolver
failure. Both triggers fired — p95 above the 2 s budget and a 10 pp precision
gap — but the default already was the ranked entry, so the fix is the claim,
the scoped fallback, and the explicit `--all`, not a new resolver.

## Boundaries

- The labels are mechanical terms unique to one book, not a human gold. A
  human-labelled 20-question set is the next measurement.
- Both p95s exceed 2 s; the medians are under 1.5 s.
- A question answered by the wrong book must be re-asked with `--reader`; the
  default does not silently merge evidence from several books.

**Falsifiers:** a prompt-only CLI answer cites a book without a scoped
fallback, or the ranked default's precision falls 5 pp below `--reader` on the
human gold. Then the resolver is the cause, not the label.
