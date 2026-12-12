# Feedback — 2026-12-12

## Boundaries, not bugs

- **Image inspection is advisory and coarse.** The local Qwen3VL model is a
  second opinion: boxes are estimates and can exceed the frame, and it can miss
  a real defect (a silk tear, a wood shard). A question focuses the assessment
  but does not make it a gate.
- **No semantic data-flow claim.** The fact that static level panels never
  reach `hit.synth` is data-flow, not call-graph; the audit does not claim it.
  The large-function counts and by-value struct parameters are review
  observations, not measured 10x defects.

## Open

None blocking. The WGSL adapter, the unreachable-function verdict, the
source-plus-question forms, `--root`, and `rheo_ask` image routing are fixed
and verified; the old `spec_not_found: no document named 'obvious'` path is
gone.
