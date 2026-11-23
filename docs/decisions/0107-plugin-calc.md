# 0107 — `plugin-calc`: basic math before LP

**Status:** Accepted (2026-11-23, measured).
**Context:** `plugin-lp` held both exact arithmetic/unit conversion and LP.
Basic prompt math is the highest-priority answer; it should not be coupled to
the LP model, and the CLI plugin order should reflect that.

## Law

1. **`plugin-calc`** (depends only on `rheo-math`) owns `Calc` and `parse`:
   exact arithmetic and unit conversion.
2. **CLI order is `calc`, `math-lp`, `agent`.** `CalcPlugin` answers basic math
   first; `MathLpPlugin` handles LP; `AgentPlugin` handles actions. Registration
   order is execution order.
3. **`plugin-lp` is LP-only.** Its `Answer` no longer carries a calculation
   variant; it owns `optimize`, `Measurer`, `Found`, `Dimension`, `Sense`.
4. **`rheo-read` uses both.** `calculation_reply` calls `plugin-calc`;
   `optimize_reply` calls `plugin-lp`. The `Reply` adapter stays in the reader.
5. **`rheo plugins`** prints `calc, math-lp, agent`.

## Measurement

| check | result |
|---|---|
| `cargo test -p plugin-calc` | 5 passed: arithmetic forms, unit sums/conversions, incompatible-unit refusal |
| `cargo test --test cli` | 23 passed, including `2 + 2` → `= 4` and the `calc, math-lp, agent` order |
| `cargo test -p rheo-read` / `--workspace` | passed |
| clippy | 0 warnings |

## Boundary

- `plugin-calc` does not know about LP, documents, or `Reply`.
- LP refuses/unknown behavior is unchanged; only the calculation split moved.
- `rheo-agent solve/make` remain the file-based developer tools.

**Falsifier:** an arithmetic prompt reaches LP or the agent first; `plugin-lp`
still contains calculation code; the plugin list order is not `calc` first.
