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
6. **Whole and part are separated by grammar, not a noun list.** A request may
   name several constructions — `... a web server that creates a function called
   bob()`. A `make`/`create`/`write`/`build a …` clause refines the deliverable
   (the last such clause is the most specific kind); a `creates`/`defines`/
   `declares a …` relative names a part and is not a candidate for the whole.
   rheo carries no artifact-kind list, so a function, a lambda, or a macro named
   in any language is a part by its clause. A language as an adjective (`a rust
   program`) carries no artifact word; the request falls back to the book's first
   listing.
7. **A construction request is any `make a <phrase>`.** `code_request` no longer
   requires the words `file`/`program`: a `make`/`create`/`write`/`build a …`
   that names no folder or directory resolves against the book or refuses. A
   quoted code body (`'fn main() {}'`), a literal file, and a folder are their
   own clauses; `needs_evidence` asks those same detectors, so a code noun that
   shares a word (`creates a function called bob()`) still cites a book.

## Measurement

- `plugin-bash` 22 tests (added `a_nested_part_does_not_outrank_the_deliverable`
  and routing/evidence cases); clippy clean; strict gate 136 suites green.
- Live Rust book: the compound prompt plans `src/main.rs` (Listing 20-5, the
  server that reads `hello.html` and sends `Content-Length`) *and* `hello.html`
  (Listing 20-4) with every text node carrying `hello cats!`. A nested part
  (`creates a function called bob()`) does not outrank the server: it is a
  definition clause, not a construction clause — `web server` alone is the
  deliverable. This holds for both the named (`called bob()`) and unnamed
  (`creates a function`) phrasing.
- `make a program in Rust that prints 'hi'` falls back to the document's first
  listing (the hello-world) and substitutes `hi`; `make a web server in Rust`
  (no `program`) now routes to the code path instead of the query path.
- A markup closing tag (`</title>`) was misread as a path (`/`); `is_path_token`
  now rejects `<`/`>` so markup is never a path.

## Boundaries

- **Parts are resolved, not yet composed.** A `creates a function called bob()`
  is recognized and does not outrank the deliverable, but its synthesis needs the
  book's function shape, the bound name, and — because the Rust book bundles
  functions with `main` — a multi-listing merge. That merge (the book's own
  incremental listings: a complete `main` plus a later handler) is the next
  stratum, together with package dependency steps (a preliminary `Cargo.toml` /
  `bun add` / `go get` when the listing imports a package). Both resolve and
  compose by the same law; neither is folded into the default path yet.
- The format template is a markup listing in the same book; resolving it from a
  second basis book (the HTML reference) is a later step.
- Content substitutes into every text node of a minimal template; a larger
  template with real copy would over-replace. Minimal templates only, for now.

**Falsifiers:** a format name (`html`, `json`) or an artifact-kind noun appears in
the finder; a markup closing tag is treated as a path; a compound request plans
one file instead of two; a nested part outranks the deliverable; `make a web
server` without the word `program` misroutes to the query path.
