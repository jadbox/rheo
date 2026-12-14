# 2026-12-14 — New big wins for Rheo as a tool (v2)

## Question

Counterfactual test patching already exists (`rheo heal --diff`,
`rheo_write`: worktree, suite, revert the production, rerun the test, refuse
`UnknownWeakOracle`). So the witness gate is not a new capability. Given that,
which **new** tool win is worth the next quarter: contract-driven mutation
testing, change-scoped contract review, or an attested change digest?

## Evidence

- **The counterfactual patch gate is built.** `heal --diff` and the MCP
  `rheo_write` path compile a worktree, run the user's suite, revert the
  production hunks, and rerun the test; a patch whose test survives the revert
  is refused. The dashmap slice admitted with `red-before: assert` and a
  receipt; a wrong candidate and a weak test were refused. The mechanism is
  not the gap; a CI wrapper and a PR-scale number are.
- **The semantic mutant selector exists as a bench.** `bench/harvest.py` turns
  a proven doc/body pair into the contradiction the doc forbids (a changed
  bound, a swapped set); 77 proofs yield 7 mutable pairs, 7/7 detected by
  `check`. `bench/mutate.py` runs mutants through the checker, not the suite.
- **The reader is exact.** 756/759 real functions byte-exact across uuid,
  once_cell, dashmap, semver, heck; 0 wrong, 3 named refusals.
- **The contract base is small but real.** 76 judged proofs on this tree (37
  echoes separate), 7 named refusals; 8 proofs on real crates.
- **Nothing runs a suite per mutant.** The gate runs a suite per *patch*; the
  mutation bench runs the checker per mutant. No product answers "does a test
  kill the contradiction this doc forbids?"

Machine: Razer Blade 18, i9-13950HX, 64 GB, RTX 4090 Laptop; tree at
`bea02937`.

## Constraints

- One law, one ledger; no LLM in the answer path.
- A mutant is the contradiction the doc names, not a random token flip.
- A report names its denominator, refusal causes, and p50/p95 per mutant.
- A refusal is a result; a false "tested" claim is the failure.
- Public tree: no corpora, no local paths.
- The loser is recorded.

## Voices

### Carmack

The witness gate is already built; stop renaming it. The new win is
**contract-driven mutation testing**, and the smallest version is one command on
one crate: for every judged doc/body proof, seed the contradiction the doc
forbids, run the covering test command in a worktree, and list what survived.
If everything dies, the report says the documented contracts are tested; if
something survives, it names an untested contract with two citations. Cost is
suite time per mutant; cap the mutant count, cache the build, and report
timeouts instead of hiding them. No service, no dashboard.

### Hiley

The doc, the body, and the test are one triangle; the patch gate proves a
change, mutation testing proves the *suite's relation to the contract*. The
whole is the contract, and a mutant must be its negation — `> 0` to `> 1`, a
swapped set — not a random edit. A random mutant measures test coverage; a
contract mutant measures whether the doc's law is enforced. That distinction is
the tool. If the suite is silent on a semantic mutant, the contract is
documentation, not a law. Falsifier: a survivor caused by the mutant being
unreachable or outside the suite's scope, not by a missing test.

### Data

The existing gate removes the witness product from the new list: only the CI
wrapper is missing, and that is packaging. The mutation report is new and has a
measurable denominator: of the 76 judged contracts on this tree, how many have a
surviving semantic mutant, with the cause. The digest has no measurement. I
accept the mutation report, subject to one table: killed, survived,
unreachable, timeout, p50/p95 per mutant. A survivor is only a finding when the
suite's scope covers the function; otherwise it is a coverage statement wearing
a contract's clothes.

## Dialectic

They agree the witness gate is not new. Carmack and Data want the mutation
report shipped as a command; Hiley wants the mutant definition restricted to
the doc's negation. The evidence that settles the product is one table on this
tree and one real crate: for each judged proof, the semantic mutant, the suite
verdict, the cause, and the time. The evidence that settles the marketing is
whether a survivor is a missing test or an out-of-scope suite.

## Critique

All three assume the judged proofs have a runnable covering suite. Most do not:
the 76 proofs live in libraries whose tests may not exercise the function, and
a mutant killed by a *different* test is not a contract witness. The
unexamined assumption is that suite coverage is known; the tool must report
the covering test, not just the verdict.

## Decision

**Build the contract-driven mutation report; do not re-ship the gate.**
Start with the 7 harvested semantic mutants on this tree, then extend to every
judged proof whose doc admits a negation and whose suite is runnable.

Accept: `rheo contracts --mutants [--test CMD]` (name pending) with a receipt
per mutant.
Defer: the witness CI wrapper (exists; needs only a measurement).
Defer: the doc review and the digest.

## Tasks

- [ ] Reuse the harvest selector; for each mutant, run the suite in a worktree
      with the mutant applied; record killed / survived / unreachable / timeout.
- [ ] Report the covering test for each kill; a kill by an unrelated test is
      labelled, not counted as a contract witness.
- [ ] Run on the 7 rows, then on the 8 external proofs (uuid, once_cell,
      dashmap) where a negation exists.
- [ ] Metrics: contracts, mutable, killed, survived, unreachable, timeout,
      p50/p95 per mutant; survivors with doc/body spans.
- [ ] Gate: if survivors are dominated by missing tests, ship the report as
      "untested documented contracts". If kill rates are high and timeouts low,
      ship it as a CI check.

## Falsifier

A survivor that the covering suite cannot reach for scope reasons, or a kill
that only an unrelated test produces: either means the report measures coverage,
not contracts. Also: per-mutant time above the suite's own runtime by an order
of magnitude makes the tool a batch job, not a gate.

## Losers

- The witness gate as a new win — it already exists; only a CI wrapper is
  missing.
- The attested change digest — no measurement.
- A blocking doc/body review — 3.6% coverage.
- Random token mutation testing — it measures coverage; the doc's negation is
  the law.

## Sources

`bench/results.md`; `bench/harvest.py`, `bench/mutate.py`, `bench/audit.py`;
`crates/rheo-cli/src/content_gate.rs` (`red_content`, `diff_red`, `run_suite`);
`rheo help` (`heal --diff`); commits `bea02937`, `fa62c520`, `d37ba942`,
`b14668f1`.
