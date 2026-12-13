# Corpora

Local data is git-ignored. The committed exceptions are this README, the
example manifest, the hand-authored `lexicon/argument.lex`, the authored
`packs/`, `gold/`, `support/`, and `profiles/sample/`.

Derived lexicons (HTML5, Hiley, Dzogchen, Rust ownership) are user data under
`${RHEO_LEXICON_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/rheo-llm/lexicons}`.
They are not committed. For local tests that exercise them:

```bash
scripts/install-lexicons.sh
cargo test -p rheo-reason --features derived-lexicons
cargo test -p rheo-cli --features derived-lexicons --test ask
```

The links created by the script are git-ignored.

Book-derived gold lives under `tests/golds/untracked/` (git-ignored). For the
local gates that use it:

```bash
scripts/install-golds.sh
cargo test -p rheo-read --features derived-gold
```

The links created by the script are git-ignored.

`corpora/profiles/sample/` is an authored narrative profile used by the public
cue test. The Dune profile is local corpus data and is git-ignored.

## Books

Source PDFs live outside the repo:

```text
<corpus-root>/books/the-practice-of-dzogchen.pdf                     (245 pages, image scan)
<corpus-root>/books/The_Undivided_universe.pdf                       (407 pages, image scan)
<corpus-root>/books/Oreilly.HTML5.Pocket.Reference.5th.Edition[A4].pdf (184 pages, text)
```

Prepare text:

```bash
scripts/prepare-books.sh
```

The first two are scans; `pdftotext` returns only form feeds. Use
`scripts/pdf-to-text.sh FILE.pdf` for one book, or
`scripts/ocr-books.sh --pages 1-30` for a small window across both scans. The
scripts use Tesseract at 300 DPI and keep page markers. The HTML5 Pocket
Reference extracts cleanly and is the recommended first book.

## Kiwix ZIM

```bash
scripts/fetch-zim.sh --dry-run   # print the latest URL and size
scripts/fetch-zim.sh --yes       # download
```

The latest checked `wikipedia_en_top_nopic` file is about **2.75 GB**. Store it
under `<corpus-root>/zim` (or another local data directory),
never in the repository. `zimdump` / `zimsearch` come from `zim-tools`; they are
not required for the scaffold.

The ZIM is for scale and translator robustness. It is not a truth gold set.

## Lexical resources

Downloaded WordNet/VerbNet/FrameNet/SemLink material lives under
[`../training/`](../training/README.md), not here. This folder is for the local
book text and the optional Kiwix ZIM.

## Translator lexicon

`lexicon/html5.lex` is committed and hand-authored. It maps the book's labeled
fields and a small set of exact paraphrase frames to schema predicates. It is
not training data and not a model: an unmapped surface refuses. The R6 gold set
is `../tests/gold/html5-translator.gold`; regenerate it with
`scripts/build-html5-gold.py` from the local book text.

## Manifest

Copy `manifest.example.toml` to `manifest.toml` and fill in the paths and
checksums. `manifest.toml` is git-ignored. The manifest records:

- corpus name and absolute path;
- file size, SHA-256, and retrieval date;
- the extracted-text path, if any;
- the fixed subset/seed for a ZIM run.

## Hygiene

- Do not commit PDFs, ZIM files, OCR output, extracted text, or `.rheom` models.
- Keep a fixed subset and a fixed seed for any ZIM measurement.
- Record the corpus date and hash in every gate report.
- Prune old extractions when the verdict is already in `tasks.md`.
