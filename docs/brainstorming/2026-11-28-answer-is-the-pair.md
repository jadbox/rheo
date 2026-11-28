# Next law: an answer is the pair, not the first witness

Status: implemented 2026-11-28. The answer path collects the first asserted
and the first denied witness of one pair and returns both rows with a
contradicted note; a Markdown heading is its own sentence (reader.rs), so it no
longer hides the pair in its section.

## What the prose half does now

```text
$ rheo ask claims.txt "does the document contradict itself?"
1 inconsistency(ies) in 1 attested claims
  - p1 "Every response is compressed." contradicts p1 "No response is compressed."

$ rheo ask claims.txt "is every response cached?"
unknown: no attested claim that `every response is cached`

$ rheo ask claims.txt "is every response compressed?"
passages: every
  - every — p1 — "Every response is compressed."
note: yes: the document asserts `every response is compressed`
```

The third answer is the defect. The document asserts the claim **and** denies
it; `yes` is a half-truth. A contradiction is not a feature of the
consistency question alone — it is a fact about the answer.

## The law

When a question asks `is A B?`, collect the first **asserted** and the first
**denied** witness of the same `A is B` pair. If both exist, the answer is the
pair:

```text
contradicted: p1 asserts and p1 denies `every response is compressed`
  - p1 "Every response is compressed."
  - p1 "No response is compressed."
```

One witness keeps today's `yes` / `no`. None keeps `unknown`.

## Why it belongs in the answer, not in a flag

`Observed` never upgrades and inference is labelled: two conflicting
observations are two rows, not a score. Reporting only the first is exactly
the atomism the project refuses — one claim does not outrank another because
it appeared earlier in the document.

## Falsifiers

- A document with one side only must still answer `yes` or `no`.
- The same sentence matching twice (copula and projection) must not look like
  a pair; the pair is positive against negative.
- A negated *subject* (`No response …`) must pair; a negated *object*
  (`… is not compressed`) must pair too — both already parse to polarity.

## The heading gap

```text
Every response is compressed.
No response is compressed.            → contradiction found

# Policy
Every response is compressed.
No response is compressed.            → none
```

A Markdown heading between the claims suppresses the pair. The heading is a
section scope, and the two facts land in different scopes. Either the scope of
a heading is the section (both claims inside it) or scope is not part of the
pair test; the first is the honest reading.
