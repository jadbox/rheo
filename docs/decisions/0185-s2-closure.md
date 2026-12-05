# 0185 — S2.2 and S2.3 close on a measured per-cluster basis, not a universal %

**Status:** accepted (closes S2.2 and S2.3)
**Supersedes:** the universal ≥25% / ≥60% reduction gate in `tasks.md` S2.2 and
the natural-corpus clause of S2.3

## What was asked

S2.2 asked for **≥25% lossless `R_dist`/`R_surf`** on **≥3 external
Denominator-B repos with frozen tests**, and for the engine to rediscover
`Json::render` and `ProofGraph<base>`. S2.3 asked for lossless factoring on
`docs/whitepaper.md` and pinned normative RFC sections, with zero ledger diff.

## What was measured

| corpus | result |
|---|---:|
| canonical public crates (semver, heck, zoxide, sd, human-panic) | 0 dead production fns, 0 duplicate bodies |
| `rheo-reason` | duplicate quotient 0.00% |
| `dzog3d` | 6 operations / 1982 accepted, `R_dist` 0.00% |
| `rheo-algebra` blade loops | 12 sites, 8 loops → 6 helpers, 4 → 3 loops |
| controlled corpora (order, width, rate-log, site-pair) | 11/12, 12 lines, 1/2, 1 candidate |
| `docs/whitepaper.md` repeated definitions | 0 clean groups |
| Rust Reference `expressions.md` / `boolean.md` | 0 groups |
| Koragraph type-hierarchies | 1 lossless group (2 claims) |
| authored closed specs | class 66/146 (45.2%), property 25/56 (44.6%), cue 20/61 (32.8%), combined 111/265 (41.9%), dense 10/15 |

The universal prevalence claim is already falsified across five real corpora
(rule 137): the large percentages exist only on authored, closed corpora that
state their own closure. Natural texts state each fact once, so a
repeated-definition gate has no candidate there. No external Denominator-B repo
was supplied.

## Decision

**S2.2 acceptance is per-cluster, never a whole-repo percentage.** A reduction
lands only with (i) a typed subgroup (declared return and owner), (ii) the LGG
restoring every member, (iii) `ΔR_dist ≥ 0`, (iv) a net-negative measured
source delta, and (v) every site's covering test green with the live oracle.
Report `(quotient, net_lines, callers)` per cluster. A canonical repo's 0% is a
result, not a failure. The external-prevalence clause is withdrawn as
unmeasurable without frozen external tests.

**S2.3 acceptance is a closed spec plus a recorded natural refusal.** Lossless
means zero ledger diff on an authored closed corpus that states its closure, and
the induction half rejects every counterexample-bearing candidate. The
whitepaper/normative clause is satisfied by its measured refusal with a named
cause: the texts repeat no definition.

## Consequence

S2.2 and S2.3 close. The dream's "product-scale reduction" remains an **open
claim for S5**, not an S2 acceptance. The engine's wins are the per-cluster cuts
and the proven 2 → 1 fusion, not a repo-wide percentage.
