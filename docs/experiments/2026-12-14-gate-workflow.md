# 2026-12-14 — Does the gate fit an agent's actual loop?

## Question

Would an agent honestly use the write gate on its own work, or is it a product
for a user that does not exist?

## Setup

`tmpagent/gate-experiment`, a standalone crate (own git repo, `[workspace]`):
`add`, then `clamp`, with tests. Two changes were made through the MCP `edit`
tool, one mixed manifest change, and one read-only check on a dirty diff.

## Evidence

| step | result | time |
|---|---|---|
| MCP `edit` add `clamp` (new surface) | written, `red-before: compile`, receipt | 0.9 s |
| MCP `edit` saturating `add` (behavior + test) | written, `red-before: assert`, receipt | 1.0 s |
| second edit without a commit | refused: `the tree has uncommitted changes; commit first` | — |
| mixed patch (`Cargo.toml` + `src`) preview | `status: clean` — no suite, no red | — |
| mixed patch `--write` | refused by shape (`.rs`/`.md`/`.txt` only) | — |
| code patch `--write` on a dirty tree | `src/lib.rs changed after the plan; retry` | — |
| code patch `--check` on a dirty tree | `status: witnessed (red-before: compile)`, file untouched | 1–2 s |
| weak patch `--check` | `UnknownWeakOracle`, file untouched | 1–2 s |

## Findings

1. **The gate's write path does not fit the loop.** An agent edits, tests, then
   commits; it does not commit before every edit. The gate requires a clean
   tree and refuses a diff already applied to the working tree.
2. **The preview is not a check.** `heal --diff` without flags is a policy
   receipt (`status: clean`); it never runs the suite or the red-before.
3. **Mixed files block real diffs.** A manifest or bench refuses by shape.
4. **The read-only check is the surface the loop needs.** `--check` runs the
   gate on the working diff, reports `witnessed`/`weak`/`compile`, and changes
   nothing. This is the question before a commit: *does my test discriminate
   this diff?*
5. **Equivalent refactors refuse.** `max/min` to `clamp` is weak by the
   current law; that is the e-graph boundary, not a bug. An agent would not use
   the gate for a known-equivalent refactor.

## Decision

Task 1's first slice is **the read-only check**, not a CI write wrapper. The
write path stays for tool handoff (MCP `edit`); the check is the agent loop.
`heal --diff --check` landed with tests (`a_check_witnesses_without_writing`,
`a_check_refuses_a_weak_patch`). Next: mixed files as `unchecked` with a
`partial` verdict, then a `rheo gate` verb and the CI wrapper.

## Falsifier

An agent check that writes to the tree, or a mixed diff that cannot be checked
at all without hand-splitting.

## Sources

`tmpagent/gate-experiment` (local), `crates/rheo-cli/src/content_gate.rs`,
`crates/rheo-cli/tests/diff_write.rs`, MCP `edit` calls in this session.
