# 0091 — Short-name identity and candidate mentions

**Status:** Accepted (2026-11-22, measured).
**Context:** P1.3: a unique short name should resolve to one admitted entity; a
tie, a title, or a modifier of a longer concept should not; a one-mention
candidate should be a labelled mention, not a hard refusal.

## Mechanism

- **`short_name_map`**: the first token of a **two-token** admitted name maps to
  that entity only when it is unique, not a title, not a stopword/question word,
  and not a direct one-token alias of any entity.
  - `Gurney` -> `Gurney Halleck`; `Mipham` -> `Mipham Namgyal`;
    `Duncan` -> `Duncan Idaho`.
  - `Paul` -> two admitted Pauls: no map.
  - `Baron` -> a title: no map.
  - `Bohr` -> the first token of the three-token concept `Bohr Atomic Physics`:
    no map. The daily trial's `who is Bohr` stays `unknown` with a suggestion.
  - `Idaho` -> a direct one-token alias: the direct match wins.
- **`aliases`** appends the short map to the query aliases; the ledger and the
  identity gate are unchanged. This is a query-time resolution.
- **`role_matches`** bridges an event role that uses the **candidate** id
  (`mipham`) to the admitted query entity (`mipham_namgyal`) when the
  candidate's display has the unique short name. The ledger role stays
  source-attested; the query entity is the admitted whole.
- **`candidate_entity`** finds a unique source-attested candidate (not admitted)
  for a name. `who_is` answers with a `Known` view and the note
  `candidate mention (not admitted)`; a one-mention name is not a refusal.

## Measurement

- `rheo-read/tests/short_names.rs`: `Gurney`/`Duncan` resolve;
  `Paul`/`Baron` do not; `Idaho` direct; `Milarepa` candidate mention.
- Held-out 46: **43/46 (0.93)** after P1.4 and the role bridge, 0 false. The
short map now feeds the graph role roster, so `Mipham summarizes ...` binds the
admitted `mipham_namgyal` and the p46 agent is no longer missing. `Who is Milarepa?` now answers with a
  candidate mention; the `Mipham` event questions remain unknown because the
  Atiyoga event at p46 has `patient=dzogpa_chenpo` and **no agent** — a role
  gap, not identity.
- Dune 30/30; daily 25/25 (including `who is Bohr` -> unknown); agent 33/33
  citations, 0 false confirmations; 372 tests.

## Residual

- A candidate mention is not an admitted merge. It is labelled and cited; the
  ledger keeps the candidate id.
- Titles and three-token names are not short names. `Baron` and `Vladimir`
  (from `Baron Vladimir Harkonnen`) do not resolve; the full surface does.
- The `Did Mipham ...` yes/no still sees a `Meditation` entity in the noun
  phrase; the p46 agent is bound, but the phrase grouping is not complete.
- The certificate role entity may be the candidate id; the display is the
  candidate surface. The certificate is source-attested; it is not an admitted
  entity.
- A short name can be wrong if the book has two people with the same first
  name; the tie rule refuses, but a unique token in this index is not a
  universal fact.

## Falsifiers

- `Paul` or `Baron` resolves to one entity.
- `Bohr` resolves to `Bohr Atomic Physics` on the daily path.
- A short name resolves to the wrong entity on the identity pair gold.
- A candidate mention has no source row.

## Losers

- **A title merge.** `Baron` is not a name.
- **A prefix/modifier merge.** `Bohr` is not `Bohr Atomic Physics`.
- **Merging the index.** The ledger and the identity gate are unchanged; the
  short name is a query alias and a role bridge.
- **A hard refusal for a one-mention candidate.** The mention is labelled.
- **A broad "any token" short map.** Only the first token of a two-token name.

## Sources

- `rheo-read/src/query/clause.rs` — `short_name_map`, `role_matches`,
  `candidate_entity`.
- `rheo-read/src/query/mod.rs` — `who_is` candidate fallback, `unknown_entity`
  allowance, `select`/`yes_no` role bridge.
- `rheo-read/tests/short_names.rs` — the Dune and Atiyoga tests.
- `tests/gold/dune-identity-pairs.tsv` — the index identity gate (unchanged).
- `docs/decisions/0078-qa-pass.md` — `who is Bohr` as a suggestion.
