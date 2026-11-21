# 0035 — Dzogchen lexicon ablation

**Status:** Accepted (translator safety gate, 2026-11-21).
**Context:** The three Dzogchen page splits are page holdouts with the lexicon as
schema. They prove record coverage, not lexical generalization. The next risk is
a silent guess when a value is missing from the exact lexicon.

## Rule

Remove five values from `corpora/lexicon/dzogchen-outer-inner.lex` in every
predicate role:

```text
c_outer_purity
c_inner_equalness
c_outer_vase_empowerment
c_inner_secret_empowerment
f_five_families
```

Run the same 45-record gold through the closed translator. Every record whose
expected clause uses a removed value must refuse; every unaffected positive
record must stay exact; every original refusal must still refuse. Restore the
lexicon and require the full baseline again.

This is a **safety gate**, not a held-out-vocabulary recovery gate. It proves
that a missing value refuses instead of falling back to a nearby value. A
Dzogchen definitional gate that could re-attest the removed values remains open.

## Evidence

Command: `cargo test --test dzogchen_ablation -- --nocapture`.

```text
R6.7 dzogchen ablation: ablated=5 affected=11 refused=16 unaffected=29
  exact=29 spans=29 restored=45/45
```

- 5 values removed across all predicate roles.
- 11 affected positive records refuse.
- 5 original refusals still refuse; no false accepts.
- 29 unaffected positives stay exact with all spans.
- Restoring the lexicon returns 40/40 positive records and 5/5 refusals.

## Boundary

- The gate does not test whether a proposer can recover the removed values from
  the source. It tests that the translator does not guess.
- The removed values are all from the outer/inner slice; the other Dzogchen
  slices remain exact and are not part of this ablation.
- The ablation uses `translate` (closed lexicon), not the definitional gate.
  That is deliberate: an empty gate cannot rescue a missing value.

## Falsifiers

- An affected record emits a clause instead of refusing.
- An unaffected record changes its clause, tier, or span.
- An original refusal becomes a clause.
- Restoring the lexicon does not restore the exact baseline.
- The test is reported as held-out-vocabulary recovery.

## Consequences

- The translator's refusal boundary is measured for the Dzogchen slice.
- `tasks.md` records the safety gate; a Dzogchen definitional gate or withheld
  vocabulary split is the next translator step.
- The next corpus step is Introduction pages 23–26 and the remaining chapters.
