# 0134 — `rheo-serve` prose reader

**Status:** Accepted (2026-11-24).
**Context:** A LibreChat user sent `who was possessed?` and got the exact
engine's refusal. The CLI already answers that question
(`rheo ask books "who was possessed?"`), because `ask` shells out to the
`rheo-read` binary. `rheo-serve` did not include that path: its chat endpoint
only accepted a `.rhl` program and a ground atom. Surfacing the JSON contract
to the user was a UX mistake; the missing reader was the cause.

## Law

1. **Prose is opt-in.** `--reader NAME` starts the prose path. `NAME` is a
   global-library entry or a text file; the value is resolved lazily at query
   time so a library can be added after the service starts.
2. **Exact wins first.** A JSON `{program, query}`, a system program plus a
   ground atom, an explicit `query/prove/ask/read/check/plan` prefix, or a
   declared tool call is answered before the reader is considered.
3. **The reader is `rheo-read`.** The service spawns the same binary the CLI
   uses (`RHEO_READ_BIN`, or a `rheo-read` sibling of the executable). No
   model, no second parser, no string matching. WordNet/VerbNet resolve through
   `RHEO_LEXICONS`, the working directory, or an ancestor's
   `training/lexicons`.
4. **Scope.** Attached documents win; otherwise the configured reader is used.
   One text file uses `--ask --text`; a library folder uses
   `--scope-text` for each text mirror plus `--any`. PDFs are represented by
   their library text mirror; a direct PDF path is not converted here.
5. **The answer is the reader's text.** Citations stay in the answer. An
   unknown or contradiction is the reader's own output, not a rewritten
   summary. A missing binary, missing WordNet, or empty document set is a
   visible refusal, never a silent answer.
6. **One reader at a time.** The index cache is file-backed, so reader calls
   serialize behind a mutex.
7. **No reader, no change.** Without `--reader`, the service keeps the exact
   contract and still returns the resource report for uploaded documents.

## Measurement

| check | result |
|---|---|
| `rheo-serve` fake-reader test | a normal prompt returns the reader's text; an exact JSON request still returns `proven` |
| live `books` probe | `who was possessed?` returns cited witnesses from the library |
| LibreChat end-to-end | test account sends `who was possessed?` and gets the same cited answer in the UI |
| `cargo test -p rheo-serve` | unit, bin, and integration suites pass |
| `cargo clippy -p rheo-serve` | clean |
| strict workspace gate | `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` → exit 0 |

## Boundaries

- The reader answers **from a document or library**; it is not open-world
  knowledge and does not perform actions. `make an html list` is a
  construction request, not a reader question.
- The first query on a document builds its index cache; the web stack relies
  on the library ledger already being warm.
- `--reader books` is deployment policy, not an engine default. Another
  deployment names its own entry or file.
- The service does not convert a direct `.pdf --reader`; use the library text
  mirror or add the PDF to the library.

**Falsifiers:** a normal prompt is answered without `--reader`; the reader path
invents a fact or drops a citation; the exact JSON path is intercepted; a
missing reader or WordNet returns a silent empty answer; a model is added to
the reader path.

**Amendment (2026-12-13).** Without `--reader`, the scope is every readable
text resource in the global library (`--scope-text` per text mirror, `--any`);
`--reader NAME` narrows it to one entry or file. The `cargo serve` alias no
longer pins `--reader books`: deployment policy stays out of the build config.

**Measurement (2026-12-13).** The all-library default is a scope choice, not
a ranking claim. Measure p95 and answer precision on a multi-book library; if
the default regresses, pass `--reader NAME` for one entry. A scoped reader is
the supported opt-in; the default stays the whole library.

**CLI note (2026-12-14).** This whole-library default is the service's. The
CLI `ask` default is the ranked entry, measured and recorded in decision 0220.
The two surfaces are not the same scope.
