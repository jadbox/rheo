# 2026-12-08 — After slice 3, which remaining bound is worth paying for?

## Question

With drift and contract refusals at 0, is the next P7 win a corpus-wide
skipped-cause census, a contract-yield hunt, or the accepted tree-sitter
fold?

## Evidence

- **Judge queues are empty** (`report ./crates`, this machine):
  contracts **0 proven / 0 pairs / 0 refused**; doc drift **proven 4 ·
  findings 0 · refused 0 · skipped 1454**. The four proofs are
  `run_step`, `loop_sentence`, `extract_guard_sentence`,
  `discover_definition` — each a general law (signature-keyed `?`
  decomposition, guard extraction, disjunctive composition), not a
  one-off.
- **Slice 3 closed its gate:** prose-condition extraction precision
  70.6% → **100%** (prose 15/15, overall 20/20) at 40% coverage on the
  P6.1 labelled sample, denominators unmoved. The 1,454 skipped did not
  shrink: the recovered shapes do not occur in judged corpus docs beyond
  the sample.
- **Contracts yield 0 proofs on this corpus.** The fragment is aligned
  (boolean cue + fenced/code-shaped predicate); no engaged doc currently
  pairs with a body. The sole pre-alignment refusal was internal state
  no param predicate can express.
- **4 workspace duplicate groups remain** — all tree-sitter helpers
  (`expression`, `named_children`, `text`, `core_ir`) across
  `rheo-py`/`rheo-rust`. A shared-crate trial previously measured net
  +2 lines plus a new dependency edge (P7.1 accepted record).
- **Suites:** host lib 89/89, serve serial 46/46, cli bin 108,
  compaction prompts 4/4. Temp-setup folding is complete for every
  surveyed cluster ≥4 sites; remainders are production scratch paths.
- **Ontological frame (constraint, not proof):** Bohm & Hiley introduce
  the implicate/enfolded order as the whole from which explicate forms
  unfold (`../The_Undivided_universe.md:1035-1069`). Read against this
  repo: a projection is lawful only if it preserves the relation it
  unfolds. The governing-clause trim obeyed that (condition paired only
  with the clause it governs); the 1,454 skipped are content still
  enfolded relative to the judgeable fragment.

## Constraints

One Complex, one ledger, one algebra; precision gate ≥90% on a labelled
sample before any new extraction wires into a judge; denominators beside
counts; no abstraction without a consumer or a falsifier + bounded claim.

## Voices

### Carmack

Smallest measured thing first: census the 1,454 by skip cause before
building anything. Today "skipped" is one bucket hiding whether the next
law is extraction, scoping, or nothing at all. A one-off probe over
`docdrift::report` internals can publish the partition in an afternoon;
only the largest class earns a law. Contracts: count judgeable docs in
`crates/` — if the honest number is ~0, proven 0 is the correct output
and the yield hunt needs an external corpus, not checker work.
Tree-sitter: re-trial only when a third adapter makes the arithmetic
change. Falsifier: the census shows no class ≥10% with a lawful general
shape — then explication pauses and hygiene is all that remains.

### Hiley

The whole is prior: refusals 0 means the explicate judge is complete for
what has been explicated — it says nothing about the enfolded remainder.
The skipped mass is not a defect queue; it is content whose relations
have not been unfolded into guard/value form. The lawful next move is
one explication law at a time, each preserving the relation it unfolds
(as the trim did), each gated on labelled precision. Folding the
tree-sitter helpers now would perfect the explicate surface (already
canonical) while the implicate remainder stays untouched — real but
small, and measurable later. Falsifier: a census class whose conditions
cannot be explicated without inventing precision — that class stays
skipped, correctly.

### Data

Every count above is cited and checkable. Proven 4 with two citations
each; refusals 0 is a measured state, not a claim of completeness.
Skipped 1,454 are abstentions — the truthful answer for shapes with no
judgeable form. Any conversion bought by loosening precision would be
confabulation with a citation-shaped costume. The census itself must
publish its denominator and labelling method, or it is another anecdote.
Falsifier: a sample labelled post-hoc to fit a preferred law.

## Dialectic

- **Agreement:** no more temp campaigns as "progress"; no forcing
  contracts proven by fencing internal-state prose; tree-sitter fold
  waits for its trigger; the next law is gated, whatever it is.
- **Disagreement:** where the mass is. Carmack suspects the census will
  show most skipped are correctly out-of-scope (scoping/blob laws doing
  their job) with a thin judgeable residue. Hiley expects a real
  enfolded class worth one explication law. Data: the census settles it,
  if labelled before the law is chosen.
- **What settles it:** the partition itself, published with method.

## Critique

Both builder and physicist initially treated "skipped 1454" as one
quantity. It is at least three: correctly out-of-scope claims,
blob/undecomposed forms, and prose conditions awaiting explication.
Spending on any one without the partition repeats the slice-3 mistake
in reverse (law first, measurement after).

## Decision

Measure, ranked: **(1) skipped-cause census** over `crates/` — publish
the partition by cause with denominators; only a class ≥10% (~145 docs)
with a named general shape earns the next law, gated at ≥90% labelled
precision. **(2) contract-yield census** — count judgeable docs and
engaged pairs; proven 0 stands until a real consumer corpus exists.
**Defer:** tree-sitter fold (trigger: third tree-sitter adapter or a
fresh trial measuring net-negative); temp clusters (trigger: shape
recurs in new code). **Losers recorded:** mechanical folding as a
campaign goal; fencing internal-state docs to manufacture contract
proofs; folding tree-sitter helpers against a measured +2-line trial.

## Tasks

- [x] Skipped-cause census (measured 2026-12-08, see Measurement): partition the 1,454 by cause (out-of-scope,
  blob, no-judgeable-form, other named), publish counts + method; pick
  the largest lawful class or record the boundary.
- [x] Contract-yield census (measured 2026-12-08: 1186 located docs, 0 engaged — plain 1173, nonboolean 11, prose 2; proven 0 is corpus truth): judgeable docs / engaged pairs on
  `crates/`; if ~0, record proven 0 as the corpus truth with its trigger.
- [ ] Tree-sitter re-trial only on trigger (third adapter).

## Falsifier

No skipped class ≥10% admits a general explication law at ≥90% labelled
precision (then 1,454 is the measured boundary, not a backlog); or the
census itself cannot be reproduced from the published method (then it
is anecdote and the decision reverts to hygiene only).

## Sources

`report ./crates` denominators and duplicate list (2026-12-08);
`docs/brainstorming/2026-12-08-p7-aftermath.md` (slice-3 gate, trim
after-measurement); tasks.md P7.1/P7.3 records; suites host 89/89,
serve 46/46, cli bin 108; `../The_Undivided_universe.md:1035-1069`.

## Measurement (2026-12-08) — skipped-cause census, boundary stands

Method: `DriftReport.skipped_causes` now records one named cause per
skipped doc at the judge (priority blob-only > predicate > law-shape);
the coarse census is reproducible via
`cargo test -p rheo-host --test docdrift skipped_cause_census_on_crates -- --ignored --nocapture`.
Subdivision of `no_claims` is the ignored in-module census
(`docdrift::tests::no_claims_subcause_census_on_crates`), classifying
each no-claim doc by its sentences' extraction/projection outcome.

Coarse partition of `crates/` skipped (total 1454):

| cause | count | % |
|---|---|---|
| `no_claims` | 1439 | 99.0% |
| `blob_only` | 12 | 0.8% |
| `incomparable_shapes` | 3 | 0.2% |

`no_claims` subdivision (total 1439):

| subcause | count | % of no_claims |
|---|---|---|
| `projector_scoped_no_law` | 668 | 46.4% |
| `no_cue_no_projection` | 661 | 45.9% |
| `extract_scoped_no_law` | 77 | 5.4% |
| `extract_fragment_main` | 33 | 2.3% |

Examples are predominantly fragments/noun phrases stating no finite
clause to explicate (`census.rs:94` "The live fusion sites…",
`planner.rs:88` "One action only…") or imperative/fragment mains
(`intent.rs:157` "True when the prompt asks…"). Verdict: the backlog
hypothesis is falsified — the two ≥10% classes are correct abstentions
(no judgeable relation stated), and every class with a named extraction
shape (`extract_fragment_main` 33, `blob_only` 12,
`incomparable_shapes` 3) is below the ≥10% earning threshold. No next
law is earned; 1454 skipped is the measured boundary, not a queue.
Falsifier not observed: a ≥10% class with a general shape explicating
at ≥90% labelled precision.

## Addendum (2026-12-08) — superintelligent assessment of the skipped frontier

The census falsified "backlog" only at the coarse grain. A
superintelligent assessor does not force the 1,454 into proofs; it
gives every skipped item a typed, checkable disposition and earns new
laws from the whole distribution:

1. **Cluster by shape, not by doc.** The assessor sees all 1,454 at
   once: fragment/noun-phrase docs (the 661 + most of 668), scoped-out
   definitions (77), fragment/ imperative mains (33), blobs (12),
   shape mismatches (3). Repeated shape → candidate general law.
2. **Body-as-oracle explication.** A fragment attached to a function
   borrows no words from the body as fact; the body's explained
   sentence is a *candidate* completion that must round-trip
   (project → same Spec/law) and pass the existing judge. Recovery
   without authorship.
3. **Counterfactual gating.** Each candidate law ships with mutants
   (polarity flip, subject swap, intervening clause) that must refuse
   or differ, and a ≥90% labelled-precision run — the slice-3 method,
   automated per cluster.
4. **Disposition ledger.** Every skipped doc ends as one of:
   `out_of_scope_fragment`, `other_subject_definition`,
   `candidate_law(<name>, precision, coverage)`,
   `needs_antecedent`, `insufficient_evidence` — each with citations
   and one typed next step. Skipped becomes fully assessed even where
   proven stays 4.

Expected yield by bucket: fragments/scoped definitions certify as
correct abstentions (proven delta ≈0, assessment completeness 100%);
the 33 fragment-mains and 77 scoped extractions are the only plausible
recovery mass, each gated. Falsifier: a disposition that cannot state
its shape and next step for every skipped doc, or a promoted law whose
mutant survives.

Landed 2026-12-08: the disposition ledger (`DriftReport.skipped_docs`:
cite + cause + next step per skipped doc; `skipped_causes` sums to
skipped). The census partition now reads from the ledger directly:
projector-scoped 668, no-cue 661, extract-scoped 77, fragment-main 33,
blob-only 12, incomparable 3. Candidate-law recovery (items 2–3 above)
remains gated and unbuilt.

Body-oracle trial (2026-12-08, P8.1/P8.2 measurement): over the 28
fragment-main fn docs in `crates/` (census class 33 incl. file docs),
strict quad alignment between the doc's extracted condition and any
body guard recovers **0** — doc conditions are prose paraphrases
("prompt asks to apply the proposed edits") whose quads never equal
code guards, and loosening to string similarity is the forbidden
fallback (translator law). The body-oracle recovery path is falsified
as stated; fragment mains stay in the candidate queue for a future
*gated paraphrase-explication* law, which needs its own labelled
sample before any wiring. Reproduce:
`cargo test -p rheo-host --lib fragment_main_body_oracle_census -- --ignored --nocapture`.
