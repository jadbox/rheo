# 0208 — Intention as a multi-witness hypothesis

Status: design note; the first rung (`usage_of`) lands with this decision.

## The problem

A docstring is a poor second witness: most docs are job labels ("Parse a
feasibility prompt"), and reading them to the letter either proves nothing or
finds convention nits. A human is productive with incomplete docs because they
infer the **intention** from several weak witnesses at once — the name, the
call sites, the tests, the role, the return type, the effects — and repair
against the inferred intention, not the sentence.

## The object

An `Intention` for a function is a set of **witnesses**, each cited:

- `usage`: how exact call sites consume the result (condition, bound value,
  discarded, unwrapped) — the compiler's reference index, never a name grep.
- `body`: the returned kind (boolean comparison, `Option` guard, value chain,
  write/read, panic site).
- `test`: assertions in a covering test (an oracle, not a hypothesis).
- `doc`: the sentence, if any, as one witness.
- `role`: public/entry/private, and whether the place allows a change.
- `name`: the identifier's tokens (a weak witness; `is_<noun>` is the one
  already used by the local-class law).

The intention is `Observed` only when an authoritative witness asserts it (a
test, an authored surface row, or a caller contract). Otherwise it is a
`Hypothesis` with its citation set. It is never inferred from similarity,
stemming, or a model.

## What it is for

1. **Completing a missing contract.** A job-label function whose exact uses are
   all conditions and whose body returns a comparison has the inferred kind
   "predicate". The completion is a `Hypothesis` sentence — a candidate, never
   `judged`, and never written into the source automatically.
2. **Repair.** When a covering test asserts a behaviour the body violates, the
   test is the intention and the failing test is the oracle. The repair is a
   candidate with a red→green gate (the existing rule).
3. **Conflict detection.** A doc that states a boolean return on a function
   whose exact uses are value/discard is not automatically a finding (a bool can
   be stored); the conflict is a **review item** with both citations, promoted
   to a finding only when an authoritative witness agrees with one side.

## Falsifiers

- A usage class inferred from a name match instead of the exact reference is
  invalid (measured: 35 "conflicts" in `crates` were `contains`/`insert` name
  collisions).
- An inferred kind admitted as `judged` without an authoritative witness.
- A repair without a red→green test, or a completion written into the source.

## First rung

`docdrift::usage_of(line) -> Usage` classifies a call-site line from the exact
reference detail: condition, value, discard, unwrap, other. A unit test pins the
four shapes. The next rung is to attach the class to `ImpactCitation` during
`exact_callers`, count the classes in the partition, and report the first
intention projection (predicate candidates) with its denominator.
