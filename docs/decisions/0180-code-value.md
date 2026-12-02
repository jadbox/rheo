# 0180 — A value carries its provenance: code is not prose

**Status:** implemented.

## The problem

Two real Python bodies refuse because their assigned value is a bare word
operator:

```python
is_guessed = guessed is not ty      # click/types.py:convert_type
cls_ = cls or model                 # pydantic/v1/main.py:validate_model
```

The shared `is_expression` predicate decides "code or prose" by a marker on an
operand: `include_lower and include_upper` is code (the `_`), while
`a binding and tail` is prose. A bare `cls or model` carries no marker, so the
value is read as prose and the set/let refuses. Loosening the rule would admit
`a binding and tail`; tightening it cannot see the difference.

The predicate is doing two jobs: **shape** (is this one expression?) and
**provenance** (did a code reader produce it?). Only the second is ambiguous,
and the sentence already knows the answer: a value is written as a quoted span.

## The law

**Provenance is carried, not guessed.** A value written as a quoted span is
**code**; an unquoted phrase is prose, a step, or a refusal — never a value.

The quote is carried from the clause that states it to the IR that checks it:

- `sequence::quoted` keeps the fence on a value span (it strips it only for
  identifiers, places, and guards). The effect's value is the sentence's own
  quoted span, so the projection and a human's body request read alike.
- `Expr::Code(span)` is the value: one expression, emitted verbatim. The
  block's structural check still applies (balanced, no top-level `;`); the
  prose/code marker is not asked of it.
- `code_source::is_code_expression` is the structural scan alone;
  `is_expression` keeps the marker, for an unquoted span.
- `StateStep.code` carries the same bit into the `Body` view, whose writers
  emit the value verbatim.

A `Body` view carries text, not provenance: `value_text` unfences at that
boundary, once. An unquoted value keeps the marker rule, so `a binding and
tail` still refuses.

## Why not the alternatives

- **Loosen the marker rule** to accept `ident op ident`: `cats or dogs` is a
  prose phrase that becomes code. The rule exists because the sentence alone
  cannot tell.
- **Mark it in each adapter**: three sites drift and a fourth adapter forgets.
  The clause parser is the one place that has the quote; the adapters stay
  thin.
- **A per-language list of operators / values**: the form is the same in
  Python, TypeScript, and Rust; a list would drift and miss the next operator.

## Boundary

`Code` is a provenance, not a licence: `x; y`, an unbalanced bracket, or a
statement still refuses. An early return's value (`ReturnIf`/`Return`) is still
a plain span and keeps the marker rule; extending the same bit to it is the
same law, not a new one.

## Falsifier

- `cls or model` and `guessed is not ty` read and re-emit exactly;
  `a binding and tail` still does not become a value.
- A `Code` span containing `;` refuses.
- The Rust corpus, the 8 packages, and tmpagent change only where the two
  bodies are; no prose claim is upgraded to a value.

## Measured

- click `types.py` 68/68 exact (was 67 + 1 refused); pydantic `main.py` 36/36
  (was 35 + 1 refused).
- 8 packages **5756 -> 5758 exact, 8 -> 6 refused**.
- Rust corpus **4362 -> 4373 exact, 0 wrong**: the law is not Python-only.

## Tasks

- [x] Add `Expr::Code` and carry the quote from the clause to the value.
- [x] `sequence::quoted` keeps the fence; `value_expr`/`value_text`/`value_ok`
  are the one boundary in `synth_body`.
- [x] The block's set/let/mutation validation trusts `Code` for provenance and
  keeps the structural check.
- [x] Measure: the two bodies read; corpora unchanged otherwise.
