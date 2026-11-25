# Oracle-backed repair planner

**Status:** measured prototype. Not wired into `rheo-llm fix`; no default path.

`crates/rheo-repair` composes compiler suggestions when no single suggestion
turns the reproduction green.

## Loop

```text
run reproduction (must be red)
  -> read compiler suggestions from the current state
  -> apply one
  -> rerun the same reproduction
  -> green: success
  -> red: keep the edit and recurse within max_depth
  -> dead end: restore, try the next action
```

Every applied action is checked by the shared evidence ledger
(`red_failed` / `repair_step` / `green_passed`). The plan is accepted only when
the same reproduction passes. There is no model, no predicted-effect trust, and
no separate planner.

## Baseline

`greedy` tries each suggestion once against the original state and keeps only a
green single action. It is the `fix` behavior.

## Frozen cases

`cases.jsonl` (sha256 `995e7000…`): two Rust projects with two and three missing
imports. No single import suggestion is green; importing all of them is.

Measured:

```text
2/2 cases: greedy fails
2/2 cases: planner green
steps: 2 and 3
```

The test also runs `cargo check` on the final tree and requires success. Test
runtime is about 1.3 s warm; this is not a cold benchmark.

## Boundary

- Compiler suggestions only. LSP code actions use the same `RepairAction`
  shape but are not wired.
- No suite oracle. A green reproduction is necessary, not sufficient; the
  existing `fix` still needs the suite for that.
- Restore is in-memory for the experiment. No plan ID or undo backup yet.
- Two cases are a proof of composition, not a promotion benchmark. The planner
  remains off by default until a larger bug set with a suite and a runtime
  comparison shows a win.

## Reproduce

```bash
cargo test -p rheo-repair
cargo run -p rheo-repair -- --root DIR --repro "cargo check" --allow-unsandboxed
```
