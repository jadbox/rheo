# 0135 — A construction is a composition of artifacts

**Status:** Accepted (2026-11-24).
**Context:** The code-example finder replayed one listing from one book. A
compound request — `make a web server in Rust that returns 'hello cats!' in an
html page` — resolved the Rust book's first web server (a TCP echo that prints
on connection), because that listing sat nearest the chapter heading. The result
was a bare `println!`, not an HTML page. An earlier patch hard-coded the format
(`output_format`/`html_document`); it was reverted: rheo names no format.

## Law

1. **A request is a conjunction of artifacts.** `split_output_clause` yields the
   program and the content; `format_clause` yields the format — a trailing
   `in a <phrase>` / `in an <phrase>` / `as a <phrase>`. The article is what
   separates a format from a domain (`in Rust` names the book, not a format).
2. **The format is a markup listing, not a name.** It resolves by the same law
   as the program — match content words against a listing — but is identified by
   its code shape: most non-blank lines carry an angle-bracket tag (`<`…`>`).
   rheo knows no markup dialect; the bracket shape is the one signal shared by
   every markup format. The format is scored by code, not caption.
3. **Artifacts link by reference.** The program is the listing that cites the
   template's file — the file's name appearing as a quoted literal, the way
   `read_to_string("hello.html")` names it. No I/O-call knowledge; the citation
   is the evidence. When no listing cites the template, the request degrades to
   one artifact (content into the program's print literal).
4. **Content flows to the leaf.** With a template, the program is written
   verbatim (it keeps citing the template's file) and the content substitutes
   into the template's text nodes — the runs between a closing `>` and an
   opening `<`. One substitution law, two surfaces: a print literal for code, a
   text node for a template.
5. **The nearest numbered section heading partitions the document.** The
   previous 80-line window missed a chapter heading hundreds of lines above a
   listing (the Rust book's `20.1. Building a Single-Threaded Web Server` vs
   Listing 20-5), so the server that serves HTML scored zero. The nearest
   preceding numbered heading is exactly the containing section; no bound is
   correct.

## Measurement

- `plugin-bash` 21 tests (added `a_format_clause_composes_the_template_with_the_program`);
  clippy clean.
- Live Rust book: the compound prompt plans `src/main.rs` (Listing 20-5, the
  server that reads `hello.html` and sends `Content-Length`) *and* `hello.html`
  (Listing 20-4) with every text node carrying `hello cats!`.
- A markup closing tag (`</title>`) was misread as a path (`/`); `is_path_token`
  now rejects `<`/`>` so markup is never a path. Covered by the new test.

## Boundaries

- The composition is one level. A component's phrase that itself names another
  construction (`an html page containing a form`) is a controlled recursion left
  for a measured need, not implemented here.
- The format template is a markup listing in the same book; resolving it from a
  second basis book (the HTML reference) is a later step, not this one.
- Content substitutes into every text node of a minimal template; a larger
  template with real copy would over-replace. Minimal templates only, for now.

**Falsifiers:** a format name (`html`, `json`) appears in the finder; a markup
closing tag is treated as a path; a compound request plans one file instead of
two; the server that serves HTML is outscored by the echo because the heading
window is bounded.
