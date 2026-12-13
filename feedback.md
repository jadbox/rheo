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
- **Relative path** with `root` works; a regression test covers it. The reported
  `No such file or directory` was not reproduced after the MCP restart; an
  absolute path remains the safe fallback.
- A test-only **patch** with `base: HEAD` and a `goal` now says “the diff
  changes no production function; omit `--goal` for a coverage write.” The old
  empty-list message was fixed; a whole-file write remains the reliable path
  for a small test file.

`rheo_inspect_img` with `panels: 2` and `roles: [..]` forwards the roles, but
the model still conflated the split (it described the contact sheet as one
building). The MCP docs and panel prompt now say a two-panel crop is left/right,
not the whole sheet, and that a 4x2 sheet should be reviewed as single frames;
the model remains advisory. It did flag the real colour/shadow mismatch between
the transferred and source bays. Single-frame review remains the reliable image
use.
