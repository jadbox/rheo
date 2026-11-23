# 0102 — Procedural how-to questions as cited passages

**Status:** Accepted (2026-11-22, measured).
**Context:** A procedural question (`How do I create a file with "hello cat" in bash?`)
used to fall through `classify` into `Shape::Intersection`, which compiles a
narrative `<agent> <verb> <patient>` event query and refused with
`unknown: no attested create event for bash`. A manual or textbook rarely encodes
an instruction as a named-entity event; it writes prose and code examples.

## Law

`classify` recognizes closed-class procedural prefixes (`how do/can/should/could/would i/we/you `,
`how to `) as `Shape::HowTo` (never `How many`, `How long/wide/...`, or
`How did <entity> ...`), and exempts them from foreign-entity rejection just
like `what is` and `what does ... say about`.

1. **Quoted payloads are checked, never assumed.** Quoted substrings in the
   prompt (`"hello cat"`, `"cat >"`) are checked against the scoped pages.
   - An **attested** quote is matched directly as an exact passage first.
   - An **unattested** quote (`"hello cat"`) is stripped together with its
     introducer preposition (`with`, `containing`, `called`, `named`, `like`,
     `for`) from the search phrase and reported explicitly in `notes`
     (`quoted \`hello cat\` is not attested in the document`).
2. **Exact structural candidates, zero BM25.** Trailing bare context
   (`in bash`, `on linux`, `using git` without an article) becomes a secondary
   candidate after the full phrase, so `create a file in bash` falls back to
   `create a file` while `store data in a file` keeps `a file`.
3. **Three ordered exact filters** (within `--chapter` / `--pages` / question
   scope, skipping TOC/index lines):
   - Exact attested quote substring.
   - Article-flexible contiguous phrase (`a` / `an` / `the` normalized, so
     `create a file` matches both `create a file` and `create the file`).
   - Same-sentence conjunction of all non-stopword content tokens (by surface
     or `wordnet.inflected_lemma`, minimum two content tokens; only when the
     higher tiers are empty).
4. **Honesty label.** Answers emit `Verdict::Passages` (carrying `src:p…`
   proofs) with `note: passages, not a procedure`. Unattested topics (`How do I
   fly to Mars?`) return `unknown`.

`READER_VERSION` bumped from 18 to 19.

## Measurement

| query / book | result |
|---|---|
| `Learning the bash Shell` — `How do I create a file with "hello cat" in bash?` | `p254`, `p537` (`cat > $msgfile`), `p638`; notes `passages, not a procedure` and `quoted hello cat is not attested in the document` |
| `Learning the bash Shell` — `How do I use "cat >" in bash?` | `p433`, `p434`, `p436`, `p437`, `p537` (`cat >`) |
| `Learning the bash Shell` — `How do I redirect output to a file in bash?` | `p76`, `p82`, `p258`, `p561`, `p787` |
| `Learning the bash Shell` — `How do I fly to Mars?` | `unknown: no attested passage for \`fly to mars\`` |
| `HTML5 Cookbook` — `How do I use canvas?` | `p134`, `p194`, `p198`, `p217` |
| `Rust Book` — `How do I create a vector?` | `p187`, `p188`, `p191`, `p466`, `p586` |
| `Carpentry for Boys` — `How do I cut a tenon?` | `p36`, `p73`, `p234` |
| `rheo-read/tests/query.rs` (`how_to_questions_return_cited_passages_or_abstain`) | passes: quoted unattested, quoted attested, content fallback, unknown, scoped |
| workspace suite | **425 tests**, strict-green, 0 clippy warnings |
| daily / agent trials | 25/25; 36/36 citations, 0 false confirmations |

## Boundary and falsifiers

- No BM25, TF-IDF, partial-keyword matching, or synthesized commands: every
  returned row is an attested sentence on a cited page with a `src:p…` proof.
- `How did Stilgar kill Agarves?`, `How many ...`, and `How long ...` stay on
  their existing event/aggregate/measurement paths.

**Falsifiers:** an unattested topic returns a passage; an unattested quoted
payload is silently dropped without a note; `How did X verb Y` or `How many` is
captured by `Shape::HowTo`; a passage lacks a `src:p…` proof.

## Losers

- **Falling through to `Shape::Intersection`.** Turns a how-to question into a
  bogus entity-role query (`no attested create event for bash`).
- **BM25 / partial-token ranking.** Violates `0007` and returns noisy sentences
  when only one word matches.
- **Synthesizing commands not in the book.** Breaks provenance and invites
  confabulation.

## Sources

- `rheo-read/src/query/mod.rs` (`Shape::HowTo`, `strip_how_to_prefix`, `how_to`,
  `extract_quotes`, `remove_quote_tokens`, `strip_trailing_context`,
  `how_to_exact_substring`, `how_to_article_phrase`, `how_to_all_content`).
- `rheo-read/src/bin/rheo-read.rs` (`READER_VERSION = 19`).
- `src/bin/rheo-llm/ask.rs` (`asks_how_to`).
- `rheo-read/tests/query.rs` (`how_to_questions_return_cited_passages_or_abstain`).
