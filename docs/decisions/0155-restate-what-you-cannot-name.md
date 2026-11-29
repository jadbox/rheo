# 0155 — A statement the adapter cannot name is restated, never refused

**Status:** accepted. 2026-11-29.

## Question

Does every statement shape need a clause of its own, or is verbatim
restatement the general fallback?

## Evidence

Adding a `for` production and a two-arm branch raised exact matches from 87
to 89 and, at the same time, refusals from 38 to 48: twenty-one functions that
had been read as restated statements (`then `for (…) { … }``) were now parsed
by the new production, failed it, and were refused. A per-function diff of the
188-function scan showed the swap precisely (21 lost, 10 gained).

The bucket counts had been hiding it: exact and refused both move when a body
crosses between classes, and only a per-function diff shows which.

## Decision

Every production is tried; if it fails, the whole statement is restated from
its span (`then `X``), which the block IR already carries as `Stmt::Store` and
the writer emits verbatim. A refusal is reserved for a statement that is not
restatable — not a control statement, not terminated, not an expression.

A loop or a branch that parses becomes a clause (`for each … [ … ]`,
`when c [ … ]; otherwise [ … ]`) so it composes; one that does not becomes a
quote. The adapter never invents a clause it cannot justify.

## Measured

```text
TS/JS scan (17 files, 188 functions)   87 -> 95 exact · 38 -> 25 refused
  per-function diff                    2 lost, 10 gained
Rust corpus                            3397 fast · wrong 0
dogfood (paths + csv, 13 functions)    13 of 13 bodies regenerate, tests pass
```

The two lost functions are in one file (`cli.mjs`), both long control-flow
bodies that now fail a production instead of being quoted whole; recorded,
not hidden.

## Losers

- `else if` chains: restated whole, not given a clause. A chain is a value
  law in Rust (an early-return chain), but as a statement it has no arm pair.
- `try`/`catch`: restated, and a restated `try` absorbs its handlers so the
  statement is not split at `catch`.

## Falsifier

A restated multi-line statement emitted at the wrong indentation, or a quoted
body whose span cannot be recovered. Both would show as a wrong body rather
than a form miss; the corpus reports `wrong=0`.
