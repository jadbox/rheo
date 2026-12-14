# 2026-12-14 — MCP need-task probe

A no-context subagent was given three tasks that each need a capability the
model lacks natively. It did not know this was a Rheo evaluation.

| task | tool | result |
|---|---|---|
| cite a local library definition of “canvas element” | `ask` | HTML5 Cookbook p193, Chapter 9 |
| change `f` to 2 and make the test fail on the old code | `edit` | `written`, `red-before: assert` |
| what color is `/tmp/opencode/red-square.png` | `inspect_media` | red, `(220, 40, 40)` |

The agent used all three, each for its stated moment: a required citation, a
clean-tree mutation whose test must discriminate, and a local image. It
cross-checked the color with a pixel sample. No approvals, no errors; `edit`
left an untracked `target/`, which it removed.

**Reading.** Zero MCP calls on the earlier plain-crate task was demand, not
discoverability. On need-tasks the tools are chosen. The open question is how
often real work contains a need-task; the usage log (current UTC day, tool,
duration, error, root) is the denominator.

Falsifier: a need-task where the agent uses a native workaround and the tool
would have been correct.

**Later (same day).** `optimize` and `summarize` were added as first-class
tools, not aliases: optimize previews or applies a fold-aware code/prose
rewrite, and summarize returns read-only condensed prose for a document or
code file. The probe table above predates them.
