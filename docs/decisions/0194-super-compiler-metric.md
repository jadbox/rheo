# 0194 — The super-compiler is a 3-tuple, not a whole-repo ratio

**Status:** accepted (2026-12-05). **Supersedes** the S5.1 phrasing that treated
“≥30% of a real repo” as a capability gate. S4.3 keeps the prevalence target.

## Context

S5.1’s “real whole-repo ≥30% reduction” conflated two independent facts: whether
the law can find and safely apply a rewrite where the shape exists, and how much
of a given repo happens to be that shape. The measured set shows the split:
authored dense fixture 68.6%, controlled Denominator-B 58.2%, self-stack 0.18%,
Clifford 0.25%, `dzog3d` 0 arm folds (already a shared tuple parser), canonical
crates 0%. A canonical repo’s correct answer is ~0% and a refusal; a 30% ratio
there is evidence of bloat, not of capability. The ratio was also gamed by
peephole line changes (retired class) and would be gamed by calling glue an
operation.

## Decision

Measure the super-compiler as three numbers with distinct roles:

1. **Soundness — pass/fail, must be 100%.** Every applied rewrite has a covering
   test that is red before and green after (or a differential oracle whose seeded
   mutants all die), a compile/re-read of the emitted body, no frozen path
   changed, and UDR = 0. One unsound rewrite fails the run. A site with no
   covering test is `no_test`, never applied.
2. **Capability — the reducible class.** On a labelled corpus, report
   `precision = applied / proposed`, `recall = applied / known sites`, and
   `mutant_kill = dead / seeded`. This measures the law, independent of how much
   of the repo is reducible.
3. **Prevalence — a corpus property, never a capability gate.** Report
   `whole_repo_pct = removed / total nonblank` **with** its denominator
   `reducible_class_pct = removed / reducible lines` and a per-class breakdown.
   The headline is the pair: “removed L of the R reducible lines (X% of the
   class), which is Y% of this repo.”

The ≥30% whole-repo figure is a **bloated-corpus prevalence target** and lives in
S4.3 Denominator B (≥5 real non-authored bloated repos with frozen external
tests; ≥25% first, >60% north star on `R_dist`/`R_surf`). It is not a gate on
every real repo.

## Measured table (2026-12-05)

| target | sites | applied | net lines | whole-repo | mutant kill |
| --- | --- | --- | --- | --- | --- |
| `parse_args` (self) | 30 arms | 1 fold | −188 (38.5% fn) | file net −143 | 3/3 green, off-by-one dies |
| `parse_options` (self) | 18 arms | 1 fold | −62 (13%) | file −35 / fold-only −6 | cursor mutant dies |
| `route.rs` (self) | 6 arms | 1 fold | −42 (24.7%) | fold file −30 | off-by-one dies |
| `agent.rs` (self) | 3 arms | 1 fold | −23 (16.7%) | file +30 (tests are the oracle) | killed |
| `receipt.rs` (self) | 3 arms | 1 fold | −12 | fold-only −5 | killed |
| `tmpagent/denominator-b` | 12×10 | 12 folds | −830 (12×84→14) | production −58.2%, repo −54.9% | frozen digest unchanged, 24 tests, `+=1` mutant 24/24 dead |
| self-stack `ask @crates simplify` | 184 proposed | — | −243 | 0.18% | — |
| Clifford | 0 arm arms | 0 | −161 | −0.25% | — |
| `dzog3d` | 0 arm folds | 0 | — | 0 | — |

Negative controls are part of the evidence: the law fires 0 where the shape is
absent.

The controlled row was re-measured from the pre-fold backup in an isolated copy
(`log.md` C7.403): the write applied all 12 folds, the frozen suite is unchanged,
and the seeded cursor mutant dies 24/24. It supersedes the earlier −44.9% figure,
which did not fold every block.

## Falsifiers

- An applied rewrite with no covering test, or one whose covering test does not
  fail on the reverted patch.
- A peephole line change (or a glue procedure) counted as an essential
  reduction.
- A generated-code cut discounted for being generated (rule 336: the generator
  is the target, the emitted tree is the shipped code).
- A whole-repo ratio reported without its reducible-class denominator.
- A `≥30%` claim asserted as a capability gate on a canonical repo.
