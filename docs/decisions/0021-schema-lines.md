# 0021 — Source-line tracking for schema errors

**Status:** Accepted (R0 parser, 2026-11-21).
**Context:** Syntax errors carried a line; schema errors were reported at
`line 0`. A bad predicate, arity, sort, or unsafe negation did not tell the
author where to look.

## Rule

The parser records the physical source line on:

- `PredDecl`, `Fact`, `ValidFact`, `Alias`, and `Rule`;
- queries via `Program::query_lines`, parallel to `Program::queries`.

Validation uses the line of the clause that owns the error:

- undeclared predicate, arity, groundness: the fact/assumption/valid/rule/query
  line;
- undeclared predicate sort: the `pred` line;
- unsafe negation, missing positive body, head range restriction: the rule line;
- inverted valid interval: the `valid` line;
- constant sort conflict: the first source line where the constant occurs;
- variable sort conflict: the rule line;
- alias sort crossing: the alias line.

Lines are 1-based physical lines, including comments and blank lines.

## Evidence

`tests/schema_lines.rs` and the `tests/gold/schema-line-*.rhl` fixtures:

```text
$ rheo-llm tests/gold/schema-line-predicate.rhl
rheo-llm: ... line 4: fact uses undeclared predicate `nope`
$ rheo-llm tests/gold/schema-line-sort.rhl
rheo-llm: ... line 3: predicate `p` uses undeclared sort `ghost`
$ rheo-llm tests/gold/schema-line-arity.rhl
rheo-llm: ... line 4: fact `p` has arity 2, expected 1
$ rheo-llm tests/gold/schema-line-negation.rhl
rheo-llm: ... line 8: negative body variable `?y` is not bound by a positive literal
```

The test asserts both `ParseError::line` and the rendered `line N:` prefix.

## Boundary

- `.rheom` snapshots have no source lines; line tracking is a source-parse
  diagnostic, not a certificate field.
- A line is physical, not a clause ordinal; comments and blank lines count.
- Schema errors that aggregate multiple sites use the first site or the owning
  rule.

## Falsifiers

- A schema error reported at line 0.
- A line shifted by a comment or blank line.
- An arity or undeclared-predicate error citing the wrong clause.
- A constant sort conflict citing a line that does not contain the constant.

## Consequences

- R0 schema-error line numbers are met.
- R0 is met; parser-refusal coverage is recorded in `0023`.
- R3.2b was measured here; `0024` later implements it for monotone assumptions. The Dzogchen corpus remains parked.
