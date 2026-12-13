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

## Scoped write gate: test-only coverage works (2026-12-13)

`rheo_write` on an existing integration test as a whole file:

- **Absolute path**, no `base`: `status: written (test-only coverage; suite
  green)`, with backup and receipt. The scoped gate ran the test target and the
  change landed; `cargo test --test pavilion_extension` is green. This is the
  fixed case.
- **Relative path** with `root` returned `No such file or directory`. The
  absolute path is the reliable form for whole-file writes.
- A **patch** with `base: HEAD` and a `goal` was refused with “the goal names
  no changed function” even with the test function in the goal and a corrected
  hunk. A whole-file write is the reliable path for a small file.

`rheo_inspect_img` with `panels: 2` and `roles: [..]` forwards the roles, but
the model still conflates the split (it described the contact sheet as one
building). It did flag the real colour/shadow mismatch between the transferred
and source bays. Single-frame review remains the reliable image use.
