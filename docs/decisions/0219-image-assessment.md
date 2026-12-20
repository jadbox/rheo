# 0219 — image assessment is an advisory tool, not an engine act

Status: landed 2026-12-12. MCP tool names renamed 2026-12-14 to `ask`,
`edit`, `optimize`, `summarize`, and `inspect_media`; older `rheo_*` names
elsewhere in this record are historical and are accepted for one release.
**Single-frame default (2026-12-20):** two-frame panel review is retained in
the code behind `TWO_FRAME_PANELS_ENABLED = false` but disabled; only one frame
is accepted per request, `--panels 2`/`2x1`, MCP `panels: 2`, `--roles`, and
two-panel comparisons refuse by name, and a detected composite over one frame
refuses.

`rheo ask "assess <image.jpg|png>"` (also `inspect`, the source-first
`ask image.png "assess this"`, and MCP `inspect_media`) runs a local
Gemma-4-12B through a shared `llama-server` (or the one-shot `llama-mtmd-cli`
when `RHEO_VISION_SERVER=0`) and prints a scene assessment.

## The boundary

- **Advisory, not attested.** The engine does not read pixels. The text is a
  local model observation, labeled `advisory, not attested`; it never enters
  the answer path for prose or code and is never `Observed`.
- **No writes.** The tool reads one image and shells out; it does not edit a
  file, a ledger, or a worktree.
- **JPG and PNG only.** `.jpeg` is accepted as JPG. An existing non-image after
  `assess` is a named refusal, not a prose fallback.
- **A missing dependency names itself.** The shared path needs `llama-server`,
  the Gemma-4-12B model, and its projector; the one-shot fallback needs
  `llama-mtmd-cli`. Configuration: `RHEO_VISION_SERVER_BIN`, `RHEO_VISION_BIN`,
  `RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, `RHEO_VISION_DRAFT` (`off`
  disables speculation), `RHEO_VISION_URL`, `RHEO_VISION_PORT`,
  `RHEO_VISION_IDLE_SECS`, `RHEO_VISION_TIMEOUT` (default 180 s),
  `RHEO_VISION_DIR`. The same keys may be placed in
  `$RHEO_VISION_CONFIG` or `$XDG_CONFIG_HOME/rheo-llm/vision.env`; the
  environment overrides the file. When neither names the model or projector,
  the built-in Gemma-4-12B paths under
  `/mnt/storage/models/llama.cpp/gemma4/` are used; a missing file still
  refuses by name.
- **Boxes are estimates.** The model can report a box outside the frame. The
  header says so; the numbers are not measurements.

## Service surface

The OpenAI service (`/v1/chat/completions`) accepts image content parts
(`image_url`, `input_image`, `image`, and image `file`/`input_file` parts) with
base64 data or saved bytes. It stores the bytes under `uploads/` (reusing
identical bytes), then runs the same `rheo inspect-media --json` CLI path on
that path. Text output keeps the advisory header and assessment; JSON mode
returns the CLI assessment envelope. Image attachments share the session
lifetime of text attachments: a clear command is a barrier, and a follow-up
inherits the saved image when it names the image/attachment or follows an
advisory image answer. Remote image URLs are refused by name and never
fetched; image bytes never enter the text reader, and the result stays
`advisory, not attested`.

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
frame for clipping."` and MCP `ask { source: "shot.png", question: "…" }`
are the same path; `inspect_media { path, question?, panels?, region?, roles?, root }` is the
shortcut: no question is the canned overall/objects/oddities review, a question
focuses it, `region` scopes the focus to one pixel box, and two-frame `panels`/
`roles` are retained but disabled (`panels: 2` refuses by name).

Every box is validated against the frame; impossible coordinates are appended
as `box check: N of M boxes out of frame`, never trusted. A focused question
ends with a `FOCUS CHECK` line per named defect (present / not visible /
uncertain).

`--panels 2` crops the image into two equal columns with ffmpeg, assesses each
with a panel-local coordinate instruction, and validates boxes per panel. That
code path is retained but **disabled** while `TWO_FRAME_PANELS_ENABLED = false`;
one frame is the active limit — `--panels`, MCP `panels`, or `panels` on `ask`
with any value above one refuses by name instead of silently dropping the
argument. A fast luma grid check (`composite_grid`, one ffmpeg decode at longest
side 512) also refuses a tiled contact sheet/composite with more than one
frame when no panel argument was supplied. When two-frame review is re-enabled,
the crops remain independent and a comparison-cued question (`compare`,
`comparison`, `versus`, `vs`, `differ`, `same`, `match`, `contrast`, `similar`,
`both panels`, `which panel`, `pairwise`) refuses by name rather than returning
two descriptions as a verdict. This is a cue list, not a semantic proof; an
unlisted comparison question still gets two independent descriptions. The
model still often emits sheet-sized boxes per panel, so the box check stays
essential.

`--region x1,y1,x2,y2` (MCP `region`) states the reviewer's focus box in
full-image pixels: the model marks a defect outside it as `outside the region`.
A region with panels is refused, as is a box outside the frame; neither is
silently clipped. `--roles a,b` (MCP `roles`) gives the two panels their kinds
left to right when two-frame review is enabled, so a photo and a render tile
are not read as one kind; the count must match the two panels. A 4x2 contact
sheet is not a two-panel strip: review single frames, because a mixed strip can
still conflate the kinds.

The model is capped at 1024 tokens, `--temp 0.1`, `-ngl 99`, flash attention,
and a 1024 minimum image-token budget. The server uses one slot and a 32768
context, plus `--cache-reuse 256`.

## Speculative decoding

The server starts the matching MTP draft head with `--spec-type draft-mtp
--spec-draft-n-max 2`. The target model verifies every token, so this is not a
second model in the answer path; it only proposes candidates.

Measured on the same prompts and temperature 0.1:

| Case | Without draft | With MTP draft |
|---|---|---|
| One Wave frame, 1280×720 | 8.6–8.9 s | 4.2–4.5 s |
| Contact sheet, one request | 12.8–13.4 s | 5.7–6.0 s |
| Four panels, `--panels 4` | 44.1 s | 22.1 s |
| Generation | 62 tok/s | 121 tok/s |
| First request (cold) | 16.5 s | 5.9–7.9 s |
| Second request | 7.9 s | 3.4–3.7 s |

Draft acceptance was 0.64–0.78 with a mean accepted length of 2.3–2.6 tokens.
The speedup is a generation win; image encoding and prompt evaluation are
unchanged.

The output is **not byte-identical**. At temperature 0.1 the draft path samples
differently, and even temperature-0 repeats differ; the cause is not isolated
(near-tie sensitivity or draft-path sampling), so the equality claim is the
checklist, not the text. On the four dzog3d screenshots the findings are
unchanged: the floating water orb, overhead beams, overexposure, clipping, and
aliasing are all reported; there is no repetition, and Gemma's box problem is
unchanged.

The draft head adds a 242 MB file; model, projector, and draft fit the 16 GB
laptop GPU (10.4 GB measured at the earlier 16384 context; the current 32768
server has not been re-measured).

## Shared server lifecycle

A fixed port (`8936`) makes the server visible to every Rheo process. The first
image request starts `llama-server` in a new session; later CLI or MCP requests
reuse it. A detached `rheo vision-reaper` owns shutdown:

- each request holds `active/<pid>`;
- an MCP image call additionally names its own process in
  `sessions/<mcp-pid>` via `RHEO_VISION_SESSION`;
- the reaper prunes dead PIDs; when a session lease dies, the server stops;
  with no session, the idle window is `RHEO_VISION_IDLE_SECS` (default 120);
- a crash cannot orphan a 5 GB child; the reaper is a separate session too, so
  it survives the CLI, not the machine.

`RHEO_VISION_URL` points at an external server and disables management.
`RHEO_VISION_SERVER=0` keeps the old one-shot `llama-mtmd-cli` path (no reuse;
the tests use it with a fake binary).

Measured with Gemma-4-12B and the MTP draft on the One Wave frame and the
2064×292 contact sheet: first request **5.9–7.9 s** cold, second **3.4–3.7 s** on the same
server; a 5 s idle test stopped the server; SIGKILL of the MCP process
stopped it through the dead session lease within one reaper cycle. The 4-panel
contact sheet takes **22.1 s**.

## Why Gemma replaced Qwen3VL

Four dzog3d screenshots were compared side by side at the same prompt and
temperature 0.1 (plus the contact sheet at temperature 1.0). Gemma-4-12B won
overall:

- **Contact sheet:** Qwen said `clean`; Gemma found the floating water orb,
  overexposure, clipping, and the floating overhead beams, and produced the
  FOCUS CHECK.
- **Single One Wave frame:** Qwen said `clean`; Gemma found the overexposure,
  floating beams, a disconnected edge, aliasing, and the material seam.
- **HUD screenshot:** Qwen read the text more accurately; Gemma's boxes were
  worse and it invented a small horizon artifact. This is the one clear loss.
- **Cannon scene:** Qwen fell into a repeated `target posters` loop until the
  token cap; Gemma stayed coherent.

Gemma's bounding boxes are worse than Qwen's: most use a 0–1000 scale and are
flagged by `box check`. Its object coverage and oddity detection are better;
the box check is what keeps the output honest. The model is 6.3 GB versus
4.7 GB; the MTP draft head recovers the generation cost (see above). Qwen3VL
files were deleted after the switch.

## Tests

- `image` 4: with `RHEO_VISION_SERVER=0`, a fake `llama-mtmd-cli` proves the
  route, dimensions, header, and advisory label; a missing binary names the
  install and `RHEO_VISION_BIN`; an existing `.md` is refused by name; a 64x32
  sheet splits into two 32x32 panels through ffmpeg. The shared server is
  measured manually (no fake `llama-server`).
- `mcp` 14: the tool is listed; `rheo_inspect_img { path, root }` is the
  default, `rheo_inspect_img { path, question, root }` and
  `rheo_ask { source, question, root }` focus it, and the fake records the
  prompt. The default capture has `OVERALL` and no `The reviewer asks`.

Falsifier: a missing model falls back to prose instead of the named error, an
image assessment is reported as attested, a source question is parsed as a
path or dropped, the tool writes a file, a second request reloads the model, a
killed MCP leaves `llama-server` alive, or a live session's server is stopped
by another session's death.
