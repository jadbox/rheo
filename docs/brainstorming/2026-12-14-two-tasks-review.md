# 2026-12-14 — Do the two open tasks survive review?

## Question

Are the two proposed tasks — (1) ship the write gate as a product, (2) measure
and harden the all-library reader default — the right next work, and is each
planned robustly enough to ship without a silent hole?

## Evidence

**Gate.**
- Five merged `uuid` commits replayed: 3 written with `red: assert`
  (`285967d`, `34ec102`, `4639d67`), 1 refused as compile-red on an existing
  function (`97eceffa`), 1 refused by file shape (`fda00eb`: benches and
  `Cargo.toml`). 0 false admits after the fixes.
- The replay found three bugs the authored pilot missed: production below an
  early `#[cfg(test)]` counted as coverage; the red kept only a tail test
  module; feature-gated suites were invisible.
- Real-commit time: 4–6 s per replay on uuid, excluding the first compile.
- Diff scope is `.rs`, `.md`, `.txt`; a mixed-file patch refuses by shape.
- The gate already exists (`heal --diff`, `--test`, MCP `edit`); the missing
  pieces are a CI surface, mixed-file policy, and a pinned corpus.

**Library.**
- `tasks.md` P1: the all-library default's p95 and precision on a multi-book
  library are **unmeasured**. The README and whitepaper claim “every readable
  text resource by default”.
- The natural-prose derived core is 0%; the library is the domain, not truth.
- No multi-book library is in the public tree; corpora are local and
  git-ignored.

## Update — workflow experiment (2026-12-14)

An agent experiment in `tmpagent/gate-experiment` changed the first slice:

- MCP `edit` works and is fast (0.9–1.0 s) with a receipt, but requires a clean
  tree; a second edit without a commit refuses.
- `heal --diff` preview is policy-only (`status: clean`), never the suite or the
  red-before; `--write` refuses a dirty tree and a diff already applied.
- A mixed manifest patch refuses by shape.
- A new read-only `heal --diff --check` runs the gate on the working diff,
  reports `witnessed`/`weak`/`compile`, and changes nothing. That is the
  agent's question before a commit.

**Revised first slice:** the read-only check, not a CI write wrapper. The write
path stays for tool handoff; the check is the loop. Mixed files as `unchecked`
with a `partial` verdict, then a `rheo gate` verb and the CI wrapper.

**No-context agent (same day).** A fresh subagent built a standalone crate with
an exact test and used **no Rheo tool at all**: direct edits and `cargo test`
were sufficient. The task had no verification moment. The gate's trigger is the
commit/PR, not the agent's memory: put the check there, and make real mixed
diffs checkable.

## Constraints

- No false admit; a pass-through file is *named* and digested, never silently
  “verified”.
- A gate reports its denominator, refusal causes, and p50/p95.
- The library default must name its corpus, machine, and questions; no number
  without a denominator.
- Public tree: no corpora, no local paths; the replay corpus is pinned by SHA
  and fetched by a script.
- One law, one ledger; no second execution model.

## Voices

### Carmack

Task 1 first: it is the only capability with a live mechanism and a real
failure history. Ship the smallest CI surface: `rheo gate --base REV --test
CMD` on a PR checkout, one receipt. Mixed files are the adoption blocker: a
manifest or bench must be **named unchecked with a digest** and the verdict is
`partial`, not `refused` and not `verified`. Pin ten commits and publish the
table before the wrapper. Task 2 is a measurement, not a product: it is one
afternoon of questions and a decision rule. Falsifier for 1: a false admit; for
2: p95 over budget with no scoped fallback.

### Hiley

The change, its test, and its receipt are one whole; a pass-through is a hole
in the whole only if it is silent. Naming the unchecked file and digesting it
keeps the projection lawful — the reviewer sees what was not judged. The
library is the same problem one level up: the corpus is the whole, the ranked
entry is a projection. Do not delete the all-library path to make the default
fast; measure both and let the user choose. Falsifier for 1: an unchecked
manifest that breaks the build is called “verified”; for 2: the ranked default
drops the book the question cites.

### Data

The ten-commit table is n=10, one repository, merged human commits — not AI
PRs. It supports a **beta** claim, not “shipped”. The mixed-file policy needs a
receipt field: `unchecked: [path, digest, reason]`. The library measurement
needs a local corpus, twenty labelled questions, and both defaults; without
labels, “precision” is a slogan. Accept both, with those denominators.
Falsifier for 1: a replay where the gate admits a change whose test passes on
the revert; for 2: a p95 or precision claim without the corpus digest.

## Dialectic

They agree both tasks make current claims true and that the gate comes first.
They disagree on what “ship” means: Carmack wants the CI wrapper now; Data says
the corpus is too small for more than a beta, so the wrapper must label itself
`partial` when files are unchecked and the README must scope the claim.
Hiley adds the representation rule: unchecked is a named row, never silence.

## Critique

Both plans assume a user exists. The gate's user is an AI-agent team whose
tests may be weak, flaky, or feature-gated; the library's user is a researcher
with books that are not in the tree. The unexamined assumption is that a
correct gate is adopted. The real blocker is the test command and runtime, so
`--test` and a `partial` verdict matter more than the wrapper's UX.

## Decision

**Accept both, in order.** Task 1 is a beta product with a partial verdict;
Task 2 is a measurement that decides a default. Neither is “done” without its
pinned denominator.

## Tasks

**Task 1 — gate product (beta).**
- [ ] `bench/replay.py`: 10 pinned commits (SHA, patch, suite command,
      expected verdict), run `heal --diff` in a throwaway worktree; report
      admitted/refused/cause, p50/p95.
- [ ] Mixed-file policy: `.rs/.md/.txt` are checked; any other file is
      `unchecked` in the receipt with its digest; the verdict is `partial`
      when unchecked files exist. No silent pass.
- [ ] CI wrapper `rheo gate --base REV [--test CMD]`: parent checkout, patch,
      suite, revert, red-before, receipt; exit 1 on refusal or partial.
- [ ] README results table with the denominator and the beta scope.

**Task 2 — library default.**
- [ ] Local 3–5 book corpus with a digest; 20 questions with expected
      cites/refusals.
- [ ] Measure all-library vs `--reader NAME`: p50/p95, correct cite, refusal,
      wrong-book.
- [ ] Decision rule: if all p95 > 2 s or precision < scoped − 5 pp, default to
      the ranked entry and make `--all` explicit.
- [ ] Record the corpus, machine, and questions; no corpus in the tree.

## Falsifier

Task 1: a pinned replay admits a patch whose test passes on the reverted
production, or a manifest marked verified. Task 2: a default that is slower
than the budget or cites the wrong book without a scoped fallback.

## Losers

- A silent pass-through for manifests and benches — rejected; unchecked is a
  named row.
- “Shipped” for the gate on n=10 — it is a beta until the corpus widens.
- Deleting the all-library path to win p95 — rejected; measure and choose.
- More adapter/law work before either — deferred.

## Sources

`bench/results.md` (replay, audit, reader); `tasks.md` P1; `README.md` “What is
unusually strong”; `docs/whitepaper.md` §9–§10; commits `c7277aaf`, `d08dc5d2`;
`rheo help` (`heal --diff --test`).
