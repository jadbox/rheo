# 0106 — `rheo-lp`: a real math plugin library

**Status:** Accepted (2026-11-23, measured).
**Update (2026-11-23):** basic arithmetic/unit calculation moved to `plugin-calc` (`0107`), registered before `math-lp`.
**Context:** Prompt arithmetic, units, and robust LP were implemented inside
`rheo-read` (`query::optimize_reply` / `calculation_reply`). The CLI `math-lp`
plugin was a presence marker used only to pass `--no-math-lp` to the reader,
and math could be disabled at runtime with that flag. The agent plugin had no
LP code; the confusion was structural.

## Law

1. **One neutral engine.** `rheo-lp` depends only on `rheo-math` and owns
   `calculation`, `optimize`, `Dimension`, `Found`, `Measurer`, and `Answer`.
   It has no document parser and no `Reply` type.
2. **The reader adapts.** `rheo-read::query::optimize_reply` /
   `calculation_reply` are thin adapters: `ReaderMeasurer` maps a document
   probe to `rheo_lp::Found`; `Reply`/`Optimization` construction stays in
   `rheo-read`. The hard-coded math calls are gone.
3. **The CLI plugin is real.** `MathLpPlugin::resolve_pre` calls
   `rheo_lp::answer` for document-free math and is registered before `agent`.
   Registration order is execution order. Document-grounded math returns no
   pre-answer, so `ask` still delegates to `rheo-read`, which supplies the
   measurer.
4. **No runtime disable.** `--no-math-lp` is removed. Math is always registered
   in `rheo-read`; a user who does not want it removes the plugin at build time
   (`Registry::with_defaults` / `plugins.rs`).

## Measurement

| check | result |
|---|---|
| `cargo test -p rheo-lp` | 9 passed: arithmetic, units, algebraic/prose/robust LP |
| `cargo test -p rheo-read` | optimize gold (including document-grounded cutting) and reader suites pass |
| `cargo test --test cli math_plugin_answers_before_agent_and_reader` | `2 + 2` → `= 4`; LP objective 10, `x = 2`, `y = 2`; JSON `kind: calculation`, `exact: 4` |
| `rheo plugins` | `math-lp, agent` (math first) |
| `cargo test --workspace` | passed; clippy 0 warnings |

## Boundary

- `rheo-lp` does not parse documents; `Measurer` is the only grounding hook.
- The reader’s `Reply` shape is unchanged, so existing gold output is stable.
- `rheo-agent solve/make/study` remain the file-based developer tools; the
  prompt-level LP is the `math-lp` plugin. Folding those commands onto
  `rheo-lp` is a separate change.

**Falsifiers:** a normal question is answered by math; a document-grounded
optimization is solved without the document; the reader’s optimization output
changes on an existing gold; `--no-math-lp` is still accepted.
