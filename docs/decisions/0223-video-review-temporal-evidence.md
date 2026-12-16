# 0223 — Video and still glitch reviews use deterministic temporal evidence and a critical verdict

**Status:** Accepted (2026-12-16, measured).
**Context:** A whole-clip review of `1000032774.mp4` said "motion is smooth and
coherent ... no visible flickers, popping, or tearing ... Usable for showcase"
even though the floor tiles obviously pop and reshuffle on every frame. The
same miss is in the raw trace response for `q2_720_cand.mp4` (`Flicker: Not
visible`, `Popping: Not visible`). The server sent the clip directly to Gemma-4
at 6 fps with only generic defect wording; the model rationalized the colored
floor shapes as intentional low-poly style.

## Law

1. **Deterministic temporal scan before the VLM.** `inspect-media` decodes every
   native frame at 160x90 RGB and computes a 4x4 grid of mean absolute frame
   deltas. It reports persistent unstable regions (mean >= 1.5x the global
   median and >= 4/255) and localized per-transition spikes (>= 1.8x that
   region's median and >= max(1.5x global median, 8/255)). The scan is pixel
   telemetry, advisory, never attestation.
2. **Evidence in the prompt and output.** The server video prompt includes the
   telemetry as a pointer to inspect across consecutive frames; text and JSON
   outputs carry `temporal scan:` / `temporal_scan`. The fallback per-frame
   path includes the same whole-clip evidence.
3. **Critical review rule.** Image/video prompts require temporal consistency
   of patterned surfaces (tiles, floor, ceiling, text): popping, reshuffling,
   shape/color changes, floating or misaligned patches, seams, holes, and
   clipping are defects, not style. Review-intent prompts ask for an explicit
   `VERDICT:` line (critical defects present / usable with defects / clean).
4. **Bounded and truthful.** The scan is not a verdict; the VLM must still
   inspect the flagged regions. A static clip produces no unstable cells or
   spikes; telemetry never claims an artifact by itself.

## Measurement

- Attached clip (`1000032774.mp4`, 2.00s, 24 frames): scan found bottom-center-left
  19.3/255 mean (2.4x global, peak 28.2 at frames 3->4), bottom-center-right
  14.5/255 (1.8x, peak 25.4 at 3->4), top-center-left 13.4/255 (1.7x, peak 23.0
  at 21->22), and 3 localized transition spikes.
- Same generic whole-clip question before the change: "motion is smooth and
  coherent ... no visible flickers, popping, or tearing ... Usable for
  showcase." After the change: reports temporal popping/reshuffling of floor
  path shapes and ceiling blocks with frame intervals, `Popping/reshuffling:
  Present`, `Tile/pattern breaks: Present`, `VERDICT: critical defects
  present`.
- Still frame review (`f012.png`) after the change: `Floor Tile Artifacts:
  colored patches ... severely misaligned ... floating, hard-edged shapes`,
  `VERDICT: critical defects present`.
- Unit tests: `rheo-cli` image lib 13 passed (localized floor spike, static clip
  no spikes, critical review prompt/verdict); MCP short-video test asserts
  temporal evidence and output; clippy `-D warnings` clean.

## Falsifiers

- A glitchy clip review says clean while the scan reports unstable regions;
  the VLM verdict contradicts the cited regions without explanation.
- A clean/static clip gets a critical verdict from the telemetry alone.
- The scan reads sampled frames instead of every native frame, or the output
  omits the telemetry/verdict required by review prompts.


## Polish validation (2026-12-16)

**Perplexity-sourced scene checks.** Four game screenshots were located through
Perplexity search with published captions/descriptions: GTA VI Launch Gallery
`Vice City 15` (boats between viewer and skyline) and `Jason and Lucia 16`
(foreground tree framing distant city at low sun); *The Single Player*'s Elite
Dangerous Asp Explorer (blue exhaust toward the ringed/eclipsed planet with the
Milky Way behind); and Tomb Raider's `Cappadocia` chamber (cavernous room with
futuristic technology and artifacts). Rheo image descriptions matched the core
scene in **4/4** cases (coastal marina + boats + skyline; silhouette tree +
grassy hill + car/figures + hazy skyline; spacecraft + eclipsed body + blue
engine flares + nebula/stars; cavern chamber + skylight + chains + three
glowing machines + circular floor). Game/franchise names are metadata, not
image pixels, so Rheo does not invent them.

**Injected image glitches (4/4 caught).**
- GTA VI marina: floating flat-color polygons cutting across water/docks ->
  `critical defects present` (major rendering artifacts, floating geometry,
  pattern break).
- GTA VI sunset: ragged black cutout + magenta block -> `critical defects
  present` (floating black geometry and magenta block).
- Elite Dangerous: offset horizontal tear band + white/black seam lines +
  orange block -> `critical defects present` (severe tearing, seams, clipping).
- Tomb Raider: wrong-perspective colored tile grid + black bar -> after the
  explicit (1)-(3) check rule, `critical defects present` (artifact bars,
  tearing/seams).

**3-second clips (36 native frames at 12 fps, 3.00s, 640x360).**
- Clean sunset pan: temporal scan highlighted the tree area (3.1x global) but
  the review contextualized it as coherent foliage and kept the clip clean.
- Tomb Raider tile popping/reshuffling: scan bottom-center 3.7x/3.6x; review
  `critical defects present`.
- Elite Dangerous tearing + orange-block flicker: scan 2.7x/2.5x and 33
  spike transitions; review named horizontal white/black tearing bars and
  `critical defects present`.
- GTA VI black cutout + colored patches popping: scan 2.5x/2.3x and 12 spike
  transitions; review reported black/colored overlays popping and reshuffling,
  `critical defects present`.

**Prompt polish.** The critical rule now explicitly names (1) hard-edged
flat-color blocks/bars/patches, (2) solid black cutouts as holes/missing texture,
(3) straight offset/duplicated cuts as tearing/seams, and (4) clipping/broken
geometry; reporting any requires `VERDICT: critical defects present`. Clean
reference screenshots remained `VERDICT: clean`; a clean pan clip stayed clean.


**Visual-language section (2026-12-16).** Image and video reviews now include
a `VISUAL LANGUAGE / VIBE` section: genre/period, palette, lighting/shadows,
materials/geometry, emotional atmosphere, and visible production-era cues
(low-poly geometry, tiled low-resolution textures, flat lighting, limited
palette, aliasing/dithering, 1990s software rendering vs modern cinematic
rendering), anchored to visible cues and hedged as `evokes/looks like`.
Measured examples: the Tomb Raider chamber reads as a techno-organic,
moody concealed-laboratory aesthetic (earthy browns/greys, cyan-green glow,
directional shadows); the GTA VI sunset reads as cinematic, painterly,
warm monochrome golden-hour silhouettes with a peaceful/melancholic nostalgia
vibe; the corridor frame reads as low-poly, cool-toned, flat-lit, slightly
surreal low-fidelity geometry evoking early-2000s 3D or modern lo-fi.


**Scene-content coverage (2026-12-16).** Detailed scene descriptions remain
mandatory: `1. OVERALL` and `2. OBJECTS` precede `VISUAL LANGUAGE / VIBE` and
`ODDITIES` in both image and video prompts, and OBJECTS must be filled even
when the question asks only about vibe or defects. Prompt text now demands a
visible-only inventory with relative positions and counts where countable, and
forbids inferring objects from genre expectations. Validation on the five
Perplexity-sourced screenshots (GTA VI Vice City 15, GTA VI Jason and Lucia 16,
Elite Dangerous Asp Explorer, Tomb Raider Cappadocia, No Man's Sky alien hive)
covered **43/43 expected visible elements (100%)** with no omitted major
region; object location/placement matched the visible composition (e.g. three
deer right, two green pedestal windows plus unlit right pedestal, black
tentacled creature left + blue creature center). Vibe-only and defect-only
prompts still emitted the full OBJECTS list. A unit test locks the section
contract. Residual slips are minor: the speedboat is sometimes called a small
yacht, and docked boats can include an unconfirmed "sailboat" guess.


**Global inspection queue (2026-12-16).** Every llama.cpp image/video call now
takes one of **two global inspection slots** before encoding/invoking the
model; extra calls wait in FIFO order until a slot frees. The queue is
file-backed under `<RHEO_VISION_DIR>/queue`: each waiter publishes an
`flock`-held numbered entry, active entries hold their lock for the whole call,
and a dead process's unlocked entry is pruned by the next waiter. The gate
covers both the shared HTTP server path (`request_server`/
`request_server_video`) and the one-shot `llama-mtmd-cli` fallback, so separate
CLI, MCP, and service processes share the cap. Unit tests cover two slots plus
a queued third and stale-entry pruning; an end-to-end test runs four
`rheo inspect-media` processes against a fake server and observes maximum
concurrency 2 with all four succeeding and no queue entries left behind.
