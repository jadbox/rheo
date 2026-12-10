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

## The decision rule (recorded before Neon's review)

The engine never decides by a score. It asks **which witness is authoritative
for this claim at this scope**, and the answer selects the action.

| decision | may act when | otherwise |
|---|---|---|
| complete a contract | an **authored** sentence exists (a surface row) | the inferred completion stays a `Hypothesis`; printed, never written |
| repair the code | a **failing covering test** names the behaviour | refuse, even with a strong inferred intention |
| change a file/module | the file's tests and the guide claim agree | refuse |
| change an invariant | the manifest/guide invariant is itself checked | refuse |
| call something perfect/cheapest | test + role (not entry/oracle/frozen) + a cost measure | refuse; asymptotic is not cheapest |

Thresholds:

- **Two independent witnesses, at least one authoritative for the kind.**
  Usage + body agreeing on "predicate" is a `Hypothesis`; a test asserting the
  examples makes those examples `Observed`; the universal needs an authored
  sentence or a property test.
- **One weak witness is never an act.** A name, a doc phrase, or a single call
  site can propose; it cannot authorise.
- **A mention is not a claim.** A quotation, an example, or a doc reference is
  provenance. The census proved this: a doc quoting `` `Returns true when
  <body>` `` was flagged as a return-type finding until a cue inside a fenced
  span was excluded.
- **The human authors the authority.** A universal contract, a new invariant,
  or a public/entry rename is the human's decision; the engine proposes with
  citations and never writes it into the source.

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
