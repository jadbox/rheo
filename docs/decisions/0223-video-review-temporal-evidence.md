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
