# 0055 — The plan is grounded in the observed root

**Status:** Accepted (environment evidence, 2026-11-21).
**Context:** The planner was exact, but the agent assumed the catalog's initial
state. An occupied `hello_world` directory made `cargo new` fail even though
`cargo init` was already in the catalog.

## Probe

Catalogs now declare:

```text
probe(condition, kind, value).
```

Kinds: `path_absent`, `dir`, `file`, `tool`, `cwd`. The harness evaluates them
before planning, prints each result, and builds the initial condition set.

```text
probe c_absent_hello (path_absent hello_world): yes
probe c_dir_hello (dir hello_world): no
probe c_tool_cargo (tool cargo): yes
probe c_cwd_root (cwd .): yes
```

The trace records the observed initial conditions:

```text
initial	c_absent_hello,c_cwd_root,c_tool_cargo
```

## Occupied root

```text
$ rheo-agent run project-setup.rhl --goal init_rust_project --root /tmp/occupied --yes

probe c_dir_hello (dir hello_world): yes
probe c_absent_hello (path_absent hello_world): no

plan: init_rust_project
  1. cd hello_world  [bash:p55]
  2. cargo init      [rust:p12]

observe c_manifest_hello (file hello_world/Cargo.toml): yes
plan valid: all predicted effects observed
```

An empty root still plans `cargo new`. The action law did not change; the
initial state did.

## Gate

- empty root → `cargo new`; occupied root → `cd` + `cargo init`;
- each plan verifies against its observed initial state;
- the trace records the probes;
- unknown probe kinds and absent tools refuse without execution;
- no plan is valid from an unobserved initial fact.

## Bounded replan

`tests/gold/replan.rhl` injects a partial failure: `touch flag; exit 7` creates
the condition, then exits nonzero. The harness re-probes once, selects a
different plan, and does not retry the failed step.

```text
1. touch flag; exit 7  [test:replan]
   exit: 7
   observe c_flag (file flag): yes
replanning from the observed state
plan: finish
  1. test -f flag && touch checked  [test:replan]
   exit: 0
   observe c_checked (file checked): yes
plan valid: all predicted effects observed
```

The final trace records the revised initial set and the new step:

```text
initial	c_flag
step	check_flag	test -f flag && touch checked	c_flag	c_checked:file:checked	test:replan
```

The failed step appears once in the output; `exit: 7` is not repeated.

## Refusals

An unknown probe kind refuses before execution:

```text
rheo-agent: unknown probe kind `nonsense`
```

An absent tool probes `no`; the planner then refuses because no action can meet
its precondition:

```text
   probe c_tool_missing (tool rheo-agent-absent-tool-xyz): no
rheo-agent: no plan within the search bound
```

Neither case executes a command.

## Falsifier

The agent still assumes absent; occupied root fails; a plan is valid without its
initial probes; the trace omits the initial facts; a failed command loops.

## Consequences

- The agent plans from the observed root, not a fictional clean directory.
- `cargo new` and `cargo init` are selected by facts, not preference.
- The same probe schema applies to git, HTML5 Cookbook, and Python venv.
