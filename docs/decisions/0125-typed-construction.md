# 0125 — Typed construction pipeline

**Status:** Accepted (2026-11-23).
**Context:** Literal file writes worked, but a composed request such as an HTML
list inside a Rust function had no typed path. A general English grammar would
be a second parser; a shell `printf` template would hide escaping and
validation.

## Law

1. **One sentence becomes a typed goal, not shell text.**
   `rheo_build::parse` recognizes a small construction grammar and returns
   `Goal`; `rheo_build::solve` composes it into `Artifact`; one target renderer
   produces the bytes. Verbs and target phrases are one table (one `VERBS` x
   `TARGETS` product); adding a target is a row, not a prefix chain. Ordinary
   frames (`turn ... into ...`, `save ... as ...`, `write ... to ...`) are
   exact, anchored rewrites to the canonical sentence; the canonical grammar
   stays the authority and an unmatched frame refuses.
2. **The solver is recursive.** `HtmlList`, `HtmlElement`, and `RustFunction`
   are typed nodes. A Rust function may contain an HTML artifact; the solver
   renders the inner artifact and wraps it in a Rust string literal.
3. **Rendering is target-specific.** HTML escapes text and emits `ul`/`ol` or
   an element; Markdown emits lists, tables, and headings; Rust escapes a
   string literal and emits a function. The HTML tag set, void tags, and child
   tags are data. Unknown tags, invalid identifiers, empty item lists, and
   malformed tables refuse.
4. **Plan, then write.** `BuildPlugin` is an action plugin before the shell
   planner. With `in <file>` it returns a `WriteStep`; without a destination it
   returns a `ReportStep`. A literal `create ... with the text ...` remains the
   shell escape hatch.
5. **No silent file.** No destination means no write. A write is previewed and
   approved; the path is confined to the workspace root. An overwrite preview is
   a unified diff (`--- a/`, `+++ b/`, `@@`, `-`, `+`, context) so the removed
   lines are visible; a file over 1 MiB is named by size instead of loaded.
6. **Constructed is not observed.** A report says `constructed, not observed`.
   Generated markup is not a source fact; a model proposer is not involved.
7. **The service returns artifacts, not host writes.** `rheo_build` returns the
   rendered artifact and optional destination; the client decides whether to
   write it.

## Grammar

```text
make an html list with items cat, dog, fish [in list.html]
make an html list with bullet point 1 is About and bullet point 2 is Portfolio
make an html ul with children A, B, C [in nav.html]
make a rust function named list_html that returns a string that contains
  an html list with items cat, dog [in src/lib.rs]
return an html list with items cat, dog, fish

make a markdown list with items cat, dog [in list.md]
make a markdown table with headers Name, Age and rows Alice, 30 | Bob, 25
make a markdown heading level 3 Trailer
make a rust function named list_md that returns a string that contains
  a markdown list with items cat, dog

make a markdown file from pages 14–26 of book.pdf in notes.md
make an html list from the section titles of book.pdf in outline.html
make a markdown list from the section titles of book.pdf

turn pages 1-2 of book.pdf into markdown in notes.md
save pages 14-26 of book.pdf as markdown in notes.md
write pages 1-2 of book.pdf to notes.md
list the items cat, dog as html
put cat, dog in a bulleted list
make a list of the chapters in book.pdf
write a markdown list of cat, dog to list.md
make a numbered html list with items one, two
make a table in markdown with headers Name, Age and rows Alice, 30 | Bob, 25
```

The same artifact grammar accepts `make`, `create`, `develop`, `return`,
`produce`, `build`, and `generate`. Source requests use `from pages A–B of
<document>` or `from the section titles of <document>`. The grammar is a
construction grammar, not general English. Unknown shape or tag refuses.

## Measurement

| check | result |
|---|---|
| `rheo_build` unit tests | list, bullet points, Markdown list/table/heading, nested Rust function, source pages/sections, verbs, unknown tag |
| `rheo-cli/tests/build.rs` | report, HTML write, nested Rust write, overwrite diff preview, rewrite frame |
| `rheo-serve` `rheo_build` tool | composed artifact, source pages, no write |
| construction gold | 59 exact cases: artifact bytes or refusal |
| phrasing diagnostic | 24/30 ordinary sentences; the six refusals are a missing document or an ambiguous target |
| `cargo test --workspace` | 130 suites, 0 failures |
| strict gate | exit 0 |
| clippy | clean |

## Boundaries

- HTML, Markdown, and Rust profiles; JSON is next.
- The phrasing diagnostic (`cargo run -p rheo-build --example phrasing`) is
  24/30 on ordinary sentences; the refusals are a missing document or an
  ambiguous target. Widening is a lexicon, not a parser; a frame that does not
  match refuses rather than guesses.
- The sentence grammar is deliberately small; a model proposer into the same
  `Goal` is the next step for broader phrasing, behind the same solver and
  validation.
- No arbitrary Rust or raw markup is accepted in a verbal construct.
- The result is constructed, not an observed claim.

## Code transformation projection

The LSP planner is the second solver under the same contract. A clause is typed
(the existing `RenameClause`, `MoveClause`, `FormatClause`, ...), refused when
ambiguous, planned against the server snapshot, previewed, and verified after
apply. `move the function <name> from <file> to <file>` is a composed
projection: a remove edit and a create edit, coalesced into one batch.

Text construction projects an `Artifact` to bytes; code transformation projects
a typed clause to `EditStep`s. Both are `plan -> preview -> verify`; the
representation is not unified, only the contract.

**Falsifiers:** a construction request falls through to shell `printf`; a write
has no preview or escapes the root; an unknown tag renders; the service writes
to its host; a report claims observed; a move applies one half and not the
other, or writes without verification.
