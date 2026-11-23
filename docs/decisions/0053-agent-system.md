# 0053 — The agent system: first working loop

**Status:** Accepted (agent evidence, 2026-11-21).
**Update (2026-11-23):** the separate `rheo-agent` CLI is removed (`0109`);
the agent is the default `agent` plugin in `rheo`. The catalog/LP/learn/study
tools are gone. The `rheo --agent` flag is removed. The same
plan/approve/execute loop is the default `agent` plugin in `rheo` (`0105`),
and the former `bash-help` plugin is merged into it. The `rheo-agent`
catalog/LP/learning tools remain.
**Context:** The whitepaper §16 agent system is now implemented for one vertical
slice: project setup. The loop is law → plan → confirmation → execution →
observation → trace → fold.

## Components

- `src/plan.rs`: action catalog, bounded planner, plan proof, observations.
- `tests/gold/project-setup.rhl`: cargo new/init/run, cd, build; 42 facts.
- `tests/gold/git-setup.rhl`: mkdir, cd, git init; same schema.
- `rheo-agent` workspace member:
  - `plan` prints a cited plan;
  - `run` executes only with `--yes`, in a sandbox root;
  - `ask` maps ten known phrasings to a plan request;
  - `learn` folds traces into candidate laws with a held-out check.
- `src/trace.rs`: trace parse/render, law templates, held-out prediction.

## Evidence

Project setup:

```text
plan: run_rust_project
  1. cargo new hello_world  [rust:p12]
  2. cd hello_world         [bash:p55]
  3. cargo run              [rust:p14]
```

Execution:

```text
Hello, world!
observe c_dir_hello (dir hello_world): yes
observe c_manifest_hello (file hello_world/Cargo.toml): yes
observe c_source_hello (file hello_world/src/main.rs): yes
observe c_cwd_hello (cwd hello_world): yes
observe c_ran_hello (exit 0): yes
plan valid: all predicted effects observed
```

Git setup, same schema:

```text
1. mkdir git_demo   [bash:p55]
2. cd git_demo      [bash:p55]
3. git init         [git:cli]
plan valid: all predicted effects observed
git repo: yes
```

Trace learning:

```text
law cargo_new_hello: cargo new {name} -> dir:{name}, file:{name}/Cargo.toml,
  file:{name}/src/main.rs  support=2 spans=rust:p12
law cd_hello: cd {name} -> cwd:{name}  support=2 spans=bash:p55
law cargo_run_hello: cargo run -> exit:0  support=2 spans=rust:p14
learn: laws=3 heldout=3/3
```

Intent gate: **10/10** known phrasings map to the same typed request; missing
name, unknown task, and unsafe names refuse.

## Boundary

- The planner is bounded and catalog-driven; it does not parse Rust or shell.
- Execution is bash in a read-only host with a writable workspace, private
  `/dev` and `/proc`, and no network; it is not a general container.
- `ask` supports ten project-setup phrasings, not general language.
- The optional model phrasing and folded `.rheom` section are deferred.
- Learned laws are admitted into catalogs and `FoldView`; see 0054.
- A failed command triggers one bounded replan; a second failure yields
  `plan invalid`.

## Falsifier

A plan fails in the sandbox; a predicted effect is unobserved; a command is
invented; a trace law does not predict held-out traces; an unknown phrase is
executed; a destructive plan runs without `--yes`.

## Consequences

- The magical loop is real for one slice: one action law, two tools, a proof,
  an execution, an observation, and a held-out law.
- The next phase is a second task or a real user snippet, not a broader parser.
