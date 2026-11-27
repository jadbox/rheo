# 0140 — One reader, one answer path

**Status:** Proposed (2026-11-27).
**Context:** Dogfooding the repository's own documents found the CLI answers the
same text differently depending on the route. A profiled `.md` goes to the CLI
profile plan; the same bytes as `.txt` go to the reader's discovery path. Only
the reader has the comparison, copula, polar, contrast, and consistency folds.

```
rheo ask docs/plan-undo.md  "does undo require a clean repository?"
  unknown: no attested clean event

rheo ask plan-undo.txt      "does undo require a clean repository?"
  - undo — "… but undo must not require a clean repository."
  note: no: the document denies `undo requires a clean repository`
```

This is a Cartesian split: two matchers over one document. The profile plan is
not wrong for what it owns (events, roles, scopes), but it is a second answer
engine for shapes the reader already owns, so every new prose law must be
written twice or silently diverge.

## Decision

1. **The reader is the answer path.** The profile plan is a projection over the
   reader, not a second matcher: it adds profile events, roles, and scopes as
   refinements of the reader's ledger, and it asks the reader for the shapes the
   reader owns.
2. **Reader-owned shapes answer first.** Copula, polar, comparison, definition,
   contrast, and consistency questions are answered by
   `query::reply_with_plugins` before `parse_plan` runs. The profile plan runs
   only when the reader abstains (`Unknown`) or the question needs a profile
   relation, role, or scope.
3. **Disagreement is a bug.** Where both paths can answer, a fixture requires
   the same verdict and the same citation. A mismatch is a failed gate, not two
   acceptable styles.
4. **No second grammar.** A shape added to the reader must not be re-implemented
   in `rheo-cli`; the CLI may format an answer, not decide one.

## Migration

1. In `ask_one`, after the document is loaded and before `parse_plan`, call the
   reader for the reader-owned shapes with the profile's support tier. If the
   result is not `Unknown`, print it and stop.
2. Keep `parse_plan` for `--as-of`, page scopes, profile relations, and role
   queries; those are the plan's real consumer.
3. Add a fixture pair (profile `.md` and discovery `.txt`) for a copula, a polar,
   and a comparison question; require identical verdicts.
4. Delete the CLI's duplicate shape matchers only after the fixture pair is
   green. Until then they are a labelled fallback.

## Measurement and falsifier

- Fixture: the same question over `docs/plan-undo.md` and `plan-undo.txt`; the
  verdict, page, and quoted sentence must match.
- Gate: `docs_qa` 15/15, `book_qa` 11/11, Go comparison 4/4, and the profile
  fixtures agree; zero wrong.
- Falsifier: any question where the two routes disagree after migration. A
  refusal on one route and an answer on the other is a failure, not a style.

## Non-goals

- Merging the profile and reader data structures in one step. The profile's
  relations, roles, and scopes stay; they become refinements over the reader's
  answer rather than a parallel pipeline.
- Removing `ask_discover`'s subprocess boundary in this paper.

## Why this is the next structural step

The measured prose laws are narrow seeds. Each new seed currently lands in one
of two engines, and dogfooding shows the split immediately. One answer path is
the precondition for any further prose law to transfer to the CLI surface the
user actually runs.
