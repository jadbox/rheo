# 2026-12-22 — Foundation polish after user testing

**Question:** Which gaps from V23 user testing are load-bearing for the
foundation, and which are noise?

## Carmack

- **One kernel, not three adapters.** `read/show/cat` lived only in the
  service branch while CLI/MCP fell into code-focus. Move the parser into the
  shared kernel and delete the service copy.
- **Stale tests are false gates.** `plan_selects_components_by_effect_signature`
  still expected 3 templates after the plan gained `tick_loop`; update the
  expectation instead of rationalizing drift.
- **Don't clone the tool catalog.** Service `/mcp` still exposes the older
  native subset. A second hand-written dispatcher would duplicate routing;
  defer until there is one host-owned catalog and one call shape.
- **Keep the smallest measured implementation.** Grep purpose should reuse the
  code reader's explanation sentence before adding local heuristics.

## Hiley

- **One projection law.** `read` has one report; `grep` has one report;
  `check` has one report. Adapters may render or wrap, not invent a second
  interpretation of the same prompt.
- **Purpose is not the declaration.** The declaration names the signature; the
  purpose names the body's general intent. The explain/summarize projection is
  the natural source.
- **A refusal must name its boundary.** Prose `review explain` should return the
  prose report, not leak a reader event-kind refusal.

## Data

- **No silent fallthrough.** Unrecognized prose prompts abstain or route by an
  explicit rule; natural reads like `read the docs` must not become code focus.
- **Every gap gets a falsifier.** The remaining `/mcp` catalog gap is bounded
  by a parity test: one tool call must produce the same payload on stdio MCP
  and `/mcp`, or name the difference.

## Decisions

1. Add `insight::parse_read_prompt` + `looks_like_read_target`; route
   `read/show/cat` through `holon_kernel::evaluate`; remove the service-only
   read branch.
2. Route prose `explain`/`describe` through `prose_report` instead of the
   reader event-kind path.
3. Refresh the stale snake-plan test expectation to `5 derived, 4 template`.
4. Defer the service `/mcp` modern-catalog unification until the shared
   dispatcher exists; record the falsifier in `tasks.md`.
