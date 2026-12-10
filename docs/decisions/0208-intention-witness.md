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

## The telos is per scope

An intention is not one verdict for the tree. Each scope carries its own telos,
its own witnesses, and its own oracle; healing at the wrong scope is how a
"fix" breaks the whole.

| scope | telos | witnesses | oracle |
|---|---|---|---|
| function | purpose / contract | exact usage, body kind, covering test, doc, name | the covering test |
| file | module purpose and exports | file-top doc, public surface, guide anchor | the file's tests and the guide's claim |
| program | architecture invariants | manifests, guide, crate graph | the invariant (no-link, CPU-only, membership, test-required) |

A deviation is a two-citation finding at **its** scope. A repair is admitted
only by that scope's oracle: a function's test cannot justify a program
invariant change, and a program invariant cannot justify changing a function's
behaviour. The function ledger (the partition) and the file/program findings
(the architecture pack) are the same law at different scopes.

The first projection lands with this note: the partition prints the **usage
census** (condition/value/discard/unwrap over exact callers) and a
**review** list of bool contracts discarded at a call site. A review item is
not a finding; it is an intention that disagrees with one witness and needs the
scope's oracle.

## The first projection (landed)

`docdrift::predicate_candidates(graph)` returns the functions that are:
a job label (no checkable doc), every **exact** caller a `Condition`, and the
body a derived `predicate`. The inferred sentence is `Returns true when
<body condition>.` — a `Hypothesis` with the caller citations and the body
condition. It is printed by `report` and is never admitted as `judged`,
never written into the source, and never used to cut a doc.

The negative cases are law, not a bug: a value or discard caller is not a
predicate usage; a function with a checkable doc is already judged or refused,
not a candidate; a body that is not a single predicate refuses.

The **example witness** is landed: `predicate_examples(graph, id)` reads the
covering test's boolean assertion lines and returns the asserted true/false
cases with their citations. A bare call or a non-boolean comparison is not an
example. The examples are `Observed`; the universal condition stays a
`Hypothesis`.

## A test is authoritative for its examples, not for a universal

A covering test asserts particular cases (`assert!(is_ready(1))`,
`assert!(!is_ready(0))`). Those examples are `Observed`; the universal
`returns true when x > 0` stays a `Hypothesis` unless a property test encodes
the condition. So a predicate candidate with a test gains **observed examples**
and keeps its universal as a hypothesis. A body that contradicts an asserted
example is the repair finding, and the failing test is the oracle. A test does
not license writing the universal sentence into the source.

## The decision rule (corrected by Neon's review, 2026-12-10)

The engine never decides by a score. It asks **which witness is authoritative
for this claim at this scope**; the witnesses are stratified, and no witness
crosses roles.

| witness | authoritative for | never authoritative for |
|---|---|---|
| authored contract (surface row, non-echo doc) | a universal obligation, repair direction and target | overriding a frozen scope veto |
| covering test (digest-frozen, whole scope) | concrete examples, red→green liveness | the universal contract, or code-vs-test direction |
| role (`pub`/private, oracle, frozen, `#[cfg(test)]`) | a **veto/permission gate** on edits | behavioural intent |
| body | what the code does (the factual span) | what it ought to do (body-vs-body is a drift-pin) |
| exact usage | kind compatibility, conflict `ReviewItem`s | contract admission or repair |
| name | a tie-breaker inside a proven morphological law | contract admission or repair |

Gates, in order:

0. **Role/scope veto → `Refuse(RoleVeto)`.** A frozen oracle, a
   `#[cfg(test)]` helper, an out-of-scope edit, or a public/entry rename.
1. **Repair the code** requires **both**: an authored checkable contract that
   is `Violated` (two citations), and a **digest-frozen covering test** that is
   red→green over the whole covering scope. Additionally: the surviving patch
   set must be **unique modulo `CoreIR` equivalence** (≥2 inequivalent green
   patches → `Refuse(AmbiguousRepair)` with the abductive input), exact caller
   usage/types must stay unbroken, and the emitted source must re-read.
   Without an authored contract, an unfrozen failing test is
   `Refuse(DirectionAmbiguous)`; a human-frozen test with a unique candidate is
   `CandidateRepair(OracleBound)`, never `Proven`.
2. **Complete the contract** is read-only: a body-derived sentence is one
   witness (a drift-pin) and is **always refused** for `judged`. A `Hypothesis`
   completion needs: a silent/job-label doc, a non-echo checkable body,
   unanimous exact usage, zero contradicting test assertions, a name that does
   not contradict the kind, and a non-test public/module role.
3. **Refuse, named**: `ConflictNeedsReview` for non-authoritative disagreement
   (a discarded bool contract, a name/usage clash); `NoAuthoritativeWitness` /
   `NoCandidate` / `WeakOracle` with the missing premise.

The corrected position on the earlier rule: **a failing covering test plus an
inferred usage-intention is not enough to repair.** Usage constrains the kind
(a predicate), not the universal (`x >= 1` vs `x == 1` vs `x != 0` all pass the
same suite). The `is_ready` counterexample is the standing proof. Behavioral
repair requires an authored contract, or a human who freezes the oracle and
approves a uniquely determined candidate.

Falsifier (Q1): a rule that returns *act* while an inequivalent body still
satisfies every cited witness, or while mutating/reverting the authoritative
witness does not flip the verdict. Falsifier (Q2): a repair admitted by a
smaller witness set that later produces a false behavioural repair or violates
another scope's invariant; until a held-out corpus of job-label bugs with 0
false repairs under `{failing test + usage + name + role}` exists, the refusal
stands. Neon's reply: `docs/brainstorming/2026-12-10-intention-neon-reply.md`.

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
