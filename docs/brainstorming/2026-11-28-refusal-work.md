# 2026-11-28 — How should the remaining prose↔code refusals be worked?

## Question

Should the next work be another per-bucket reader law, or a fix to the class
that produces the refusals — and if the latter, which class?

## Evidence

```text
scoped round-trip exact 2553 / ~5000 · explain 89 · spec 63 · synth 163
landed this stretch: guarded match arms +33 · unit bodies +3 ·
                     template-fragment enumeration (explain 110→94)
rejected by measurement this stretch: conditional form (10 attempts, decision
  0144), map element type (6), if-let guard, single-control path, chain
  ownership, guarded append
rejected by reading code: unclosed-block mask hypothesis (matching already
  masks); prefix-sentence projection (projects, to the value form)

the "unclosed block" refusal now prints its fragment:
    unclosed block: "        || token.co"
that is the middle of a condition, not a block. A caller is slicing the body at
an offset computed on another string.
```

## Constraints

- no second algebra, no second execution model;
- refusals stay named and attributable;
- every change measured on the scoped corpus, wrong = 0, green gate;
- no abstraction without a consumer (the consumer here is the editor verb).

## Voices

### Carmack

Stop. Ten attempts on one seam is a design smell, not bad luck. The pattern in
every loss is the same: a law is applied to a *fragment* whose origin was lost,
so the fix is based on the wrong substring. The smallest measurable step is to
make the reader carry its origin: one body string, ranges into it, never a
re-sliced copy. Then "unclosed block" cannot happen and the bucket shrinks by
construction. The second smallest step is to key the histogram by the *law that
declined*, not by the error message — 89 explain refusals are currently five
messages, and the messages lie.

Cost: one refactor of the reader's slicing, a day; falsifier: the same refusal
disappears without a new law.

### Hiley

The body is the whole; a clause is a projection. Every loss this session came
from treating a projection as if it were the whole — the sentence as the only
channel for form, the fragment as the block, the bucket as the shape. The
question is not "which law is missing" but "what is the whole the law projects
from". Here the whole is the function body plus its offsets. Fix the projection
(origin-preserving slices), and several "laws" dissolve. What is lost in a
message-keyed histogram is precisely the relation between a refusal and the
place it came from.

### Data

The claim "a caller slices wrongly" is supported by one printed fragment. That
is evidence for one function, not for the class. To accept the class, count:
how many explain refusals print a fragment that does not start at a statement
boundary? If most do, the class is real; if one does, fix that caller. The
evidence must be counted, not narrated. Also: the bucket counts themselves are
unverified against the law that produced them; the trace records successes
only.

## Dialectic

They agree: the histogram is measuring the wrong thing, and the next move is an
instrument, not a law. They disagree on scope: Carmack wants the refactor now;
Data wants the count first; Hiley says the count *is* the instrument (origin +
producer per refusal).

## Decision

Measure first, then refactor:
1. trace every explain refusal with (law, origin, fragment head);
2. count refusals whose fragment does not begin at a statement boundary;
3. if the class is confirmed, make the reader origin-preserving; else fix the
   named caller;
4. only then return to the loop-as-tail and the deferred conditional form.

## Tasks

- [ ] `RHEO_READ_TRACE=failures` prints law, byte origin, and fragment head for
      every refusal the reader returns.
- [ ] count origin-misaligned refusals; record the number in `tasks.md`.
- [ ] if > 1/3, refactor slices to ranges over one body; else fix the caller.
- [ ] re-measure scoped exact, wrong, gate.

## Falsifier

If the count shows fewer than a third of explain refusals have a misaligned
origin, the class is not real and the next work is per-shape laws after all.
