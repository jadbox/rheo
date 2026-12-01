# 0165 — A quote is a dialect fact; an attested span is not re-lexed

**Status:** implemented (2026-12-01). The law is lexical, not a dialect
parameter: a lifetime's signal is local.

## Context

`declarations.push('font-style: italic;')` was refused: the shared scan read the
`'` through `closes_char` (a one-character literal) and then a lifetime rule,
so the `;` inside the string ended the expression. In TypeScript a
single-quoted run is a string; in Rust `'a` is a lifetime. The same bytes are
two languages.

## Decision

A lifetime's signal is **local**: `'ident` is followed by a type continuation
— space, `>`, `,`, `)`, `]`, `}`, `:`, `+` — or the end of the text. It never
scans across code to a later quote: `&'a str` is followed by a space, while
`'font-style` is followed by `-`. So `opens_single_quote` decides:

- a char literal or an empty string (`'a'`) opens a quote;
- `'ident` followed by a type continuation is a lifetime, left as code;
- any other `'ident` (followed by `-`, `.`, `(`, `[`, `{`, `!/?`, `=`, `;`) is
  a string when a closing `'` occurs on the line; the run is masked as data.

This is one lexical law, not a language table: the same predicate serves
`is_expression` and `code_mask`.

## Losers

- **A dialect parameter through every `is_expression` call**: correct but
  viral; it makes the shared law carry a language for a local ambiguity.
- **An attested span**: the reader marking its own operands as trusted is a
  provenance change; the failing case is decided by the quote's next char, so
  the larger change is not needed.
- **Masking single-quoted strings in the adapter**: local, but the masked text
  is not what the sentence says, and the writer must restore a spelling the IR
  no longer carries.
- **A closed run of any content**: misreads `&'a str` when the lifetime is
  followed by a space.

## Limits

A single-quoted string whose first word ends at a space and whose mark appears
later (`'hello world; bye'`) is still read as a lifetime followed by code; a
real fixture would name it. `'a'` and `'a` are unchanged.

## Falsifier

`tmpagent/real-ts/syntaxHighlighter.ts` is **17/17 byte-exact** (was 16/17);
the Rust corpus stays **4256 / 0**; a Rust closure with `&'a str` and a later
char literal still reads. A lifetime whose immediate follower is a space is
never a string; a string whose follower is `-`, `.`, or `;` is.
