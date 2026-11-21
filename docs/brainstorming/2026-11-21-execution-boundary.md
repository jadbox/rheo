# 2026-11-21 — Make the execution boundary observed

## Question

Should Phase H make the agent's execution boundary honest — read-only host,
writable workspace, and `cwd` as an observed effect — instead of
`--dev-bind / /` and a `cd ` string prefix?

## Evidence

- `rheo-agent/src/main.rs:101` parses `cwd` from command text with
  `strip_prefix("cd ")`; the target is `cwd.join(target.trim())`.
- `rheo-agent/src/main.rs:119-122` runs `bwrap --unshare-net --dev-bind / /`:
  the command has read-write access to the whole host.
- Audit 2026-11-21: a catalog command `touch /tmp/opencode/rheo-sandbox-escape`
  ran, the agent printed `plan valid: all predicted effects observed`, exit 0,
  and the host file existed. The sandbox claim was false.
- Audit 2026-11-21: `cd "my site"` failed with
  `cd target does not exist: .../"my site"`; the bounded replan repeated the
  same command and exited 2. The quoted path is valid shell, but the harness
  parsed the quotes as part of the path.
- Manual bwrap check: `--ro-bind / / --dev /dev --proc /proc --bind <root> <root>
  --unshare-net --clearenv` runs `cargo new`/`cargo run`,
  `python3 -m venv .venv`, and `git init`; an outside `touch` fails with
  `Read-only file system`.
- `observe` and `probe_initial` use `root.join(value)`; an absolute `value`
  replaces the root, and `..` escapes it.
- The `tool` probe interpolates the name into `bash -c`; a catalog value can
  inject a host command.
- 226 workspace tests pass; the agent harness is 10/10.
- Catalog duplicates and `learn --admit` output are unchecked, but no measured
  failing case exists yet.

## Constraints

- One planner; `rheo-reason` stays pure and executes nothing.
- No network; no host writes; `--yes` is still the confirmation gate.
- Existing Rust, git, Python, and HTML5 tasks stay green.
- The workspace is the only writable region; the host is read-only context.
- This is a write-containment boundary, not a secrecy boundary.
- No second execution path and no new ontology.

## Voices

### Carmack

The claim "sandbox" is false. The smallest fix is the bwrap flags: read-only
root, private `/dev` and `/proc`, a writable bind for the root, no network, a
clean environment, and host cargo/rustup read-only. Test the escape and keep
the existing tasks green. The `cd` string parse is the same class of bug: run
the command, then apply the declared `cwd` effect. No new abstraction; make the
existing one true. Falsifier: an outside write exists, a current task fails, or
the escape test cannot be made deterministic.

### Hiley

The execution boundary is the cut between law and world. A host-wide bind
collapses the cut; a command-string prefix is a shadow of the `cwd` relation.
The catalog already declares `creates(c_cwd_site)` and
`observe(c_cwd_site, cwd, "site")`; the harness should use the declared effect,
not parse the command. The workspace is the explicate region; the host is
read-only context. One relation, one projection. Falsifier: a quoted cwd fails
or a declared cwd escapes the workspace.

### Data

Evidence: the escape audit returned exit 0 and `plan valid` while the host file
existed. That is a false claim. The space-cwd audit returned exit 2 and the
replan repeated the failing `cd`. The fix must be checked: outside write absent,
quoted cwd observed, `..` refused, absolute observation refused, and a tool
probe unable to execute a shell fragment. Admission and duplicate catalogs are
also unchecked, but there is no failing evidence; defer them with triggers.
Falsifier: any test shows a host write, a valid plan from an unobserved path, or
a shell fragment executed by a probe.

## Dialectic

They agree: the sandbox claim is the most severe unchecked boundary, and it
should be fixed before adding features. Carmack would stop at the flags; Hiley
adds the `cwd` relation; Data adds path containment and a safe probe. These are
compatible and testable without a new layer. The disagreement is scope, not
direction: admission and duplicate catalogs are real but have no measured
failure, so they are deferred rather than bundled.

## Critique

Both missed that `--dev-bind / /` was chosen for tool access, not isolation. The
fix must preserve cargo, git, and Python with a read-only host and a writable
workspace, not remove them. The second assumption is that `cd` is a shell
command; in a plan it is a state transition. Once `cwd` is an effect, the
command is provenance, not parser input.

## Decision

**Accept Phase H — execution boundary.** Defer checked admission and strict
duplicate catalogs.

## Tasks

- [ ] bwrap: read-only host, private `/dev` and `/proc`, writable workspace,
      no network, clean environment, host cargo/rustup read-only.
- [ ] Remove `cd ` string parsing; apply `cwd` observations to the harness
      state.
- [ ] Workspace-relative path helper; reject absolute and `..` paths in
      `dir`, `file`, `cwd`, and probes.
- [ ] Safe tool probe: pass the name as `$1`, never interpolate it into a shell
      string.
- [ ] Tests: outside write blocked; quoted cwd works; `..` cwd refused;
      absolute observation refused; tool-probe injection inert; existing tasks
      green.
- [ ] Docs: whitepaper §16, decision 0056, testing, tasks.

## Falsifier

A command writes outside the workspace; a quoted cwd fails; a `..` cwd is
accepted; an absolute observation reads outside; a tool probe executes a shell
fragment; an existing task fails.

## Sources

- `rheo-agent/src/main.rs`, `src/plan.rs`, `tests/gold/*.rhl`,
  `rheo-agent/tests/harness.rs`.
- Audit commands, 2026-11-21: escape catalog and `space-cwd.rhl` under
  `/tmp/opencode/rheo-audit`; manual bwrap probes for cargo, git, Python.
- `docs/decisions/0053-agent-system.md`, `0054-learned-action.md`,
  `0055-environment-grounding.md`.
- Profiles: `docs/brainstorming.md`; Data is a fictional-character
  reconstruction, not a quotation.

## Outcome

Implemented in Phase H. The escape is blocked, quoted cwd validates, `..` and
absolute paths refuse, and the tool probe is inert. `cargo`, `git`, Python, and
HTML5 still validate under the tighter boundary. 231 workspace tests and 15
harness tests pass. Record:
[`decisions/0056-execution-boundary.md`](../decisions/0056-execution-boundary.md).
