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

## surface_linear focus and corridor readability (2026-12-13)

`rheo_ask` with `source: room.wgsl` and `question: "explain surface_linear"`
returns the focused **surface_linear:5055** contract:
`split.base + split.field`. That confirms the radiance/reflectance split is
downstream of `surface_split`; a page is not the whole material.

`rheo_inspect_img` on the form-only corridor said the siding “does not read
as timber … flat, repetitive 2D texture with high-contrast banding.” That was
actionable: deep lap protrusion plus a weak fill was the zebra. Reducing the
lap protrusion to 0.012 m, closing the board gap to 0.92 pitch, warming the
siding, and raising the pavilion fill to 2.0 made the corridor read as lit
timber. Single-frame review is the useful mode; boxes still exceed the frame.
