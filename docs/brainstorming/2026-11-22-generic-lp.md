# 2026-11-22 — Generic LP models or a catalog per domain?

**Status:** accepted and measured (`0100`): `units.rs`, `spec.rs`, domain-free prompt optimizer (20/20), and `rheo-agent study` (3/3 data-only specs); 419 tests, 0 false.

## Question

Should LP robustness come from extending the `make` catalog for each domain
(farm, diet, transport, …), or from a **generic declarative model + cited
binding layer** over the existing `rheo-math::lp::Model`?

## Evidence

**The generic solver already exists.** `rheo-math::lp::Model` has `sense`
(min/max), variables with bounds and `integer`, objective terms, and constraints
with `<=`, `>=`, `==`; `rheo-agent solve <model.json>` exposes it. A farm model
is a `max` model with revenue terms and land/water constraints; a diet model is
a `min` model with nutrient demands; transport is a `min` flow model. None
needs Rust.

**The `make` catalog is a template, not the general layer.** `Catalog` carries
`cost`, `consumes`, `produces`, `integer`, `supply`, `capacity`, `demand`; the
solver is always `Sense::Minimize`, the objective is action cost, and the only
constraints are those three shapes. It cannot express revenue (farm), a ratio
(blending), or an equality assignment. Those are not bugs in `make`; they are
the boundary of a template.

**Measured state.** Calculation 20/20; declared LP 10/10; make-plan 37/21/36;
measurement 6/6; book+LP 119/18 board feet → cost 27; 401 tests; daily 25/25;
agent 36/36 citations, 0 false.

**The robustness gap is binding, not solving.** A new domain is data: names,
coefficients, units, bounds. The current bridge is one `--param
action.resource=value`; a farm needs several coefficients (yield, water, price,
land), a diet needs several nutrient coefficients, and each must be cited. The
book may say “about 2” or “up to 15”, which an exact coefficient cannot hold.
The reader returns printed units; `rheo-math` has exact arithmetic but no unit
algebra.

## Constraints

- One solver; no second execution path.
- No Rust code per domain. A new domain is a model file, a binding manifest, and
  a gold.
- Every coefficient has a source span or an explicit declared value; every plan
  has a certificate.
- Units and dimensions are checked; an incompatible unit refuses.
- Approximate values are intervals or refusals, never silent floats.
- The base install stays model-free; the LP surface is deterministic.
- `rheo-reason` is untouched; the model lives in `rheo-math`/`rheo-agent`.

## Voices

### Carmack

Do not build a farm module. The generic `lp::Model` is the smallest thing that
already covers farm, diet, and transport; the missing work is **authoring and
binding**. Add a declarative model file with source ids and units, a binding
manifest that fills parameters from cited answers, and a validator that refuses
incomplete or dimensionally wrong models. Keep `make` as a convenience template
for flow-with-demands. The test is concrete: express farm, diet, and transport
as three data files, change zero Rust, and pass 10 queries each. If a domain
needs a new constraint type, add one generic constraint, not a domain branch.
Falsifier: any new domain requires a Rust edit.

### Hiley

The whole is the **flow of quantities through activities**, not “farm” or
“diet” as separate kinds. The generic model is the right projection: variables
are activities, constraints are conservation and demand, the objective is a
value. A per-domain catalog is a shadow manifold that preserves one projection
and loses the relation; it will grow a branch for every farm. Keep one law: a
linear model with cited coefficients and units. But a representation that omits
units is not the relation; `2` acres and `2` hours are different. Units and
intervals are part of the model, not decoration. Falsifier: two domains need
separate solvers or a manual sync hook.

### Data

A generic model is lawful only if every coefficient is cited and dimensioned. A
template that guesses “a chair needs 2 board feet” from a sentence without the
unit is confabulation. A farm plan that uses a yield with no page is not an
answer. The gate must reject a missing coefficient, an incompatible unit, an
approximate value treated as exact, and an infeasible model. A plan without a
complete binding is `Unknown`, not a plausible completion. Falsifier: a plan
uses a number with no span, or a diet mixes grams and servings.

## Dialectic

**Agreement.** The generic `lp::Model` is the layer; `make` is a template. New
domains are data, not Rust. Units, intervals, and source ids belong in the model
and the gate. No LLM supplies truth.

**Disagreement.** Carmack wants the smallest binding/validator now and no new
abstractions without a consumer; Hiley wants units/intervals in the model from
the start because they are the relation; Data wants a hard refusal on any
uncited or undimensioned coefficient. The evidence that settles it is three
data-only domains and a unit/interval gold, not a debate.

**What settles it.** Farm, diet, and transport expressed as data files, zero
Rust changes, 10 queries each, every coefficient cited, units checked, one
approximate-value case that refuses or returns a robust interval plan.

## Critique

- A declarative model is still authoring work. Templates reduce it, but a
  template is data, not a new solver; do not let “template” become a domain
  branch.
- The generic model can express nonsense. It needs a schema/validator, not a
  truth claim; feasibility is not correctness.
- The book often gives ranges, not points. Intervals are the honest representation
  of “about 2”; a single float hides the uncertainty.
- A model proposer (LLM or heuristic) is tempting. It is the highest
  confabulation risk and belongs behind the same gate and a blind gold, not in
  the default path.

## Decision

**Accept the generic declarative model + cited binding layer; defer per-domain
code and the model proposer.** `rheo-math::lp::Model` is the law; `make` remains
a convenience template. The next layer is:

1. A declarative model file with source ids and units.
2. A binding manifest (`study`) that fills several parameters from cited
   measurement/fact answers.
3. A unit table with exact factors and a dimensional check.
4. Interval coefficients for approximate values; a robust plan or a refusal.
5. A validator: complete bindings, consistent units, finite bounds, feasible
   model, certificate.

Templates (production, diet, transport) are **data** that instantiate the
generic model, not Rust modules.

## Tasks

- [ ] P1.9a Declarative model file with `source` ids and units; `solve` reads it;
      every coefficient is cited or explicitly declared.
- [ ] P1.9b `study`: bind several `@ask` answers to named parameters; refuse a
      missing or uncited parameter.
- [ ] P1.9c Unit table (inches/feet, grams/servings, hours/shifts) with exact
      factors; a dimension mismatch refuses.
- [ ] P1.9d Interval coefficients for “about 2” / “up to 15”; return a robust
      plan or `Unknown`.
- [ ] P1.9e Three data-only models (farm max profit, diet min cost, transport
      min cost), 10 queries each, **zero Rust changes**, 0 unsupported.
- [ ] P1.9f Templates as data (production/diet/transport); no Rust per domain.
- [ ] P1.9g Model proposer deferred. Trigger: after P1.9e, a domain still needs
      hand-authoring and a blind model gold exists; the proposer is shadow-only
      behind the same gate.

## Falsifier

- A new domain requires a Rust edit, or a per-domain match arm.
- A coefficient has no span or no unit; a unit mismatch passes.
- An approximate value is treated as exact.
- A model is infeasible or an integer value is fractional.
- Two domains need separate solvers or a manual sync hook.

## Losers

- **A farm/diet/transport Rust module.** The model is data.
- **The `make` catalog as the universal surface.** It stays a template.
- **An LLM model proposer now.** Highest confabulation risk; no gold.
- **Exact-only coefficients.** Approximate values become intervals or refusals.
- **A second solver per template.** One `lp::Model`, one `microlp` backend.

## Sources

- `rheo-math/src/lp.rs` — generic `Model`, `Sense`, `Relation`, `solve`.
- `rheo-agent/src/main.rs` — `solve` (generic JSON), `make` (flow template),
  `--param`.
- `src/plan.rs` — catalog `cost`/`consumes`/`produces`/`supply`/`capacity`/
  `demand`.
- `rheo-read/src/query/measurement.rs` — cited number+unit.
- `docs/decisions/0096-math-crate.md`, `0097-engine-math-wiring.md`,
  `0098-make-plan-lp.md`, `0099-book-measurement-lp.md`.
- `tests/gold/carpentry-make.rhl`, `tests/gold/lp/transport.json`,
  `rheo-agent/tests/carpentry_make.rs`.
