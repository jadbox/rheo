# 2026-12-08 — What most bounds Rheo's intelligence now, and the smallest step that lifts it?

## Question

Composition (P5.1), drift factoring and fix ergonomics (P5.2b), and the
person-tier measurement (P5.2a, below bar) are landed. What single capability
absence most bounds Rheo's intelligence today, and what is the smallest
measured step that lifts it?

## Evidence

- **Composition works, in one language.** Multi-clause specs compose into a
  verified program (Rust): per-clause read-back, per-clause mutant kills,
  denominator 4 accepted / 4 refused; CLI construct path wired both
  preview directions. TS/Python targets take the single-clause path and
  refuse by name — composition is currently Rust-shaped.
- **Doc prose mostly does not project.** Doc-drift on `crates/`: **1 proven,
  0 findings, 301 refusals, 1119 skipped**. Refusals are predicate-projection
  asymmetry: doc sentences yield predicate laws where bodies yield
  guard/return laws (or nothing). Contracts: 0 proven / 0 pairs / 16 refusals
  — the numeric/section laws engage; prose conditions do not.
- **A second projector already exists and fits the prose.** The engine's
  clause projector `project_claim` (WordNet verb selector, subordinate-clause
  guards, copula kinds — the reader's claim law, rules 25–41) reads natural
  sentences that the mechanism projector (`project_prose`, closed lexicon)
  refuses or flattens. Doc-drift currently uses only the mechanism projector.
  Two projectors produce `Spec`s judged by one law set (`laws_from_spec`) —
  the seam is visible in the 301 refusals.
- **The upstream bound is unchanged.** Natural expository derivation is
  frozen at 0/100 (rule 322); reader claim admission is Go ch.2 F1=78%;
  person-identity joining measured 0.67 < 0.90 bar and does not ship.
  Everything downstream (drift precision, core coverage, join yield)
  inherits admission quality.
- **Fix ergonomics are landed and gated.** Both repair directions preview
  unified diffs (single and batch), apply atomically/per-function behind
  oracles, and print suggestions with blame evidence. The remaining risk
  there is amplification: a wrong projection repaired in batch corrupts at
  batch scale — mitigated today only by diffs-in-preview and re-judging by
  the same projector that erred.

## Constraints

One complex, one ledger; CEGIS sole synthesis verdict owner; observed never
upgrades; precision gates are halt conditions (90% joining bar precedent);
P5.3 memory remains on hold by user instruction; no new projector dialect
without a labelled precision sample.

## Voices

### Carmack

The smallest measurable step is a projector swap behind the existing judge:
doc-side, try `project_claim` (WordNet verb selector) alongside
`project_prose`, keep the same-family comparability filter, and measure the
conversion on `crates/` (refusals → proofs/findings) plus precision on a
hand-labelled sample of doc sentences *before* any finding ships. Cost: one
WordNet load in the report path and a labelled sample to write. If conversion
is under 2× or precision under bar, the swap deletes cleanly — the judge and
report stay. Falsifier: precision below 90% on the labelled sample, or a
false finding on the fracture fixture.

### Hiley

Two projectors are two laws wearing one name. A mechanism sentence and a
claim sentence are both clauses of the one discourse complex; `laws_from_spec`
already judges them in one space, which proves the whole is prior: the
clause is the atom, the mechanism dialect is a specialization, not a second
reading. The super-intelligent move is therefore not "try a second projector"
but its consequence: one reading law for all prose — books, whitepaper,
comments — with dialect specializations as lexicon rows, measured by
read-back equality. What is lost in today's shadow: 1119 skipped docs are
not absent claims; they are claims the current shadow cannot display.
Falsifier: a sentence whose clause law and mechanism law disagree on the same
body — that pair, not vocabulary, would prove two laws.

### Data

Every gain ships with its denominator or it did not happen. Today the honest
numbers are 1/0/301/1119 — a system that says "I do not understand these
comments" 98% of the time is calibrated, not stupid. Converting refusals to
findings without a precision sample would be fluent confabulation:
a wrong "drift" finding is worse than a refusal because it invites a wrong
repair. Three requirements: (1) labelled precision sample before findings
from the new projector; (2) per-surface denominators in one report block —
proven/findings/refusals/skipped for contracts, drift, composition — as the
standing calibration surface; (3) batch repairs keep diffs-in-preview and
re-judging by an *independent* check where one exists (the crate suite for
code; for comments, the suite cannot judge prose — the user's diff review is
the oracle, and the preview is therefore load-bearing, not decoration).
Falsifier: any new projector admitted without its labelled sample, or a
success count printed without its refusal denominator.

## Dialectic

**Agreement.** (1) The doc-side projector is the binding constraint on every
downstream number (drift precision, contract yield, join coverage). (2) The
swap is measurable in days with existing machinery (`project_claim` +
`laws_from_spec` + the landed judge). (3) Denominators are part of the
result, not garnish.

**Disagreement.** Carmack sequences by measurement order (swap first, merge
later if the data says so). Hiley would name the merge the goal and treat the
swap as its first slice — same work, different claimed endpoint. Data
disagrees with both on priority: calibration surface first, because without
it neither can tell whether the swap helped. **Settling evidence:** the
labelled-sample precision and the `crates/` conversion count. If the clause
projector converts refusals with ≥90% precision, Hiley's merge is the road;
if it converts noise, Carmack's delete-first discipline applies and the
denominator surface is the durable win.

## Critique

All three underweight two things. First, **blame recency is change
provenance, not truth**: the suggestion feature already labels itself
evidence, but automation bias will read "suggest:" as "prescription" —
worth one line in every suggestion ("newer ≠ righter; tests decide"), not a
new mechanism. Second, **batch repair amplifies projector error**: re-judging
a repaired comment with the same projector that misread it is circular; the
diff preview is the only independent check for comment direction, which is
why always-diff (landed) matters more than it looks.

## Decision

**Accept** three moves, ranked, each falsifier-gated:

1. **One clause projector for doc prose (P6.1).** Doc-drift doc-side tries
   `project_claim` alongside `project_prose` under the existing same-family
   judge. Gate: labelled precision sample (≥50 doc sentences, hand-labelled
   law match) at ≥90% before findings from this path ship; `crates/`
   conversion measured and published either way.
2. **Composition projections to TS/Python (P6.2).** `synth_composed`
   spellings for TS and Python over the same `ComposedSpec`, each with its
   language oracle battery (compile + per-clause mutants). One law, four
   projections counting prose read-back.
3. **Standing denominator surface (P6.3).** One report block publishing
   per-surface proven/findings/refusals/skipped (contracts, drift,
   composition refusal counts), so calibration is a surface, not a habit.

**Losers recorded.** A third projector dialect (the two existing ones must
converge, not multiply); blame recency as an automatic direction (evidence
only); batch repair without previews (rejected — preview is the oracle for
comment direction); reopening natural-prose derivation mining (0/100 frozen;
the projector swap earns its way back via doc precision first).

## Tasks

- [ ] **P6.1 Clause projector for doc prose.** Labelled sample (≥50 doc
  sentences from `crates/`, hand-labelled projected-law match), admission at
  ≥90% precision; then docdrift tries `project_claim` doc-side under the
  same-family judge; `crates/` counts before/after published. Falsifier:
  precision below bar ships findings anyway, or conversion is claimed
  without the sample.
- [ ] **P6.2 TS/Python composition.** Same `ComposedSpec`, TS and Python
  spellings seated by their adapters, per-clause mutant batteries through
  the node/python oracles. Falsifier: a language's mutant survives, or a
  partial composition emits in one language (refusal must be whole-spec).
- [ ] **P6.3 Denominator surface.** One report block: contracts, doc drift,
  composition — proven/findings/refusals/skipped each. Falsifier: a bare
  success count on any surface.

## Falsifier

The ranking falls if P6.1's labelled precision clears bar while conversion
stays ~zero (then doc prose projects but bodies don't answer — the bound is
body-side, and P6.2 leads), or if the clause/mechanism pair ever disagrees
on one body (then two laws exist and merging is unsound).

## Sources

`crates/rheo-host/src/docdrift.rs` (judge, counts); `crates/rheo-read/src/contracts.rs`
(locator); `crates/rheo-reason/src/spec.rs:3703` (`project_claim`);
`crates/rheo-reason/src/core_ir.rs:396` (`laws_from_spec`); log 2026-12-08
entries (P5.1 slices, P5.2b steps, drift ergonomics); `tasks.md` Priority 5.
