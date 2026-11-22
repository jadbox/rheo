# 0097 — Math in the engine: exact calculation and a declared LP surface

**Status:** Accepted (2026-11-22, measured).
**Context:** `0096` created `rheo-math` but left it unwired. This slice wires the
exact core into `rheo-read` and the MILP layer into `rheo-agent`.

## Calculation in `rheo-read`

- `query/calculation.rs` normalizes a question that reduces to numbers and
  `+ - * / %`: `what is`, `how much is`, `calculate`, `compute`, `evaluate`;
  `percent`, `of`, `times`, `multiplied by`, `divided by`, `plus`, `minus`,
  `over`.
- It evaluates with `rheo-math::eval` (`BigRational`) and returns
  `Verdict::Calculated { expression, exact, proof }`. The display is exact
  (`9.6`, `3/7`), never `f64`.
- A letter or an unknown word falls through to the document reader; a question
  that is arithmetic but malformed (`1/0`) is `Refused`.
- JSON adds `calculation.{expression,exact,proof}`.
- Gold: 20 questions, **20/20 exact, 0 false**.

## LP in `rheo-agent`

- `rheo-agent solve <model.json> [--json]` reads a declared model:
  `sense` (`max`/`min`), `variables` (`name`, `min`, `max`, `integer`),
  `objective` terms, and `constraints` (`terms`, `relation` `<=`/`>=`/`==`,
  `rhs`).
- It calls `rheo-math::lp::solve`: bounds and constraints checked within `1e-6`,
  integer values exact, objective recomputed, FNV-1a certificate over the model
  bits, values, objective, and tolerance.
- Gold: **10 models** with known optima (continuous max, integer knapsack,
  min-cost demand, transport, diet, budget, scheduling, production, assignment,
  capped demand); **10/10**.
- CLI gold: `tests/gold/lp/transport.json` → objective **41**, values
  `ax=10, ay=0, bx=2, by=13`, certificate.

## Measurement

| gate | result |
|---|---|
| calculation gold | **20/20**, 0 false |
| LP model gold | **10/10** |
| workspace | **396 tests**, strict-green |
| daily / agent | 25/25; 36/36 citations, 0 false |
| licenses / native | MIT/Apache-2.0; no C toolchain |

## Boundary

- A calculation is **computed**, not observed. It has no document span; the
  expression is the source. The exact proof is the expression and result.
- An LP answer is **solved**, not observed. The model is declared in a file; the
  engine does not invent an objective or constraints from prose. The certificate
  covers the model and the checked solution, not a Datalog proof.
- Continuous values are never printed as exact; integer models return integers.
- `rheo-reason` stays untouched. The calculation path is in `rheo-read`; the LP
  command is in `rheo-agent`; both consume `rheo-math`.

## Next

- Wire the catalog/plan layer to an LP: actions have costs/resources; a plan is a
  solved model with a certificate. This is the "make reasoning" consumer.
- A fourth unseen-document gold remains the generalization gate.
- A natural-language model extractor is **not** this slice; it would need its
  own gold and a source-attested model.

## Falsifiers

- A calculation prints a float, or a document question is treated as arithmetic.
- A calculation gold row disagrees with hand arithmetic.
- An LP solution violates a bound, or an integer value is not integral.
- The CLI accepts a model with an unknown variable or a malformed relation.
- A dependency with a non-permissive license or native C enters the tree.

## Losers

- **A float calculation path.** Exact rationals instead.
- **NL-to-LP extraction now.** The model is declared; the extractor needs a gold.
- **Solving in `rheo-reason`.** The core stays untouched; the surfaces consume
  `rheo-math`.
- **A model without a certificate.** Every solve carries one.

## Sources

- `rheo-read/src/query/calculation.rs`, `reply.rs` (`Verdict::Calculated`).
- `rheo-read/tests/calculation.rs`, `tests/gold/calculation.tsv`.
- `rheo-agent/src/main.rs` (`solve_command`, `parse_model`).
- `rheo-math/tests/lp_gold.rs`, `rheo-agent/tests/solve_cli.rs`,
  `tests/gold/lp/transport.json`.
- `docs/decisions/0096-math-crate.md` — the crate and license audit.
