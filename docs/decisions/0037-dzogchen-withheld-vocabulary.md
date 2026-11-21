# 0037 — Dzogchen withheld-vocabulary gate

**Status:** Accepted (translator recovery gate, 2026-11-21).
**Context:** The three Dzogchen page splits use the exact lexicon as schema, and
the ablation gate proves only refusal safety. The missing evidence was recovery
of a source-only value after it was removed from the lexicon.

## Rule

Remove five values from every predicate role in
`corpora/lexicon/dzogchen-outer-inner.lex`:

```text
c_outer_purity
c_inner_equalness
c_outer_vase_empowerment
c_inner_secret_empowerment
f_five_families
```

A deterministic **role-prefix proposer** turns a normalized surface into a
candidate (`outer purity` -> `c_outer_purity`; `five families` ->
`f_five_families`). The proposer does not read the source and does not know the
expected constant. The **source-attested gate**
`tests/gold/dzogchen-withheld-gate.tsv` attests only five
`(predicate, constant)` pairs with a page/quote. `admit` accepts a candidate only
when the gate has the pair and non-empty evidence.

The gate is a hand-authored artifact over the same OCR pages; this tests the
admission path and source attestation, not open-domain lexical induction.

## Evidence

Command: `cargo test --test dzogchen_withheld -- --nocapture`.

```text
R6.8 dzogchen withheld: withheld=5 ablated=11 gate=5 recovered=5/5
  gate_accepts=5/5 false_accepts=0 refusals=4/4 no_gate_refused=5/5
  spans=5/5
```

- All 11 constant roles are removed; the exact lexicon cannot recover them.
- **5/5** withheld positives recover as `Observed` with
  `ClauseBasis::Definitional` and the gate's evidence.
- **4/4** unattested probes refuse with `GateRefused`; zero false accepts.
- Without the gate, the same candidates refuse **5/5**.
- Every recovered clause keeps `dz:p22`.

## Boundary

- The proposer is a role-prefix normalization, not a model. It does not map
  arbitrary English to a constant.
- The gate is source-attested but hand-authored; it is not generated from a
  definitional field parser yet.
- This is a recovery gate for withheld **values**, not a held-out vocabulary
  split over new terms. A model proposer would be measured separately.
- `c_outer_purity` etc. are the same constants used by the outer/inner engine
  oracle; no engine semantics changed.

## Falsifiers

- A withheld value recovers without a gate row.
- An unattested probe is accepted.
- A recovered clause is not `Observed` or lacks the gate evidence.
- Removing the gate still recovers a value.
- The test is reported as open-domain translation.

## Consequences

- The Dzogchen withheld-vocabulary gate is met: recovery 5/5, refusals 4/4,
  zero false accepts.
- The only open engineering-review item is the conditional support-role
  projection; it waits for a query that needs it.
- The next corpus step is Introduction pages 23–26 and the remaining chapters.
