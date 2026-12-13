# 2026-11-22 — Should the next phase make every reader answer proof-carrying?

## Question

Should the next phase make the reader’s answers **source-attested
certificates** — one ledger certificate, checked independently, with every
answer row referencing a fact — instead of adding more query shapes?

## Evidence

- Profile `who died?` on Children of Dune: rows carry `"proof": null`;
  `"validation": "ok"` is a narrative audit of the event table, not a
  certificate of the answer.
- Discovery `how many kill events`: `"proof": null`.
- Discovery `who is Everett?`: **12/12** rows `"proof": null`; `what is the
  implicate order?`: 2/2 `"proof": null`.
- Discovery `who killed Agarves?` carries a readable trace string
  (`kill(e_…), event_page(…), event_quote(…), agent(…)`), but it is not a
  `.rheom` and `check` cannot verify it.
- The engine’s `.rheom` baseline on `tests/gold/argument.rhl`: **10,339 bytes,
  42 facts, 42 proof nodes**; `rheo-llm check` verifies it.
- The reader’s ledger (`events.tsv`, Dune v16) and the profile’s
  `narrative.rhl` are the provenance sources; the reader emits neither.
- QA is broad: 48 general questions (`0078`) and 22 scientific questions
  (`0082`), 0 wrong answers found. The proof surface is unchanged.

## Constraints

- One complex, one ledger; no second store, no manual sync hook.
- Observed facts keep spans; Observed never upgrades; unknown abstains.
- Keep the `.rheom` hash/check contract (`0006`); answers must not change.
- No new dependency; the reader already depends on `rheo-reason`.
- The profile’s curated roles and the discovery role gold (0.85/0.83) must not
  be laundered by a proof.

## Voices

### Carmack

Ship the smallest checkable unit: a fact id plus a quote/page/text-hash. Do not
run a Datalog closure for an observed event; the proof of “Stilgar killed
Agarves” is the span and the quote, not a derivation. A per-answer manifest with
`event`, `page`, `quote`, `role`, and a text hash can be checked in milliseconds.
Measure certificate bytes and check time; delete the readable trace strings and
`proof: null`. The full `.rheom` is for derived facts. Falsifier: a tampered
quote or role passes.

### Hiley

The ledger is the whole; a certificate is a projection, not a parallel atom.
One certificate per ledger, with answer rows selecting facts, not one proof per
row that can drift. The distinction between Observed and Inferred is the point:
an observed fact’s proof is its source relation (span, quote, gate), a derived
fact’s proof is the rule step. The profile narrative and the discovery graph
are two projections; do not let the certificate become a third. Falsifier: two
certificates for the same ledger disagree; a sync hook appears.

### Data

The evidence is the rows above: 12/12 mentions, profile rows, counts have
`proof: null`; `validation: ok` is not per-row; a citation is not a proof. A
certificate must be independently checkable without the ledger, and a tampered
row must fail. Unknown and refused carry no proof. The readable trace is a
claim, not a check. Falsifier: an answer row has no proof; a tampered row
passes.

## Dialectic

**Agreement.** One certificate per ledger; rows reference fact ids; check the
quote, page, role, and text hash; distinguish Observed from Inferred; no second
store.

**Disagreement.** The container. Carmack wants a light per-answer manifest;
Hiley wants the ledger certificate; Data wants independent checking of both.
The evidence that settles it: the `.rheom` baseline (10 KB, 42 facts) and the
Dune ledger size. Measure the full certificate and a light manifest; choose the
smallest that a tampered quote/role/page cannot pass.

**What settles it.** A tamper test on quote, page, role, and text hash; a byte
and check-time budget; the 356 existing answers unchanged.

## Critique

The unexamined assumption: a proof of an **observed** event is the same kind of
thing as a logical derivation. It is not. The certificate must carry the tier
(`Observed` / `Inferred` / `Hypothesized`) and the gate decision; `check` must
verify the span/quote for Observed and the rule step for Inferred, and must
never upgrade. A single proof string that mixes both hides that distinction.

The loser is not only `proof: null`; it is the idea that a readable trace is a
certificate.

## Decision

**Accept: the next phase is the proof-carrying reader.** One ledger
certificate, one check, every answer row referencing a fact; the reader’s
answers become independently verifiable against the source text.

## Tasks

- [ ] Define the reader certificate: `event`, `event_kind`, `event_page`,
      `event_quote`, `event_role`, `passage`/`mention`, a text hash, and a tier;
      spans are source labels, quotes are checked against the text.
- [ ] Emit the certificate from `rheo-read` (`--rheom`/`--certify`) for the
      ledger; the answer names its row fact ids. No second store.
- [ ] Add `reader-check` (or extend `check`) to verify quote, page, role,
      entity, text hash, and row references; a tampered quote/page/role fails;
      unknown/refused carry no proof.
- [ ] `ask --json` rows carry a non-null `proof` for every answer row, on both
      the profile and discovery paths; the readable trace is retired or becomes
      the fact id.
- [ ] Measure the certificate size and check p95 on Dune (191 pages) and the
      Bohm book (670 pages); set the budget from the measurement, not a guess.

## Falsifier

A tampered quote, page, role, or text hash passes; an answer row has
`proof: null`; a proof-checked answer differs from the uncertified answer; the
certificate needs the ledger to check.

## Sources

`rheo-read/src/query/reply.rs` (`Evidence.proof`, `Row.proof`),
`rheo-read/src/bin/rheo-read.rs` (JSON rows),
`src/bin/rheo-llm/ask.rs` (profile JSON `proof: null`),
`docs/decisions/0006-rheom-format.md`, `0015-predicate-local-rederive.md`,
`docs/archive/rheo.tools.md`, `docs/decisions/0078-qa-pass.md`,
`docs/decisions/0082-bohm-scientific-qa.md`. Baseline:
`rheo rheom tests/gold/argument.rhl -o /tmp/argument.rheom` → 10,339 bytes,
42 facts, 42 proof nodes. Personas are reconstructions, not quotations.
