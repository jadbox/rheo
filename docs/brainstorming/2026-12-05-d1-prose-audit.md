# 2026-12-05 — D1 prose derivability audit

**Method.** Stratified declarative sentences, skipping headings, tables, code
fences, list scaffolding, and page furniture. `docs/whitepaper.md`: 1,503
filtered declarative sentences, 50 evenly spaced. *The Undivided Universe*:
body only (Preface–Ch. 15), 4,094 filtered, 50 evenly spaced. A sentence is
**derivable** only when a stated two-premise rule from the six-rule set yields
it; identity duplicates and paraphrases are excluded.

## Counts

| Doc | n | derivable | close-miss | not | derivable % |
|-----|---|-----------|------------|-----|-------------|
| `docs/whitepaper.md` | 50 | 0 | 1 | 49 | 0.0% |
| *The Undivided Universe* | 50 | 0 | 11 | 39 | 0.0% |
| Total | 100 | 0 | 12 | 88 | **0.0%** |

Rule-of-three 95% upper bound: ~6% per 0/50, ~3% combined. A stratified hand
sample, not a random one; the 0/100 is robust for the six-rule set.

## The 12 close-misses

| # | Loc | Sentence (excerpt) | Why not derivable |
|---|-----|--------------------|-------------------|
| W05 | whitepaper L655 | A definition licenses `enfolded` ... | generic licensing, not `When C, S`; instance is a quotation |
| B03 | book p25 L1236 | This follows from the wave nature ... | bridge is a physical law, not a stated conditional |
| B06 | p48 L2281 | We therefore emphasise ... | causal argument against mechanical push, not a class/property rule |
| B10 | p85 L4011 | ... determine the ratios ... therefore transmissivity | second premise (ratios -> T/R) is unstated physics |
| B11 | p93 L4329 | All this implies ... narrowing down | physical process, not a class link |
| B13 | p111 L5130 | ... irrevocability only when ... | `S only when C`; the instance asserts C (affirming the consequent) |
| B16 | p133 L6237 | This implies ... will not agree | context-dependence principle, not a stated universal |
| B20 | p163 L7707 | if we regard measurement as a disturbance ... | antecedent is a stance, not asserted |
| B23 | p184 L8757 | ... so if this number is large ... | limiting step `e^{-NF} -> 0` is unstated math |
| B27 | p218 L10444 | This implies a helical motion | premise is an equation; bridge is physics |
| B29 | p244 L11969 | It is therefore clear ... cannot be consistent | **modus tollens**, not modus ponens |
| B50 | p401 L19654 | We are therefore free ... | normative permission, not a class/property entailment |

## The five strongest misses

1. **B29 (p244)** — modus tollens: `consistent -> j° positive`; `not j°
   positive`; therefore `not consistent`. Sound, but outside the listed
   fragment. Adding modus tollens gives 1/100 = 1%.
2. **B10 (p85)** — sentence-local `therefore`; the bridge "T/R are functions
   of the coefficient ratios" is unstated physics.
3. **B23 (p184)** — `so`; the limit `e^{-NF} -> 0` is unstated math.
4. **B16 (p133)** — cross-sentence `implies`; the bridge is a
   context-dependence principle, not a stated rule.
5. **B11 (p93)** — cross-sentence `implies`; the inference is an irreversible
   physical process, not a checkable class/property rule.

The nearest genuine definitional chain — "the quantum world is subtle" +
"subtle means finely woven" -> "finely woven" — is **never stated as a
conclusion**; the book only says the more subtle levels are the more finely
woven. It is a missed opportunity, not a missed derivation.

## Verdict

**Below 5%.** The sound `UDR = 0` ceiling under the six-rule set is **0/100**;
the D2 trigger does not fire. Freeze natural-book core coverage at the measured
floor (0%; the recorded 18 are identity pairs, decision 0193), and direct
prose entailment at prose↔code/manifest specs where the closure is stated.
`claim-combined.md` **41.9%, UDR 0** remains the positive control.

**Uncertainty: medium-low.** The 0/100 is robust for the six-rule set; a
stratified sample could miss a low-frequency stated chain, so the 95% upper
bound is ~3% only if treated as representative.
