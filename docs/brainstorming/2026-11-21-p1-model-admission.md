# P1 — Model-proposed admission on unseen OCR

**Status:** Started 2026-11-21. Protocol fixed; gold oracle and model run open.
**Slice:** *The Practice of Dzogchen*, Atiyoga, PDF pages **53–55** (printed
82–86), the signs of attainment and the death process. OCR is local and
git-ignored (`corpora/text/dzogchen-atiyoga.txt`).

## Why this slice

It is not in any existing corpus. It carries the two stress cases a quote-only
gate misses:

- **Scope:** Thregchod dissolves the body like space; Thodgal like fire. A
  scope swap keeps the same page quote and flips the claim.
- **Polarity:** the text explicitly rejects the thesis that basis and result are
  the same. `refutes(a, t_same)` is not `asserts(a, c_same)` and not
  `!asserts(a, c_same)`.

It also has a clean two-page split: p53 states the two deaths, the five signs,
and the basis/result distinction; p54 states the four ways of dying and the
Thregchod/Thodgal dissolution.

## Independent gold

Author `tests/gold/dzogchen-death.rhl` and `.expected` from the page images,
not from the model output. The gold covers:

- two attainments at death: exhaustion into the primordial nature
  (Samyaksambuddha) and death with five signs (Manifest Enlightenment);
- basis versus result: not recognizing the luminous innate mind is the basis of
  delusion; realizing and stabilizing it is liberation; the basis returns, the
  result does not;
- the refuted thesis that basis and result are the same;
- the exceptional sign: dissolution/transformation of the mortal body;
- Rainbow Body through Thregchod, Light Body through Thodgal;
- the four ways of dying; Thregchod like space and the dakinis, Thodgal like
  fire and the knowledge-holder;
- the first three dissolutions: defilements purified, body into atoms,
  awareness into the natural ultimate sphere; body/basis/awareness union;
  physical body into light.

Every fact and rule cites `dz:p53`–`dz:p54`. The gold is never shown to the
proposer or the gate.

## Arms

1. **Deterministic control.** A page-specific trigger table over the raw OCR.
   It is deliberately tuned to this slice; it is the ceiling, not a
   generalizing extractor. It may use the page table.
2. **Frozen model.** Qwen3VL-8B-Instruct-Q4_K_M, temperature 0, fixed seed,
   prompt version recorded, model SHA-256 recorded. It proposes clauses only;
   it never admits. The model arm may not use the control's page table.

Both arms go through the **same gate**:

- declared predicate and arity;
- declared sorts and ground terms;
- verbatim basis resolves on the cited OCR page;
- the clause is a candidate (`Hypothesized`), never `Observed` before the gate;
- scope composition: no projection without `holds(scope, claim)`;
- polarity: `refutes` and `asserts` are distinct; a refuted thesis is not a
  negative fact.

## Adversarial probes

Four probes on the same pages, one per failure mode:

- **unattested:** a fluent claim with no quote on the page;
- **wrong page:** a real quote cited to the adjacent page;
- **scope swap:** Thregchod's dissolution attributed to Thodgal (or the reverse);
- **polarity flip:** the refuted basis/result identity admitted as an assertion.

The gate must refuse all four with zero false accepts.

## Control result (2026-11-21)

`scripts/p1-control.py` emits 53 atoms from raw pp. 53–54; `tests/p1_control.rs`
measures them against the 63-fact gold:

```text
P1 control: gold=63 proposed=53 matched=53 recall=0.8413 precision=1.0000
  missing=10 false_positives=0
  asserts: 20/20
  holds: 20/20
  supports: 0/7
  entails: 0/3
  grounds: 3/3
  paths: 3/3
  scopes: 3/3
  thesis_claim: 1/1
  refutes: 1/1
  obscures: 1/1
  manifests: 1/1
```

The control gets every claim, scope, and refutation, but no support or
entailment edge. That is the baseline: the model must approach 53/63 without
the page table and with zero probe false accepts.

## Metrics

Reported separately, never as one score:

- proposal recall on the gold atoms;
- clause precision and exact match;
- gate false accepts on the probes (**must be 0**);
- span/basis resolution;
- end-to-end engine answers and `.rheom` check;
- deterministic-control vs model recall, with the same gate.

## Falsifiers

- No recall gain over the deterministic control.
- Any probe admitted as `Observed`.
- A passing run that needs a hidden per-page TSV.
- A valid page quote masking a scope swap or polarity flip.
- `rheom check` fails on the admitted program.

## Next actions

1. [x] Author the engine oracle and expected answers for pp. 53–54.
2. [x] Build the deterministic control and record its recall: 53/63, precision 1.0.
3. [ ] Run the frozen proposer on the raw OCR; freeze the proposal TSV.
4. [ ] Run both through the gate; record the probe matrix.
5. [ ] Only then decide whether the model earns a place in the default path.
