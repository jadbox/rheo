# Feedback — open items (updated 2026-12-13)

## Open

- **Python is syntax-gated only.** A whole-file `.py` write is accepted by
  `ast.parse`; a syntactically valid script with wrong logic writes. There is
  no Python suite. `scripts/panel_pages.py` is in this class. Say
  “syntax-gated; no Python suite”, not “closed”.
- **Semantic code questions are a policy boundary, not a solved capability.**
  “Is `room_max[0]-0.06` the correct mirror?” still returns the body/evidence
  and `Unknown`. That is honest; it is not a usability solution.

## Boundaries, not bugs

- **Scoped suite is only half-bounded.** A changed integration test runs
  `cargo test … --test <stem>`; a production-only patch with an inline witness
  still runs the whole `--lib` suite. The 1080p timing test can veto there under
  load. This is a deliberate tradeoff, not a correctness closure. Reproduced:
  the wall-split patch passed its new test but the gate refused on
  `deferred_budget_holds_at_1080p` at p95 21.352 ms.
- **Image inspection is advisory and coarse.** Boxes are estimates and can
  exceed the frame. A two-panel strip is the supported experimental form; more
  than two refuses by name. Roles label the two panels left to right, but the
  model can still misread a photo tile as a render. A single frame cannot judge
  motion, collision over time, or the swarm ring.
- **No semantic data-flow claim.** The fact that static level panels never
  reach `hit.synth` is data-flow, not call-graph; the audit does not claim it.
  Large-function counts and by-value struct parameters are review
  observations, not measured 10x defects.

## Resolved

See `feedback-resolved.md` for the Sphere layout/stride host tests, the scoped
write-gate test-only retest, and the `surface_linear`/corridor note.

“Open: None” would be wrong: the two open limitations above are real, and the
scoped-suite boundary can recur.
