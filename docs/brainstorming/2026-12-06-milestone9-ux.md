# 2026-12-06 — Should the human CLI print raw envelopes for plans and tool calls?

## Question

For milestone 9, should `rheo ask` (without `--json`) print the raw plan/call
JSON, or a readable projection — and is the CLI's local tool executor the right
interface for a human?

## Evidence

- `rheo ask '{"lookup":{...}}'` prints a 600-character JSON envelope in **text**
  mode. The steps, importance, and tiers are correct but unreadable at a glance.
- `rheo ask '{"tool":"webfetch",...}'` prints `{"tool":"webfetch",...}` with no
  statement that the service does **not** execute it; the agent does.
- `read`/`grep`/`glob` print the useful bytes and are pleasant.
- `rheo ask --help` does not mention tool calls, lookup plans, or `replace`.
- The service is an API: JSON is its language. The CLI is a person's language.

## Constraints

- The envelope stays the machine truth; `--json` must not change.
- CLI/service parity must stay byte-identical under `--json`.
- No second plan renderer that can drift from the selection: the text is a
  projection of the same `plan`.

## Voices

### Carmack

Ship the smallest thing that helps a person: a numbered plan and a one-line
call. Do not build a rendering abstraction for two cases; two small functions
are cheaper and testable. Help is part of the interface: a surface nobody can
discover is not shipped. Falsifier: a user cannot tell whether a tool executed.

### Hiley

The plan is the shadow of the selection; the projection must preserve the
relation — order, importance, and who executes each step. A JSON blob that
looks like an answer obscures the whole. The human line is lawful only if it
carries every step and its rank. Falsifier: the text drops a step the envelope
has.

### Data

A raw call printed without attribution is ambiguous, not false. Say **the agent
executes this**; say **local** for the reads the CLI performs. Abstention is
still better than a fluent wrong claim, but here there is no uncertainty to
state — only a missing label. Falsifier: the text claims a local read executed
a web tool.

## Dialectic

Agreement: keep `--json` exact; make the text a faithful, labelled projection;
add help. Disagreement: none material. The evidence settles it.

## Critique

Both missed the service: a chat client sees the plan as assistant content and
may render it as prose. That is the API's contract and is not changed here; the
CLI is the user interface under test.

## Decision

Accept. Text mode prints a numbered plan (tool, arguments, importance,
capability, executor) or a one-line call with `the agent executes this`; `--json`
keeps the envelope. Help gains a "tool calls, plans, and prose edits" section.

## Tasks

- [ ] `plan::describe` — the one text projection, from the same selection.
- [ ] CLI web call: human line by default, JSON under `--json`.
- [ ] Help section.
- [ ] Tests: text plan, text call, `--json` parity unchanged.

## Falsifier

A text plan omits a step or rank present in the envelope; or a text call does
not say who executes it.

## Sources

`crates/rheo-tool/src/plan.rs`; `crates/rheo-cli/src/ask.rs`;
`crates/rheo-cli/src/tool_exec.rs`; `crates/rheo-cli/tests/tool_exec.rs`;
manual session at `/tmp/opencode/ux`.
