# 2026-11-22 — What next phase actually improves robustness?

## Question

Should the next phase be a **blind held-out prompt gold on a second document**,
or a **roster-free short-name identity gate**?

## Evidence

- The suite is **367 tests**, strict-green; daily 25/25; agent 32/32 citations,
  0 false confirmations.
- The prompt-clause gold is **30/30 exact, 0 false answers** — but it is Dune
  only, and it was authored after the failures were known. It is a self-graded
  exam.
- The four clause rules removed three false answers in ten prompts. The
  residual in those ten is four near-miss refusals; three are short names
  (`Gurney`, `Paul`, `Baron`) and one is a possessive of a near miss (`Paul's`).
- The daily trial covers four documents (Dune, HTML5, Rust, Bohm, Dzogchen) but
  with simple first-command shapes. The hard classes — relative/control,
  multi-sentence, possessive, coordination — are measured only on Dune.
- The identity gold has eight pairs. It marks `Duncan Idaho` / `Idaho` as
  **different** (“no evidence without roster”) and `Baron Harkonnen` /
  `Baron Vladimir Harkonnen` as different. A short-name merge would reverse a
  recorded decision.
- In the discovery ledger, `Gurney` is a candidate with 69 mentions and
  `Gurney Halleck` is admitted with 23. `Paul` is a candidate with 105;
  `Paul Atreides` (15) and `Paul Muad'Dib` (11) are separate admitted entities.
  `Duncan` (59) is a candidate; `Duncan Idaho` (21) and `Idaho` (207) are
  separate admitted entities. Candidate counts are not identity evidence.
- The role gold is 48 rows, patient 0.98, exact 0.96; two structural rows
  remain (embedded gerund, quote merge).
- No model parser. The trigger is a measured syntactic residual class, not a
  hunch.

## Constraints

- One ledger; one complex. No second store and no sync hook.
- Observed never upgrades; inference is labelled; unknown abstains.
- Identity is provenance, not a prefix. A false merge attributes another
  entity's facts; a refusal does not.
- The default path stays model-free (`0069`).
- The 30-prompt gold is the exam. Do not edit it to fit a new rule.
- Every accepted move needs a gate and a falsifier; every deferred move needs a
  trigger.

## Voices

### Carmack

The 30/30 is self-graded. The smallest thing that can be measured is a
30-prompt held-out set from a book the rules never saw. A short-name gate is a
larger change with a worse failure mode: a false merge is a silent attribution
error, while a refusal is visible. Measure generalization first. If the held-out
set passes, the residual tells you which feature is worth building; if it fails,
you have the class that justifies the next fix. Cost: one gold and one runner.
Falsifier: held-out exact below 0.90, or any false answer.

### Hiley

A rule that only works on Dune is a script for one book. The whole is the
discourse complex across documents; the Dune gold is one projection. A blind
held-out set tests whether the relation — last interrogative, matrix verb,
possessive head, coordinated entities — survives a new surface. The short-name
question is an identity question: the short name is a partial view of the same
whole only if the provenance shows it. `Gurney` and `Gurney Halleck` may be one
entity, but the candidate/mention split is not proof. Do not merge a partial
view into the whole because the prefix is convenient.

### Data

A gold authored with the failures in view is not evidence of generalization. A
gold authored before running is. A short-name merge on a prefix would be a
plausible completion, not an attested identity; the identity gold already marks
`Duncan Idaho` / `Idaho` as no evidence without a roster. A refusal is a valid
result. Build the held-out set, then report the status, the page/quote, and the
false-answer count. Do not count a refusal as a miss.

## Dialectic

**Agreement.** Both moves are real. The held-out set is the prerequisite: it
tells you whether the frequent residual is syntax, identity, or coreference. The
short-name gate is not justified by one book's candidate counts.

**Disagreement.** Whether to spend the phase on evidence or on the user-facing
short-name refusal. The original ten prompts show short names are common; the
30/30 shows the rules are tuned to Dune. Carmack and Data say measure first;
Hiley says the identity relation is real but needs provenance, not a prefix.

**What settles it.** The held-out exact/false count and the residual class
frequency. If short-name refusals dominate an unseen document, the identity gate
is the next feature. If syntax dominates, the next feature is a narrow rule or
an opt-in parser. If coreference dominates, record the trigger and do not revive
the 0.45 resolver.

## Critique

What both missed:

- A held-out set on Bohm is scientific prose, not narrative; the role and
  coordination classes are sparse. The gold must be authored for the document's
  own shapes — definitions, relative/control, multi-sentence, and coordination
  of terms — not forced into Dune's narrative questions.
- A held-out set on HTML5 exercises the discovery path on a technical book; the
  profile path is Dune-only, so the gold should not pretend to test profile
  coverage.
- Event ids are fragile across reader changes. The held-out gold should judge
  **status plus a cited page and answer label/quote**, not a Dune event id.
- The short-name direction matters: `Duncan` → `Duncan Idaho` is not the same
  question as `Idaho` → `Duncan Idaho`; `Paul` is ambiguous between
  `Paul Atreides` and `Paul Muad'Dib`. A gate must handle ambiguity by refusing,
  not by picking the larger candidate.

## Decision

**P0: Build and run a blind held-out prompt gold on two unseen documents
(Bohm and HTML5), authored before running.** Gate: exact ≥ 0.90 and
false answers = 0. Do not add a short-name merge or a model parser before this
passes.

**P1 (conditional):** if P0 passes and the residual is identity, build a
conservative short-name gate with provenance evidence:
- the short surface is a unique candidate or a roster entry,
- one admitted entity accounts for its mentions (subset or overlap), and
- a positive/negative pair gold shows **0 false merges**.
`Paul` must refuse while it is ambiguous between two admitted entities.

**P2 (deferred):** same-prompt pronoun resolution (the previous sentence's
unique subject) only if P0 shows it is a frequent residual; its own pronoun gold,
gate ≥ 0.95 and 0 wrong bindings. The 0.45 resolver in `0079` is the warning.

## Tasks

- [ ] `tests/gold/prompt-holdout-bohm.tsv`: 30 prompts from *The Undivided
      Universe*; definitions, relative/control, multi-sentence, possessive,
      coordination. Expected status, page, and answer label authored from the
      source before running.
- [ ] `tests/gold/prompt-holdout-html5.tsv`: 20 prompts from the HTML5
      Cookbook; the same classes over technical terms, plus a scope and a
      definition.
- [ ] A runner over the real `rheo ask` path (not the library) that records
      status, cited page, answer label, and the false-answer count; print the
      residual class.
- [ ] Gate: exact ≥ 0.90, false answers = 0. If it fails, record the residual;
      do not edit the gold to pass.
- [ ] Only if the residual is identity: expand `dune-identity-pairs.tsv` with
      `Gurney` / `Gurney Halleck`, `Paul` / `Paul Atreides`,
      `Duncan` / `Duncan Idaho`, and negatives `Baron` / `Baron Vladimir
      Harkonnen`, `Paul` / `Paul Muad'Dib`. Measure a candidate gate; 0 false
      merges.
- [ ] Record the loser in `docs/decisions/0086-...` once the phase is measured.

## Result (`0086`)

The P0 held-out gold ran on **Atiyoga** and **HTML5 Cookbook**: 46 prompts,
**31/46 (0.67), 0 false answers**. The 0.90 target is not met. The residual is
6 evidence/definition-selection misses, 3 identity/short-name misses, 2
morphology misses, 1 definition-term phrase miss, 2 possessive/relative
definition misses, and 1 query-slot miss. The four clause rules were not the
main residual. See `docs/decisions/0086-heldout-generalization.md`.

## Falsifier

- A held-out prompt answers the wrong event, or a non-answer prints rows: the
  rules do not generalize; P0 fails and the residual class is the next phase.
- A correct held-out answer is lost because the gold's ids changed: the gold
  format is wrong; fix it to status + page/label before judging.
- A short-name gate later produces a false merge on a negative pair: the gate is
  not admissible.

## Losers

- **A short-name prefix merge now.** Candidate counts are not identity evidence;
  the identity gold already marks `Duncan Idaho` / `Idaho` as no evidence without
  a roster.
- **A model parser now.** The 30/30 is self-graded; a parser before a blind
  held-out set would be tuned to the same gold.
- **Cross-sentence pronoun resolution now.** 0.45 precision in `0079`; a narrow
  same-prompt rule needs its own gold.
- **Tuning the 30-prompt gold.** The gold is the exam; editing it to pass a new
  rule would hide the overfit.

## Sources

- `tests/gold/dune-role-prompts.tsv`, `rheo-read/tests/prompts.rs` — 30/30,
  0 false answers.
- `rheo-read/tests/roles.rs`, `tests/gold/dune-role-gold.tsv` — 48 rows,
  patient 0.98, exact 0.96.
- `tests/gold/daily-trial.tsv` — 25 first-command prompts over four documents.
- `tests/gold/dune-identity-pairs.tsv`, `rheo-read/tests/identity.rs` — eight
  pairs; short-name splits and the recorded “no evidence without roster”.
- Discovery ledger `entities.tsv` — `Gurney` 69 candidate / `Gurney Halleck` 23
  admitted; `Paul` 105 / `Paul Atreides` 15 / `Paul Muad'Dib` 11; `Duncan` 59 /
  `Duncan Idaho` 21 / `Idaho` 207.
- `docs/decisions/0079-discocirc-review.md` — pronoun precision 0.45.
- `docs/decisions/0085-prompt-clause-rules.md` — the four rules and the
  model-parser trigger.
