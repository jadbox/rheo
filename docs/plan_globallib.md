# Global library — build plan

Goal: keep the global library pure files + symlinks, with a BM25 ledger as the
cache/index for global library queries. Ordered layers; each layer leaves the
repo green. Sources of truth: this list + `docs/decisions/0104-global-library.md`.

**Status (2026-11-23): implemented through L6.**
`cargo test -p rheo-library` (10) and `cargo test --test cli global_library` (3)
are green. The plan below is the as-built design; the corrections from the first
draft are recorded at the bottom.

## Design decisions

- **Library dir stays pure content** (`~/.config/rheo-llm/library/`, env-overridable
  with `RHEO_LIBRARY_DIR`): plain files (copied at add time) + symlinks (folders,
  pointing at their real location). No `manifest.tsv`, no hidden files.
- **`rheo-library` crate** (workspace member under `crates/rheo-library`) owns
  library-dir location + env override, entry enumeration, ledger persistence,
  and BM25 sync/query. The CLI bin (`rheo-llm`) keeps arg parsing and calls it.
- **Ledger**: a single JSON file at the library's parent directory
  (`~/.config/rheo-llm/ledger.json`, env-overridable with `RHEO_LEDGER_DIR`).
  tmp+rename writes, read-time validation, schema version field. Not SQLite.
- **Record key = relative path within library** (`rust.txt`, `notes/a.md`) —
  never the canonical true path (folders can move). Validation = `(size,
  mtime_ns)`, not size alone.
- **`bm25` crate** (michael-jb/bm25, MIT, 2.3.2): `EmbedderBuilder::with_avgdl`
  built from the ledger's corpus average; `Scorer` for queries. The crate's
  `Embedding`/`Scorer` do not implement serde, so embeddings persist as
  `[[index, value], ...]`, never via a derive.
- **BM25 is corpus-level.** `avgdl` lives in the ledger header (and is copied
  onto each record). Every document and the query are embedded with the same
  value. A per-document `avgdl` would cancel length normalization — see the
  corrections.
- **Sync-on-use.** `add`, `ledger add`, `ls --index`, and `ask` all call the
  same sync. It stats every record and re-reads/re-embeds only changed files,
  pruning records for documents that disappeared. A relative `avgdl` drift above
  35% (or an explicit `reindex`) refits the average and re-embeds everything.
- **Ask output**: always show the ranked candidates loaded for the prompt
  (name, score, position) on stderr. `--top N` (default 5) limits how many are
  shown; the winner (top-1) is still the only document loaded.
- **Symlinked folders**: `add <folder>` validates the folder (>=1 supported
  doc, `pdf/txt/md/markdown/rhl`), symlinks `<sanitized-name>` to the folder's
  canonical path, replaces a stale link with a note, refuses empty/unsupported
  folders. Enumeration is depth-limited (8), capped (500 files,
  `RHEO_LIBRARY_MAX_FILES`), hidden-skipping, extension-filtered, and
  cycle-safe via a canonical-path visited set.
- **`rm` unlinks only.** It removes the file or folder *symlink* and drops the
  entry's ledger records and its text mirror. Folder contents are never
  traversed or deleted; a real directory is refused.
- **Folder PDFs are converted, not skipped.** `add <folder>` converts each PDF
  (except one with a sibling `.txt/.md/.markdown`) to a text mirror under
  `<ledger dir>/text/<entry>/<rel>.txt`. The folder itself is never written to.
  A newer PDF makes its mirror stale; `ask` converts missing/stale folder PDFs
  before resolving, so a PDF dropped into a linked folder is searchable on the
  next ask. `add --refresh` forces reconversion and `rm` drops the mirror.

## Layers

**L0 — Crate + scaffold.** `crates/rheo-library` is a workspace member and a
root dependency. It owns location, enumeration, ledger, and BM25.
`src/bin/rheo-llm/library.rs` is a thin CLI shim.

**L1 — Symlink folders.** `add <folder>` validates, sanitizes the name, symlinks
into the library (replace a stale link), and indexes recursively. `ls` shows
`<folder>/` + `N docs` + `[index k/N]`; `rm` unlinks and never touches contents.

**L2 — Pure files (drop manifest.tsv).** No manifest reads or writes. A stale
`manifest.tsv` is skipped by enumeration and left alone (user files are never
deleted). Enumeration is metadata-only: page and token counts are computed at
embed time and stored in the ledger, so listing or querying never reads the
corpus. The source recorded at add time is stored in the ledger.

**L3 — Ledger infra.** JSON load/validate (version, corrupt → error), tmp+rename
writes, header `config`, per-record `relpath`, `size`, `mtime_ns`, `source`,
`pages`, `token_count`, `embedding`, `embedder_config`. Prune, re-embed on
`(size, mtime_ns)` change, deterministic tie-break.

**L4 — `ledger` + wiring.** `rheo ledger add <name>` syncs one entry;
`rheo ledger` / `rheo ledger reindex` / `rheo ls --index` refit and re-embed
all. `add` builds the ledger for what it just added; `rm` calls
`forget_entry`; `ask` stat-syncs on entry.

**L5 — BM25 query path.** `resolve_question` embeds the question with the
ledger's corpus config, scores every searchable record, sorts by score desc then
relpath asc, and returns the winner plus the ranked list. Output goes to stderr;
`--top N` controls the list length.

**L6 — Tests + docs + decision record.** `crates/rheo-library` unit tests
(embedder, ranking, ties, corrupt/version, drift) and three CLI tests (folder
add → ask inside → rm keeps contents; ledger index; empty/collision refusal).
README and `--help` updated. Decision: `docs/decisions/0104-global-library.md`.

## Out of scope

- Answers across multiple documents at once (a future `--all`).
- `ls --index` does not convert PDFs (it has no extraction script); `ask`
  converts missing/stale PDFs, and `add --refresh` forces reconversion.
- SQLite / multi-file ledger, search-engine crate, embedding cache in the
  library directory.

## Corrections from the first draft

- **Corpus avgdl.** The draft embedded each document with its own length as
  `avgdl`; that makes `dl/avgdl = 1` and removes BM25's length normalization.
  The corpus average now lives in the ledger header and is shared.
- **`--top N`.** The draft said it would load N documents. The ask pipeline
  loads one; `--top N` now limits the ranked candidates shown.
- **`ledger add`.** The draft conflated "index a file/dir" with "add to the
  library". `ledger add <name>` syncs an existing entry; `reindex` /
  `ls --index` rebuild the cache.
- **Folder PDFs.** The draft skipped them. They are now converted to a text
  mirror (outside the library and the user's folder); a sibling text file wins,
  and a changed PDF invalidates its mirror until re-added.

## Falsifier

The library refuses a folder with no valid docs; `ask` picks the wrong file when
the ledger is stale; `rm` deletes anything inside a symlinked folder; a same-size
edited file passes undetected; a corrupt ledger loads silently; a tied query
picks a non-deterministic winner.
