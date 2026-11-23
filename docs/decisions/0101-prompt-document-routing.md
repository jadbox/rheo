# 0101 — A document named on the command line or in the prompt

**Status:** Accepted (2026-11-22, measured).
**Context:** `ask` already extracts and caches PDF text (`0071`), but the
default command refused a `.pdf` argument with a hint to run `pdf` first. A
question should not need a separate extraction step, and a user should not have
to know which subcommand reads a document.

## Law

The default command routes to `ask` when the command line names a document:

1. A positional with a reader extension (`pdf`, `txt`, `md`, `markdown`).
2. A document path inside a prompt, in either form:
   - marked: `Use the file: <path>` / `file: <path>` / `document: <path>`;
   - bare: `./book.pdf who was luke?`.
3. The clause is removed before the question is answered, so the path never
   becomes part of the question. The remainder is tidied of leading joiners.

A `.rhl` path stays a program (the default engine); only a marked
`Use the file: x.rhl` reaches `ask` as a claims ledger. A `.txt` path is a
document.

Path resolution is exact and explicit: `\ ` unescapes, a leading `~` expands to
`$HOME`, matching quotes are removed, and the path must exist. A bare path is
the longest existing prefix ending at a reader extension, so spaces inside a
path are kept. The prompt clause is removed only when the remaining question is
non-empty; a standalone path is still a document positional.

## Measurement

| gate | result |
|---|---|
| `tests/cli.rs`: positional PDF, bare prompt path, marked prompt path | **3/3**, `extracting:` once, exit 0 |
| `ask` unit tests: marker, bare, escaped spaces, no false positive, positional document wins | **2/2** |
| `rheo -p '... Use the file: ~/...Learning the bash Shell....pdf'` | extracts once, answers `unknown` for `create` (honest boundary), cache hit in 0.12 s |
| `rheo -p '/…/Children of Dune.pdf who was luke?'` | extracts, answers `unknown: no entity named luke`, 0 false |
| default `.rhl` program path | unchanged (`.rhl` is not a document argument) |
| workspace suite | **424 tests**, strict-green, 0 clippy warnings |
| daily / agent trials | 25/25; 36/36 citations, 0 false confirmations |

## Boundary and falsifiers

- Only existing files count. A prompt that mentions `book.pdf` without the file
  present falls through to the default engine.
- `.rhl` is never diverted from a positional; it is a program unless explicitly
  marked as a file.
- A document clause is not guessed from vague words (`file: hello cat?` is not
  a path).

**Falsifiers:** a `.rhl` program is diverted by a positional; a question with a
path loses part of its text; a bare path with spaces is truncated; a missing
file is treated as a document; a document path is converted twice on a cache
hit.

## Losers

- **Refusing a PDF with a hint to run `pdf` first.** The user must name a
  subcommand they do not need.
- **Extracting into a separate `.txt` by hand.** The cache already keys by
  canonical path and size.
- **A fuzzy path search** (glob or substring). Only exact existing paths count.

## Sources

- `src/bin/rheo-llm.rs` (`routes_to_ask`).
- `src/bin/rheo-llm/ask.rs` (`document_in_question`, `marked_document`,
  `bare_document`, `expand_document_path`, `parse_options`).
- `tests/cli.rs`.
