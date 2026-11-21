# 0020 — Quoted constants with escapes

**Status:** Accepted (R0 parser, 2026-11-21).
**Context:** Quoted constants were accepted only by stripping the outer quotes.
Escaped quotes broke `split_top_level`, atom keys joined raw arguments, and the
`.rheom` reader split fields on whitespace, so `"Ada Lovelace"` could not
round-trip.

## Rule

A constant may be a double-quoted string with these escapes:

- `\\` backslash
- `\"` quote
- `\n` newline
- `\r` carriage return
- `\t` tab

An unterminated quote, an unknown escape, an empty quoted constant, or trailing
text after the closing quote is a parse error. A quoted constant is one term in
an atom, one alias term, and one query argument.

Canonical keys quote every constant that is not a plain identifier, escaping
the same characters. `"Ada Lovelace"` is `"Ada Lovelace"` in a key; `"bob"` is
`bob`, the same constant as a bare `bob`. A comma, quote, or parenthesis in a
constant therefore cannot make a key ambiguous.

The `.rheom` line tokenizer keeps a quoted atom together across spaces and
parentheses; alias terms are written with the same key encoding. The quoted span
parser uses the same escape rules.

## Evidence

`tests/quoted.rs` and the gold fixtures:

```text
tests/gold/quoted-valid.rhl
  lives("Ada Lovelace", "New York")
  lives("O'Reilly", "St. John's")
  lives("back\\slash", "quote\"inside")
  known(?p) :- lives(?p, "New York")

tests/gold/quoted-unterminated.rhl -> unterminated quoted constant
tests/gold/quoted-escape.rhl       -> invalid escape `\q`
tests/gold/quoted-empty.rhl        -> quoted constant is empty
```

The valid knowledge round-trips through `.rheom` with equal state, pointwise,
and proof hashes. A quoted alias merges `"Ada Lovelace"` with `"Ada L."` and
`merged_terms = 1`.

## Falsifiers

- An ambiguous atom key (a comma in a constant splits an argument).
- An invalid escape, unterminated quote, or empty constant accepted.
- A quoted atom or alias failing the `.rheom` round-trip.
- A quoted constant with spaces split into two fields.

## Boundary

- Double quotes only; no single-quoted constants.
- No `\u{...}` or other escape forms; the allowed set is fixed.
- Literal newlines are not part of a line-oriented `.rhl` constant; use `\n`.
- Predicates, sorts, and variables remain bare identifiers.

## Consequences

- R0 quoted constants are met.
- Remaining small R0 items: line numbers for schema errors, the gold fixture
  set, and parser-refusal coverage.
- R3.2b remains measured and deferred; the Dzogchen corpus remains parked.
