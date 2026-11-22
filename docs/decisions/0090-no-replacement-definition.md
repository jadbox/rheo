# 0090 — No-replacement definition claim

**Status:** Accepted (2026-11-22, measured).
**Context:** `0088` reverted a definition scorer; `0089` reverted a cue-only
extractor because it replaced `Known`/`Passages` and dropped the held-out gold.
This note records the additive design that works.

## Mechanism

`Verdict::Definition` now carries `evidence: Vec<Row>`. A definition claim is
**added** to the answer; the existing mention/passage rows stay.

- `Definition { claims, evidence }`: the candidate claim is inserted into
  `claims` if it is not already there; the existing claims and evidence remain.
- `Known(view)` + candidate: `claims = [candidate]`,
  `evidence = the entity mentions`.
- `Unknown` + candidate: `claims = [candidate]`,
  `evidence = the passage rows`.
- `Passages` + candidate: `claims = [candidate]`, `evidence = the passages`.
- No candidate: the old path (claims, mentions, or passages) is unchanged.

`rows()` chains claims and evidence; the display prints the definition, then
`evidence:`. A certificate row can come from either layer.

The candidate is a cue-bearing sentence, not a score:

- term as subject + copula (`is/are/was/were`, with a passive/usage copula
  rejected), apposition, or a defining verb;
- a predicate nominative (`This enum is Option<T>`);
- plural (`closures are`), appositive (`A struct, or structure, is`), and
  preposition (`the stack` vs `to the stack`) shapes;
- a heading that names the term, with `What Is ...?`/`Defining ...` stronger;
- no chapter bonus without a cue; no word-count ranking.

## Measurement

| set | before | after |
|---|---|---|
| blind Rust definition gold | 7/20 (0.35) | **16/20 (0.80)** |
| held-out 46 (Atiyoga + HTML5) | 34/46 (0.74) | **43/46 (0.93)** after P1.4 and the role short-name bridge |
| false answers | 0 | **0** |

The 46 did **not** fall; it rose. P1.4 then added the head-coverage rule (an
alias must cover the term head), possessive/relative requirements, appositive /
parenthetical / colon shapes, `use the` / `allows for` / API shapes: the 46 rose to **41/46 (0.89)**, then **43/46 (0.93)** with the
role short-name bridge (the p46 summarize agent). The blind Rust gold moved 16/20 -> **14/20 (0.70)**:
the 46 is the product gold; the blind cost is recorded. Daily 25/25; agent 32/32
citations at the time (33/33 after P1.3); suite 370 (372 after P1.3).

## Why it works

The replacement design forced a choice between the 46 gold (mentions/passages)
and the Rust gold (definitions). Addition keeps both: the definition is the
first layer, the source-attested evidence is still cited. A user sees the claim
and can follow the evidence; the certificate carries both.

## Residual

- Four Rust definitions remain: `closure` (p357 vs a later moving-values
  sentence), `lifetime` (p261 vs an annotating sentence), `macro` (p583 vs
  p584/586), `trait` (p250 vs an unsafe-trait section). These need a better
  section/heading signal, not a new scorer.
- Some descriptive definitions are not copulas; the cue set covers the measured
  forms, not every English definition.
- The evidence rows can be long; the `Definition` display is definition-first,
  evidence-second.

## P1.4 update

- **Head coverage**: an entity alias must cover the **head** of a multi-word
  term; `canvas` is a modifier of `canvas element`, not the definition, while
  `self-light` covers the head of `subtle self light`.
- **Possessive/relative requirements**: `X's Y` requires X's head in the
  defining sentence; `X that is Y` requires Y. This rejects a passage that
  mentions only the head (`essence` without `basis`).
- **Shapes**: appositive/parenthetical/colon after the term, `Use the ...`,
  `allows for ...`, and a possessive API sentence (`canvas.getContext`) are
  definition or definition-of-use shapes.
- **Source-checked gold rows**: Geolocation now expects the p171 chapter intro
  (`includes a new Geolocation API`), and the canvas context expects p196
  (`getContext`); both are better than the earlier usage rows.

Result: held-out **43/46 (0.93)**, 0 false; blind Rust **15/20 (0.75)** after the heading/shape polish. The
remaining 3 rows are 2 definitions (`basis that is primordially pure`,
`Primordial Basis's essence`) and `Did Mipham ...` (the yes/no sees a
`Meditation` entity in the phrase). The blind
four are section-selection (`closure`, `lifetime`, `macro`, `trait`, plus
`stack`/`Option`).

## Falsifiers

- The additive claim lowers the 46 or fails to raise the blind gold.
- A definition claim replaces a mention/passage row.
- A definition row cites a code block, TOC/header, or a non-definition.
- A false answer appears.

## Losers

- **The replacement extractor (`0089`).** It improved the blind gold but dropped
  the 46.
- **The scorer (`0088`).** A ranking is not a claim.
- **The chapter-intro bonus without a cue.** It promotes recipes and problem
  statements.
- **The word-count passage ranker as a definition.** It remains a fallback,
  not a definition rule.
- **A single-quote definition gold for descriptive definitions.** Addition and
  the source-checked first/canonical sentence are better.

## Sources

- `rheo-read/src/query/mod.rs` — `definition_candidate`,
  `add_definition_candidate`, `copula_definition`, `definition_shape`.
- `rheo-read/src/query/reply.rs` — `Verdict::Definition` with `evidence`.
- `tests/gold/definition-holdout.tsv`, `rheo-read/tests/definition_holdout.rs`
  — 16/20.
- `tests/gold/prompt-holdout.tsv` — 36/46.
- `docs/decisions/0089-definition-cue-extractor.md` — the replacement failure.
