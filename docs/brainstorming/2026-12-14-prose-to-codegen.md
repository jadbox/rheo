# 2026-12-14 — prose-to-codegen: review a document into a project

## Question

What is the smallest integrated Rheo feature that reviews a document against a
project and proposes **additive or corrective code generation** for missing or
broken features — without becoming an LLM codegen path and without deleting
code the way `optimize` does?

## Evidence

- `rheo heal` is the write gate, not a generator. It admits a proposed
  `(goal, change)` only when the goal and body share a `Spec` key, the goal does
  not contradict the complex, and the covering suite is green; it restores on
  red (`crates/rheo-cli/src/content_gate.rs`, `diff_receipt`).
- `rheo-code::proposal::ChangeSet` already models `Delete | Update | Generate`,
  file edits, before-hashes, preview/accept, stale checks, a sandboxed root and
  an oracle. `apply` refuses a `Generate` with no file edit and refuses to
  overwrite an existing file (`crates/rheo-code/src/proposal.rs:343-436`).
- `proposal.rs` already emits review-only `Generate` rows for missing tests,
  but each has `Oracle::Refused` and no file edit
  (`crates/rheo-cli/src/proposal.rs:52-64`). The review exists; the generated
  content does not.
- `report`/`clarify` expose project findings, missing tests, guide anchors and
  cross-derivations (`crates/rheo-cli/src/project.rs`), but they do not produce
  a code proposal.
- `rheo-build` already assembles programs from one typed sentence:
  `build <sentence> into <dir>` writes a crate, runs its tests, and prints the
  demo (`crates/rheo-cli/src/code_prompts.rs:2953,3008`).
- `program_plan::plan_program` decomposes a feature sentence into board, motion,
  spawn, growth, collision, adversary, input, score, render and loop
  components; it explicitly refuses a game name as a selector
  (`crates/rheo-reason/src/program_plan.rs:10`). `assemble` selects the family
  from those components, never from "Pac-Man" (`crates/rheo-code/src/assemble.rs:669`).
- Live probe: `build a 20x20 maze with ghosts, pellets, walls, score, and arrows
  into …` produced 1 derived function, 10 templates, and 6 passing tests. The
  generated tree is a Pacman-like maze core, not the manual `tmpagent/pacman`.
- Live probe: `build a 20x20 breakout with a paddle, a ball, bricks, and score
  into …` refused: `the plan is not buildable: motion is missing (a declared
  motion law)`. Breakout is the missing-component falsifier, not a hidden pass.
- The archived Pac-Man and Breakout dogfoods (`docs/archive/tasks-2026-12-14.md`)
  were built by **manual content-gate writes**, not from a document. There is no
  doc-to-project generator today.
- `spec.rs` applies a document's changelog through the same `ChangeSet`; a
  prompt-only spec falls back to construction. The spec route is the natural
  place to add generated files, not a second applier.

## Constraints

- One representation: a document feature and a code body are the same
  `Spec`/`Effect`/`Span`; no second codegen ontology.
- No LLM in the answer path. A model may propose, but the deterministic
  generator or a checked `Spec` decides; an unambiguous doc/prompt is required.
- **Additive/corrective only.** Codegen/heal never emits `Kind::Delete`;
  deletion stays `optimize`'s certified path. Existing code, signatures,
  visibility, docs and tests are preserved unless the requirement explicitly
  updates that contract.
- Every requirement carries a document span or a declared prompt; an ambiguous
  requirement is a typed question, not a guess.
- Every generated write goes through `ChangeSet::apply` (or `heal`): preview,
  before-hash, safe root, oracle, restore on red. Empty-project generation is a
  `Generate` row with no before; it must compile and test.
- Rust is the active code surface. Games are a test family, not a new law.
- `generate_code` is an MCP/CLI surface only after the review + generation gate
  works; it is not a second writer.

## Voices

### Carmack — builder

Ship the smallest measurable vertical slice. Do not try to turn arbitrary
Pacman prose into a game. Take one explicit feature sentence per requirement,
feed it to the existing `ProgramPlan`/`assemble` or a typed constructor, emit
`Generate`/`Update` rows with `FileChange`s and `Oracle::Command`, and let the
existing `ChangeSet` gate write. Pacman is the positive because the maze family
already exists; Breakout is a named missing motion component, not a reason to
invent a template in the first pass. Cost: one requirement projection, one
generator adapter, no new applier. Falsifier: a generated row with no cited
requirement, no test, or a deletion.

### Hiley — process physicist

The project is the whole; the document is an explicate projection of some of
its features. Review must compare requirements to code at the same level
(feature/contract), not match prose words to function names. Generation is the
unfoldment of a bounded `FeatureSpec`, not a guess at the missing whole. The
review must report what is implemented, missing, broken and ambiguous as one
ledger; a generated feature is lawful only when the feature's relation to the
existing whole is preserved. Falsifier: a feature is generated but its
contract contradicts the project, or two generated features are one law wearing
two names.

### Data — grounded reviewer

Every requirement needs a source span and an acceptance test. If the document
does not state the behavior, answer `Unknown` with a question; do not fill the
gap. Generated code must compile and its test must fail before the generated
body (or be a declared new-surface compile witness). The evidence is the file,
the span, the test result and the receipt. Falsifier: a fluent generated module
with no citation, a test that passes on an empty stub, or a write that bypasses
the gate.

## Dialectic

They agree on the load-bearing points: use the existing `ChangeSet`/`heal`
gate, keep generation additive, require a cited and testable requirement, and
make Pacman the first measured family while Breakout is a refusal until its
motion component exists.

They disagree on extraction. Carmack wants a structured feature sentence, not
free prose. Hiley wants the document's feature order preserved and reviewed as a
whole. Data will not admit an unstated requirement. The synthesis: a v1
**FeatureSpec** is an explicit requirement + acceptance sentence, extracted
from a document section or a prompt; arbitrary high-level prose returns
`ambiguous` rows and a clarify request. The document can be high-level, but the
feature line must be unambiguous before codegen.

## Critique

The obvious failure is a second LLM-shaped codegen path with a human-readable
diff but no oracle. The second is treating a game name as a generator branch
(`if pacman`); the existing `program_plan` already rejects that. The third is
using `optimize` to make generated code small: codegen must not delete, and
`optimize` must stay a separate certified act. The fourth is claiming Breakout
from a Pacman-shaped plan; the missing motion law is the honest refusal.

## Decision

Accept a **document/project feature review** plus a **deterministic additive
generator**:

1. Project a document (or an unambiguous prompt) into `FeatureSpec` rows with
   spans, inputs/outputs, acceptance and status `defined | ambiguous | missing`.
2. Review the project: map each `defined` feature to existing contracts/tests;
   report `implemented | missing | broken | ambiguous` with denominators.
3. For a `defined` missing feature, select the existing `ProgramPlan`/
   `assemble`/typed-constructor backend; if no backend exists, refuse by name
   and emit a clarify question. No model invention.
4. Emit a `ChangeSet` of `Generate`/`Update` rows with cited spans, file edits,
   `Oracle::Command("cargo test …")`, and no `Delete` rows. Preview first;
   `--write` applies through the existing gate.
5. Empty project: the same rows create `Cargo.toml`, `src/lib.rs` or `src/main.rs`,
   and tests; `Generate` has no before-hash.
6. Existing project: new module/function + `mod` wiring + test; broken feature
   is an `Update` of its body/contract, not a deletion. Preserve unrelated code.
7. `rheo generate` (CLI) and `generate_code` (MCP) are the surfaces after the
   gate is green. They take a document or an explicit feature prompt plus a
   project root; preview is the default; no prompt/doc is a refusal.

**v1 family:** Pacman-like maze features already supported by
`ProgramPlan`/`assemble_maze`. **Breakout:** refused until a paddle/ball/brick
motion law and templates exist; the refusal is a task, not a hidden branch.

## Tasks

Added to [`tasks.md`](../tasks.md).

## Falsifier

A generated change has no document/prompt citation, is not additive or
corrective, deletes existing code, lacks a discriminating oracle, or is written
without the `ChangeSet` gate. Breakout called generated without its motion law
is a false admit. Free prose treated as a defined feature without clarification
is a false admit.

## Sources

- `crates/rheo-cli/src/code_prompts.rs:2953,3008` — `build`/`build_into`.
- `crates/rheo-reason/src/program_plan.rs` — component plan, snake/pong tests.
- `crates/rheo-code/src/assemble.rs` — `assemble`, `assemble_maze`.
- `crates/rheo-code/src/proposal.rs:343` — `ChangeSet::apply`.
- `crates/rheo-cli/src/proposal.rs:42` — review proposals; missing-test rows.
- `crates/rheo-cli/src/spec.rs:47` — document spec/changelog route.
- `tmpagent/pacman`, `tmpagent/breakout` — manual gate-built games.
- Live probes in this repository, 2026-12-14.
