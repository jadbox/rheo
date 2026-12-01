# 0145 — Measure the round trip on the code the reader saw

**Status:** accepted, 2026-11-28.

## Question

Should the scoped corpus compare a re-emitted body against the raw source,
comments included, or against `strip_comments(source)`?

## Evidence

```text
not-exact sample, 40 windows, after the block-terminator fix:
  comment in the source window, absent from the made window   31
  compound assignment (src `hash ^= v`, made `hash = hash ^ v`) 7
  other (value if/else, terminator)                            2

explain_function strips comments before any law and documents it:
  "A line comment is not code: it is skipped before parsing and never quoted."
```

Every comment-bearing body was therefore impossible to reproduce by
construction: the sentence has no channel for a comment, so no emitter can
restore one. The corpus was measuring a fidelity the design does not claim.

## Constraints

- The exclusion must stay visible, not silent: a count is printed.
- Comments must still be stripped by the reader, never reinterpreted.
- The gate stays `wrong == 0`, full probes included.

## Decision

Compare against `strip_comments(body)`. Print `comment-bearing bodies: N` in
the summary so the excluded population is never hidden. Keep the 40-window
first-difference sampler (`RHEO_SAMPLE_NOT_EXACT=1`) as the classifier for
what remains.

## Measured

```text
scoped exact     2872 -> 3164   (+292)
full exact       2883 -> 3172
inconclusive      467 -> 175
comment-bearing                   319
wrong                               0
gate                             green
```

## Loser

Raw-text comparison. It looked stricter but measured an information channel
the reader deliberately discards; it priced 319 bodies as failures for a
property the design refuses to carry.

## Falsifier

If a comment ever changes the emitted body (a doc comment consumed as a
clause, a comment inside a literal stripped), the exclusion is hiding a real
defect and must be reverted. `strip_comments` respecting string and char
literals is the guard (test `char_mask_tests`).

## Next

Classify the remainder by trivia vs shape. Trivia already found: compound
assignment (one law, both emitters, +79 exact). Shape remains: the value
`if`/`else` tail (decision 0144).
