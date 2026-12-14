# 0221 — WGSL has static safe cuts, not a performance rewriter

**Status:** Accepted (2026-12-14).
**Context:** WGSL was read-only. The user asked for a safe default optimize
instead of benchmark-gated reports. A shader has no cargo test oracle and no
target GPU in the normal gate, so only cuts with a static proof can be default.

## Law

1. **Unreachable function cut.** A function not reachable from any
   `@vertex`/`@fragment`/`@compute` root, any attribute-marked function, or a
   call in a global initializer cannot run; removing it is semantics-preserving.
   A module with no stage entry point has no proof root and refuses.
2. **Adjacent duplicate pure `let` collapse.** Two consecutive single-line
   `let` bindings with the same rhs at the same indentation become
   `let second = first;`. The rhs must contain no call, constructor, or
   statement. The first binding is in scope; evaluation order and value are
   unchanged.
3. **Write is backup-gated.** `--write` writes the source only after the static
   edits, with a `.rheo-backup` copy. `summarize`/`audit` remain read-only.
4. **No performance rewrites.** Workgroup size, precision, vectorization,
   override variants, and pipeline layout changes need a target-GPU benchmark
   and output differential. They are not source rewrites here.

## Falsifiers

- A removed function is reachable from an entry point, an attribute-marked
  function, or a global initializer.
- A collapsed `let` changes the value or evaluation order, or its rhs has a
  side effect/call.
- A write has no backup, or a WGSL summary is called sound when it is lossy.

**Boundary:** Naga validation and a GPU differential are still required before
any performance rewrite. Those are not implied by these cuts.
