# 0079 — DisCoCirc review and three probes

**Status:** Accepted (2026-11-22).
**Context:** the Quantinuum essay *Talking quantum circuits* and
[`2301.10595`](https://arxiv.org/abs/2301.10595) propose text circuits: entities
as wires, events as boxes, meanings as vectors. The essay’s experiment is a toy
language of actors moving; the paper is a grammar-to-circuit distillation for a
fragment, with parsing, anaphora, quantifiers, and determiners deferred. The
circuit/vector algebra is not adopted: it is a second algebra and the geometric
bridge was already measured and deleted (`0004`). Three probes were run to test
whether the *ideas* help real use-cases.

## Probe 1 — discourse-reference resolver: dropped

Dune’s discovery ledger has **11,099** pronoun rows. A deterministic filter over
the existing candidate set (pronoun number/person, entity kind) resolves
**3,397** to a single candidate. A 100-row human-checked sample of those is
**45 correct, 55 wrong** (precision **0.45**); the gate is 0.95.

Wrong examples from the sample:

| pronoun | resolved | sentence |
|---|---|---|
| `it` | `encountering` | “Encountering the deep green side of a bed, **it** leaped upward…” |
| `she` | `stilgar` | “Would **she** sense Stilgar’s doubts?” (she = Jessica) |
| `him` | `alia` | “Alia fears **him**.” (him = the Baron) |
| `their` | `stilgar` | “Two simple thrusts of my knife would still **their** hearts.” |

The query side is worse: “who possessed **her**?” has no antecedent *in the
question*. Resolving from the document’s last sentence is not sound, and a wrong
binding is a false confirmation. The sound behavior is to refuse and ask for a
name.

**Decision:** keep abstention. Revisit only with a resolver measured on a real
100-pronoun gold, precision ≥ 0.95, no wrong role binding, and no false
confirmation.

## Probe 2 — narrative projection: dropped

Measured on the Dune ledger:

| object | bytes |
|---|---|
| `--overview` | 345 |
| `events.tsv` | 66,159 |

A projection that preserves every event, role, page, and span is at least the
event table: **192×** the overview. The ≤ 2× overview gate (690 B) is
arithmetically impossible. The event table already *is* the lossless projection;
a second rendering changes no query answer. No continuity error was found that
the table hides.

**Decision:** drop as a default feature. A dev-only rendering can return only
with a demonstrated inspection win and a sensible bound (for example ≤ 2×
`events.tsv`), not the impossible overview bound.

## Probe 3 — circuit normal form: already satisfied

`tests/gold/html5-paraphrase.rhl` and `tests/html5_compaction.rs` already
quotient the “grammar bureaucracy” at the logical layer: duplicate facts,
body’ order, alpha-renaming, duplicate literals, and subsumed rules. The gate
is green and the measured compaction is:

```text
fact 1.38x, rule 2.67x, body 2.75x, clause 2.16x;
subsumed 2; state/pointwise equal
```

A surface “one long sentence vs several short sentences” is the translator’s
exact mapping, not a new normal form. The reader’s event id includes the
sentence hash **by design**: a span is not a paraphrase.

**Decision:** no new normal form. Revisit only with a paraphrase gold the
translator maps to unequal atoms, where a new form gives equal hashes without a
false merge.

## Deferred triggers

- **Interval state model:** Dune’s profile has death and possession events, no
  `alive`/return event. The trigger is a corpus that asserts a return.
- **K2 VerbNet role mapping / K4 parser:** no 30+ relation/role gold where the
  surface verb is the event predicate; no measured recall gap.

## Losers

- The vector/quantum circuit algebra (`0004`).
- Free spider identity; evidence-gated identity stays.
- A dependency parser or anaphora model in the default path (`0065`, `0069`).
- The 2× overview size gate as written.

## Falsifiers

- A resolver at ≥ 0.95 precision on a real 100-pronoun gold, with no false
  confirmation and no wrong role binding.
- A projection that fits a sensible bound and finds a continuity error the
  table hides.
- A paraphrase gold where the existing canonical form gives unequal atoms and a
  new form gives equal hashes without a false merge.
