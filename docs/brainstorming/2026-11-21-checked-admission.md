# 2026-11-21 — Checked admission

## Question

Should Phase I make `learn --admit` a checked catalog transaction — parse,
evaluate, build, and plan before writing — instead of appending facts as text?

## Evidence

- `rheo-agent/src/main.rs:356-374` reads the base, appends
  `law.catalog_facts(...)`, and writes the output. No parse, evaluate, build, or
  plan check.
- `Catalog::from_knowledge` assigns `command` last-wins and inserts
  `observe`/`probe` last-wins. A conflicting value is silently chosen by atom
  order.
- Audit 2026-11-21: a base with `venv_py = "python3 -m venv .venv2"` was used
  for a learned `venv_py = "python3 -m venv .venv"`:

```text
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into learned.rhl
$ grep 'command(venv_py' learned.rhl
command(venv_py, "python3 -m venv .venv2").
command(venv_py, "python3 -m venv .venv").
$ rheo-llm plan learned.rhl --goal init_python_venv
  1. python3 -m venv .venv2  [python:cli]
```

The agent said “admitted” but planned the base command, not the learned law.

- 231 workspace tests pass; the harness is 15/15.
- Symlink observations and `--replace` admission have no failing case yet.

## Constraints

- One catalog, one planner; `rheo-reason` stays pure.
- The valid Python and HTML5 admissions must still plan and execute.
- No output file on refusal.
- No `--replace` in this phase: a replacement needs its own gate.
- No new execution model.

## Voices

### Carmack

The smallest fix is to make admission a transaction: load the base, refuse an
existing action, build the candidate catalog with the existing
`parse_program`/`evaluate`/`Catalog::from_knowledge` path, optionally plan one
goal, and only then write. No replacement flag. Falsifier: a conflicting
admission writes a file, or a valid admission stops working.

### Hiley

Admission is the cut between a candidate law and the catalog. Appending text
loses the relation: the file is not the catalog until it is parsed and built.
Two commands for one action are a contradiction, not a preference; refuse
rather than choose by atom order. The learned law should become a checked
catalog before it becomes a file. Falsifier: two commands coexist in one built
catalog, or the plan ignores the learned command.

### Data

The audit is the evidence: “admitted” was a false claim. The check must be
observable: exit nonzero, name the existing action, and leave no output file.
Duplicate `command`/`observe`/`probe` keys refuse. A valid admission must still
plan and execute; the trace remains the evidence. Falsifier: an output exists
after refusal, or the admitted plan uses the old command.

## Dialectic

They agree: check before writing, and refuse contradictions. Carmack wants the
smallest transaction; Hiley wants the candidate to become a catalog before it
becomes a file; Data wants no output on refusal and a plan after success. These
are one design: build in memory, check, plan optionally, then write. They
disagree only on replacement, which is deferred.

## Critique

The missing check was hidden by the test: the Python base had no `venv_py`, so
appending could only add. The test certified a reconstruction of admission, not
a scene with an existing action. The second assumption is that duplicate facts
are harmless because the evaluator deduplicates atoms; conflicting commands are
distinct atoms, so the set does not save us.

## Decision

**Accept Phase I — checked admission.** Defer `--replace` and symlink
observations.

## Tasks

- [ ] `Catalog::from_knowledge` refuses conflicting `command`, `observe`, and
      `probe` values with distinct `PlanError` variants.
- [ ] `learn --admit` refuses an existing action, builds the candidate, and
      optionally plans `--goal` before writing.
- [ ] Refuse incomplete option groups.
- [ ] Tests: conflicting and identical re-admission write nothing; duplicate
      catalog keys refuse; valid admissions still plan and execute.
- [ ] Docs: whitepaper §16, decision 0057, testing, tasks.

## Falsifier

Admission succeeds with two commands; the plan uses the base command; an
invalid or unplanned catalog is written; a duplicate observation silently
overwrites.

## Sources

- `rheo-agent/src/main.rs`, `src/plan.rs`, `tests/gold/python-*.rhl`,
  `tests/gold/html5-video-*.rhl`, `rheo-agent/tests/harness.rs`.
- Audit, 2026-11-21: `/tmp/opencode/rheo-admission`.
- `docs/decisions/0054-learned-action.md`, `0056-execution-boundary.md`.
- Profiles: `docs/brainstorming.md`; Data is a fictional-character
  reconstruction, not a quotation.

## Outcome

Implemented in Phase I. Admission refuses an existing action, builds the
candidate catalog, and plans `--goal` before writing; conflicting, identical,
bad-goal, and incomplete-option requests leave no output. Duplicate
`command`/`observe`/`probe` keys refuse in `Catalog::from_knowledge`. 234
workspace tests pass; the valid Python and HTML5 admissions still plan and
execute. Record:
[`decisions/0057-checked-admission.md`](../decisions/0057-checked-admission.md).
