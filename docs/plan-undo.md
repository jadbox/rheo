# Plan undo — selective, conflict-safe rollback

**Status:** first slice implemented (2026-11-25): CLI `undo` with a
session-scoped plan ID, file/tree backup, post-plan hash check, and conflict
refusal. Selective multi-plan/file/function undo and the OpenAI `rheo_undo` tool
call remain tabled.

Most code changes happen in git repositories, so git already provides a safety
net. That does not make selective undo free: a plan may touch untracked files,
a dirty worktree, or several plans in one session. Git is a second net, not the
ledger. The journal below is the canonical record; a git adapter may help
produce diffs and blobs, but undo must not require a clean repository.

## Product

Every action plan gets an ID and a session. The user can say:

```text
undo
undo last 2
undo last 2 plans
undo last 2 edits
undo plan ses_7f3a/plan_0002
undo file src/main.rs
undo function handle_hello
undo all
```

Default unit: **plans**. A user action is a plan. `edits` selects individual
changes explicitly.

## Scope

The ledger is **session-scoped**, like soft facts:

```text
ses_7f3a
  plan_7f3a/0001
  plan_7f3a/0002
  plan_7f3a/0003
```

A plan ID from another session is rejected. There is no global “last plan”
file.

- CLI: `--session` or `RHEO_SESSION`; journal under the state dir.
- OpenAI: `session_id` in the request/header, with a TTL ledger or plan
  receipts in the conversation. No session ID means ephemeral; no cross-turn
  undo.
- The service does not infer a session from an IP.

## Data

Plans group changes. Changes are the undo unit.

```text
Plan {
  session_id,
  plan_id,
  status: proposed | applied | partial | failed | undone,
  pre_hash,
  post_hash,
  changes: [ChangeId],
  opaque_steps: [StepId],
}

Change {
  change_id,
  plan_id,
  seq,
  target: File { path, range } | Symbol { file, name, signature_hash },
  before: Option<BlobHash>,
  after: BlobHash,
  content_ref,
}
```

A plan with no file changes has an ID and `undo: no changes`.
A shell step is opaque; a plan with an opaque step is either snapshot-backed or
marked non-undoable.

## Execution split

The executor owns the journal and the transaction.

- **Service:** plan ID, session ledger metadata, selector resolution, tool-call
  intent, receipts.
- **Harness:** before/after content, preflight, atomic apply, idempotency,
  journal.

The service never claims a rollback without a harness receipt. Before the
receipt it says **“undo proposed.”**

## Protocol

Plan result:

```json
{
  "session_id": "ses_7f3a",
  "plan_id": "ses_7f3a/plan_0002",
  "operations": [
    {"kind": "replace_range", "path": "src/main.rs", "range": [12, 18],
     "before_hash": "...", "after_hash": "...", "patch": "..."}
  ],
  "opaque_steps": [],
  "pre_hash": "...",
  "post_hash": "..."
}
```

Apply receipt:

```json
{"plan_id": "...", "status": "applied", "post_hash": "..."}
```

Without an applied receipt, a plan is `proposed`, not undoable.

Undo tool call — one call, not many edit calls:

```json
{
  "name": "rheo_undo",
  "arguments": {
    "session_id": "ses_7f3a",
    "selector": {"kind": "last", "count": 2},
    "idempotency_key": "undo_7f3a_0001"
  }
}
```

The harness resolves the selector against its journal, preflights every
`after_hash`, applies inverses in reverse order, verifies every `before_hash`,
and returns one receipt.

```json
{
  "undo_id": "ses_7f3a/undo_0001",
  "status": "undone",
  "plans": ["ses_7f3a/plan_0002", "ses_7f3a/plan_0001"],
  "post_hash": "..."
}
```

An undo is itself a plan, with its own ID. History is append-only.

## Conflict rule

All-or-nothing by default.

1. Select changes.
2. Sort reverse chronological.
3. Preflight every selected change against the current content.
4. If any current hash does not match the change’s `after`, apply nothing and
   return the conflict list.
5. Apply inverses; verify each `before`.
6. Return a receipt.

A broad undo never overwrites a newer user edit. It refuses and names the
conflict. No silent merge.

File and function undo are filtered reverts across plans, not stack pops.
`undo function` uses file + symbol + signature/body hash. A rename, move, or
external edit is a conflict.

## Idempotency

Every undo has an `undo_id` and idempotency key. A repeated tool call returns the
stored receipt; it does not apply twice. A network retry is safe.

## Gates

- Apply a plan, undo it: root tree hash equals pre-plan.
- Failed behavior test: automatic undo; root unchanged.
- Newer user edit: undo refuses with a file conflict.
- `undo last 2`: resolves to two plan IDs and shows them.
- `undo file` / `undo function`: selects across plans and refuses on overlap.
- Cross-session plan ID: rejected.
- Opaque shell step: non-undoable or snapshot-backed; never silently skipped.
- Undo of an undo: allowed as a new plan.

**Falsifier:** a plan lacks an ID; undo crosses sessions; a broad undo
overwrites a newer edit; a partial undo is applied silently; the service claims
“undone” without a receipt.

## Git adapter

In a git repo:

- capture `HEAD`, dirty status, and untracked paths at plan apply;
- prefer the journal for per-change before/after; use `git diff` and `git show`
  to populate blobs when possible;
- do not require a clean tree;
- never use `git reset --hard` as the undo implementation;
- a git-level fallback may restore a whole tree only when the journal says the
  plan is the sole writer and the tree has not changed.

## Non-goals

- Cross-session undo.
- Silent merge of conflicting edits.
- Undoing opaque shell side effects without a snapshot.
- Rewriting the journal.
- Server-side rollback claims without a harness receipt.
