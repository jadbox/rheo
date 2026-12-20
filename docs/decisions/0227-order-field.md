# 0227 — The Order Field: one carrier, one movement, one law, many projections

**Status:** Accepted (2026-12-20).

## Source

Bohm & Hiley, *The Undivided Universe*:

- **Undivided wholeness** (§2.1–2.2, §5.1): the whole context is prior to
  separable parts; an observed property is a cut in a context, not an
  independent atom.
- **Order** (§15.6): similar differences and different similarities of those
  differences; an order of orders at their points of contact.
- **Implicate/explicate order** (§15.5): an explicate order is a partial
  projection of a wider implicate organization.
- **Holomovement** (§15.3): persistent forms are recurring enfoldments and
  unfoldments of one movement, not permanent entities.
- **Active information** (§3.2): form organizes activity; a distinction is
  active only when masking it changes actual work.
- **Limited mirrors** (§15.13): every projection abstracts and is partial.

This is an engineering order, not a physical claim. The obligation is tighter:
one carrier and one movement, with named projections and refusals.

## Diagnosis

Rheo's top ontology is unified (`order.rs`, `cross_order`,
`rheo_effect::Envelope`, `LearningLedger`, `holomovement`), but the semantic
core is federated:

- `first_order.rs` owns `Term`/`Atom`/`Formula` plus a bounded tableau and
  lowers to `Spec` after the fact.
- `spec.rs`/`core_ir.rs` own a separate `Effect`/`Spec`/`Body`/`CoreIR`
  world.
- `cross_ledger.rs` owns `SemanticClaimNode` and joins through `Spec` keys.

The order law is therefore a sidecar instead of the carrier. Every new law is
re-expressed across parser, frames, formula, spec, claim, grid, and envelope.
The fix is not a crate merge; it is one semantic carrier behind the existing
order law.

## Law

1. **One carrier.** `field::Cell` is one distinction: `path` (order address),
   `label`, `contact`, `polarity`, `tier`, `scope` (context, guards,
   exclusions, falsifier), and `support` (spans, premises, rule). Its `key()`
   is content-addressed and excludes support; `digest()` includes support.
   Repeating a claim adds spans to one cell, never strength or a second cell.
2. **One grid lowering.** `Cell::grid()` lowers a cell to the shared rooted,
   prefix-closed `DistinctionGrid`; the contact value carries polarity, tier,
   scope, and label so opposite or guarded distinctions cannot silently join.
3. **One movement.** `field::Field` is append-only: `Observe`, `Admit`, and
   `Retract` events. Cells are a materialized projection; `Field::replay`
   rebuilds them from the movement and `digest()` covers the materialization.
4. **Qualifiers stay explicit.** Polarity, tier, scope, interval, and order
   level remain separate dimensions on the one cell. Undivided wholeness is
   not untyped flattening.
5. **Many projections, no duplicate stores.** `Formula`, `Spec`, claims,
   proofs, and envelopes are views over cells. `OutcomeForm` stores its claim
   label and cells; `Outcome::argument_specs` re-spans the cells and projects
   `Spec` from them instead of storing a second semantic copy.
6. **Adapters propose; the gate admits.** Parsers, code adapters, and plugins
   propose cells or enfoldments. Only admitted events enter the field; no
   adapter writes final answers or hidden facts.
7. **Active information is a projection difference.** A cell, law, frame, or
   connector is active only when masking it changes the actual projected
   envelope, proof, plan, or test digest. Unchanged is `advisory`.

## V5.0 landed slice

- `crates/rheo-reason/src/field.rs`: `Polarity`, `Scope`, `CellSpan`,
  `Support`, content-addressed `Cell`, `Cell::grid()`, append-only
  `Field`/`FieldEvent`, replay, and digest.
- `crates/rheo-reason/src/first_order.rs`: `OutcomeForm` carries the claim
  label plus field cells; `Formula` projection emits effect cells directly;
  `Outcome::argument_specs` re-spans cells and projects `Spec` from them.
- Tests: `field::tests::*` (3), `first_order` **41** including
  `formula_readings_are_field_cells_projected_to_specs`; `cross_ledger` **6**;
  `rheo-host cross_answer` **2**; `self_dogfood` **5**; clippy clean.
  Benchmarks preserved: FOLIO **100/204 correct, 0 wrong definite**, 78
  uncertain, 26 refusals; ProofWriter dev open **181/199** (18 NAF-dependent),
  closed **199/199**, 0 refused, 199 replayed.

## Open slices

- **V5.1 — Express one parser law as an admitted enfoldment.** Pilot the V4.39
  relative guard as field data: one enfoldment/guard cell projects once to the
  formula reading, `Spec`, proof, and cross-projection; masking it changes a
  digest or reports `advisory`. Falsifiers: relative-guard tests, first-order,
  FOLIO `0 wrong definite`, ProofWriter.
- **V5.2 — One proof/witness carrier.** Move first-order tableau/readings onto
  the shared proof/witness/field events; tableau remains a search strategy, not
  a second semantic store. Falsifiers: proof replay, first-order, ProofWriter
  replay.
- **V5.3 — Cross-ledger as field projection.** Replace
  `SemanticClaimNode`/`CrossLedger` storage with field cells/projections; keep
  cross-projection joins on the same order law and stale replay refusal.
  Falsifiers: `cross_ledger` **6**, `cross_answer` **2**, `self_dogfood` **5**.
- **V5.4 — One active-information delta.** One mask/project/compare-digest law
  for readings, frames, connectors, plans, tests, answers. Falsifiers:
  `cross_answer`, `order_plan`, `form_order` masks.
- **V5.5 — Parser/frame laws as data.** Move open-class construction branches
  into admitted enfoldments/construction tables; each surface adapter proposes
  only. Falsifiers: constructor ablation, benchmark gates with zero wrong
  definite answers, replay from the field.

## Falsifiers

- `cargo test -p rheo-reason --lib field` and
  `first_order::tests::formula_readings_are_field_cells_projected_to_specs`:
  repeated observation merges support on one form; retraction is named and
  replayable; cell grids are rooted, prefix-closed, and qualifier-sensitive;
  formula readings store cells and project `Spec` with requested spans.
- A pilot law must project once to formula, `Spec`, proof, and envelope; if it
  needs a per-layer special case, the carrier is not yet one.
- Benchmarks must preserve FOLIO `0 wrong definite` and ProofWriter open/closed
  replay results; no capability may be bought with silent omission.
