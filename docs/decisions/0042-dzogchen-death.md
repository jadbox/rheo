# 0042 — Death and attainment: the P1 gold oracle

**Status:** Gold oracle and model gate measured (2026-11-21). The model does not enter the default path.
**Context:** P1 tests model-proposed clauses on unseen raw OCR. The selected
slice is *The Practice of Dzogchen*, Atiyoga, PDF pages 53–54 (printed 82–83):
the signs of attainment and the death process.

## Source and argument

The OCR is local and git-ignored. The gold is authored from the page images, not
from model output, and is never shown to the proposer or the gate.

The modeled argument:

- a Dzogpa Chenpo yogi displays signs of attainment at death;
- two attainments: exhausting the contaminated mortal body into the primordial
  nature (Samyaksambuddha), or death with five signs (lights, sounds, images,
  relics, earth tremblings) as Manifest Enlightenment;
- basis and result are not the same: not recognizing the single luminous innate
  mind is the basis of delusion; realizing and stabilizing it is liberation; the
  basis returns, the result does not;
- the exceptional sign is dissolution/transformation of the mortal body:
  Rainbow Body through Thregchod, Light Body through Thodgal;
- four ways of dying; Thregchod dissolves like space and the dakinis, Thodgal
  like fire and the knowledge-holder;
- the first three dissolutions: defilements purified and body into atoms;
  body/basis/awareness union; physical body into light.

## Engine oracle

`tests/gold/dzogchen-death.rhl` — **63 facts + 3 rules + 20 queries**. Every
fact and rule cites `dz:p53`–`dz:p54`. Command:
`cargo test --test dzogchen_death -- --nocapture`.

```text
dzogchen death: facts=63 rules=3 queries=20 observed=9 inferred=6
  unknown=5 contradictions=0 spans=66/66
```

The oracle checks the scope split directly:

```text
holds(s_thregchod, c_thregchod_space)  observed
holds(s_thregchod, c_thodgal_fire)     unknown
refuted_claim(a, c_basis_result_same)  inferred
asserts(a, c_basis_result_same)        unknown
!asserts(a, c_basis_result_same)        unknown
```

The last three are the polarity probe: a refuted thesis is neither asserted nor
a negative fact.

## Deterministic control

`scripts/p1-control.py` is the page-specific baseline over raw pp. 53–54;
`tests/p1_control.rs` measures it against the gold.

```text
P1 control: gold=63 proposed=53 matched=53 recall=0.8413 precision=1.0000
  missing=10 false_positives=0
  asserts 20/20, holds 20/20, supports 0/7, entails 0/3,
  grounds 3/3, paths 3/3, scopes 3/3, refutation 3/3, manifests 1/1
```

It gets every claim, scope, and refutation, but no support or entailment edge.
This is the ceiling the general proposer must approach without the page table.

## Model arm

Frozen Qwen3VL-8B-Instruct-Q4_K_M (SHA-256
`67d1659bfe71b89d50b45a4ad1a9e5b997e5bb16ce5da66a6a6167abd569e9e2`),
temperature 0, seed 42, prompt `dzogchen-death-proposer-v1`. The frozen
proposal TSV is `tests/gold/dzogchen-death-model-proposals.tsv`.

```text
P1 model: proposals=28 accepted=15 rejected=13 matched=15/63
  recall=0.2381 precision=1.0000 false_positives=0
P1 probes: refused=4/4
P1 rheom: check ok facts=15 proof_nodes=15
```

Rejections: **6** claim term absent from the quote, **2** quote not on the
cited page, **5** unknown claim. The model emitted only `asserts`; it proposed
no holds, scopes, grounds, paths, supports, or entailments. It matched **15/63**
against **53/63** for the deterministic control, so it does not earn a place in
the default path.

The four probes — unattested, wrong page, Thregchod/Thodgal scope swap, and the
refuted basis/result identity posed as an assertion — were all refused. The
accepted program passes `rheo-llm check`:

```text
check: /tmp/opencode/p1-model-accepted.rheom
format: rheom 3
facts: 15
proof nodes: 15
proof verify: ok
certificate: ok
```

## Boundary

- The gold covers pp. 53–54 only. The fourth dissolution is cut off in the OCR
  and is not modeled.
- There is no translator gold yet. P1 is about raw-OCR admission, not labeled
  surfaces.
- The page split for the model gate is p53 dev, p54 held-out; the engine oracle
  covers both.
- The deterministic control is measured at **53/63** atoms; the frozen proposer
  at **15/63**. See
  [`brainstorming/2026-11-21-p1-model-admission.md`](../brainstorming/2026-11-21-p1-model-admission.md)
  for the arms, probes, metrics, and falsifiers.

## Falsifiers

- A gold fact without a page span.
- A scope swap that derives as `scoped_claim`.
- A refuted thesis that is asserted or negated as a fact.
- A model proposal admitted without a verbatim page quote.
- A passing P1 run that needs a per-page constant TSV.

## Next actions

1. Build the deterministic control and record recall.
2. Run the frozen proposer on the raw OCR.
3. Run both through the gate with the four adversarial probes.
4. Decide whether the model earns a place in the default path.
