# Feedback — open items (updated 2026-12-13)

## Open

None beyond the accepted boundaries below. Each has a named fallback and a
falsifier; none is an unreproduced failure.

## Boundaries, not bugs

- **Python is syntax-gated only.** A whole-file `.py` write is accepted by
  `ast.parse`; a syntactically valid script with wrong logic writes. The write
  gate runs no Python suite. `../dzog3d/scripts/panel_pages.py` is in this
  class. Say “syntax-gated; no Python suite”, not “closed”. The gate is a
  syntax oracle (`content_gate.rs::python_syntax`); a behavioural oracle is not
  defined. Fallback: run the script and read the logic; the receipt says
  `red: none (syntax)`. Falsifier: a Python behavioural gate on the same write.
- **Semantic code questions return evidence or `Unknown`.** “Is
  `room_max[0]-0.06` the correct mirror?” returns the focus packet and
  `focus: attested structure, not a prose answer`; a semantic claim is unknown
  unless the contract states it. That is the policy boundary, not a usability
  solution. Fallback: name the function for its contract and body, and decide
  against the source. Falsifier: an attested contract, or a two-citation
  finding, that answers the semantic question.
- **Scoped suite is only half-bounded.** A changed integration test runs
  `cargo test … --test <stem>` (`test_command_for`, `content_gate.rs:944`); a
  `src` change still runs the whole `--lib`/`--bins` target, so an unrelated
  timing test can veto it. The 1080p veto is cited from the dzog3d gate
  (`deferred.rs:1420`, p95 21.352 ms), not re-run here. Deliberate tradeoff:
  the gate proves the changed target, not the crate. Fallback: rerun the named
  target by hand, or use the coverage route for a test-only change. Falsifier:
  a changed `src` function whose covering test is a single integration target
  the gate does not run.
- **Image inspection is advisory and coarse.** Boxes are estimates and can
  exceed the frame. A two-panel strip is the supported experimental form; more
  than two refuses by name. Roles label the two panels left to right, but the
  model can still misread a photo tile as a render. A single frame cannot judge
  motion, collision over time, or the swarm ring. Falsifier: a measured
  two-frame motion judgement from one still.
- **No semantic data-flow claim.** The fact that static level panels never
  reach `hit.synth` is data-flow, not call-graph; the audit does not claim it.
  Large-function counts and by-value struct parameters are review
  observations, not measured 10x defects. Falsifier: a data-flow reader with a
  checked reaching-definition result.

## Resolved

See `feedback-resolved.md` for the Sphere layout/stride host tests, the scoped
write-gate test-only retest, and the `surface_linear`/corridor note.
