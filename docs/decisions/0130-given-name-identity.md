# 0130 — Given-name identity

**Status:** Accepted (2026-11-24).
**Context:** A reader of a narrative asks `who is Paul?` when the document calls
the person `Paul`, `Paul Atreides`, and `Paul Muad'Dib`. The index admits
`Paul Atreides` and `Paul Muad'Dib` as separate entities, so a bare `Paul`
refused with `no entity named Paul` and a suggestion. `0091` already bridges a
*unique* given name (`Gurney` -> `Gurney Halleck`); a *tie* (`Paul`) deliberately
refused. This note extends the tie case from a refusal to a labelled inference.

## Law

1. A bare title-case name is the **given name** of an admitted two-token name
   whose first token it equals (`Paul` -> `Paul Atreides`). It is a query-time
   bridge, never an observed identity; the roster stays the only authoritative
   alias source.
2. **Unambiguous** — exactly one full name — answers that entity, noted
   `inferred: X is the given name of Y`.
3. **Ambiguous** — two or more full names — answers with the set: `` `Paul` is
   the given name of Paul Atreides, Paul Muad'Dib; the full name disambiguates``.
   It never picks one; the tie rule is unchanged.
4. A **three-token concept** (`Bohr Atomic Physics`) is not a name and never
   answers a bare `Bohr`, so `who is Bohr` stays `unknown` (unchanged from
   `0091`).
5. The short-name map, the identity gate, and the ledger are unchanged. The new
   bridge fires only after `entity_match` and the short map both miss.

## Measurement

- `rheo-read/tests/query.rs::a_bare_given_name_resolves_to_its_full_name`:
  `who is Gurney?` -> `Gurney Halleck`; `who is Paul?` -> both full names, no
  `no entity named` refusal.
- Dune deterministic `who is Paul?` -> `the given name of Paul Atreides, Paul
  Muad'Dib`; with the roster -> `Paul Atreides` (987 mentions), unchanged.
- `rheo-read/tests/short_names.rs` (a tie refuses) still passes: the short map
  and `entity_match` are untouched.

## Boundary

- "Many names" (`Muad'Dib`, `The Preacher`, `Usul`) are roster aliases, not
  string inference. The given-name bridge does not merge `Paul Atreides` and
  `Paul Muad'Dib`; it reports them.
- A given name is only the first token of a two-token name; titles, surnames,
  and three-token concepts are excluded.

**Falsifiers:** a bare given name resolves when the book has two people with that
given name; `Bohr` answers `Bohr Atomic Physics`; the tie picks one Paul; the
short map or the identity gate regresses.
