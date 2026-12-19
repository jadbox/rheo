# 0056 — The execution boundary is observed

**Status:** Accepted (execution evidence, 2026-11-21).
**Context:** The harness claimed a sandbox, but `bwrap --dev-bind / /` gave every
command the host read-write, and `cwd` was parsed from command text with
`strip_prefix("cd ")`. Both were unchecked trust in the execution boundary.

## Sandbox

`rheo-agent` now runs every step through:

```text
timeout 120 bwrap
  --die-with-parent
  --ro-bind / /
  --dev /dev
  --proc /proc
  --bind <root> <root>
  --unshare-net
  --clearenv
  --setenv PATH <host path>
  --setenv HOME <root>
  --setenv XDG_CONFIG_HOME <root>/.rheo/xdg/config
  --setenv LANG C.UTF-8
  --setenv CARGO_HOME <host cargo home>
  --setenv RUSTUP_HOME <host rustup home>
  --chdir <cwd>
  bash -c <command>
```

The host is read-only context; the workspace is the only writable region; no
network; a defined environment. `CARGO_HOME` and `RUSTUP_HOME` remain readable
so `cargo` still works. `XDG_CONFIG_HOME` points inside the root's `.rheo`
state so tool config writes stay removable with the workspace transaction.
This is a write-containment boundary, not a secrecy boundary: the host remains
readable.

Escape audit, before the change:

```text
1. touch /tmp/opencode/rheo-sandbox-escape  [audit:escape]
   exit: 0
   observe c_done (exit 0): yes
plan valid: all predicted effects observed
$ test -f /tmp/opencode/rheo-sandbox-escape && echo ESCAPED
ESCAPED
```

After the change:

```text
1. touch /tmp/rheo-agent-sandbox-escape  [test:sandbox]
   stderr: touch: cannot touch '/tmp/rheo-agent-sandbox-escape': Read-only file system
   exit: 1
   observe c_done (exit 0): no
plan invalid: predicted effects were not observed
```

The host file is absent.

## Cwd is an effect

`cwd` is no longer read from the command string. The command runs normally; a
`creates` condition observed as `cwd` updates the harness cwd after
canonicalization, and must stay inside the workspace.

Quoted path audit, before the change:

```text
2. cd "my site"  [audit:space]
   cd target does not exist: .../"my site"
plan invalid: predicted effects were not observed
```

After the change:

```text
2. cd "my site"  [test:cwd]
   exit: 0
   cwd: /tmp/.../my site
   observe c_cwd_site (cwd my site): yes
plan valid: all predicted effects observed
```

The command is provenance; the declared effect is the state transition.

## Path and probe rules

- `dir`, `file`, `cwd`, `path_absent`, and their probes resolve only
  workspace-relative values; absolute paths and `..` refuse.
- A `cwd` effect is canonicalized and must remain under the root.
- The `tool` probe passes the name as `$1`:

```text
bash -c 'command -v -- "$1"' bash <name>
```

A catalog value with shell syntax is one argument, not a command.

## Gate

- all current Rust, git, Python, and HTML5 tasks validate under the new sandbox;
- an outside write is refused and the host file is absent;
- a quoted cwd plans and validates;
- `..` cwd and absolute observations refuse;
- a tool probe containing `;` executes nothing.

```text
$ cargo test -p rheo-agent --test harness
15 passed
$ cargo test --workspace
231 passed
```

## Falsifier

A command writes outside the workspace; a quoted cwd fails; a `..` cwd is
accepted; an absolute observation reads outside; a tool probe executes a shell
fragment; an existing task fails.

## Consequences

- The word “sandbox” now names the measured boundary: read-only host, writable
  workspace, private `/dev` and `/proc`, no network.
- `cwd` is a normal action effect. The harness no longer parses shell text.
- The same path rule covers observations and probes.
- `cargo`, `git`, and Python remain instances of the same schema under the
  tighter boundary.

## Deferred

- Checked `learn --admit` output (parse, evaluate, plan, duplicate action).
  Trigger: admitting into a non-empty base or re-admitting a changed law.
- Duplicate `command`/`observe`/`probe` detection in `Catalog::from_knowledge`.
  Trigger: a catalog declares two values for one key.
- Symlink observations outside the workspace. Trigger: a catalog observes a
  symlink; `cwd` is already canonicalized and contained.
