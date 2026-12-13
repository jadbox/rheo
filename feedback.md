# Feedback — open items (updated 2026-12-13)

## Open

None. The former gaps are closed: a whole-file `.py` write is syntax-gated by
`ast.parse`; a semantic code claim stays evidence or `Unknown`; WGSL struct
layout/stride is the host's `naga` test, not a Rheo audit.

## Boundaries, not bugs

- **Image inspection is advisory and coarse.** Boxes are estimates and can
  exceed the frame. A two-panel strip is the supported experimental form; more
  than two panels refuses by name. Roles label the two panels left to right,
  but the model can still misread a photo tile as a render. A single frame
  cannot judge motion, collision over time, or the swarm ring.
- **No semantic data-flow claim.** The fact that static level panels never
  reach `hit.synth` is data-flow, not call-graph; the audit does not claim it.
  Large-function counts and by-value struct parameters are review
  observations, not measured 10x defects.

## Review focus fixed; write gate timing flake (2026-12-13)

`Review pulse_response. Does the band depend on amplitude or per-object
state?` now returns the focused packet at **pulse_response:110** with the
distance/phase/band/strain body, not the 216-function compaction. Good.

`rheo_write` with `base: HEAD` and a combined production+test patch worked
through the witness gate: the new `long_walls_are_bay_sized_radiance_regions`
test was accepted, the patch applied in the detached worktree, and the new
test passed. The write was then refused because the **full crate suite**
failed on `deferred::tests::deferred_budget_holds_at_1080p` at
**p95 21.352 ms** under gate load. Locally (idle GPU) the same suite passes
**220/220**.

The gate should scope the suite to the changed test/module, or exclude/retry
timing-sensitive tests when they are not the changed function. A performance
test is not a red-before oracle for a geometry split.
