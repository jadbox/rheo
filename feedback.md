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

## Image inspection (2026-12-12, later)

`rheo_inspect_img` works with the local Qwen3VL model. On a single 1280×720
frame from `out/1096_one_wave_wood.mp4` it identified the tree, table, wall,
sphere and beam, and reported clean lighting with no clipping. On a contact
sheet it described the four panels and the stylized layout. That is useful as
a coarse second opinion.

Limits observed:

- The inspection is advisory and coarse: the single-frame boxes are estimates,
  and it did not flag the silk tear or the wood shard as defects.
- `rheo_ask` with an image source returned
  `refused: spec_not_found: no document named 'obvious'`; the dedicated
  `rheo_inspect_img` is the working entry. Either route image sources from
  `rheo_ask` to inspection or return a clearer "use rheo_inspect_img" message.
- Keep the model path/status visible; the tool already reports the model and
  advisory status, which is good.
