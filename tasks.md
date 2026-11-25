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
- [ ] A structural mutant (wrong type or missing `pub`) beyond an import.
- [ ] A failed self-repair is a case, not a silent retry; add one refusal.

## 3. Self-learning

- [x] Case bank schema and first three cases in
      `experiments/self-improve/self-repair.jsonl`.
- [x] First structural retrieval: `scripts/self-retrieve.py` filters retained
      cases by diagnostic, language, and oracle; no string similarity.
- [ ] Extend retrieval to rule, relation, and schema keys.
- [ ] Retain both fixes and refusals; a refusal with a reason is training data
      for the next retrieval, not a rule.
- [ ] Induce a rule only with a proof obligation and a held-out gate. No model
      training in the answer path.

## 4. Self-knowledge

- [ ] Index `README.md`, `docs/whitepaper.md`, and `tasks.md`; ask ten
      questions about Rheo's own contract.
- [ ] Measure answered/unknown/false, with spans. Unknown is acceptable;
      a false answer is not.

## 5. Guardrails

- [x] Self-edits run in a worktree or branch; main is untouched.
- [ ] A human approves the diff before commit.
- [ ] A regression test lands with every fix.
- [ ] The gate, checker, and rule-pack semantics are not self-edited without
      external review.
- [ ] Every accepted change carries a reproduction, a certificate, and a
      measured before/after.

## 6. Metrics

- [x] Fix rate on the first three self-repair mutants: 3/3.
- [ ] Fix rate on structural mutants.
- [ ] False-answer rate on the self-knowledge questions.
- [ ] Gate wall time and flake rate.
- [ ] Review cost: files, lines, and test additions per accepted fix.
- [ ] Unknown rate by question shape (definition, property, relation, code).

## First experiments

- [x] Baseline audit: run `scripts/self-audit.py`, record findings.
- [x] Self-repair mutants in a worktree: 3/3, all compiler import fixes.
- [ ] A ten-case case bank from existing repair and scope tests.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 798 tests / 146
      binaries, 0 failed.
- [x] clippy clean.
- [x] Self-improve audit baseline: 22 observations; 3/3 self-repair mutants;
      structural retrieval by `E0425`.
