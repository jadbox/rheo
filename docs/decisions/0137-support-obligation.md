# 0137 — Support is a checked obligation, not a score

**Status:** accepted (2026-11-24)

## Context

The provenance gate proves that a row's page and quote exist in the source. It
does not prove the quote says the row. A role swap passes:

```text
row:    death, patient=paul
quote:  "Namri died."
```

Paul is a known entity, the death cue is present, and the quote is on the page.
The same hole admits `Namri was not dead` and `Halleck said Namri died` as
observed deaths.

## Decision

Every profile row carries a **support obligation**:

- the quote is on its page — the existing proof;
- each role entity is named in the **cue clause**; clause boundaries are
  profile data (`clause`), not a CLI language table. A cue-initial quote
  fragment may take its role from the sentence, and a description or pronoun
  may take it from the immediately preceding same-paragraph context;
- the relation cue is not negated;
- active/passive direction is checked when the profile declares `passive`
  markers and the relation declares agent cues: a passive patient precedes the
  cue and its agent follows; an active agent precedes and its patient follows;
- future and conditional markers are separate from possibility; all are a
  `modality` failure;
- the event is asserted, not reported, conditional, future, or modal.

A row is `Supported`, `Unknown`, or `Unsupported`. A pronoun with no explicit
antecedent is `Unknown`, never guessed. An `Unsupported` row refuses the answer.
An `Unknown` row is fatal to counts, thresholds, state questions, and `first`;
a list may show it with its support status.

The support **markers are profile data** (`negation`, `reported`, `modal`,
`pronoun`, `clause`, `passive`, `future`, `conditional`), not a CLI language
table. A profile without markers checks role binding only; a
profile that declares markers checks them. The same code serves another
language by changing the profile, not the engine.

Absence is checked too. A query with no selected rows carries the admitted row
count and the rejected candidates with their gate reason. A count includes only
selected rows; an unresolved row makes the count `Unknown`. One refusal is never
turned into a zero.

## Why not a parser or an embedding

A dependency parser would improve role binding and coreference. It is a new
oracle with a new failure mode, and the current role/context rule already closes
the role-swap, negation, attribution, and modality holes on the Dune gold. The
obligation is deliberately smaller than semantic understanding: a quote can be
supported for attribution and still be irrelevant to the question.

## Falsifier

A role-swapped row passes; `did not die` counts as a death; a reported event is
`Observed`; a count includes an `Unknown` row; `none` is returned from lexical
absence alone.

## Discovery projection

`rheo-read` rows carry the same status vocabulary at a lower tier: a row with
roles checks that each role is named; a mention row checks its label; a row with
no role frame is `provenance`. `--test support` on discovery forces JSON and
fails on `unknown`; it reports provenance-only rows explicitly. Scope witnesses
are `provenance`, not `supported`.

## Limit

Discovery uses a `SupportProfile` data pack for the same markers. English ships
as `corpora/support/english.tsv`; `rheo-read --support-profile FILE|none`
overrides or disables it. Definition evidence stays provenance; the claim is
checked. A failed profile candidate is retried for the same relation and answer
slot; the retry is recorded, never hidden.
The answer certificate is profile-only; a discovery certificate must not pretend
to the profile tier. `check-answer` verifies the certificate hash, source and
profile hashes, each quote as the attested sentence or first mention, each row's
support status, and absence: the admitted row count in the certificate scope and
every rejected candidate's page/quote and reason. It does not rerun the reader.
