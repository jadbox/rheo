# Medical dictionary trial: conversion, reader shape, and per-ask rebuild — assessment and plan

Status: assessment only. No code landed. Branch `medical-dictionary-plan`.

## Measured facts (2026-12-07, this machine)

- Stedman's Medical Dictionary: 59.6 MB PDF, 1,180 pages, scanned images with an
  embedded OCR text layer. Converted sidecar: 7.3 MB plain text.
- Conversion (plain `pdftotext`) interleaves the two dictionary columns line by
  line. `pdftotext -layout` keeps both columns side-by-side in a char grid.
  `pdftohtml -xml` emits **zero** text elements for this PDF (image + OCR layer),
  so the script's existing `--layout` path (`scripts/pdf-to-text.sh:245-283`)
  produces page markers only — an empty-output trap for this class.
- `pdftotext -bbox` **does** expose word coordinates for the embedded OCR layer
  (846 words on p.496). A min-crossing boundary split (boundary x=193 on a
  397-wide page, 0 crossings, 418 left / 428 right words) followed by
  column-then-y-then-x sort reconstructs the entry column-contiguously:
  `hyperten'slon [G. hyper, over, + L. tendere, to stretch.] Supertension.`
  The headword garble (`slon` for `sion`) is in the embedded OCR itself; no
  extraction mode fixes it.
- Fresh Tesseract (`--psm 1`, 300 DPI) reads the same entry correctly
  (`hyperten'sion`) and keeps column order, at ~3.2 s/page single-thread
  (~0.5 s render + ~2.7 s OCR). Book-wide: ~63 min serial, minutes-scale
  parallel (Uncertainty: medium — wall time at 16 workers unmeasured).
- Per-ask cost on this book: first ask ~2 min; a warm-cache repeat
  (`what is anemia?`) measured **57.8 s wall, 99% CPU, single thread**, same
  answer as the first time. Parent `rheo ask` ~530 MB RSS while waiting.

## Why every ask rebuilds (perf trace)

- The in-process Definition shortcut (`crates/rheo-cli/src/ask.rs:2646-2662`)
  runs `WordNet::load_cached` (full artifact), `index::build`, and
  `graph::build` (two full parses: events + claims) on **every** ask, and
  writes no cache. It exists to avoid a subprocess + second load.
- The ledger cache (index+graph TSVs, ~16 MB for this book) exists only on the
  discovery subprocess path (`rheo-read --ask`, `load_ask_document`), which a
  plain answered `what is X?` never reaches; an unanswered one pays **both**
  builds (in-process, then discovery).
- The derived-knowledge sidecar (`knowledge.rs`) caches only
  entailments/closure/weed for the compact path — none of which a definition
  answer needs. Even on compact hits, index and double `read_document` rebuild.
- No parallelism anywhere in the reader path (no rayon in `rheo-read`).
- Cache-key wart: ledger roster component is a hash of the roster **path
  string**, not its content (`bin/rheo-read.rs:1152`), unlike the sidecar's
  content digest (`knowledge.rs:181-183`).
- Semantic difference to respect: in-process uses `build(.., None)` admission
  (mentions ≥2); the ledger path uses `build_filtered(.., Some(wordnet))`
  (≥3 + content filter). Unifying can change answers; gold must re-run.

## Reader state for dictionary text (survey)

- No headword/entry handling exists. ALL-CAPS is refused as structure
  (`structure.rs`). Definitions require a copula/cue (`patterns.rs`); a
  verbless entry fragment yields no claim ("noun phrase, not a clause").
- `what_is` takes only graph `definition` claims with exact subject; the
  definition-candidate scorer disqualifies lines containing brackets
  (`query/mod.rs:4070`) — exactly the pronunciation/etymology lines that mark
  dictionary entries.
- A new parse with `pattern = "definition"` needs no downstream change
  (`graph.rs` admits it; `what_is`/`reply.rs` already render exact-subject
  definitions).

## Conversion options and licenses (Perplexity research + local probes)

| Option | License | Reading order | Cost on 1,180 pp | Verdict |
|---|---|---|---|---|
| `pdftotext -bbox` + column sort (new) | Poppler (already a script dep; shelled out, not linked) | Explicit: min-crossing boundary, column→y→x. Full-width lines (running heads) need a band rule. | Seconds–minutes | **Default candidate.** Handles born-digital + embedded-OCR layers. Fallback to plain when positions are sparse. |
| `pdftotext -layout` + gutter split | Poppler | Char-grid gutter; works here, brittle for proportional fonts | Seconds | Viable simpler variant; `-bbox` is more robust. |
| `pdfplumber` / `pdfminer.six` | MIT | Coordinates exposed; same explicit sort needed | ~2 min (extrapolated) | Fallback if `-bbox` yields no positions on some PDF class. Pure-Python. |
| PyMuPDF | **AGPL-3.0** | Block order, not guaranteed | Seconds | Rejected: copyleft trap; poppler `-bbox` already gives coordinates. |
| Docling | MIT code, per-model terms | Layout models, good order | ~3.1 s/page CPU ≈ 61 min | Rejected as default: heavy deps/models for structured output rheo does not consume. Documented fallback only. |
| Marker | Apache code, **weights OpenRAIL-M (restricted)** | Good | >16 s/page CPU ≈ >5 h | Rejected: license + cost. |
| GROBID | Apache-2.0 | Scholarly structure, not dictionary columns | — | Rejected: wrong shape. |
| OCRmyPDF | MPL-2.0 | Adds OCR layer; no order fix | Minutes+ | Only if a layer must be created; order still ours to fix. |
| Tesseract re-OCR (--psm 1 / TSV) | Apache-2.0 | Column order from segmentation/TSV sort | ~3.2 s/page/thread | **Gated tier**: only when embedded-layer garble is measured high (see Slice 4). |
| PaddleOCR / EasyOCR | Apache-2.0 (weights to check) | Boxes exposed; own sort needed | Tens of minutes+ CPU | No advantage over Tesseract here; rejected for now. |

## Plan (slices, each with its gate)

### Slice 1 — Stop rebuilding per ask (do first; biggest quality-of-life)
- For large documents (threshold on text chars/pages, e.g. >500k chars),
  skip the in-process shortcut and route Definitions through discovery's
  ledger cache. Semantics change is confined to large docs; re-run
  `bohm_gold`, `prompts_holdout`, prose docs gates.
- Also: share one in-process build across multiple `-p` questions in a single
  invocation (the ask loop reruns the pipeline per question today).
- Fix the ledger roster key to a content digest.
- Falsifier: a large-doc follow-up still costs rebuild time, or a gold answer
  flips without a named cause.
- Expected: first ask on Stedman's ~60 s (ledger build), follow-ups at
  TSV-load + reply-scan cost (measure; target <10 s).

### Slice 2 — Column-aware conversion (`scripts/pdf-to-text.sh`)
- New default for the text engine: `pdftotext -bbox` → python3 stdlib parser:
  per page, find the min-crossing vertical boundary (both sides ≥15% of words,
  crossings ≤2%); lines crossing it (running heads/titles) form a full-width
  band emitted at their y-position; sort column→y→x; reconstruct lines by y.
  Fall back to plain `pdftotext` output when `-bbox` yields too few positioned
  words vs plain chars.
- Fix the `--layout` pdftohtml trap: refuse/warn when it emits no text but
  plain extraction has text.
- Sidecar invalidation: existing sidecars are keyed by path+size; a converter
  change must stamp a version so stale plain conversions regenerate (design
  point — check host cache key in `documents.rs`).
- Gates: Stedman sample pages (hypertension entry contiguous); single-column
  regression (Undivided text unchanged modulo whitespace); table-heavy pages
  fall back (no clean gutter → row order preserved).

### Slice 3 — Dictionary-entry reader law (after Slice 2 lands real text)
Subagent option 1, adapted to Stedman's inline shape: an entry is a
sentence-initial headword token, optional balanced pronunciation parenthesis,
optional balanced etymology bracket, optional POS token, then a verbless
defining fragment in the same sentence — parsed as
`definition(subject=headword, object=fragment)` with the synthetic-copula
precedent. Also an abbreviations arm (`ABG arterial blood gas.`).
Guards: balanced brackets only; strip at most one closed-class POS token;
refuse `see …` openings, pronoun/particular headwords, fragments with their
own finite subject; headword stress apostrophes normalized for matching
(`hyperten'sion` → `hypertension`), no fuzzy matching (garbled headwords
degrade honestly, labelled).
Fixture from real converted Stedman pages (inline shape) **and** a
standalone-headword-line dictionary (modern shape); assert bracket periods
create no spurious spans, `what is ascites` → exact-subject Definition,
`see`-only entries produce none, gold claim counts unchanged.

### Slice 4 — Gated re-OCR (only if measured needed)
Audit a stratified sample of ~100 entries from the Slice-2 text: headword
garble rate (headword token not a clean normalized form). Only if high,
add a converter tier: detect garbled embedded layer on probe pages
(dictionary hit-rate), re-OCR with Tesseract in parallel workers, same
column sort from TSV. License Apache; cost measured before adopting.
Falsifier: re-OCR garble rate is not lower than embedded on the audit sample.

### Deferred / rejected
- Parallelizing the reader (rayon): only if Slice 1 is rejected; determinism
  risks (enumeration-ordered claim IDs) for a win caching makes moot.
- Compact-path index caching + essence sidecar reuse: real, but for the
  compact/essence routes, not definition asks. Queue after Slice 1.
- Docling/Marker/PyMuPDF/GROBID as converter defaults: see table.

## Sequencing rationale
Conversion order is the catastrophic defect (entries shredded), but it is
invisible until the reader can consume entries — and per-ask rebuild is what
makes every probe cost a minute. Slice 1 first (unblocks all iteration),
Slice 2 + 3 together (converted text + the law that reads it; either alone
changes no answers), Slice 4 only on measured garble.
