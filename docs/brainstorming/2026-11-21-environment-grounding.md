# 2026-11-21 — Ground the plan in the observed environment

## Question
Should the next phase make `rheo-agent` probe the environment before planning
(and replan from a failed command), or add model-proposed action laws?

## Evidence

- The agent currently assumes the catalog's initial state. For project setup it
  assumes `c_absent_hello`, so an existing `hello_world` directory makes
  `cargo new` fail even though `cargo_init` is in the catalog.
- `Catalog::plan_from` can already choose `cargo_init` when `c_dir_hello` and
  `c_cwd_hello` are initial; the gap is that the agent never probes the root.
- 222 workspace tests pass; three book-backed action sources; learned laws are
  admitted into catalogs and `FoldView`.
- The planner is exact but its inputs are only as honest as the initial state.
- Model-proposed laws were rejected on ground clauses in P1; action laws are a
  smaller gate, but they are not the current failure.

## Constraints

- No destructive action without `--yes`.
- Probes are read-only and run in the same sandbox root.
- No network; no general agent; one planner.
- A failed probe is an observation, not a guess.
- The plan proof must name which facts were observed and which were assumed.
- The model remains a proposer; it does not probe or admit.

## Voices

### Carmack

Probe first. The smallest fix is to observe `c_absent_hello`, `c_dir_hello`,
and the tools before planning, then call `plan_from`. Empty root selects
`cargo new`; occupied root selects `cd` + `cargo init`. No new ontology.

If a command fails, probe again and replan once. Do not loop. Measure both
roots; if the occupied root still fails, the probe is wrong.

### Hiley

The initial state is part of the whole. A plan that assumes absence is a
fiction; the action relation is between the environment and the step, not a
script. The probe is the cut that selects the explicate state.

A failed command is a new observation of the whole, not an error to retry. The
replan must preserve the relation: same goal, new initial state, new proof.

### Data

I will not accept an unobserved initial fact. If a probe cannot run, the answer
is `Unknown`, not “assume absent.” The plan must show which facts were observed
and which were assumed.

A failed command is evidence. The next plan must name the changed fact.

## Dialectic

They agree: probe before planning; no hidden assumptions; bounded replan; no
model-proposed law in this phase.

They disagree on how much failure handling belongs here. Carmack wants one
replan; Hiley wants the failed observation recorded; Data wants the plan to show
the changed fact. The gate can include all three without a general agent.

## Critique

The planner is not the weak layer now. The weak layer is the input state. Adding
another book or model law would multiply plans on a false initial state.

The second assumption is that “cargo new” is the canonical path. In an existing
directory, the lawful action is `cargo init`; the catalog already knows it. The
agent must observe, not prefer.

## Decision

**Accept environment grounding for the next phase.** Defer model-proposed laws.

## Tasks

- [ ] Add `probe(condition, kind, value)` facts to the catalogs:
      `path_absent`, `dir`, `file`, `tool`, `cwd`.
- [ ] Add `Catalog::initial_from_probes(root)` or an `ObservedState` builder.
- [ ] Agent `run` probes before planning; no `catalog.initial` assumption.
- [ ] Empty root → `cargo new`; occupied root → `cargo init`.
- [ ] One bounded replan after a failed command; record the changed fact.
- [ ] Refuse when a required probe cannot run.
- [ ] Tests for empty and occupied roots; tool-missing refusal; no retry loop.

## Falsifier

The agent still assumes absent; the occupied root fails; a failed command loops;
a plan is valid without its initial facts observed; a probe result is not
recorded in the trace.

## Sources

- `rheo-agent/src/main.rs`, `src/plan.rs`, `tests/project_setup.rs`.
- `tests/gold/project-setup.rhl`, `git-setup.rhl`, `html5-video-*.rhl`,
  `python-*.rhl`.
- `docs/decisions/0053-agent-system.md`, `0054-learned-action.md`.
- Data profile: Perplexity search, 2026-11-21 (fictional character; review voice).
