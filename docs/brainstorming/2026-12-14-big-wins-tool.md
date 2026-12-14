# 2026-12-14 — New big wins for Rheo as a tool

## Question

Which new tool bet is worth the next quarter: a **witness gate** that refuses
patches whose test does not discriminate them, a **change-scoped contract
review** that annotates only the functions a patch touches, or an **attested
change digest** that writes release notes from cited bodies?

The 2026-12-12 multi-file gate / e-graph / spec-compiler plan is out of scope
for this meeting. These are different products.

## Evidence

- **The witness mechanism is live.** On a real crate (`dashmap`), a seeded bug
  plus a proposed fix and test was admitted with `red-before: assert` and a
  receipt carrying the failing assertion on the reverted production. A wrong
  candidate (`Locked`) and a weak test were refused, writing nothing. This is
  the only candidate with an end-to-end measurement.
- **The reader is exact on real code.** 756 of 759 functions across uuid,
  once_cell, dashmap, semver, and heck re-emit byte-identically; 0 wrong, 3
  named refusals. A review or digest tool inherits this substrate.
- **The doc/body checker is precise but narrow.** 76 judged proofs on this tree
  (37 echoes reported separately), 7 named refusals with causes; 8 of 225
  documented functions on real crates (3.6%). Review comments would be rare.
- **The proof path survived a full mutation audit.** 76/76 judged proofs were
  withdrawn by a semantics-changing doc edit; five false-proof classes were
  found and fixed along the way. Precision is now evidenced, not asserted.
- **No PR-scale number exists.** The 7-task pilot, 12 mutation rows, and 76/76
  audit are controls. Nothing yet measures the gate on merged changes.

Machine: Razer Blade 18, i9-13950HX, 64 GB, RTX 4090 Laptop; tree at
`bea02937`.

## Constraints

- One law, one ledger; no LLM in the answer path.
- A gate reports its denominator, its refusal causes, and its p50/p95.
- Thin adapters; no per-repository spelling branches.
- A refusal is a result; a false admit is the only failure.
- Public tree: no corpora, no local paths.
- The loser is recorded.

## Voices

### Carmack

The witness gate. It is the smallest thing that ships and it is already
mechanically true: run the suite on the patch, revert the production, run it
again. If the test still passes, the patch is unwitnessed — refuse. No diff
engine, no e-graph, no LLM. The product is one CI step:
`rheo witness --base origin/main --test "cargo test -q --lib"`. Cost is two
suite runs and the flakiness of the user's tests; make the second run optional
(`--revert-only`) and cache the build. Ten real PRs will tell us whether the
value is real. If a PR's test passes on the revert, that is the finding, and it
sells the tool better than any demo.

### Hiley

The gate is half the whole. A change is admitted by its witness, but the
reviewer also needs the *intent*: the doc that says what the change is for.
The doc/body checker is the second projection, and it is cheap to add to the
same command as a non-blocking annotation with two citations. A tool that
checks only the test proves consistency, not purpose. But do not make the
annotation blocking: coverage is 3.6%, and a gate that is silent 96% of the
time teaches users to ignore it. One command, two projections, one verdict:
the test is the gate, the doc is the note.

### Data

Only the witness gate has a measured mechanism. The contract review has 76
judged proofs and 0 findings on this tree, but no false-positive rate on real
patches; the audit is not a review simulation. The digest has no measurement at
all — summary quality is unmeasured and the prose writer is narrow. I accept
the witness gate with the doc annotation as non-blocking, subject to one
number: the red-before rate on ten merged PRs, with the cause of every failure.
If the rate is low, the honest product is test-strengthening, not a gate.

## Dialectic

They agree on the witness gate and disagree on the second projection. Carmack
would ship the gate alone; Hiley wants the doc note in the same command; Data
accepts it only as non-blocking and measured separately. The evidence that
settles the product is the PR table: red-before rate, gate verdict, and cause
(weak test, flaky test, non-replayable). The evidence that settles the note is
a false-positive count on touched functions, not the whole crate.

## Critique

All three assume a merged PR's test is runnable in the parent commit. Many are
not: the test imports new helpers, the fix spans crates, or the suite is slow.
The unexamined assumption is that the *witness* exists upstream. If it does
not, the tool's real win is telling the author to write one — a refusal, not a
pass. That is still a product, but a different one.

## Decision

**Ship the witness gate as the next tool; measure it on ten real PRs first.**
Add the change-scoped doc annotation as a non-blocking second line in the same
command. Defer the digest.

Accept: `rheo witness` (CI step, receipt, refusal causes).
Accept as non-blocking: doc/body annotations for touched functions.
Defer: the attested change digest.

## Tasks

- [ ] `rheo witness --base REV --test CMD [--json]`: check out the parent, run
      the suite (expect green), apply the patch, run it (expect green), revert
      the production hunks, run it again (expect red); refuse otherwise.
- [ ] Receipt: patch digest, parent revision, test command, both runs, the
      failing assertion, p50/p95.
- [ ] Ten merged PRs from a pinned repository, each with a test: replay and
      record red-before, verdict, cause.
- [ ] Doc note: run `check` only on the patch's touched functions; print
      two-citation findings; never block.
- [ ] Gate: red-before ≥ 8/10 and 0 false admits → ship the CI action. If
      weak-oracle dominates → ship the refusal and the test-strengthening
      advice. If non-replayable dominates → name the scope.

## Falsifier

The gate admits a patch whose test passes on the reverted production. Or the
ten-PR red-before rate is below 5/10: then the tool's value is bounded by test
quality, and the honest product is a test-strengthening check, not a gate.

## Losers

- The attested change digest — no measurement, narrow prose writer.
- A blocking doc/body review — 3.6% coverage would train users to ignore it.
- The 2026-12-12 multi-file/e-graph/spec-compiler plan — not this product.
- "The gate needs the engine" — the landed slice says the hard part is the
  user's test, not the checker.

## Sources

`bench/results.md` (gate slice, reader census, proof audit); commits `bea02937`,
`fa62c520`, `d37ba942`, `b14668f1`; `rheo help`; `bench/mutate.py`,
`bench/audit.py`; the dashmap replay and the ten-PR plan above.
