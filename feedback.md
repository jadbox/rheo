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

## MCP capability test (2026-12-12, WGSL + write + panels)

Tested the current `rheo` MCP from the dzog3d P5 revision. The short version:
the read tools are useful, the write gate works, and the two gaps are free-form
prose questions over a code file and 2-D contact-sheet panels.

### WGSL audit works

`rheo_ask { question: "audit crates/rheo-dzog-render/src/room.wgsl" }` returned
**215 functions, 215 explained, 0 refused** in about a second, then:

- 6 unused: `ray_aperture`, `plane_t`, `in_rect`, `thin_transmitted`,
  `dielectric_reflected`, `capture_normal`
- largest: `shade` 286 lines, `surface_split_mode` 262, `fs_base` 197
- deepest: `shade` 8, `fs_base` 6
- 220 dynamic index reads, 11 `array<>`, 14 `textureSample`
- 37 structs by value, largest `Hit` 23 fields

That is a good structural worklist. Two limits:

- It is lexical/structure, not a host/shader contract check. It did not catch
  that the WGSL sphere uniform declared `array<Sphere, 32>` while the host
  buffer and validator admit `MAX_SPHERES = 128`; we found that by hand.
  A binding-size/array-size cross-check against the Rust upload would be a
  high-value addition.
- WGSL remains read-only; `check`/rewrite refuse with `WGSL reads`. Fine, but
  say it plainly in the tool result when an agent asks for a WGSL write.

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
useful. Two UX frictions:

1. A patch that names its own files must omit `path`; the error
   `a patch names its own files; omit path` is clear, but an agent will try
   `path` first because the tool schema has it. Consider ignoring `path` when a
   patch is detected, or include the hint in the schema description.
2. A `goal` that does not literally name the changed function is refused:
   `the goal names no changed function; omit --goal to check each function's
   doc`. The message is accurate but the goal was a real sentence about the
   change. Suggest accepting the goal and deriving the changed function, or
   saying "name `resolve_support` in the goal" explicitly.

`.rheo/` was untracked; we added it to dzog3d's `.gitignore`. Consider a
default ignore hint in the receipt.

### Image review: focus check is the useful part

Gemma-4-12B works through both `rheo_ask { source, question }` and
`rheo_inspect_img { path, question }`. The `FOCUS CHECK` is the best part:
on a frame where the cloth was out of shot it answered
`Cloth clipped into a wall: not visible`, which was correct.

`panels` is the limitation. On a 4x2 contact sheet, `panels: 8` split it into
**eight vertical strips**, each containing two frames, so it described each
strip as a split-screen. A `rows`/`cols` option or `panels: [4, 2]` would make
contact sheets usable. The boxes still routinely exceed the frame; the tool
reports this, which is good.

The focus check also treats "particles outside the hedge" as any particles in
front of or above the hedge, not outside the court. That is a prompt-semantics
issue, not a bug, but a region-relative check would be sharper.

### The real gap: prose Q&A over a code file

`rheo_ask { source: "crates/rheo-dzog/src/shell.rs", question: "Review this
function..." }` is refused:

```text
refused: `crates/rheo-dzog/src/shell.rs` is a code_file (intent: Query);
use a compaction or audit prompt (no prose/library fallback)
```

This is the most wanted capability for "help analyze code": a free-form
question about a source file. The structural `audit` is not a substitute for
"does this collision law have an edge case?" Consider allowing a prose source
question or auto-routing it to `explain`/`audit` with the question as the
focus, the way image questions work.
