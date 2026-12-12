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

## Image review update (2026-12-12, Gemma-4-12B)

`rheo_ask` now accepts an image source and returns a useful `FOCUS CHECK`.
On a 1280x720 courtyard frame from `out/1101_one_wave_detail.mp4` it answered
the explicit "cloth clipped into a wall" question with
`Cloth clipped into a wall: not visible`, which is correct: the cloth is out
of that frame. `rheo_inspect_img` uses the same Gemma-4-12B model and identified
the tree, tiled floor, hedge, benches, sphere and post.

Remaining limits:

- Boxes are still estimates and often exceed the frame; the tool reports this.
- The review calls the render "stylized, low-poly" and "flat textures". That is
  a fair second opinion on the current pavilion; it is not an automatic defect
  verdict.
- A single frame cannot judge motion, collision over time, or the swarm ring;
  use a clip or a sequence of frames for those.
- The model is advisory; no correctness claim is implied.
