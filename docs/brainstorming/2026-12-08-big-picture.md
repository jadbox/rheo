# 2026-12-08 — Which three upgrades most increase Rheo's robust intelligence?

## Question

Given the measured state, which three features — one of them a major code-generation upgrade — give Rheo the largest robust (proven, abstaining, far-reaching) increase in intelligence, and in what order?

## Evidence

- **Code generation today is a seed, not synthesis.** `synth` turns one mechanism
  `Spec` into one function from a closed lexicon; anything outside refuses by
  name (`docs/whitepaper.md:1704-1723`). Construction is template-shaped (static
  web server, counter, dice, header fallback; `:1725-1749`, `:2315-2340`).
  Clause shapes already exist separately (guard, action, causal report,
  period, state) — composition of clauses into one multi-behavior program is
  the missing law. Verified surfaces: preview-by-default writes, compile +
  generated-test + read-back gates, breaking edits revert (L4.1, 2026-12-07).
- **Natural-prose derivation is frozen at zero.** 100-sentence audit: **0/100
  derivable**; the Undivided's 18 "entailed" are identity pairs; authored
  closed corpora reach 41.9% (log C7.449, C7.497; rule 322). The derivation
  that fires on real artifacts is the prose ↔ code/manifest join with two
  citations.
- **The workspace join works but yields thinly.** `condense ./crates`: 1
  architecture contradiction (whitepaper:549 vs `rheo-read/Cargo.toml:16`),
  474 missing-public-test findings, 0 contract pairs / 7 refusals (rule 291,
  310). The reader law for contract pairs exists; the yield is bounded by
  doc/body claim extraction, not by the join.
- **Identity joining is precision-gated at 57%.** Exact-name candidates over
  65 labelled pairs: 37/65 same-referent; only both-sides acronym-majority
  joins (9/9). Person-name joining awaits a contextual signal (L4.6).
- **Learning is designed, not shipped.** Persistent packs (L4.7) wait on the
  ledger layout split (151 MB single-file ledger; acceptance: warm `rheo ls`
  <300 ms). Clarification chains accumulate premises (L4.2 progress) but the
  typed Lookup→Probe→Question ordering is unlanded.
- **Reader admission is the upstream bound.** Go ch.2 claims F1=78%; the
  whitepaper's candidate class is 26.74% of characters, kept by rule 29.
  Every downstream number (core, cuts, join yield) inherits this.

## Constraints

One Complex, one ledger, one algebra; CEGIS is the sole code-synthesis verdict
owner; observed never upgrades; every non-proof names a closed disconnect;
no abstraction without a consumer or a falsifier + bounded claim; packs and
lexicons are data, never entity-specific code.

## Voices

### Carmack

Composition, not new mechanisms. The clause shapes exist; the smallest
measurable step is composing three of them (state + guard + report) into one
program where each clause round-trips through read-back and kills its own
seeded mutant. Cost is bounded by the closed lexicon — refusals stay honest.
The join's cost is already measured (ledger parse); ship the person-tier pilot
only past the 90% precision bar the gold sets, or not at all. Delete-first:
no new text splicers (the peephole class is retired, rule 321). Falsifier: a
composed program whose clause interactions let a mutant survive, or a
generated test that cannot fail.

### Hiley

The Spec is prior; code is its explicate shadow. Composition is one law with
many projections — the request, the body, and the generated test are three
projections of one distinction set, which is why read-back equality is the
gate, not eyeballing output. The join is the same whole at workspace scale:
docs, bodies, tests, and manifests are one discourse complex, and identity is
provenance, not type — which is why a 57%-precision merge is not a joining
law but a candidate projection. Memory is accretion of the complex: a learned
fact is a distinction with a span, never a rung promoted by repetition.
Falsifier: a composition needing a second law for code that the Spec does not
state, or a joined identity whose spans disagree.

### Data

Every claimed gain needs its denominator. Codegen: publish the refusal count
alongside the success count, per-clause mutant kills, and a held-out clause
(outside the dev lexicon) that must refuse by name. Join: two citations or
silence; the acronym tier earned joining at 9/9, the exact-name tier at 57%
did not — the bar is the bar. Memory: a learned premise cited to its turn or
the answer does not exist; a tampered pack refuses by digest. "Super
intelligence" is a claim about coverage with abstention intact, measured on
corpora the rules were not tuned on. Falsifier: any surface answers fluently
where the proof has a hole.

## Dialectic

**Agreement.** (1) Code generation's next power is composition of existing
clause laws into multi-behavior programs under per-clause read-back — one
law, several projections — not a wider template catalog. (2) Precision gates
are halt conditions, not targets to tune against (identity 57%, rule 34's
precision collapse). (3) All three features are refused-by-name at their
boundaries; the refusal denominator is part of the result.

**Disagreement.** Carmack ships the composition slice first (it reuses landed
shapes and is measurable in days). Hiley would sequence the identity law
first — without it the workspace whole stays a candidate list. Data refuses
to rank any of it above publishing denominators. **Settling evidence:** the
composition slice's mutant survival. If clause interactions let mutants
survive the per-clause gates, composition is not one law and the join becomes
feature #1; if the slice passes with 100% clause-mutant kills, order stands.

## Critique

Both missed that the join's thin yield (0 contract pairs on `crates/`) may be
a reader-extraction bound, not a join bound — widening admission (L4.4's
partition) could matter more than either build. Also unexamined: generated
tests are Rheo's own oracle for its own synthesis; a clause the lexicon
misreads produces a test that agrees with the misreading. The held-out-clause
denominator is the only guard, and it must be counted, not asserted.

## Decision

**Accept** three features, ranked, each consumer-gated with its falsifier:

1. **Compositional spec synthesis (the code-generation upgrade).** A prose
   spec of several guarded clauses (state, guard, action, report, period)
   synthesizes one program — struct + methods — where every clause's law
   round-trips through read-back `check`, a generated test per clause kills
   its seeded mutant, and out-of-lexicon clauses refuse the whole spec by
   name. This completes the north star's first arrow (prose → spec → code)
   at feature level instead of function-template level.
2. **The whole-workspace join, completed.** Person-name identity tier on a
   contextual signal (titles/possessives/citation contexts), admitted only
   past the gold precision bar; contract-pair yield widened via L4.4's
   partition. The workspace becomes one checkable theory: guide claims,
   bodies, tests, manifests — every finding two-cited. What it already
   catches today, concretely: a guide claim vs its body
   (`discover_definition`, whitepaper vs `translator.rs`) as a two-citation
   finding; a guide no-link claim vs a `Cargo.toml` dependency as an
   architecture contradiction; the missing-test law turning the guide's
   test obligation into a 474-item worklist, each item citing the guide
   line and the untested `fn`; a crate absent from workspace `members` as
   an orphan. (A doc guard (`energy >= 1.8`) disagreeing with its body
   (`1.75`) is *already* caught by the contract checker — `check
   <path>:<fn>`'s contract verdict and `contracts::report`; P5.2's
   increment is yield: 0 pairs / 7 refusals on `crates/` today, widened
   by L4.4 extraction, not existence.) In one sentence: it is the difference
   between docs that *assert* the code behaves and a checker that proves
   the assertion against the code, the manifest, and the test suite —
   or refuses by name.
3. **Persistent provable memory — ON HOLD until told otherwise (2026-12-08).** Ledger layout split, then L4.7 hashed
   packs (tier `Declared` forever, removal removes dependents), with L4.2's
   typed Lookup→Probe→Question ordering. Refusals convert to cited knowledge
   across sessions; learning stays accretion under proof obligations.

**Losers recorded.** Open-ended natural-prose derivation mining (0/100
measured; rule 34 precision collapse); new peephole text laws (retired,
rule 321); template catalog growth for construction (each template is a
dead end the composition law replaces); similarity/retrieval fallbacks in
the answer path (rule 12).

## Tasks

- [ ] **P5.1 Compositional spec synthesis.** Slice: a 3-clause spec (state +
  guard + causal report) → struct with methods; per-clause read-back holds,
  per-clause mutant dies, generated tests green; out-of-lexicon clause
  refuses by name with the refusal denominator published. Falsifier: a
  mutant survives its clause gate, a composed clause's contract differs
  from the spec's law, or a success count ships without its refusal count.
- [ ] **P5.2 Workspace join completion.** Person-tier pilot on the entity
  gold (contextual signal features; precision measured before any joining),
  then L4.4 partition rows that raise contract-pair yield on `crates/`.
  Falsifier: person-tier precision below the joining bar on the gold ships
  as joining anyway, or a finding cites one span.
- [ ] **P5.3 Persistent packs.** Ledger split (<300 ms warm `rheo ls`),
  hashed pack export/import with digest refusal, two-session acceptance
  fixture, L4.2 typed ordering. Falsifier: an answer depends on an uncited
  learned premise, or a tampered pack imports.

## Falsifier

The ranking falls if the P5.1 slice shows clause interaction defeating
per-clause gates (then P5.2 leads), or if the person-tier pilot clears 90%
precision while composition stalls on lexicon breadth (then identity is the
lever). Either observation reorders without new philosophy.

## Sources

`tasks.md` (Priority 4, Stage 12 status); `log.md` C7.449/C7.454/C7.497;
`docs/whitepaper.md:1704-1764, 2315-2340`; AGENTS.md rules 12, 29, 34, 321,
322; entity gold `crates/rheo-reason/tests/gold/entity-identity.tsv` (65 pairs).
