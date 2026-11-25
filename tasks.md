# Tasks — self-improvement loop

Prior ledger: [`docs/tasks-archive/2026-11-27-tasks.md`](./docs/tasks-archive/2026-11-27-tasks.md)

## 0. Stance

Rheo is a work tool. Self-improvement is evidence, not vibes. A direction is
admitted only when it reduces work or increases trust: fewer unknowns, fewer
false answers, a faster gate, or lower review cost.

## 1. Self-observation

- [x] `scripts/self-audit.py` collects work observations with spans:
      TODO/FIXME, large files, unused allowances, clippy warnings, test failures.
- [x] Baseline: 22 observations (20 large files, 2 `#[allow(dead_code)]`).
      False positives from grep examples and a generated `todo!()` string were
      removed by tightening the scanner.
- [x] Store the ledger under `experiments/self-improve/audit.jsonl`.
- [ ] Rank by impact and cost, not by count alone; the size list is context.

## 2. Self-repair

- [x] Worktree harness: a detached sibling worktree gets one probe, Rheo
      repairs it, and the result is recorded. Main is untouched.
- [x] Three mutants from Rheo's own code (missing `HashMap`, `BTreeMap`,
      `VecDeque` imports): 3/3 fixed in 1.18 s, 0.93 s, 0.29 s warm.
- [x] Ten import cases (collections, sync, path): 10/10 fixed in 0.18–0.71 s.
- [x] One refusal case: missing function with no suggestion; Rheo returns
      `unknown: no attested repair`, recorded as a case.
- [x] Structural missing-`pub` mutant: fixed in 15.76 s. The harness `PATH`
      omitted rust-analyzer; with the host `PATH`, the hint is found. The
      provider also escalates rust-analyzer's `pub(crate)` candidate to `pub`
      when the red/green oracle demands it.
- [x] Manifest-first LSP detection: a Cargo workspace with helper `.py` files
      is Rust, not Python; test added.

## 3. Self-learning

- [x] Case bank: ten import repairs, one refusal, and one structural
      visibility repair across `self-repair.jsonl` and
      `self-repair-structural.jsonl`.
- [x] Structural retrieval: `scripts/self-retrieve.py` filters all retained
      cases by diagnostic, language, and oracle; E0603 now returns the
      visibility case, E0425 the import cases. No string similarity.
- [ ] Extend retrieval to rule, relation, and schema keys.
- [ ] Retain both fixes and refusals; a refusal with a reason is training data
      for the next retrieval, not a rule.
- [ ] Induce a rule only with a proof obligation and a held-out gate. No model
      training in the answer path.

## 4. Self-knowledge

- [x] A closed contract excerpt, ten questions, answered/unknown/support
      measured. Result: 10/10 answered, 10/10 supported, 0.02–0.06 s.
- [x] The first run found one unsupported row: `Unknown means no ...` was read
      as a negated claim. `Support::check_mention`/`check` now treat negation
      inside a definitional cue (`means`, `refers to`, `defined as`) as part of
      the definition. A regression test covers it.
- [x] Index the full `README.md`, whitepaper, and task ledger with a prose
      projection. Result: 9 answered, 1 unknown; 6/10 clean, 4/10 fully
      supported. Unsupported passages are now dropped and an empty passage set
      becomes `Unknown`; a regression test covers it.
- [ ] Improve full-document definition selection for `oracle`, `certificate`,
      `unknown`, and `refused`; the current answers are clean but weak.

## 5. Guardrails

- [x] Self-edits run in a worktree or branch; main is untouched.
- [ ] A human approves the diff before commit; the self-repair runs are
      evidence, not accepted changes.
- [ ] A regression test lands with every accepted fix; self-repair currently
      proves the gate, not a new test.
- [ ] The gate, checker, and rule-pack semantics are not self-edited without
      external review.
- [ ] Every accepted change carries a reproduction, a certificate, and a
      measured before/after.

## 6. Metrics

- [x] Fix rate on the ten import mutants: 10/10; one refusal recorded.
- [x] Fix rate on the structural mutant: 1/1 (15.76 s).
- [x] Contract self-knowledge: 10/10 answered and supported.
- [x] Full-document self-knowledge: 9/10 answered, 6/10 clean, 4/10 fully
      supported after filtering unsupported passages. The remaining weak terms
      are recorded as work, not false answers.
- [ ] Gate wall time and flake rate.
- [ ] Review cost: files, lines, and test additions per accepted fix.
- [ ] Unknown rate by question shape (definition, property, relation, code).

## First experiments

- [x] Baseline audit: run `scripts/self-audit.py`, record findings.
- [x] Self-repair bank: ten import mutants (10/10) plus one refused function.
- [x] Self-knowledge: ten contract questions, 10/10 supported after the
      definitional-negation fix.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 801 tests / 146
      binaries, 0 failed.
- [x] clippy clean.
- [x] Self-improve audit baseline: 22 observations; 3/3 self-repair mutants;
      structural retrieval by `E0425`.
