# Feedback — 2026-12-12

## Boundaries, not bugs

- **Image inspection is advisory and coarse.** The local Gemma-4-12B model is a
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

## MCP capability test (2026-12-12, WGSL + write + panels)

Tested the current `rheo` MCP from the dzog3d P5 revision. The short version:
the read tools are useful, the write gate works, and a free-form code question
returns evidence rather than a refusal.

### WGSL audit works

`rheo_ask { question: "audit crates/rheo-dzog-render/src/room.wgsl" }` returned
**215 functions, 215 explained, 0 refused** in about a second, then:

- 6 unused: `ray_aperture`, `plane_t`, `in_rect`, `thin_transmitted`,
  `dielectric_reflected`, `capture_normal`
- largest: `shade` 286 lines, `surface_split_mode` 262, `fs_base` 197
- deepest: `shade` 8, `fs_base` 6
- 220 dynamic index reads, 11 `array<>`, 14 `textureSample`
- 37 structs by value, largest `Hit` 23 fields

That is a good structural worklist.

### Rust check is exact

`rheo_ask { question: "check crates/rheo-dzog/src/shell.rs:resolve_support" }`
returned `resolve_support ... exact`. It used the preceding `//` comment as the
contract. Good.

`simplify` on the same function proposed one peephole: inline a named `t` used
once. `0 certified, 1 peephole` is honest; we did not apply it because the name
aids the collision explanation. No semantic simplification was proposed.

### `rheo_write` gate works

We applied a real doc-only patch to `resolve_support`:

```text
patch: .../tmp
base: bd1596f...
files: 1
test: cargo test -p rheo-dzog
red: none (coverage)
written: 1 file
backup: .rheo/proposal/b69f...
receipt: .rheo/heal/heal_1797116693370.json
```

The changed crate's **328 tests** passed. The backup and receipt paths are
useful.

### Image review: focus check is the useful part

Gemma-4-12B works through both `rheo_ask { source, question }` and
`rheo_inspect_img { path, question }`. The `FOCUS CHECK` is the best part:
on a frame where the cloth was out of shot it answered
`Cloth clipped into a wall: not visible`, which was correct.

The boxes still routinely exceed the frame; the tool reports this, which is
good.

### A code question gets evidence

`rheo_ask { source: "crates/rheo-dzog/src/shell.rs", question: "Review this
function..." }` no longer refuses. A source plus a free-form question returns a
code focus packet: the named function (or the file's functions) with its line,
stated contract, body, and mechanism. A semantic claim is explicitly
`unattested`; the packet is evidence, not an LLM answer.

## Addressed feedback re-test (2026-12-12, later)

The CLI now verifies the three main asks:

- **WGSL binding cross-check works.** `rheo ask "audit .../room.wgsl"` prints
  `spheres [group 0, binding 9]: array<Sphere, 512>; host MAX_SPHERES = 512
  (room.rs:129); match`. That is the contract check we asked for.
- **Code prose returns a code focus packet.** `rheo ask <file> "Review
  resolve_support..."` returns the function line, contract, body and mechanism,
  and explicitly says a semantic claim is unknown unless the contract states
  it. That is the honest evidence form, not a refused question.
- **CLI image grids work.** `rheo ask <sheet.png> "..." --panels 4x2` split the
  4x2 contact sheet into 8 tiles with correct 369x209 panels.

Two MCP-transport findings, resolved:

- `rheo_inspect_img { path, question, panels: 4, rows: 2 }` returned
  `rheo: No such file or directory (os error 2)` because the MCP server's
  working directory is the Rheo repo, not dzog3d. Pass `root` (or an absolute
  path); the tool now says so.
- `rheo_ask` over MCP returned only the status object because the server had
  added `structuredContent`; the client displayed that and hid the packet.
  Tool results are text-only again; the packet is back.

The CLI remains the working path; restart the MCP after a rebuild to pick up
the text-only payload.

## MCP retest after 0608b751 (2026-12-12, 19:00)

Both transport bugs are fixed; the MCP now matches the CLI.

- `rheo_ask { source: "crates/rheo-dzog/src/shell.rs", question, root }`
  returns the full **code focus** packet: function line, contract, body and
  mechanism, with the explicit note that a semantic claim is unattested.
- `rheo_inspect_img` works with an **absolute path** and with a **relative path
  + `root`** (`out/1102_review.png` + dzog3d root). `panels: 4, rows: 2` split
  the 4x2 contact sheet into 8 correct 369x209 tiles.
- The WGSL binding cross-check is useful: `spheres [group 0, binding 9]:
  array<Sphere, 512>; host MAX_SPHERES = 512 (room.rs:129); match`.

The image review is still advisory and its boxes often exceed the frame, but
its focus check is direct. On a 1102 tile it named the concrete defect:
“the hedge is composed of repetitive, blocky segments rather than organic
foliage,” and called the sphere reflection simplified. That matches the current
visual state; the field-grown replacement is in progress.

No remaining MCP transport issue in this session.

## Demo image + WGSL prose focus (2026-12-12, later)

`rheo_inspect_img` on the current orb frame correctly named the defect:

> The sphere is not reflective; it has a flat, matte appearance with a sharp,
> horizontal line dividing two shades of blue, suggesting a texture mapping or
> lighting error. The foliage and grass exhibit significant aliasing and jagged
> edges due to the low-poly style.

That matches the human review. The focus check is the useful part; boxes still
exceed the frame.

WGSL prose focus now works: `rheo_ask { source:
"crates/rheo-dzog-render/src/room.wgsl", question: "Review the sphere metal
path in shade_hit..." }` returns a code focus packet for `shade_hit` with its
line, body, and mechanism, and says WGSL has no contract reader. The full
215-function audit is no longer substituted for a named function.

The binding cross-check still works: `spheres [group 0, binding 9]:
array<Sphere, 512>; host MAX_SPHERES = 512; match`.

## WGSL focus now works (2026-12-12, later)

The updated `is_code_file_path` admits WGSL. `rheo_ask` with
`source: crates/rheo-dzog-render/src/room.wgsl` and
`question: "Review shade_hit..."` returned a **code focus** packet:

```text
matched: shade_hit
shade_hit:5458
contract: none stated
body: ... glass_valid ... kind == 7u ... metal_surface ...
note: WGSL has no contract reader; the body and mechanism are the evidence.
```

That supersedes the previous “WGSL prose focus gap” entry. An explicit
`audit` remains whole-file (`215 functions`), which is correct. The
`reflection` spec guard no longer fires on `reflect`; the focus question was
accepted.

Binding cross-check still matches: `spheres [group 0, binding 9]:
array<Sphere, 512>; host MAX_SPHERES = 512 (room.rs:129); match`.

The image review remains useful for the coarse read; on the orb it correctly
called out the flat matte sphere and horizon seam.

## Image review drives enclosure; code write gate limits (2026-12-12, final)

`rheo_inspect_img` on the court frame named two real defects: "glowing white
spheres" (the swarm) and "missing enclosure" on the left. Both were fixed: the
swarm billboards were removed, and the pavilion's missing long wall was
mirrored with its bench. The boxes still exceed the frame, but the qualitative
read was correct and actionable.

`rheo_ask` on `pavilion_family_seeded` with a numeric mirroring question
returned the focus for `mirrored_params` plus the entire body of
`pavilion_family_seeded`. The body is now capped at 1200 chars with a pointer
to `explain`, and `Review <fn>...` routes to focus too. It still does not answer
whether `room_max[0]-0.06` is the correct mirror: the packet is evidence, and a
semantic claim remains `unattested`.

`rheo_write` gaps addressed:

- MCP `rheo_write` now takes `base`; a dirty tree is allowed when `base` names
  the clean revision.
- A changed integration test (`tests/*.rs`) is a coverage write gated by the
  suite, not a production function that needs an inline witness.
- A new integration test file under a missing `tests/` is created; the path
  pre-check no longer refuses the target.
- `git apply` retries with `--recount` and supplies a missing final newline, so
  a stale hunk count is not a corrupt patch. A genuine context mismatch still
  refuses.

Still open: `.py` writes refuse by name; there is no Python suite/syntax gate
yet. The MCP description now names the base/witness shape.

### Addendum: write-gate witness shape

A changed top-level integration test (`#[test] fn ...` in `tests/`) is a
coverage write: the suite is the gate. A changed production body still needs
the inline `#[cfg(test)]` witness; the distinction is now in the gate.

## WGSL focus verb matters; contact-sheet review (2026-12-13)

`rheo_ask` with `source: crates/rheo-dzog-render/src/room.wgsl` and
`question: "explain pulse_response"` returns the useful focused form:

```text
pulse_response:110  when camera.pulse_params.z < 0.5 return 0;
distance = length(p - camera.pulse.xyz); phase = (distance - radius)/width;
band = exp(-phase^2); strain = sin(phase*2pi)*exp(-phase^2*0.5);
return (band, strain, phase, pulse_color.a)
```

That is enough to confirm the front is canonical: no amplitude and no
per-object state, only the global active flag and the front. The same file
with `question: "Review pulse_response. Does the pulse band depend on
amplitude..."` returned the whole-file compaction; `Review <fn>...` now routes
to focus (WGSL is a code file; a review that names a function focuses, and the
body is capped), while `explain <fn>` remains the compact form.

`rheo_inspect_img` on a 2x2 contact sheet (observed page, dissolve, court,
extension) was weaker than on a single frame: it treated panel 2 (still the
photo) as a render and invented perspective errors, and its boxes again
exceeded each panel. It did correctly flag the generated extension's flat
treeline and inconsistent beam perspective. Panel review is now limited to
**two panels, left to right**; more than two refuses by name. `roles`
(`--roles a,b`; MCP `roles`) labels the two panels, and single-frame review
remains the strongest use.

## appearance_albedo focus for M1 (2026-12-13)

`rheo_ask` with `source: room.wgsl` and
`question: "explain appearance_albedo"` returned the focused line and
mechanism at **appearance_albedo:3550**: the observed texture atlas, the
16×16 tile inset, LOD from the UV footprint, page alpha as the
radiance-vs-reflectance face, and the synthetic pattern deviation. That is
exactly the hook the M1 p-set-radiance test needed; no whole-file audit.

The same run also confirmed the constraint: the page only carries observed
radiance when `Panel.sample` exists; the Rust panels had none, so the flat
albedo was honest. The one-panel bake (15.6 m wall) produced a 60×256 page
that was mostly unseen and read as a tan gradient — a region-granularity
problem, not a shader problem.
