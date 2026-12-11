# 0213 — The write gate is one law, two projections

Status: accepted. The code path is the existing `heal`; the prose path is
`heal FILE --claim` and the MCP `rheo_write` claim branch.

## Context

`heal` already binds a code proposal to its goal: the goal projects to a
`Spec`, the body to a `Body`, and a mismatch is a two-citation finding. The
write path applies the healed body, runs the crate suite, and restores on red.
The prose half stopped at a read-only assess (`receipt --assess --prose`): it
could say whether a paragraph states a goal, but it could not admit a write or
refuse a contradiction.

An LLM editing prose needs the same guarantee it gets for code: a proposed
sentence is either admitted by an attested check, or refused with a reason and
the spans that decide it. A prose write with no gate is a draft with no witness.

## Decision

**A write is a proposal in both surfaces. The authority is the claim (prose) or
the goal (code); the artifact is the change; the gate is the same shape.**

```text
Write = (authority, change, artifact)
Admit(Write) -> Written(receipt) | Refused(reason, citations) | Restored(reason)
```

| | Code | Prose |
|---|---|---|
| authority | goal (`--goal`) | claim (`--claim`) |
| change | healed body | appended or replaced sentence |
| attested check | goal/body `Spec` key + contract | document `claim_pack` |
| gate | crate suite | re-read claim pack |
| refusal | two-citation finding | two-citation contradiction |
| restore | on a red suite | on a new contradiction |

The prose gate:

1. the claim must be an **admitted claim** by the same reader `check` uses; a
   fragment is a named refusal;
2. the candidate document is read through `claim_pack`; a contradiction the
   document did not already prove refuses the edit with its two citations
   (`label:line:order`, resolved to the source sentence);
3. a write is re-read; a regression restores the original.

The gate refuses **new** contradictions, not pre-existing ones. A document
already inconsistent is reported with its baseline count; the edit is judged on
what it adds. A duplicate is a labelled cut, not a refusal.

## Uniformity rules

- One verb: `heal` for both surfaces; one mutation: `--write`; one MCP tool:
  `rheo_write`.
- One receipt shape: `status`, `reason`, `citations` (plus the code path's
  `goal_check`/`sentence`).
- One refusal rule: a file is untouched on a refusal, and a failed write is
  restored.
- One reader: the prose gate and `check` use `read_document` + `claim_pack`, so
  a claim the gate admits is a claim the checker can see. No second parser.

## Evidence

- `crates/rheo-cli/tests/prose_write.rs` (5): contradiction refused with
  `doc:1:0` / `doc:2:1`, consistent claim written, fragment refused, refused
  replace writes nothing, consistent replace written.
- `crates/rheo-cli/tests/mcp.rs` (2): the MCP `rheo_write` claim branch refuses
  the same contradiction and leaves the file unchanged.
- `rheo-cli` bin 116, cli 75, write_rs 21 (the code path is unchanged).
- The door fixture is the known true positive: `The door is open.` against
  `The door is not open.` is one proven pair.

## Boundary

The prose gate checks **consistency**, not completeness: a new, non-contradictory
claim is admitted even when no other sentence supports it. Support and
entailment are separate laws (`check`, `compact_prose`), and the write gate does
not turn them into a veto. A deictic edit (`this` with no antecedent) and a
cross-document contradiction are named gaps, not silent passes.
