# Feedback — resolved (2026-12-13)

Positive results and retests; open items and boundaries stay in `feedback.md`.

## Sphere layout/stride (host invariant)

The host now has the missing naga layout test and a host packing test:

- `sphere_gpu_layout_matches_the_host_record` parses `room.wgsl`, finds the
  six-vec4 `Sphere` struct, and asserts offsets `0, 16, 32, 48, 64, 80` and
  span **96**; `MAX_SPHERES * 96 = 49_152`.
- `sphere_record_packs_the_host_fields` packs a sentinel `Sphere` through the
  same `sphere_record` helper the upload uses and checks every vec4 field
  (center/radius, albedo/emission, transmission/ior/density/metallic,
  absorption/roughness, surface, surface_axis/dispersion).
- Full lib suite: **222/222** when run alone. The 1080p timing test is
  load-sensitive; see the scoped-suite boundary in `feedback.md`.

## Scoped write gate: test-only coverage works

`rheo_write` on an existing integration test as a whole file:

- **Absolute path**, no `base`: `status: written (test-only coverage; suite
  green)`, with backup and receipt. The scoped gate ran the test target and the
  change landed; `cargo test --test pavilion_extension` is green.
- **Relative path** with `root` now works; a regression test covers it. The
  absolute path remains the safe fallback.
- A test-only **patch** with `base: HEAD` and a `goal` now says “the diff
  changes no production function; omit `--goal` for a coverage write.” The old
  empty-list message was fixed; a whole-file write remains reliable for a small
  test file.
- A production+inline-witness patch still runs the whole `--lib` suite and can
  be vetoed by the 1080p timing test under load; that tradeoff is named in
  `feedback.md`, not closed.

`rheo_inspect_img` with `panels: 2` and `roles: [..]` forwards the roles, but
the model still conflated the split (it described the contact sheet as one
building). It did flag the real colour/shadow mismatch between the transferred
and source bays. Single-frame review remains the reliable image use.

## surface_linear focus and corridor readability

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
