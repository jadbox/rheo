# 0054 — A learned action law is admitted and plans a third task

**Status:** Accepted (learned-action evidence, 2026-11-21).
**Context:** Trace folding produced candidate laws, but they were printed, not
admitted. This slice admits a learned law into a catalog and uses it to plan and
execute a third task.

## Seed and base

- `tests/gold/python-seed.rhl`: hand-authored once, to produce experience. One
  action: `venv_py` = `python3 -m venv .venv`.
- `tests/gold/python-base.rhl`: no `venv_py` action; it has only the sorts,
  predicates, initial state, and goal. Planning the base refuses.

The seed is run three times with distinct names; each run writes a trace:

```text
step  venv_py  python3 -m venv .venv  c_cwd_py,c_tool_python
      c_venv_py:dir:.venv  python:cli
```

## Learn and admit

```text
$ rheo-agent learn one.trace two.trace --heldout held.trace \
    --admit python-base.rhl --out python-learned.rhl \
    --action venv_py --name py_demo
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into python-learned.rhl
```

The admitted facts:

```text
action(venv_py).
command(venv_py, "python3 -m venv .venv").
requires(venv_py, c_cwd_py).
requires(venv_py, c_tool_python).
creates(venv_py, c_venv_py).
observe(c_venv_py, dir, ".venv").
```

No hand-authored `venv_py` exists in the base catalog.

## Plan and execute

```text
plan: init_python_venv
  1. python3 -m venv .venv  [python:cli]
     requires: c_cwd_py, c_tool_python
     creates: c_venv_py
```

Execution in a fresh sandbox:

```text
observe c_venv_py (dir .venv): yes
plan valid: all predicted effects observed
venv: yes
```

## HTML5 Cookbook: a third book-backed instance

`tests/gold/html5-video-seed.rhl` / `-base.rhl` use the Native Video recipe
(p103). The learned `write_video` law is admitted into a base without that
action:

```text
law write_video: printf '<video controls src=movie.mp4></video>' > index.html
  -> file:site/index.html  support=2 spans=cookbook:p103
learn: laws=4 heldout=4/4
admitted write_video into html5-learned.rhl
```

The planned page executes in a sandbox, writes `site/index.html`, and observes
the file and the `grep` exit. The learned HTML5 `write_video` law is also admitted into `FoldView`
as an action fold with two instances; `tests/fold_view.rs` verifies the action,
support, spans, and effect.

## Gate

- two distinct training traces are required;
- the held-out trace predicts command, requires, and effects **1/1**;
- the learned law is admitted into a base catalog with no hand-authored action;
- the admitted action plans and executes the third task;
- the observed `.venv` matches the learned effect;
- no single-trace law and no correlation-only law.

## Falsifier

The learned law does not predict the held-out trace; the base catalog can plan
without the learned action; the admitted plan fails in the sandbox; the observed
effect differs from the learned effect; a new action name is required per trace.

## Consequences

- The magical loop is now complete for one action: experience → trace → law →
  admission → plan → execution → observation.
- Python joins Rust/bash/git as an instance of the same action schema.
- Broader books and model-proposed laws remain deferred; the admission gate is
  the boundary.
