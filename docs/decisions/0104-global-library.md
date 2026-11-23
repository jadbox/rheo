# 0104 — Global library: pure files, folder links, BM25 ledger

**Status:** Accepted (2026-11-23, measured).
**Context:** `rheo add` was single-file and copy-only. `ask` selected a book by
exact token/name overlap over the whole copy of every file on each question, and
`manifest.tsv` existed only to keep page counts and provenance alongside those
copies. A folder could not be added at all; a question over a large library had
no ranked notion of relevance.

## Law

1. **The library directory is pure content.** `~/.config/rheo-llm/library`
   (or `$RHEO_LIBRARY_DIR`) holds only:
   - plain files copied by `add <file>` (a PDF is converted to text once), and
   - symlinks to folders from `add <folder>`.
   There is no `manifest.tsv`. Provenance and page counts live in the ledger;
   a folder link's target is its own provenance.
2. **The ledger is a cache, not truth.** One JSON file next to the library
   (`$RHEO_LEDGER_DIR/ledger.json`, else the library's parent). Atomic
   tmp+rename writes, schema version, corrupt/wrong-version → an error, not a
   silent rebuild. Records are keyed by **library-relative path** (`rust.txt`,
   `notes/a.md`); identity is the path, not the canonical target (a folder may
   move).
3. **BM25 is corpus-level.** `avgdl` is stored once in the ledger header and
   copied onto each record. Every document and the query are embedded with that
   same value. Sync is incremental (`size, mtime_ns` per record); a relative
   `avgdl` drift above 35% triggers a full re-fit and re-embed. `add` and `ls
   --index` keep the ledger current; `ask` stat-syncs on entry. Enumeration is
   metadata-only: page and token counts live in the ledger, so an unchanged
   library is listed or queried without reading document contents.
4. **Folders are virtual for selection.** A folder is never the answer. Its
   documents are enumerated recursively (depth 8, 500 files, hidden skipped,
   cycle-safe) and scored as `<folder>/<sub-path>`. `ask` loads the winning file.
   PDFs inside a folder are converted to text mirrors under
   `<ledger dir>/text/<entry>/<rel>.txt` — never into the user's folder. A PDF
   with a sibling `.txt/.md/.markdown` is ignored in favour of that text. A
   changed PDF invalidates its mirror. `ask` converts missing/stale folder PDFs
   before resolving (cached extraction), so a PDF dropped into a linked folder
   is searchable on the next ask; `add --refresh` forces reconversion.
5. **`rm` never deletes folder contents.** It unlinks the library entry (file or
   folder symlink) and drops that entry's ledger records. A real directory in
   the library is refused, never recursively removed.
6. **Ranked provenance.** `ask` prints the ranked candidates it considered
   (name + score) on stderr; `--top N` (default 5) limits how many are shown.
   The winner is still the only document loaded (multi-document answers remain
   out of scope).

## Measurement

| check | result |
|---|---|
| `cargo test -p rheo-library` | 10 passed: embedder, ranking, tie-break, corrupt/version ledger, round-trip, drift |
| `cargo test --test cli global_library` | 3 passed: file add/ls/ask/rm; folder add → rank a file inside → rm keeps contents; ledger index + empty-folder refusal + collision refusal |
| folder walk | 3 supported docs + 1 `.tsv` + 1 hidden; 3 indexed, `notes.tsv` and `.hidden.md` skipped |
| `ask` over a 3-file folder | "ownership in Rust" → `notes/rust.md` (1.813); a mixed query ranks `cooking.md` then `rust.md`; `--top` deterministic |
| `ls` after folder rm | library empty; target tree intact including `sub/`; the text mirror is dropped |
| folder PDFs | standalone `guide.pdf` converted and searchable; `manual.pdf` skipped because `manual.txt` exists; touching the PDF drops it to `[index 1/2]`; `ask` auto-converts a PDF added after `add` |

## Corrections to the first draft

- The draft embedded each document with its **own** length as `avgdl`, which
  cancels BM25 length normalization. The corpus `avgdl` now lives in the ledger
  header and every record is embedded with it.
- The draft said `--top N` would load N documents. The ask pipeline loads one
  document; `--top N` now controls the ranked candidates shown, not loading.
- `ledger add <name>` indexes an existing library entry; `ledger reindex`
  (and `ledger` with no argument, and `ls --index`) refits and re-embeds all.

**Falsifiers:** a folder with no supported document is accepted; `rm` deletes
anything inside a linked folder; a same-size edit is not detected on the next
sync (mtime is part of the signature); a corrupt ledger loads silently; a
non-deterministic winner for a tied query.
