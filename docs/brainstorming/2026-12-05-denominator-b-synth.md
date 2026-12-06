# Denominator-B, controlled — 2026-12-05

This is a **controlled capability proof**, not a real-world prevalence claim. The
repo is authored and git-ignored (`tmpagent/denominator-b`); it exists to test
the arm-inversion law at repository scale with a frozen external oracle.

## The corpus

- A standalone Cargo package (`[workspace]`, no workspace inheritance).
- `src/main.rs`: 12 subcommands (`alpha`…`lima`), each a value-flag parser with
  **10 flags** printed in the same six-line `args.get(index + 1) … clone()`
  template; the flags and messages are unique per subcommand.
- `#[cfg(test)]` unit tests name every parser (the covering-test gate).
- `tests/external.rs`: **12 frozen external tests**, one per subcommand, running
  the built binary with all 10 flags and asserting the joined output. The writer
  never edits this file.

Source (rustfmt-normalized): **1426 lines**; 24 tests; frozen external suite **87 lines**.

## Live run

```
rheo ask 'simplify tmpagent/denominator-b and overwrite'
```

- production source: **1426 -> 785 lines (-641, -44.9%)**.
- repo (source + frozen external): **1513 -> 872 (-641, -42.4%)**.
- **12 rewritten, 14 unchanged, 0 no test, 0 refused, 0 failed**.
- `cargo test`: **12 unit + 12 external passed** after the write; the frozen
  external suite (`tests/external.rs`, 87 lines, sha256 `3d889a26b809ea30...`) was not
  edited.
- `ΔR_dist` **8000 bps** per parser (10 arms, 1 message parameter, 0 target
  parameters); one **shared** `value` helper for the whole file.

## What the gate caught

The first run folded `alpha` (-42 lines) and **refused the other eleven at +8
lines**. Cause: each function inserted its own helper, and the second helper was
named `next_value` (the first `value` existed). The longer name pushed every
emitted row over the `rustfmt` width, so the formatted item grew. The fix is the
law's own distinction rule: **reuse the exact helper body** when the file already
carries it; one operation, one helper. After the fix, all twelve fold with the
same short `value` call and the post-`rustfmt` gate accepts every one.

## Boundary

This proves the law and the gate on a controlled corpus. The real S5.1 gate
(**>=30% across real bloated repos with frozen external tests**) is still open;
the real self-stack run was **-243 lines / 0.18%**, and the honest real target
needs a user-named or public repo whose tests are external to the writer.
