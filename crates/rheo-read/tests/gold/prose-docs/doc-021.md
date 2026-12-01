# 0057 — Admission is a checked catalog transaction

**Status:** Accepted (admission evidence, 2026-11-21).
**Context:** `learn --admit` appended law facts to a base as text. A conflicting
re-admission silently wrote two commands for one action; `from_knowledge`
selected one by atom order, so the agent could say “admitted” and plan the
base's old command.

## Audit before the change

Base action: `venv_py = "python3 -m venv .venv2"`. Learned law:
`venv_py = "python3 -m venv .venv"`.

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

## Catalog keys

`Catalog::from_knowledge` now refuses distinct values for one key:

```text
action `make` declares more than one command
condition `c_done` declares more than one observation
condition `c_done` declares more than one probe
```

`requires`, `creates`, `deletes`, `initial`, and goals remain sets: multiple
values are lawful. Identical facts deduplicate as one atom.

## Admission

`learn --admit <base> --out <file>` now:

1. loads the base catalog;
2. refuses if the learned action already exists in the base;
3. appends the learned facts in memory;
4. parses, evaluates, and builds the candidate catalog;
5. optionally plans `--goal`;
6. writes the output only after all checks pass.

```text
$ rheo-agent learn one.trace two.trace --heldout held.trace \
    --admit base.rhl --out learned.rhl --action venv_py \
    --name py_demo --goal init_python_venv
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into learned.rhl
```

Conflicting and identical re-admission refuse, and write nothing:

```text
$ rheo-agent learn one.trace two.trace --heldout held.trace \
    --admit base.rhl --out learned.rhl --action venv_py --goal init_python_venv
rheo-agent: action `venv_py` already exists in base.rhl
$ test -f learned.rhl || echo "no output"
no output
```

A bad goal refuses after the catalog builds:

```text
rheo-agent: admitted catalog does not plan `missing_goal`: unknown goal `missing_goal`
```

Incomplete option groups refuse:

```text
rheo-agent: `--admit` and `--out` must be used together
```

## Evidence

```text
$ cargo test --test catalog_validation
3 passed
$ cargo test -p rheo-agent --test harness learned_action
1 passed
$ cargo test --workspace
234 passed
```

The valid Python and HTML5 admissions still plan and execute; the Python test
also asserts the conflicting, identical, bad-goal, and incomplete-option
refusals leave no output.

## Gate

- one command per action; one observation and probe per condition;
- an existing action refuses;
- the candidate must parse, evaluate, and build;
- an optional goal must plan;
- no output on refusal;
- valid admissions still plan and execute.

## Falsifier

Admission succeeds with two commands; the plan uses the base command; an
invalid or unplanned catalog is written; a duplicate observation silently
overwrites.

## Consequences

- Admission is now a checked transaction, not text concatenation.
- `Catalog::from_knowledge` is the single place that decides conflicting keys.
- The learned-law loop has no unchecked write boundary.

## Deferred

- `--replace` admission. Trigger: a learned law must revise an existing action.
- Symlink observations outside the workspace. Trigger: a catalog observes a
  symlink; `cwd` is already canonicalized and contained.
- Atomic output via temp-and-rename. Trigger: a measured partial-write failure.
