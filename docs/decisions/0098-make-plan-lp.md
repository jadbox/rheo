# 0098 — Make plans as an LP over the catalog

**Status:** Accepted (2026-11-22, measured).
**Context:** `0097` wired a declared LP model. The catalog/plan layer still
chose a boolean sequence and ignored cost. This slice makes the catalog carry
costs and resource flows, and solves a **make plan** with `rheo-math`.

## Catalog schema

New `.rhl` predicates (all numeric arguments are quoted strings; bare numbers
are not identifiers):

| predicate | meaning |
|---|---|
| `cost(action, n)` | unit cost |
| `consumes(action, resource, n)` | units consumed per execution |
| `produces(action, resource, n)` | units produced per execution |
| `integer(action)` | the action is indivisible |
| `supply(resource, n)` | initial inventory |
| `capacity(resource, n)` | gross-consumption limit |
| `demand(goal, resource, n)` | required net production for the goal |

`ActionDef` gains `cost`, `consumes`, `produces`, `integer`; `Catalog` gains
`supplies`, `capacities`, `demands`. Missing cost is zero; missing integer is
continuous. A malformed or negative number refuses.

## Model

`rheo-agent make <catalog.rhl> --goal <name> [--json]` builds:

- one variable per action, `min = 0`, `max = 1e9`, integer iff declared;
- minimize `sum(cost * count)`;
- for each resource:
  - supply: `sum((consumes - produces) * count) <= supply`;
  - capacity: `sum(consumes * count) <= capacity`;
  - demand: `sum((produces - consumes) * count) >= required`.
- `rheo-math::lp::solve` checks every bound and constraint within `1e-6`,
  returns integer counts exactly, and certifies the model and solution.
- The plan reports positive action counts and the resource balances. A balance
  below a demand is an error, not a printed plan.

This is a **make plan**: how many of each action, not the order. The boolean
`plan` command still returns the ordered sequence. Combining counts and order is
a later layer.

## Measurement

Fixture `tests/gold/make-plan.rhl`:

| goal | demand | cost | counts |
|---|---|---|---|
| `furnish` | 3 chairs, 2 tables | **37** | wood 2, labor 2, chair 3, table 2 |
| `chairs_only` | 5 chairs | **21** | wood 1, labor 1, chair 5 |
| `tables_only` | 3 tables | **36** | wood 2, labor 2, table 3 |

`rheo-agent/tests/make_cli.rs` checks the CLI, counts, cost, balances, and
certificate. The suite is **397 tests**; daily 25/25; agent 36/36 citations, 0
false.

## Boundary

- The catalog is the source: costs, flows, capacities, and demands are declared,
  not extracted from prose.
- A make plan is `Solved`, not `Observed`; its certificate is the LP certificate,
  not a Datalog proof.
- Integer actions return exact counts; continuous actions carry `1e-6`.
- A resource with no affecting action refuses when a positive demand or a
  non-trivial constraint remains.
- The boolean `plan` remains the ordered-action proof; the LP does not replace it.

## Falsifiers

- A make plan violates a demand, supply, or capacity within tolerance.
- An integer action returns a fractional count.
- A cost or flow is negative, non-finite, or duplicated inconsistently.
- The LP selects an action the catalog does not declare.
- The three-goal gold changes cost or counts.

## Losers

- **Cost-blind planning.** The boolean BFS remains for order, but not for
  quantity.
- **A separate model file for make plans.** The catalog is the model source.
- **Continuous counts for indivisible actions.** `integer(action)` makes them
  exact.
- **A plan without a certificate.** Every make plan carries one.
- **NL-to-catalog extraction now.** The catalog is declared.

## Sources

- `src/plan.rs` — `ActionDef`, `Catalog`, `cost`/`consumes`/`produces`/
  `integer`/`supply`/`capacity`/`demand`.
- `rheo-agent/src/main.rs` — `make_command`, `make_plan`, `flow_terms`.
- `tests/gold/make-plan.rhl`, `rheo-agent/tests/make_cli.rs`.
- `docs/decisions/0096-math-crate.md`, `0097-engine-math-wiring.md`.
