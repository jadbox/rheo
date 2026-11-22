# 0096 — A math crate: exact arithmetic and optional MILP

**Status:** Accepted (2026-11-22, measured).
**Question:** which permissive Rust math stack supports calculation and
make-style reasoning, and where does it live?

## Evidence

Perplexity search (2026-11-22) and crates.io/docs.rs:

| crate | license | pure Rust | role |
|---|---|---|---|
| `good_lp` 1.15 | **MIT** | yes | modeling API; all values `f64` |
| `microlp` 0.6/0.7 | **Apache-2.0** | yes | real/integer/boolean MILP; no C toolchain; slower, poor in debug |
| `minilp` | archived | yes | predecessor; prefer `microlp` |
| `Clarabel` | Apache-2.0 | yes | continuous convex; **no integer variables** |
| `HiGHS` | MIT | **no (C++)** | fast MILP; native toolchain |
| `lp-solvers` | MIT | shells out | external solver executable |
| `num-rational` | MIT OR Apache-2.0 | yes | exact rationals |
| `num-bigint` | MIT OR Apache-2.0 | yes | arbitrary integers |
| `num-traits` | MIT OR Apache-2.0 | yes | numeric traits |
| `nalgebra` | Apache-2.0 | yes (optional BLAS) | linear algebra; not needed yet |
| `ndarray` | MIT OR Apache-2.0 | yes | arrays; pulled by `microlp` |
| `rust_decimal` | MIT | yes | fixed decimal; not chosen |

**The trap:** `good_lp`'s default feature is `coin_cbc`, which needs a C
compiler. The crate must use `default-features = false, features = ["microlp"]`.
That keeps the tree pure Rust: `microlp`, `sprs`, `ndarray`, `matrixmultiply`,
`rawpointer`, `web-time`, `log`, `smallvec`, `fnv` — all permissive.

## Decision

Create `rheo-math`, a workspace member with two layers:

- `exact.rs`: `BigRational` parse/eval/format for integers, decimals, fractions,
  and percentages. `+ - * /` and parentheses; division by zero refuses. A
  terminating decimal is printed exactly; otherwise `n/d`. No `f64` in an exact
  answer.
- `lp.rs`: an explicit `Model` (sense, variables, objective, constraints) solved
  with `good_lp` + `microlp`. The solver is `f64`; the result is checked against
  every bound and constraint within `1e-6`, integer variables are rounded and
  required to be integral, and the objective is recomputed. A certificate hashes
  the model bits, values, objective, and tolerance with FNV-1a.
- `lp` is a feature of `rheo-math`, default-on **in this crate**. A consumer
  that wants exact arithmetic only uses `default-features = false`.
- `rheo-reason` is untouched. `rheo-math` has no dependency on the reasoner or
  on `rheo-algebra`. `rheo-read` (calculation questions) and `rheo-agent`
  (make/plan reasoning) are the future consumers; neither is wired yet.

## Measurement

| gate | result |
|---|---|
| exact tests | 4: parse, precedence, formatting, division by zero |
| LP tests | 5: continuous max, integer knapsack, minimize + deterministic certificate, infeasible, bad index |
| `cargo test --workspace` | **387 tests**, strict-green |
| native dependencies | **none**; `cargo tree -p rheo-math` has no `cc`/`cbc`/`highs` |
| licenses | MIT / Apache-2.0 only |

## Boundary and soundness

- A calculation answer must cite its operands from the ledger; the arithmetic is
  exact and deterministic.
- An LP answer is `Solved`, not `Observed`: the model's constraints must come
  from attested facts or a declared profile, never from the solver. The
  certificate records the model and the checked solution, not a Datalog proof.
- Continuous solutions carry a tolerance and are never printed as exact. An
  integer model returns exact integers; a non-integral value refuses.
- A model with an empty variable set, a bad index, a non-finite bound, or an
  empty constraint refuses.
- `microlp` is slow in debug; tests use tiny models and the workspace test
  profile is `opt-level = 2`. Large LPs are a release-build gate.

## Next gates

- [x] 20-question calculation gold (percentages, ratios, multi-step arithmetic)
      with exact rational answers, 0 false (`0097`).
- [x] 10-model LP gold (transport, diet, budget, scheduling) with known optima;
      every constraint checked; 0 unsupported (`0097`).
- [x] Wire `rheo-read` calculation questions to `rheo-math` (`0097`).
- [x] Wire `rheo-agent solve <model.json>` to `rheo-math`; a declared model
      returns a checked solution and certificate (`0097`).
- [x] License gate: `cargo tree` contains only MIT/Apache-2.0; no `cc` build.
- [x] Wire the catalog/plan layer to an LP: a make plan is a solved model with
      a certificate (`0098`).

## Falsifiers

- A dependency with a non-permissive license, or a native C build, enters the
  base tree.
- A continuous value is presented as exact, or an integer value is not integral.
- A returned solution violates a constraint or a bound within tolerance.
- The LP model is not source-attested.
- The exact arithmetic disagrees with a hand calculation on the gold.

## Losers

- **HiGHS / CBC now.** Native toolchain and compile cost; `microlp` is enough
  for the first slice.
- **Clarabel for MILP.** It is continuous only.
- **`lp-solvers`.** It shells out to an external executable.
- **`minilp`.** Archived; `microlp` is the maintained fork.
- **A float answer path.** Exact rationals for calculation; `f64` only inside
  the LP solver with a checked tolerance.
- **A new rule engine.** The LP solver is a computation, not a second logic.

## Sources

- `rheo-math/src/exact.rs`, `rheo-math/src/lp.rs`, `rheo-math/Cargo.toml`.
- `Cargo.toml` — workspace members and `default-members`.
- Perplexity search, 2026-11-22: `good_lp` crates.io/docs.rs (MIT; `f64`;
  MILP; default `coin_cbc`), `microlp` crates.io (Apache-2.0; pure Rust),
  `num-rational` crates.io (MIT OR Apache-2.0), `nalgebra` (Apache-2.0),
  `ndarray` (MIT OR Apache-2.0), Clarabel (Apache-2.0, continuous only), HiGHS
  (MIT, C++), `lp-solvers` (MIT, external executable).
- `docs/decisions/0094-field-report.md`, `0095-what-if.md` — the query surface
  the math layer will plug into.
