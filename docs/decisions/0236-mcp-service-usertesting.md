# 0236 — MCP and service user-testing boundary

**Status:** Accepted (2026-12-20).

## Source

Live user testing of the stdio MCP server, the HTTP OpenAI/MCP service, and
Rust code-generation experiments under `tmpagents/` exposed boundary gaps:
read-only `ask` could reach CLI write routes, service attached documents
returned resource notes for truth/consistency questions and exposed scratch
cache paths, MCP write capabilities lacked truthful annotations, codegen apply
suffixes leaked into the mechanism, and a trailing arithmetic modifier was
silently dropped by Rust mechanism synthesis.

## Laws

1. **Read-only means no mutating route.** MCP `ask` refuses build/write/
   repair/construct/overwrite-and-execute prompts with `read_only_tool` before
   any CLI handler runs. `annotations.readOnlyHint` is truthful on the tool
   listing (`edit`, `optimize`, `generate_code`, `change`, `move`, `undo` are
   not read-only; read/review/summary/verify/gate are).
2. **Attached scope is a real scope.** An attached prose document answers
   truth-value questions through the same propositional/first-order engine
   with V11 hypothetical probes, and consistency questions through the reader;
   citations and simplify output name the attachment, never the scratch cache
   path. An `and apply the change` suffix is stripped before mechanism parsing.
3. **Paths resolve once.** Relative `RHEO_BIN`/`RHEO_READ_BIN` values are
   canonicalized by the service so child commands with a different working
   directory still find the binary.
4. **Unmodeled mechanism modifiers refuse by name.** A reduction with a
   trailing arithmetic modifier (`sum of values plus one`) refuses before
   parameter binding can hide it; it never silently emits the unmodified sum.

## Evidence

- `rheo-cli --test mcp` (35 passed, including
  `read_only_ask_refuses_build_and_publishes_tool_annotations`)
- `rheo-serve --lib` (57 passed, including attached truth probes and
  `write_suffix_strips_the_apply_phrase_without_touching_the_mechanism`)
- `rheo-rust --lib` (161 passed, 1 ignored, including
  `an_unmodeled_reduction_modifier_is_refused_not_dropped`)
- Live service checks: attached truth `TRUE`/`UNCERTAIN` with probes,
  consistency contradiction with `contra.md` citation, simplify `compact:
  note.md`, and scratch-root add/modify-function apply/revert.
- Rust codegen experiments in `tmpagents/`: word-count CLI, pacman, tic-tac-toe,
  add function with generated tests, modify function failing-test revert.
- Clippy `-D warnings` clean for `rheo-cli`, `rheo-serve`, `rheo-rust`.

## Falsifiers

- A read-only `ask` call creates or edits a file, or a write-capable tool is
  advertised read-only.
- An attached truth/consistency question returns a resource-report dead end,
  cites a cache path, or drops its probes.
- A relative binary override breaks child execution after root switch, or a
  trailing mechanism modifier is dropped instead of refused.
