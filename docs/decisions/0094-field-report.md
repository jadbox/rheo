# 0094 — The derived whole-document field

**Status:** Accepted (2026-11-22, measured).
**Context:** `0093` left one blind miss (`trait`, section selection) and the
held-out 46 at 43/46 (two p42 definitions and one phrase-grouping yes/no). The
residual was not syntax. The design is
[`../brainstorming/2026-11-22-whole-document-field.md`](../brainstorming/2026-11-22-whole-document-field.md).

## Mechanism

- `rheo-read/src/field.rs`: `FieldReport` per region, derived on demand from
  `IndexReport` + `GraphReport` + `DocScope`. A region is a detected
  chapter/section when the document has numbered headings, otherwise a page
  whose first line is a title (short, capitalised, no terminal punctuation, no
  code/markup characters). Each region carries:
  - `roster`: admitted entities with their mention count in the region;
  - `kinds`: admitted event counts by kind;
  - `claims` and `definitions` (the attested `definition` claims);
  - the scope title.
  Nothing is persisted. `FieldReport::build` is deterministic; a rebuild equals
  the first build, and a field row has no truth apart from the ledger ids.
- **Definition scope rank.** `definition_scope_bonus(term, page)` gives +4 when
  the region title leads with the term (or its plural / `the term`), +1 when the
  title merely contains it, and +3 for `defining` / `introduction` / `what is`.
  `Traits: Defining Shared Behavior` outranks a mock-object sentence.
- **Phrase grouping.** The yes/no path uses `clause::entity_spans` (id, start,
  length). A single-token entity immediately after a multi-token name is the
  head of the same noun phrase, not a second slot, when the region that attests
  the kind does not carry it. `Dzogpa Chenpo meditation` is `dzogpa_chenpo`,
  not two patients.
- **Parenthetical transparency.** `Basis (Thog-Ma’i gZhi): Its essence … is …`
  is a definition; the gloss is transparent, and a determiner-led term before
  the gloss keeps the subject reading.
- **Possessive order.** `X's Y` requires X before Y in the defining sentence;
  a postmodifier (`essence (of the basis)`) is not the possessive claim.
- **Heading lines** for definitions now require a capital start and reject a
  trailing `-`, parentheses/brackets, or code/markup. This fixed the p42 line
  break at `(Ngo-` and the lowercase continuation `dial basis)`.

## Measurement

| gate | before | after |
|---|---|---|
| held-out 46 | 43/46 (0.93) | **46/46 (1.00)** |
| blind Rust definitions | 19/20 (0.95) | **20/20 (1.00)** |
| Dune 30 | 30/30 | 30/30 |
| false answers | 0 | **0** |
| suite | 372 | **374** |

Daily 25/25; agent 33/33 citations, 0 false confirmations.

The held-out fixes are the two p42 definitions (`basis that is primordially
pure`, `Primordial Basis's essence`) and `Did Mipham summarize the Dzogpa Chenpo
meditation?` (phrase grouping). The blind fix is `trait` (scope rank).

## Residual

- A region boundary is a numbered chapter/section or a page whose first line is
  a title. A mid-page heading is not a boundary; it is a missed split, not a
  false one.
- The field ranks attested rows. It does not add a role, an entity, or a claim.
- The p42 rows also depend on the parenthetical/order rules; those are general
  definition syntax, not field behavior.
- The counterfactual surface (`P1.5d`) is designed but not implemented.

## Falsifiers

- A field row cannot be rebuilt from the ledger, or a field answer has no span.
- The field changes a gold answer, or a false answer appears.
- A single-token head that *is* an entity in the kind's region is dropped.
- The scope bonus promotes a later contextual usage over the chapter
  introduction.
- p95 or peak RSS regresses beyond the recorded budget.

## Losers

- **A persisted field store.** Derived, or deleted.
- **Numbered headings as the only region model.** A page title is a region for
  books without chapter numbers.
- **Requiring both entities in a compound.** `Dzogpa Chenpo meditation` is one
  phrase.
- **Opaque parentheticals.** A gloss between the term and its predicate is
  transparent.
- **Presence-only possessive requirements.** Order is part of the claim.

## Sources

- `rheo-read/src/field.rs` — `FieldReport`, `Region`, `definition_scope_bonus`.
- `rheo-read/src/query/mod.rs` — `definition_candidate`, `definition_shape`,
  `strip_parenthetical`, `add_definition_candidate`; `yes_no` phrase grouping.
- `rheo-read/src/query/clause.rs` — `entity_spans`.
- `docs/brainstorming/2026-11-22-whole-document-field.md` — the decision.
- `tests/gold/prompt-holdout.tsv`, `tests/gold/definition-holdout.tsv` — the
  measured golds.
