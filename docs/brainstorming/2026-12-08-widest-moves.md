# 2026-12-08 — Which widest moves make Rheo Data-grade superintelligent, and in what order?

## Question

Should the next superintelligence investment go to paraphrase explication,
cross-document joins, fragment role assignment, universal disposition
ledgers, or the verified doer-learner loop — and in what order?

## Evidence

- **Assessment is now complete on two surfaces.** Doc-drift: proven 4 ·
  findings 0 · refused 0 · skipped 1455, every skipped doc carrying a
  typed disposition + next step. Contracts: 1186 located docs, 0 engaged,
  1186 disengaged by named cause. Report JSON publishes both ledgers and
  the 125-doc candidate queue.
- **The skipped mass is fragments, not failed proofs.** `no_claims`
  subdivides to projector-scoped 668 + no-cue 661 (fragment/noun-phrase
  docs), extract-scoped 77, extract-fragment 33; plus blob-only 12 and
  shape-mismatch 3. Examples read as headings/labels, not clauses.
- **Strict body-oracle alignment recovers 0/28** fragment-main fn docs:
  prose paraphrase conditions never quad-equal code guards. Loosening
  to string similarity is the forbidden translator fallback.
- **Slice-3 gate is the proven method:** hand-labelled sample →
  precision measured → law only at ≥90% (70.6% → 100% after
  governing-clause trim + only-when refusal).
- **Joins with two citations already work** where subjects match:
  contract pairs, architecture contradictions, missing-test findings —
  each a doc span + source span receipt, no new machinery concept.
- **Suites are green** (host 89/89, serve 46/46, cli bin 108); mechanical
  folding is exhausted (every surveyed temp cluster folded; tree-sitter
  fold measured net +2 lines, trigger = third adapter).

## Constraints

One Complex, one ledger, one algebra; ≥90% labelled-precision gate
before wiring; no similarity/stemming/embedding fallback in the
translator; retained experience is provenance, never observed fact;
denominators published beside counts; permanent memory remains on hold
until explicitly lifted.

## Voices

### Carmack

Smallest measurable first: the cross-document join trial on the 77
scoped extractions — the two-citation join already exists, a probe
counts joinable subjects in an afternoon, and zero is a fine answer.
Paraphrase explication is the expensive one: it needs a labelled sample
before anyone writes a law, and its precision is genuinely unknown.
Universal ledgers everywhere are cost without a consumer — build them
when a bucket blocks a decision. Falsifier: join trial recovers <5% —
then joins are not the widest move, whatever they cost.

### Hiley

The whole is prior: the 1,329 fragment-class docs are not failed
claims, they are parts awaiting their role in the whole — headings,
labels, topics whose relation to the following claim is the fact.
Assigning those roles (topic spans attached to the clause they
introduce) explicates without inventing a finite verb, and improves
every downstream projection (reading, condensation, core) at once.
Paraphrase-to-guard is lawful only if it preserves the relation
(condition → guard); resemblance is not relation. Falsifier: role
assignment that changes the claim ledger — then the shadow replaced
the relation.

### Data

Every number above is cited and checkable; abstention remains a result,
not a defect. Candidates enter only with labelled precision and
mutant kills. One underweighted oracle exists: a typed clarification
question (Lookup → Probe → Question) answered by the author or test
suite, retained as user-attested provenance — evidence, not inference.
Falsifier: a disposition that cannot state its shape, evidence, and
next step; a promoted law whose mutant survives.

## Dialectic

- **Agreement:** census before law; no similarity fallback; no
  manufactured proofs; memory stays provenance-labelled; denominators
  always published.
- **Disagreement:** order. Carmack: join trial first (cheapest, infra
  exists). Hiley: fragment roles first (largest class, whole-relative).
  Data: whichever produces a labelled measurement first; clarification
  questions may shortcut both where an author oracle exists.
- **What settles it:** the join-trial count (days) and the fragment-role
  ledger check (does role assignment leave claims untouched?).

## Critique

All three initially optimized *proven count*. The census says proven is
the wrong shadow: most skipped items state no judgementable relation,
so the widest helpfulness may be (a) giving fragments their correct
discourse role and (b) asking one typed question that resolves a whole
cluster — neither moves proven, both move understanding. Unexamined
assumption surfaced: that assessment must end in a verdict on the doc.

## Decision

Measure, ranked: **(1) cross-document join trial** on the 77 scoped
extractions (probe only; two-citation receipts required). **(2)
Fragment role assignment** as a readability projection (topic/label
spans; claim ledger must be byte-identical). **(3) Paraphrase-explication
labelled sample** (fragment mains + scoped conditions; ≥90% gate before
any wiring). **(4) Clarification-oracle design** (typed questions with
user-attested provenance) feeding (1)–(3) where an author/test oracle
exists. **Defer:** universal ledgers to remaining surfaces (trigger:
opaque bucket blocks a decision), permanent memory (on hold),
tree-sitter fold (third adapter). **Losers recorded:** strict quad
body-oracle (measured 0/28), string-similarity alignment, proven-count
chasing, memory-as-truth.

## Tasks

- [ ] Join trial: count scoped extractions whose subject joins a body
  in-file/cross-file with two citations; publish count + method.
- [ ] Fragment roles: assign heading/label/topic roles to the fragment
  classes as a projection; gate = claim ledger unchanged.
- [ ] Paraphrase sample: label fragment-main + scoped conditions;
  candidate law only at ≥90% precision with mutant kills.
- [ ] Clarification oracle: typed Lookup/Probe/Question consumption of
  the candidate queue, answers retained as user-attested provenance.

## Falsifier

Join trial <5% recoverable *and* paraphrase sample <90% precision
*and* role assignment moves the claim ledger — then the widest honest
move is (4) asking well, and P8 becomes assessment-only by measurement.

## Sources

`report ./crates` denominators + JSON ledgers (2026-12-08);
`docs/brainstorming/2026-12-08-after-slice3.md` (census, slice-3 gate,
body-oracle 0/28); tasks.md P7/P8 records; suites host 89/89, serve
46/46, cli bin 108. Personas are reconstructions per
`docs/brainstorming.md`, not quotations.

## Measurement (2026-12-08) — join trial falsified as stated

Probe (`scoped_join_trial_census`, ignored): over the 68 scoped-out
fn docs in `crates/` (census class 77 incl. file docs), head-token
hits against pub fn names/file stems: 5 fn-hits, 6 file-hits, 8 docs
with any raw hit. Hand labelling: **0 genuine joins** — every hit is a
generic-word coincidence (`prose`, `key`, `context`, `text`,
`refusal`, `measurement`, `proposal`). A head token is a resemblance,
not a relation; a real join needs subject-phrase resolution, which is
the paraphrase problem again. Decision (1) is falsified as stated;
scoped extractions stay candidates for the gated paraphrase sample.
Reproduce: `cargo test -p rheo-host --lib scoped_join_trial_census -- --ignored --nocapture`.

## Landed (2026-12-08) — fragment roles in the disposition ledger

Every skipped doc now also carries a discourse `role` (surface-shape
only: heading/label/imperative_fragment/topic_span/fragment/
claim_bearing/empty). Corpus distribution: fragment 865,
imperative_fragment 469, topic_span 106, claim_bearing 15; heading and
label rules fired 0 times (kept as named shapes, not corpus facts).
Gate held: proofs/findings/refusals/claims unchanged (proven 4,
skipped counts identical by cause) — roles are assessment metadata,
never claims. Reproduce: `cargo test -p rheo-host --test docdrift
skipped_cause_census_on_crates -- --ignored --nocapture` (ROLE rows).

## Measurement (2026-12-08) — paraphrase overlap fails the gate

Probe (`paraphrase_overlap_census`, ignored): 85 no-claim
fragment/scoped fn docs scored by condition-word overlap with body
source tokens. 50 positive, 24 at ≥0.5. Hand-labelled the 24:
**10 genuine** (42% precision) — misses are param-name overlaps
(name/file/text/question/gate), garbled extraction conditions, and
wrong-subject alignments. Below the ≥90% gate: **no paraphrase law
wires**. A future attempt needs semantic alignment (WordNet
gloss/verb-synonym) with its own labelled sample; token overlap is
falsified as the alignment signal. Reproduce: `cargo test -p
rheo-host --lib paraphrase_overlap_census -- --ignored --nocapture`.

Semantic trial (2026-12-08): condition words expanded through full
WordNet synsets (lemma + synonyms; `load_ask` leaves synsets empty by
design — the full `load` is required). 27 candidates at ≥0.5 over 85
docs; hand-labelled genuine ≈9/27 (33%) — below lexical overlap
(42%). New misses are generic-word coincidences and pronoun-antecedent
conditions. Surface alignment in both forms is falsified; remaining
recovery is clarification-oracle resolution (item 4), not a matching law.

## Measurement (2026-12-08) — prose `other` subdivided

The 871-sentence `other` bucket (1984 book) decomposes by surface
shape: symbol-led 142, short-fragment 75, numeric 49, code-braces 29,
bracketed 0 in the shipped classifier's live run (3 in the offline
shape probe), residual `other` 576. A random sample of the residual is
predominantly OCR-degraded math prose (garbled symbols, broken
sentences) plus a minority of intact claims the extractor grammar
refuses. Verdict: subdivision shipped in the classifier
(`other_subcause`, dispositioned via `coverage_next`); the residual is
a corpus-quality boundary, not a named law — recorded, not forced.

## Second-book census (2026-12-08) — generality confirmed

*The Undivided Universe* (8248 sentences): unparsed 3916 = no_verb 1196,
no_terminal 807, other 579 (all subcauses), claim_copula_miss 381,
claim_relation_refused 236, claim_no_shape_miss 163,
claim_auxiliary_miss 88, claim_negative_miss 84, not_declarative 79 —
same shape as 1984, no new class above 5%. The disposition partition
generalizes; the residual is corpus-quality (OCR math prose), not a
second-book surprise.

Answer batch (2026-12-08): seven further attestations retained
(total 8). Consumption 0/8: three bodies return Option/Result
(outside predicate space), four return bool via single-binding bodies
the comparator cannot read. The gate is honest; reachable consumption
today is zero — recorded, not forced.

## Measurement (2026-12-08) — judgment widening falsified at the quad layer

Labelled admitted-shape set (7): wants_apply, wants_apply-neg,
wants_overwrite, known_or_conflict (+neg), is_shared, adjacent.
Genuine-positive ≈3/7. Root cause found by probe: `condition_quad`
returns `None` for all prose conditions tried ("prompt asks to apply
the proposed edits", "source already states the assertion") — no
copula, and the lexical-verb fallback requires a lexicon verb the
prose subjects don't always supply in decomposable position. A
comparator widening keyed on quads therefore cannot honestly agree
prose with code bodies; the admitted-leaf block was written, measured
(still Incomparable everywhere), and **removed** rather than shipped
dead. Consumption remains 0/8. The lawful unlock is a doc-side
decomposition law (finite-clause → quad) with its own labelled sample —
the same shape problem as paraphrase explication, now located precisely.

## Measurement (2026-12-08) — finite-clause decomposition landed, consumption still gated on body quads

`condition_quad`'s prose fallback now decomposes finite clauses:
inflection-mapped verbs (`asks`→ask via `is_verb_form`), homograph
subjects (`prompt asks…` — prompt is both noun and verb; the matrix
verb is the first finite verb after the subject head), auxiliary+
negation (`does not ask` → negated `ask`), object required, fragments
refuse. Six-shape unit fixture incl. subject-swap and polarity mutants
(test `finite_clauses_decompose_and_fragments_refuse`). Consumption
trial unchanged 0/8: body quads for membership/call forms are also
`None`, so agreement still cannot be stated — the remaining gate is
body-side decomposition, not doc-side. Blast radius: reason 641,
docdrift 15, cli bin 108 green; denominators move only by new docs
(drift skipped 1465, contracts disengaged 1194). One compact_render
gold failure is pre-existing at HEAD (span-cut mean 848 bps vs 850
floor, identical with pre-change spec.rs restored) — recorded, not ours.

## Measurement (2026-12-08) — body-side quads landed; consumption gate honest at 0/8

`condition_quad` now decomposes admitted body shapes: literal-set
membership (`[lits].iter().any(|v| haystack.contains(v))` -> haystack
contains) and call-then-`.is_some_and(closure)` (-> present over the
call). Comparator agreement on admitted forms requires subject
consistency (every doc subject word in the body), a shared content
word, and object consistency. Two genuine retained answers
(wants_apply, is_shared) agree on polarity/content but their doc
subjects ("prompt", "branch") never appear in their bodies — the
lowered parameter is implicit — so subject-consistency correctly
refuses; looser variants (polarity-only, any-shared-word) let
subject-swap mutants agree and were rejected by measurement.
Consumption remains 0/8 *honestly*; the unlock is subject resolution
(parameter binding), not looser agreement. Trial bugs found+fixed:
cite-format mismatch (relative vs absolute) and non-canonical map keys.

## Insight (2026-12-08) — relating is the missing one (P8.3)

Data does not merely match conditions to guards; he understands the
operation — what the function is for, in terms of the whole inquiry.
The engine still treats each doc/body pair as an isolated shadow-play.
The widest remaining win is not another admitted shape: it is the
holomovement step — explicate each artifact into its
operation-in-context (who calls it, what it guards, what it refuses,
what it enables), so conditions are judged in situ rather than by
surface resemblance. That is the cross-document join at the level of
roles and flows, not names — the thing both falsified join trials were
reaching for and missing because they matched words instead of
relations. Recorded as tasks.md P8.3 with gate and falsifier.

## Measurement (2026-12-08) — operation-in-context census

Over all 125 candidate docs: with_callers 65, with_guards 47,
with_refusals 20, with_tests 55, complete (all four) 10. Over retained
answers, caller+test flow exists for most refused rows too — context is
present, but every flow-grounded trial so far shows context alone
never grounds a verdict (name-mention coincidences dominate, matching
the falsified join trials). Verdict: flow is published context
(dispositions carry it); flow-*aware agreement* remains gated and
unbuilt, needing a labelled sample where caller lines state the
condition (not merely name the fn) at ≥90% precision.
