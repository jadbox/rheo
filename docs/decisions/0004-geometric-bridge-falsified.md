# 0004 — Geometric bridge falsified

**Status:** Rejected and deleted (R5, 2026-11-20).
**Context:** A feature-gated PGA bridge was implemented for `inside`,
`left_of`, `before`, `occludes`, and `distance`, using `rheo-algebra` `Pga3`
rotors/translators and `Line3`, with direct numeric formulas as the baseline.

## Result

Parity and associativity passed:

- all predicates matched the numeric baseline on the fixture points;
- rotor/translator transport was associative within `1e-4`;
- degenerate planes, lines, and rotors were refused;
- no NaN cases.

The speed/simplicity gate failed:

| Measurement | PGA | Numeric | Result |
|---|---:|---:|---|
| `inside`, 100k points | **341 µs** | **158 µs** | 2.2× slower |
| transport, 20k planes | **10.70 ms** | **39.96 µs** | ~268× slower |

The wrapper was not materially simpler than the direct formulas. The feature
was removed; the default symbolic path never depended on it.

## Why delete

The project's Empty-Metaphor and geometric gates require a Clifford abstraction
to beat the simpler implementation on a measured metric. Here it did not:
a 16-blade sandwich is much more work than a 3×3 rotation for transport, and
the plane predicates reduce to the same dot products. Keeping the feature would
add a second geometry stack for no measured benefit.

`rheo-algebra`'s `Pga3`/`Line3` remain available for a future case where
composition, spatial constraint intersection, or a shared world complex
outperforms a numeric baseline. Reintroduce only with a measured win.

## Consequence

- `docs/whitepaper.md` §9 records the falsification; the symbolic path is the
  engine.
- `tasks.md` R5 is **falsified — deleted**; R6 translator/schema is next.
- No `geometric` feature remains in `Cargo.toml`.
- The numeric baseline lives in the record, not in the engine.
