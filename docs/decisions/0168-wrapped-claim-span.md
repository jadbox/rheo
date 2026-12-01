# 0168 — A wrapped claim is cited at its seam

**Status:** proposed (2026-12-01). No code. Amends the prose paragraph at
`docs/whitepaper.md:622-634` (“the span is its first line”).

## Context

`README.md:673-675`, one sentence, one claim:

```
A 20-prompt blind
Rust definition gold is **20/20 (1.00)**, 0 false after the sentence-boundary,
```

The reader assembles the paragraph (`query/prose.rs:130-158`), projects the
claim, then refuses it: the subject crosses a line break and a `Span` holds one
line (`:196-206`, reason `subject spans lines`). The claim is real; the refusal
is not.

Measured on the 40-doc gold (`manifest.tsv`, 1795 claims, 2221 skips), probe:
`query/prose.rs` copied verbatim with the guard at `:196-206` deleted; the
baseline reproduced 1795 claims, so the fork differs in one branch.

| | |
| --- | --- |
| sentences refused for a wrapped subject | **463** (21% of skips) |
| become claims with the guard removed | **463** |
| reconstructible by joining consecutive lines with one space | **463** |
| subject on 2 lines / 3+ lines | 412 / 51 |
| subject tail, relation, and object head on one line | **440** |
| split: object head 1 / 2 / 3 lines below the subject tail | 11 / 3 / 1 |
| split: subject tail one line above the relation | 8 |
| shipped claims already occupying >1 line | **1168** |
| shipped claims citing a line without their object | **193** |

The last row is the defect under the defect: one claim in nine already points a
reader at a line that does not hold its value. The log's `186` is a different
gold state; this gold yields 463.

## Decision

A claim is a sentence; the layout is not the claim. That law already holds
(`Paragraph::push` joins a wrap with one space) — 1168 shipped claims wrap. What
is missing is the citation.

- **The span is the seam line:** the one line on which the subject's last word,
  the relation, and the object's head all occur. A one-line claim's seam is its
  own line, so nothing moves for it. `Span { source, line }` is unchanged.
- **A wrap before the seam is layout.** The subject may run up the lines above
  it; the object may run down the lines below it. The claim’s text is the
  canonical sentence and renders itself, unchanged.
- **A wrap across the seam refuses,** by name: `the claim's seam spans lines`.
  No single line then cites the claim, and `Span` holds one.
- The reader proves the wrap, it does not assume it: joining the sentence's
  lines with one space and trimming reproduces `spec.claim`.

For `README.md` the seam is **674** (subject tail `gold`, `is`, object head
`**20/20`); the cited line holds the value, and the subject's head is on 673.

The anchor is the seam, not “the value”. `20/20` is a quantity inside the
object; finding it is the numeric adapter's work, and a claim law that looks for
a number is a table in the engine. The seam is syntactic, and in the gold's
quantity claims the object head *is* the quantity, so the citation lands on the
number anyway.

## Losers

- **(a) `Span` gains a line range.** `Span` is an attribution line, not a text
  extent: the code path cites a forty-line body by its `fn` line, and `line` is
  the discourse order key — two ranges (`673-677`, `674-678`) overlap and the
  order stops being total. Worse, a disagreement proof is a pair of spans
  (`Disagreement { low, high }`): a range wide enough to hold a wrapped subject
  can hold both sides' quantities, and the pair no longer checks the cited
  lines. 37 `Span { source, line }` literals and every `span.line` reader buy a
  weaker citation.
- **(b) Attach to the line of the value.** Adopted *as the seam*, rejected as
  stated: the law would have to know which token is the value, and the anchor
  would move per adapter. The seam names the same line without a number table.
- **(c) A `reflowed` claim state.** A state is a second ledger, and the claim's
  truth does not depend on the layout: a wrapped claim contradicts a one-line
  claim verbatim. Count `wrapped` as a sub-count of render-exact, as the code
  corpus counts `reflowed` — a count, not a kind.
- **(d) Keep the skip.** 463 real claims lost, 21% of all skips, including the
  `20/20` claim; the seam reads 440 of them and refuses 23 by name. Silent loss
  is not soundness.

## What is checkable

For every claim: `render_prose(spec) == spec.claim`; the file's line
`span.line` contains, in order, the subject's last word, the relation, and the
object's first token; joining the file's lines from the sentence's first line to
its last, one space, trimmed, equals `spec.claim`. A sentence whose lines are
not consecutive in one paragraph is not a sentence.

`subject_on_line` becomes `binding_on_line` (`prose_half.rs:111-118,131`): the
cited line holds the three pieces above, and the whole subject occurs on the
cited lines of its sentence. It stays `== claims`.

## Falsifier

- `README.md:673-677` reads one claim, span 674, render exact; the cited line
  holds `gold`, `is`, `**20/20`.
- The 23 split seams refuse by name with their line; no claim is emitted.
- The 1795 shipped claims stay render-exact; 193 spans move onto their value;
  the gold reaches 2235 and never falls.
- A span moved one line off its seam fails the check.
- The `46/46` one-line claim is untouched.

## Boundary

`rheo-read/src/query/prose.rs::flush`: the guard becomes the seam test and
`span(label, seam)` replaces `span(label, line)`; `prose_half.rs`'s subject
assertion becomes the seam assertion. No `Span` change, no numeric adapter
change, no new claim kind. The whitepaper sentence “the span is its first line”
becomes “the span is the line that carries the claim's seam”.

## Measured after implementation (2026-12-01)

The seam is implemented in `crates/rheo-read/src/query/prose.rs` (`seam_line`).
On the 40-doc gold the reader now yields **2040 claims** (1795 + 463 − 218),
render-exact, and 1976 skips. The seam refusal is `the claim's seam spans
lines`: **218** claims.

The earlier probe's 23 counted split seams **within the 463 wrapped-subject
set**. It did not measure the 1795 existing claims, and ~195 of those have a
split seam of their own: the relation ends one line and the object's head
starts the next, or the subject's tail ends a line and the relation starts the
next. Under the strict seam they refuse rather than move.

So the falsifier "the 1795 stay render-exact" is **not met** by the strict
seam: the total rises (2040) but 218 existing citations are lost.

**Resolved: (b), a split seam cites the object head's line.** The citation
points at the value; the subject tail and relation sit on the line(s) above,
and `Effect.form = "split"` says so. The strict-seam refusal is the loser: it
fails the falsifier and loses 218 real claims for a citation that is already
checkable at the value.

Measured after the resolution: **2258 claims** (1795 + 463 — every wrapped
subject and every existing claim), 0 seam refusals, 1758 skips; all render-exact
and binding-on-line. The invariant is: the cited line holds the object head
always, and for a whole seam also the subject tail and the relation.

