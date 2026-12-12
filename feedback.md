# Feedback — 2026-12-12 (updated after the Rheo fix)

## Fixed and verified

The three documented forms now work from the dzog3d root:

```bash
RHEO=/home/jdunlap/github/jadbox/implicate_order/rheo-lde/target/debug/rheo
$RHEO ask crates/rheo-dzog-render/src/room.wgsl \
  "Audit this WGSL file. Focus on pulse_air."
$RHEO ask crates/rheo-dzog-render/src/room.wgsl \
  -p "Audit this WGSL file."
$RHEO ask "audit crates/rheo-dzog-render/src/room.wgsl" --root .
```

All three print:

```text
crates/rheo-dzog-render/src/room.wgsl: 215 functions, 215 explained, 0 refused
```

`pulse_air` and `pulse_caustic` are explained, and `--root` resolves the source
from another cwd. The dead-function verdict is stronger: it now names
unreachable-from-entry-point functions. `pulse_air` is not flagged because the
current tree calls it from three reachable paths.

The MCP process in this session is still the old image; restarting the MCP
session is required to verify `rheo_ask` here. The CLI forms above are the
verified path.

## Out of scope, not bugs

- **No image input.** Rendered frames and contact sheets remain outside Rheo.
- **No semantic data-flow claim.** The fact that static level panels never
  reach `hit.synth` is data-flow, not call-graph; the audit correctly does not
  claim it. The review line counts and by-value struct parameters are review
  observations, not measured 10x defects.

## Request

Keep the WGSL adapter and the dead-code verdict. The current large-function
review items (shade, surface_split_mode, fs_base, by-value Hit) are useful
follow-up work, but they are not blocking this project.
