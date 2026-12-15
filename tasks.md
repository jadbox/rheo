# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** Completed work is archived at
> [`docs/archive/tasks-2026-12-14-plan-operations-ledger.md`](./docs/archive/tasks-2026-12-14-plan-operations-ledger.md).
>
> **Current focus: unassigned.** Add the next task with its falsifier before
> implementation.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when a
> cited witness, a gated write, and an oracle agree.

## Next tasks

_None yet._

## Guardrails

- One `Spec`/`Effect`/`Span` representation; no second codegen or dead-code
  ontology.
- No LLM in the answer, deletion, mutation, or API-selection decision; a model
  may propose search terms or plans only.
- Every write is previewed, cited, hashed, oracle-checked, and restorable;
  deletion requires versioned clean source *and* the undo snapshot.
- Existing code is preserved by codegen/heal; deletion belongs to `optimize`
  alone.
- Keep legacy names/exit codes working until an explicit migration decision
  removes them; aliases live in one table.
