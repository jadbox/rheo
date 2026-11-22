# 0073 — Document structure and scoped questions

**Status:** Accepted (2026-11-22).
**Context:** "does this claim hold at page N / in chapter 5?" needed the tool to
know the document's own structure, not just page markers.

## What is detected

A heading is a standalone line of 5–60 characters that begins with `chapter`,
`part`, or `book` and a number, optionally followed by a capitalised title.
Nothing else counts: the text layer has no font, size, or layout, so an ALL-CAPS
line or a page break would be a fiction. `Chapter 1 covers the basics` is
rejected because the word after the number is lowercase.

Duplicate numbers (a table of contents, then the body) keep the later
occurrence; the body follows the contents.

## Where it lives

The detected scopes are written to `structure.tsv` beside the ledger and loaded
with the index. The ledger cache is versioned (`READER_VERSION`), so a reader
change cannot leave a stale structure. A missing file loads as empty.

## How a question uses it

- `--chapter N` resolves to that chapter's page range; `--pages A-B` is direct.
- The graph is filtered to the range before the query, so a scoped answer cannot
  cite a page outside its scope.
- The reply carries the scope: a `scope:` line in the transcript, a `scope`
  object in `--json` (`start`, `end`, `label`).
- No structure, no guess: `--chapter 5` on a document without headings refuses;
  a missing chapter names the chapters that exist.

## Measured

HTML5 Cookbook, 244 pages: ten chapters detected. Unscoped `how many canvas
events` is 13 — the count includes table-of-contents pages. Scoped to chapter 5
(p125–138) it is 3, and `--pages 125-138` gives the same 3. `--chapter 99`
refuses with `have chapter 1 … chapter 10`.

## Limits

- No numbered sections (`5.2 Title`) yet; chapters and parts only.
- A table of contents is handled by last-wins, not by recognising the contents
  itself.
- A novel with unlabelled chapters (Dune) has no structure; `--chapter` refuses.
- The profile path keeps its declared scopes; `--chapter` routes to discovery.

## Losers

- **Infer structure from layout or capitals.** The text layer has neither;
  a wrong scope is worse than no scope.
- **Guess a chapter range from page proportions.** A chapter boundary is a fact
  about the document, not a fraction of it.

## Falsifier

A scoped answer that cites outside its range, or a chapter boundary off by one.
Both are pinned by `chapters_are_detected_and_ranged` and
`a_chapter_scope_limits_the_ledger`.
