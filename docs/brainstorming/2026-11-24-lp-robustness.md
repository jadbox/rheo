# LP plugin robustness for logic and program logic

**Status:** brainstorming. The LP plugin answers exact arithmetic/units/LP
prompts; this notes how it can become a trustworthy oracle for critical logic
and program logic without becoming a second execution model.

## What “robust” means here

1. **Exact, not tolerant.** Rational arithmetic end to end; no floating point in
   a proof. A solution is accepted because a certificate checks, not because a
   residual is small.
2. **Classified, not guessed.** Every result is one of `optimal`, `infeasible`,
   `unbounded`, or `unknown` (timeout/refusal). Degenerate and cycling cases are
   tests, not anecdotes.
3. **Certified.** The result carries a checkable witness:
   - primal feasible point for a feasible bound;
   - dual feasible point with equal objective for optimality;
   - Farkas certificate for infeasibility;
   - an improving ray for unboundedness.
   `rheo-reason` checks the certificate; the solver is an oracle, not the law.
4. **Deterministic.** A fixed pivot rule (Bland or lexicographic), fixed
   tie-breaking, and a stable row/column order; the same input yields the same
   certificate hash.
5. **Bounded.** A wall-clock/iteration budget returns `unknown`, never a
   truncated optimum.

## Program logic

LP is the right tool where the program’s question is linear:

- resource budgets: CPU, memory, bandwidth, time windows;
- scheduling and precedence;
- cost/throughput trade-offs;
- interval bounds on a quantity with linear constraints.

It is the wrong tool for semantic truth (`X is Y`), control-flow reachability,
or aliasing. Those stay in the symbolic stratum. An LP result is `constructed`
or `inferred`, with a certificate; it never upgrades an observed contradiction.

For integer decisions, use a small exact MILP/branch-and-bound layer only if it
keeps the certificate story (branch-and-bound proof is harder; otherwise refuse
and keep the LP relaxation as a bound, labelled as a bound).

## First slice

- Exact rational simplex with a dual/Farkas certificate for one small LP.
- A `check` that verifies feasibility, objective equality, and the certificate
  hash.
- Tests: optimal, infeasible, unbounded, degenerate, cycling-prone, a
  time-budget `unknown`, and a tampered certificate.
- A program-logic example: a linear resource budget with a proved bound.

**Falsifier:** a claimed optimum without a checkable dual; a float tolerance in
the proof; an infeasible/unbounded result with no witness; a second solver path
that bypasses the certificate.
