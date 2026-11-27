# 0141 — Geometric constraints: adapter, not a geometry of logics

**Status:** Proposed (2026-11-27). Advisory input from Gemini-Neon; the algebra
is checked locally. **No measurement has been run.** This paper records the
boundary and the falsifier, not a capability.

**Inputs:** `docs/brainstorming/2026-11-27-geometric-constraints-neon-prompt.md`
and `...-reply.md`; `docs/decisions/0004-geometric-bridge-falsified.md` (R5);
`docs/whitepaper.md`; `docs/philosophy.md`.

## Question

A user thesis: all rules are in relation to each other, and that relation is a
Clifford geometry of reflections, rotations, and translations **of logics**; in
the Bohm/Hiley ontology all things are geometric constraints.

## Verdict

1. **No Clifford inference law.** The thesis fails at four independent steps,
   and the failures are algebraic, not stylistic:
   - **metric:** reflections/rotors need a non-degenerate quadratic form; rules
     have no canonical `Q`. `Q = 0` collapses to the exterior algebra, where no
     vector is invertible, so nothing reflects or rotates;
   - **direction:** a Clifford action is a group element with an inverse;
     entailment is a directed preorder (a proof DAG). Symmetries of a constraint
     system are not derivations of it;
   - **idempotence:** conjunction is commutative, associative, idempotent
     (`C ∧ C = C`). The geometric product is neither commutative nor idempotent
     (`v v = Q(v)`); the outer/meet product is nilpotent (`P ∧ P = 0`). A
     Boolean algebra can be embedded in `Cl(k, k)` idempotents, but it is
     isomorphic to a bitset: no new inference;
   - **expressiveness:** a blade is one flat affine subspace. Inequalities and
     relational joins are not blades (LP/Farkas and pullbacks own them).
2. **The one sound use is a domain adapter.** For 3D affine flat equality
   constraints plus rigid-frame transport over a Euclidean metric, an exact
   rational `Cl_Q(3,0,1)` (signature `(3,0,1)`, `e_0² = 0`) gives checkable
   certificates:
   - constraints are planes `P = a x + b y + c z + d`;
   - conjunction is **span/rank**, not naive `∧`:
     - inconsistent iff `e_0 ∈ span(P_1..P_m)`; certificate = the `r ≤ 4`
       premises and exact multipliers `Σ λ_j P'_j = e_0`;
     - entailment iff `P_goal ∈ span(P_1..P_m)`; certificate = the exact
       multipliers, or a rational counterexample point;
   - frame transport is a rational motor `M X M̃`.
3. **PGA versus direct exact linear algebra is a representation change.** Every
   theorem above is identically provable in exact homogeneous linear algebra over
   `Q^4` plus `SE(3)`. PGA is admissible only on a measured Pareto win, never as
   a new engine.
4. **No `f32` in a proof-bearing path.** `rheo-algebra::Pga3` is `f32` with
   `PLUCKER_EPS = 1e-5` (verified in the source); near-degenerate flats cannot
   carry an exact certificate.

## Measurement (not run)

A three-way exact comparison plus an `f32` control, in a domain layer, without
touching `../dzog3d`:

| Arm | What it is |
|---|---|
| symbolic | `rheo-reason` alone: must abstain/refuse on the derived cases |
| direct exact | rational `4×4` homogeneous matrices + Plücker/Gaussian elimination |
| PGA exact | grade-specialized rational `Cl_Q(3,0,1)` |
| PGA f32 | `rheo-algebra::Pga3` control, expected to fail near-degenerate gold |

Fixtures (40, 0 wrong):

- rank/degeneracy traps: duplicate planes (must be **consistent**), parallel
  distinct planes, a prism, a coaxial pencil (must **not** be a contradiction),
  4 general planes, 4 concurrent planes, `δ = 10⁻⁷` and `10⁻¹²` adversarial
  cases, and named refusals (zero plane, disconnected frame, inequality);
- chained frames of length 1/4/8/16 mixing translation, Cayley rotor, and
  reflection; invariant under a global rational motor;
- intervals, retraction with a from-scratch hash, and 6 certificate-tamper tests;
- 6 Datalog-boundary controls.

Report exactness (`/40`, 0 wrong, 0 false contradictions), tamper rejections
(`6/6`), `p50/p95/p99` for solve and independent verify, peak RSS, determinism
(`state_hash`, `pointwise_hash`, `proof_hash`), and LOC/branch count.

**Falsifier.** Delete PGA and keep direct-exact if any exactness or certificate
check fails, if `PGA-exact` loses on its best-case chained mixed-grade workload
without a branch/LOC reduction, or if `PGA-f32` fails any `δ ≤ 10⁻⁷` case.
Confirm only if `PGA-exact` is 40/40 with 6/6 tamper rejections **and** wins the
Pareto gate.

## Non-goals

- No Clifford path in the default symbolic engine.
- No embeddings or learned metric in the answer path.
- No change to `../dzog3d` without its own gates.

## Why this settles the thesis

"All rules are in relation" is true as **composition** in the proof category:
rules compose, and the proof DAG records it. It does not give a metric. A
geometry of logics needs a quadratic form the text does not supply; the only
metric this project can admit is the domain's. That is an adapter, measured or
refused — not an ontology.
