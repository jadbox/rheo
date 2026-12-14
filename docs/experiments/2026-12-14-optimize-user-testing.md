# 2026-12-14 — optimize user testing: folds, not line minimization

Probes live under `tmpagent/optimize-probe/`; the book excerpt is
`tmpagent/optimize-probe/undivided-15.3.md` (the opening of *The Undivided
Universe*, chapter 15.3–15.4).

## The lens

Bohm and Hiley's implicate order is an **enfolded** order: each part carries
the whole in a different form; an explicate order unfolds when a movement is
reversed. Order is “similar differences and different similarities”; a stable
form is a recurrent pattern, not a thing. A fold is therefore not the shortest
spelling. It is the place where a relation repeats and can be named once while
the whole's contact structure survives. Cutting a line because it is short is
not a fold; folding a repeated contract at the right boundary is.

## Code probes

`tmpagent/webform/src/lib.rs` (486 lines): preview proposed two law-witnessed
line collapses, `parse_request` and `url_decode`; 0 certified, no fold. The
first inlines a named `first` binding into a long `split_whitespace` chain.
That is a local peephole, not an abstraction.

`tmpagent/optimize-probe/code/src/lib.rs`: preview proposed only `read_count`
(1 peephole). `--write` also cut the duplicate `twice_b -> twice_a`. The
preview was silent about a structural fold the write applied. After the fix,
the preview names the duplicate fold; the line peephole remains separate.

A distinct-doc copy (`code-docs`) was previously folded too: `twice_b` carried
“Doubles a value, alternate spelling.” and the write deleted it. A duplicate
body is not a duplicate contract. The dedupe key now includes the attached
doc/attribute block; the fold refuses when the words differ.

`tmpagent/optimize-probe/code-shared/src/lib.rs`: `pct_plain` and
`pct_plus_one` share the same two guards; `sum_positive` and `count_positive`
share another guard pair. Preview says **already canonical**. This is the
missing fold: a repeated guard/relation could become one named helper, but the
current pass only detects identical whole bodies and forwarding wrappers.

## Prose probe

`undivided-15.3.md`: 12,208 bytes, 83 sentences.

| mode | bytes | reduction | ledger |
|---|---:|---:|---|
| sound `--compact` | 12,180 | 0.2% | claims 48/48, numbers 2/2, 0 cuts |
| labelled `--condense` | 7,081 | 42.0% | 44 essential kept; 14 candidate + 25 unparsed dropped |

Across four more local documents, the labelled condensation removed **39.7–63.5%**
and dropped `candidate`, `unparsed`, `scaffolding`, `duplicate`, and
`navigation` sentences:

| document | reduction | notable dropped |
|---|---:|---|
| `README.md` | 42.8% | 77 unparsed, 25 candidate |
| `docs/whitepaper.md` | 39.7% | 112 unparsed, 53 candidate, 5 duplicate |
| `docs/testing.md` | 63.5% | 253 unparsed, 63 candidate |
| HTML5 reference | 55.7% | 872 unparsed, 144 candidate, 23 navigation |

That is a summary, not a faithful replacement. It can drop commands, URLs,
examples, qualifications, and navigation. `optimize` keeps it opt-in; `--write`
saves a copy and never replaces the source. `summarize` always uses this
reading because a summary is inherently lossy, but it is read-only and labelled
`lossy`, `derives_claims: false`. Do not make `optimize --lossy` the default.

Natural expository prose states its facts once, so the sound cut has almost
nothing to remove. The lossy reading condensation is extractive: it drops
candidate and unparsed sentences, leaves page headers and some broken
transitions, and is not a discourse fold. The current `optimize` verb exposed
only the sound render, so a dense book looked like a no-op.

## Applied

- Dedupe requires the same doc/attribute block; a different doc is a different
  contract. Test `a_duplicate_with_a_different_doc_is_not_folded`.
- The code preview reports a duplicate fold before line rewrites; `--write`
  names it again. `tmpagent` preview now shows `fold: duplicate twice_b ->
  twice_a` without writing.
- `rheo optimize <code> --json` emits the report as JSON, not the human diff.
- `rheo optimize <prose> --lossy` previews the labelled reading condensation
  (`reduction_percent`, `lossy: true`) and never calls it sound. `--write`
  saves `<stem>.condensed.<ext>` beside the source; the source is untouched.
  Page markers are stripped unless page numbers were requested.
- `optimize`, `simplify`, and `condense` are one operation for a file: code
  takes the optimizer, prose the condenser. `summarize`/`overview` are a
  different, read-only effect: a labelled lossy condensation for a document,
  and the reader's contract/mechanism prose for a code file.
- Tests `optimize` 9, `summary` 2, `join_optimize` 1; the code-shared fixture
  remains a measured gap, not a claimed fold.

## Next folds

1. **Repeated-block fold.** Detect a statement sequence that recurs in two
   functions, propose one named helper with a contract, and apply only when a
   covering test and the crate suite are the oracle. The guard pair in
   `code-shared` is the fixture; a wrong helper (changed clamp or early return)
   must fail the oracle.
2. **Discourse fold.** Fold prose by discourse role (definition, contrast,
   derivation, example) rather than sentence class. Keep the claim/number
   ledger unchanged or label the result lossy; a summary that invents a
   relation, or calls a lossy cut sound, refuses.
3. **Page furniture.** The lossy render still carries running heads; strip them
   as layout, not as claims, with a citation-free witness.

**Falsifier:** an abstraction that saves lines but loses a doc, a contract, or a
claim is not a fold. A prose fold that claims soundness with a non-zero ledger
is a refusal, not a condensation.
