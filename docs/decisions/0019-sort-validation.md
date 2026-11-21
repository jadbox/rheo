# 0019 — Declared-sort validation

**Status:** Accepted (R0 schema, 2026-11-21).
**Context:** Sorts were documentation labels. The parser checked predicate
declarations, arity, and alias term shape, but `pred p(ghost).` was accepted and
a constant could be used as an agent and a document without a diagnostic.

## Rule

- If a program contains any `sort` line, the predicate argument vocabulary is
  **closed**: every sort named by a `pred` argument must be declared.
- A program with no `sort` lines uses the predicate argument names as implicit
  sorts. Consistency is still checked; there is no vocabulary to close.
- A constant is used in exactly **one** sort across facts, assumptions, valids,
  rules, and queries.
- A rule variable is used in exactly **one** sort across its head and body.
- A negative body literal participates in the same variable check.
- The alias gate remains: a constant with one sort can be aliased only with a
  constant whose sort intersects (`0016-sort-aware-aliases.md`).

The check is a schema/consistency gate, not a value inventory or a type
hierarchy. There are no subsorts, constants declarations, or runtime sort tags.

## The HTML5 category/content overlap

The `<a>` entry uses `flow_content` as both a category and a content value. The
engine's sorts are labels, so the fixture models both positions with one shared
`sort value.` rather than pretending the vocabularies are disjoint. The
translator schema keeps its separate category/content sorts; that is a separate
stage.

## Evidence

`tests/sorts.rs` and the gold fixtures:

```text
$ rheo-llm tests/gold/sort-undeclared.rhl
rheo-llm: ... predicate `p` uses undeclared sort `ghost`
exit=3

$ rheo-llm tests/gold/sort-constant.rhl
rheo-llm: ... constant `bob` is used as sorts: agent, document
exit=3

$ rheo-llm tests/gold/sort-variable.rhl
rheo-llm: ... variable `?x` is used as sorts: agent, document
exit=3

$ rheo-llm tests/gold/sort-valid.rhl --stats
facts: 2 (observed 2, inferred 0, predicted 0)
p(bob)  [observed @src("a")]
```

The test also checks the implicit mode: `pred p(agent)` with no `sort` line
parses; the same program with `p(agent)` and `q(document)` using `bob` in both
positions is refused by the constant check.

## Boundaries

- The `.rheom` snapshot does not store `sort`/`pred` declarations; sort
  validation is a source-parse gate, not a certificate check.
- No constant membership inventory, subsort lattice, or runtime type tags.
- Queries are included in the constant consistency check; a bad query is a
  type error, not an alias invalidation (the alias gate excludes queries).

## Falsifiers

- An undeclared predicate sort accepted when a sort vocabulary is present.
- A constant or variable used in two sorts accepted.
- A valid same-sort program rejected.
- A no-sort program with a cross-sort constant accepted.

## Consequences

- R0 declared-sort validation is met.
- Remaining small R0 items: quoted constants with escapes, line numbers for
  schema errors, the gold fixture set, and parser-refusal coverage.
- R3.2b remains measured and deferred; the Dzogchen corpus remains parked.
