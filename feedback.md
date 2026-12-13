# Feedback — open items (updated 2026-12-13)

## Open

- **Python writes.** `heal`/`rheo_write` accepts `.rs`, `.md`/`.txt`, and
  structured JSON/YAML; `.py` refuses with `the diff write handles .rs and
  .md/.txt`. No Python syntax or suite gate is defined, so
  `scripts/frame_audit.py` remains unwritable through Rheo.
- **Semantic code questions.** A code focus packet gives an attested line,
  contract, body, and mechanism, not a semantic answer. A question like
  “is `room_max[0]-0.06` the correct mirror?” is `Unknown` unless the contract
  states it; a prose answer needs an explicit contract/check, not an LLM
  guess.
- **WGSL struct layout/stride.** The audit checks an `array<T, N>` count
  against a declared `MAX_*`; it does not check per-element size, alignment, or
  the host upload stride. `room.wgsl` `Sphere` is six `vec4<f32>` (96 bytes)
  and the host packs `MAX_SPHERES * 96` manually. The host `naga` layout test is
  the right gate; FieldChart has one, Sphere does not.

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
