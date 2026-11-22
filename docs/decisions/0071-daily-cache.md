# 0071 — Daily cache: key, atomic write, cap

**Status:** Accepted (2026-11-22).
**Context:** the PDF text cache made a second ask on a 407-page scan cost ~100 ms
instead of ten minutes. Three parts of it needed pinning down.

## Key: path and size, not mtime

The key was `canonical path + size + mtime`. A `touch`, or restoring a book from
a backup with a fresh timestamp, re-ran the whole OCR. It is now
`canonical path + size`.

The price is explicit: replacing a file with a different document of the **same
size at the same path** reuses the old text. For PDFs this is rare; `--refresh`
is the escape hatch. A content hash would remove the risk and cost a full read of
a 31 MB scan on every question — not worth it.

## Write: never into the final path

Extraction now writes `<cache>/<stem>-<key>.txt.part` and renames on success; a
failed or killed run removes the part file. Before this, a killed OCR left a
truncated `.txt` that looked like a complete cache entry to every later
question. The whitespace guard in `pdf-to-text.sh` only runs at the end of a
complete extraction.

## Cap: 1 GiB, oldest first

`trim_cache` runs after a successful extraction. It sums the cache directory,
and above 1 GiB deletes the oldest entries (by mtime) until under. Two entries
are never evicted:

- the file just written;
- `wordnet-ask-*.lex`, the 2.2 MB lexicon artifact (`0070`), which is cheaper to
  keep than to rebuild on the next question.

Ledger directories are evicted as directories. That is the right order of
sacrifice: text costs minutes to rebuild, a ledger seconds, the lexicon under a
second.

## Measured

| | |
|---|---:|
| first ask on a 407-page scan (OCR + index) | 598 s |
| every ask after | 73–180 ms |
| trial, five documents including the scan | **25/25** |

## Found by the trial, fixed here

- `the mean self-acceleration` was parsed as a definition because `mean` is a
  cue. A definiendum is short: the cue now requires a subject of five words or
  fewer. `what is the quantum potential` refuses instead of quoting a
  non-definition. Tested by `mean_as_an_adjective_is_not_a_definition`.
- `who is Bohr` refuses with `no attested event kind for 'bohr'`. The entity is
  known; the discover path has no entity-intent shape. Recorded, not fixed.

## Losers

- **Content-hash the PDF.** Reads the whole file per question; the size check
  plus `--refresh` is the measured trade.
- **Keep everything, no cap.** Five scanned books are a few hundred MB; a cap
  with a stated order of sacrifice is cheaper than a disk-full.

## Falsifier

Eviction deletes an entry in use, or a *replaced* PDF of the same size at the
same path returns the old text and `--refresh` is not enough. Either retires the
key rule.
