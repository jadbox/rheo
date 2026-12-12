# 0219 — image assessment is an advisory tool, not an engine act

Status: landed 2026-12-12.

`rheo ask "assess <image.jpg|png>"` (also `inspect`, the source-first
`ask image.png "assess this"`, and MCP `rheo_inspect_img`) runs a local
Qwen3VL-8B through `llama-mtmd-cli` and prints a scene assessment.

## The boundary

- **Advisory, not attested.** The engine does not read pixels. The text is a
  local model observation, labeled `advisory, not attested`; it never enters
  the answer path for prose or code and is never `Observed`.
- **No writes.** The tool reads one image and shells out; it does not edit a
  file, a ledger, or a worktree.
- **JPG and PNG only.** `.jpeg` is accepted as JPG. An existing non-image after
  `assess` is a named refusal, not a prose fallback.
- **A missing dependency names itself.** The error lists the missing binary,
  model, or projector and the override:
  `RHEO_VISION_BIN`, `RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, and
  `RHEO_VISION_TIMEOUT` (default 180 s). Defaults follow the local
  `implicatemodel` tool: `Qwen3VL-8B-Instruct-Q4_K_M` and its Q8 projector.
- **Boxes are estimates.** The model can report a box outside the frame. The
  header says so; the numbers are not measurements.

## The prompt

General-purpose scene analysis, not the original render-QA prompt:

1. overall kind and setting, the visual impression;
2. every distinct object, person, creature, text block, UI element, or region,
   with an approximate `[x1, y1, x2, y2]` when possible;
3. oddities: artifacts, broken layout, clipping, missing/duplicated elements,
   inconsistent lighting, corrupted text, aliasing, impossible geometry,
   watermarks. If none, say clean.

A source image plus any question is the focused form: the question is
prepended as "The reviewer asks: …" and the model is told to address it inside
the three sections, not repeat the summary. `rheo ask shot.png "Analyze this
frame for clipping."` and MCP `rheo_ask { source: "shot.png", question: "…" }`
are the same path; `rheo_inspect_img { path, question?, panels?, root }` is the
shortcut: no question is the canned overall/objects/oddities review, a question
focuses it, and `panels` splits a contact sheet.

Every box is validated against the frame; impossible coordinates are appended
as `box check: N of M boxes out of frame`, never trusted. A focused question
ends with a `FOCUS CHECK` line per named defect (present / not visible /
uncertain).

`--panels N` (2–16) crops the image into N equal panels with ffmpeg, assesses
each with a panel-local coordinate instruction, and validates boxes per panel.
A 4-panel 2064x292 contact sheet takes **34.9 s**; panel 3 then reported the
floating wood shards the full sheet missed. The model still often emits
sheet-sized boxes per panel, so the box check stays essential.

The model is capped at 1024 tokens, `--temp 0.1`, `-ngl 999`, flash attention,
and a 1024 minimum image-token budget. The measured 640×360 screenshot takes
**10.3 s** on this machine (RTX 4090 laptop), so the CLI is a one-shot tool,
not a hot loop.

## Tests

- `image` 4: a fake `llama-mtmd-cli` proves the route, dimensions, header, and
  advisory label; a missing binary names the install and `RHEO_VISION_BIN`; an
  existing `.md` is refused by name; a 64x32 sheet splits into two 32x32
  panels through ffmpeg.
- `mcp` 14: the tool is listed; `rheo_inspect_img { path, root }` is the
  default, `rheo_inspect_img { path, question, root }` and
  `rheo_ask { source, question, root }` focus it, and the fake records the
  prompt. The default capture has `OVERALL` and no `The reviewer asks`.

Falsifier: a missing model falls back to prose instead of the named error, an
image assessment is reported as attested, a source question is parsed as a
path or dropped, or the tool writes a file.
