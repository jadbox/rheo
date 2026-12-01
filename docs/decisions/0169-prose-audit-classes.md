# 0169 — The prose audit compares claims, not only quantities

**Status:** implemented (2026-12-01). One open limit, named below with its
measurement.

## Context

`rheo audit <doc>` ran `plugin_lp::prose::audit` alone, so it only compared
numbers. A document asserting `The gate is the 54-file scan.` and `The gate is
not the 54-file scan.` reported `0 findings`, exit 0. The consistency query
(`consistency::check`) already compared explicit positive/negative pairs,
temporal conflicts, and contrasts, but only `weed`/`consistency` used it.

Wiring the law in exposed three reader defects on the first probe, all
false-positive producers:

1. `# Gate` over `The suite is not the 54-file scan.` produced a contradiction
   between two unrelated sentences: a heading was read as a claim and donated
   its label as the document topic, so the subject `suite` bound to `gate`.
2. The description string was re-derived from `subject_span` while
   `descriptive_subject` judged it with `structural_span`, producing the clause
   `suite is not the 54` for `the suite`; a later bind adopted the clause as a
   subject.
3. A fenced worked example (`Every response is compressed.` / `No response is
   compressed.` inside a ```` ```text ```` block) read as the author asserting
   both.

## Decision

- `audit` reports the consistency classes beside the numeric findings, each
  with both spans cited and flattened to one line. A pair exits 2; a temporal
  conflict, a contrast, or an unrun class exits 1.
- A class the declared lexicon cannot run is **named as skipped**, never
  counted as consistent.
- One law, two surfaces: the per-file report and the directory summary share
  `claim_classes`, so they cannot disagree.
- **A heading is a label, not a mention.** A heading sentence contributes no
  subject, title, or object name to the document topic.
- **A description's string is the span that decided it**, and a clause is never
  an entity.
- **A fence is data, not voice.** `reader::fenced_ranges` drops every span
  inside a fenced block before any claim law sees it; one rule, no per-reader
  copy.

## Measured

- 40-doc prose gold: 2258 claims, render-exact, binding-on-line — unchanged.
- Corpus: 4259 / 0 after the reader change (4263 with the new CLI golds).
- 258 real repository documents: pair findings 2 → 1 (the fence case closed);
  exit 2 on 3 documents (1 pair, 2 pre-existing numeric `and`-join dimension
  errors); exit 1 on 1 (a contrast); exit 0 on 253.
- Temporal conflicts and contrasts never fired on those documents, so exit 1
  remains unproven on real prose.

## Open limit

The remaining pair is a **revision, not a contradiction**:
`docs/archive/tasks-2026-11-29.md` states `The family is 6 derived, 2
templated` at gate 1285 and `5 derived` at gate 1284. The functional-relation
branch pairs two positive values when neither carries a year.

Two candidate laws were tried and both broke a real gold:

- **Require a shared year** (`first.year == second.year`): the two-source gold
  loses `capital-values` (Sydney/Canberra) and `strlen-return-type` (prose vs
  code), both genuine contradictions with no year. Reverted.
- **Require different sources**: every gold case bundles its two sources in one
  document text, so source identity is not available to the law. Not tried.

Solved (2026-12-01): `Inconsistency` carries `revision: bool`. The polarity
branch and the complementary-state branch are denials; two values of one
property (`The family is 6 derived` / `5 derived`) are revisions. The CLI
reports a revision as a note (exit 1) and a denial as a contradiction (exit 2);
the query's verdict is unchanged, so the two-source gold still asserts `no:`.
The status log that was the measured defect now exits 1, labelled `revision`.

## Falsifier

`crates/rheo-cli/tests/prose_audit_classes.rs`: a pair contradicts with both
spans, a clean document exits 0, a negation of another subject does not pair, a
fenced example is not asserted, a wrapped pair is cited on one line. A future
change that makes `audit` silent on `X is Y` / `X is not Y` fails the first.
