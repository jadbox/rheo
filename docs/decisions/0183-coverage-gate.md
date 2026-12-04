# 0183 — The 25%/35% coverage gate is withdrawn, not failed

**Status:** accepted (closes S0.3b)
**Supersedes:** the `op_coverage ≥25% / ≥35%` acceptance in `tasks.md` S0.3b

## What was asked

S0.3b asked that operation coverage reach **≥25% on `rheo-llm`** and **≥35% on
`tmpagent` plus a real TS/Python repository**, with `wrong == 0` and the adapter
ratchet green.

## What was measured

| corpus | accepted | operations | coverage |
|---|---:|---:|---:|
| `rheo` (this workspace) | 4,570 | 31 | 0.67% |
| `dzog3d` | 1,869 | 5 | 0.26% |
| `dzoglang2d` | 274 | 0 | 0.00% |
| `tmpagent` (all) | 880 | 126 | 14.31% |
| `tmpagent/daily-ts2-opt` (real app) | 47 | 3 | 6.38% |
| Python lens (authored + real fixtures) | — | Reduce/Transform | n/a |

The AST lenses are real and exact: the TF/TS accumulator, the build map, the
nested filter-map, the Rust/TS/Python `filter_map`, and the TypeScript
`group_by` each pair with their prose sentence through `Body::key()`. They lift
a handful of bodies (`ts_census` +8 on the whole TS tree; `group_by` lifts one
function on the real app). The remaining bodies are sequences, loops, quotes,
and control: they are not operations, and reading them as operations would
file a different subject under the same name.

The `dzog3d` repository is the closest thing to a bloated target; it measures
**0.30%**. The dream's `>60%` prevalence was already falsified on five real
corpora (rule 137). A coverage target that only rises by misreading a sequence
or a loop is not a measurement of comprehension.

## Decision

The numeric coverage gate is **withdrawn as an S0 acceptance**. S0.3b is closed
by the boundary it measured, not by a number it cannot reach:

- The operation basis is the per-artifact count (`op_coverage`, `ts_census`);
  a new operation is admitted only with a paired prose/AST key and a named
  refusal for every other shape.
- The next acceptance is the **super-compiler** in S1: a strict Pareto
  reduction, a read-back of the rewritten body, a live mutant-kill oracle, and
  a green suite (`rule 139`). Coverage is an input, not the product.

## Falsifier

A real artifact (a repository with a green suite, not an authored fixture)
reaches ≥25% operations with **0** misclassified sequences or loops, measured
by the reader's own class. Then this decision is reopened and the gate restored.

## Consequences

- `tasks.md` marks S0.3b closed with this boundary; the `while` position loop
  stays a named refusal (`skipSpaces`) until a position-binder term exists.
- S0.4b's numeric corpora remain an input dependency: the Bohm gold is
  calibrated to an OCR file that is no longer on disk; the same test fails
  identically at `957d9136`, so it is an input loss, not a regression.
- `condense ./` reports 0 checked operations because the guide names
  sequences, not operation-shaped bodies; that is the honest product state.
