# 0189 — the report verb is `report <dir>`; `condense <dir>` refuses

**Status:** accepted (renames the project report verb)
**Supersedes:** the `condense <dir>` spelling in rules 143/146

## What was wrong

`condense <dir>` was the read-only project inventory, while `condense` was
also the prose-compaction verb and `compact`/`optimize` were the code verbs.
The name reads as work, and on a directory it names the same work as
`optimize`. A user cannot tell which of three operations they asked for.

## Decision

- `report <dir>` (and a bare `report` for `.`) is the read-only project
  inventory: guide, crawl, operation basis, duplicate groups, architecture
  findings, missing tests, composition/glue frontier.
- `optimize <dir>` / `compact <dir>` is the code compaction, preview-first.
- `condense <document>` stays the prose compaction.
- `condense <dir>` (or a bare `condense`) is **refused** with
  `reason_code: ambiguous_verb` and two next steps:
  `rheo ask 'report <dir>'` and `rheo ask 'optimize <dir>'`. The refusal is the
  project's rule: a decline beats a guess.

The report is not renamed to a top-level `rheo report`: it remains an `ask`
prompt (rule 143), so one router still owns the surface.

## Measured

- `rheo ask 'report crates/plugin-calc'` prints `project: …`, `crawl: …`,
  `bodies: …`, `duplicates: …`, `architecture: …` and exits 0.
- `rheo ask 'condense crates/plugin-calc' --json` is
  `{status: refused, reason_code: ambiguous_verb, next: ["rheo ask 'report
  crates/plugin-calc'", "rheo ask 'optimize crates/plugin-calc'"]}`, exit 2.
- `report_verb.rs` 2 tests; the CLI bin green; clippy 0.

## Boundary

An existing `condense ./` invocation now refuses instead of printing the
report. That is deliberate: the old spelling was the ambiguity. `condense` on a
file still reaches the prose path; a code file is the per-file code route.

Falsifier: a report that writes, a `condense <dir>` that silently runs one of
the two operations, or a new top-level verb for the report.
