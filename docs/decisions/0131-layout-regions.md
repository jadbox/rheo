# 0131 — Layout-aware document regions

**Status:** Accepted (2026-11-24).
**Context:** A LibreChat user attached a resume and asked
`What is Jonathan Dunlap skills on resume?`. The PDF arrived and was extracted,
but the reader admitted 0 events and 0 claims: a skills grid is a list, not a
narrative. A service-side heading/keyword window was tried and rejected: an
ALL-CAPS line is not a heading, and a 40-line window is not a region. The PDF's
text layer already carries the evidence needed for a general answer.

## Law

1. **Layout is evidence.** `scripts/pdf-to-text.sh --layout` emits page and line
   markers with `left`, `top`, `width`, `height`, and `font` from the existing
   PDF pipeline. No second PDF converter, no resume parser.
2. **A heading is taller than the body.** The body is the lower quartile of line
   heights; a heading is at least 1.2× taller, short, not a bullet, and not the
   document title (the tallest line at the top of page 1).
3. **A region is a heading and its column.** Columns are found from ink
   coverage: each line adds its height to the x-slots it spans, so a spanning
   title is a thin crossing and a gutter is the wide low-coverage valley. No
   line-width cutoff: a wide body line belongs to its column, and a title that
   crosses the gutter is still only a few percent of the page height. A region's
   content runs from the heading to the next heading in the same column of equal
   or greater height, or the column end.
4. **Region lookup is by title, not by body keyword.** A question matches a
   region when a content word equals a title token. The last matching region in
   page/vertical order wins, so `Dunlap` matches the title while `skills`
   matches `SKILLS`.
5. **The answer is a quoted view.** `rheo-read --region` prints the region's
   lines, page, and `[Observed]`; it never states a fact not in those lines. No
   match is `unknown`, not a guess.
6. **The service is a thin adapter.** For an attached PDF, `rheo-serve` asks
   `rheo-read --region` first; if there is no region, it falls back to the prose
   reader. There is no resume branch and no body search in the web layer.
7. **A term occurrence answers a yes/no question the prose reader cannot
   witness.** After `unknown`/`no`/`refused`, the service asks
   `rheo-read --term` for the last content word of the question, matched as a
   whole word and quoted with its region and page. It says the term occurs; it
   never says the person knows it. Absence stays unknown.
8. **Conversation attachments stay in scope only when the turn names them.**
   `rheo-serve` collects files from every message in the request, then dedupes
   by extracted text. Three historical copies of one resume are one resume. A
   follow-up that omits the file inherits the cached attachment only when it
   names a document — a document noun, or the document's own name. An unnamed
   turn is answered on its own terms: a process-wide cache must never put an
   unrelated upload in scope. **Boundary:** a pronoun-only follow-up
   (`summarize it`) no longer inherits; a conversation-scoped cache needs a
   client conversation id. **Falsifier:** an unnamed prompt answered through a
   cached attachment, or a named follow-up that no longer sees its document.

## Measurement

| check | result |
|---|---|
| `pdf-to-text.sh --layout` on the resume | page 1, line markers, `SKILLS` height 22 vs body 15 |
| `rheo-read --region` on that layout | `region: SKILLS`, all languages/frameworks/databases/platforms, no experience lines |
| `rheo-serve` attached PDF | returns the same `region: SKILLS` view |
| `rheo-serve` attached-PDF test | fake PDF script + fake reader returns the region view |
| term occurrence | `Does Jonathan know Azure?` → `term: azure — SKILLS p1`, not `no` |
| attachment scope | attachments from the request stay in scope; a follow-up inherits the cached one when it names a document; an unnamed turn never inherits; copies dedupe to one |
| `rheo-read` layout tests | column isolation, wide line inside a column, spanning title across the gutter, title exclusion, abstention, term occurrence, absent term |
| `rheo-host` layout cache | `-layout.txt` entry, separate from prose text |
| strict workspace gate | `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` → exit 0 |

## Boundaries

- Text-layer PDFs only. A scanned PDF has no font/position evidence; the prose
  OCR path remains, and a region question abstains.
- Two columns. Three or more columns need recursive valley detection; until
  then the model does not claim them. A sparse page may stay one column; the
  model prefers no split to a guess.
- A heading needs a size difference. Documents that style headings at body size
  have no regions and must abstain.
- The region view is not a summary and not a reasoned answer. It is the section
  text with a page.

**Falsifiers:** an ALL-CAPS prose line becomes a heading; two columns merge; a
region answer includes a line outside its heading/column; the service searches
body keywords; a resume-specific branch appears; the view states a fact not in
the quoted lines.
