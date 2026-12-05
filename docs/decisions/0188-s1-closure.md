# 0188 — S1 closes on its measured proof, oracle, and site boundaries

**Status:** accepted (closes S1 and the S1.0–S1.3 notes)
**Supersedes:** the ~25-axiom and -2,500-line deletion targets as *open-ended*
targets, not milestone gates

## What was asked

S1 asked for a proof-producing relational e-graph (S1.1), a ~25-axiom
language-neutral library that retires the `optimize.rs` splicers (S1.2), and
Pareto extraction with a live mutant-kill oracle (S1.3). The S1.0–S1.3 notes
ask for a real-target audit, prose rule coverage, a proof-driven rewrite, and
modus ponens on real corpora.

## What was measured

| item | result |
|---|---|
| S1.1 proof/verify | deterministic union-find, congruence, structural `Fold`/`Let`/`Seq`, replay `verify`, tampered step fails; `Branch`/`Loop`/`Law` still opaque |
| S1.1 AC | no AC axiom exists, so no AC-blowup guard is needed; adding one waits on a commutative consumer |
| S1.2 axioms | **4** e-graph axioms: `argmin`, identity-map, banana-split, count-map; `sort_then_first`, `fold_loops`, `argmin_loop`, `rescan_to_histogram` remain text-recognizer laws |
| S1.2 splicers | count and sum **emit from their terms**; the rescan is a named refusal; the -2,500-line target is not met |
| S1.3 extraction/oracle | Pareto extraction, 121-case live grid, four mutants killed, certificates; `mean_iou` **6.6x** at N=10,000 |
| S1.0 audit | 222 proposals, 0 failed: 217 peephole, 3 loop folds, 1 count fusion, 4 unsound; the count fusion landed on a tested helper; no essential repo reduction |
| S1.1 prose rules | Undivided: 2,533 admitted, **0 entailed**, identity 18, all other rule classes 0; the book states no closure |
| S1.3 modus ponens | **0 / 7,894** specs on four corpora; 2 on Wikipedia *Modus ponens*; the corpora state hypotheticals |

## Decision

S1 closes on the measured proof, oracle, and site boundaries. The 25-axiom
library and the -2,500-line deletion are **open-ended**, not a milestone: a new
axiom lands only with an e-graph proof, a differential oracle, and a tested
site, as count-map did. AC canonicalization and `Complex` feedback wait on a
consumer. Prose rule coverage and modus ponens are **measured zero** on the
available corpora; the logic textbooks (S1.7–S1.11) are the derivation
witnesses, not the books.

The dream's **Core distinction measure** closes on the A denominator (the
census reports `op_coverage`, `R_dist`, and `R_surf` with lossless witnesses)
and on the D7 falsifier (≥5 real corpora below 25%). The **B denominator**
(bloated external corpora, >60%) is an **S5** acceptance, as the status line
already says.

## Consequence

S1 is closed. S4.2, S4.3, and S5 remain; the product-scale B claim lives in S5.
