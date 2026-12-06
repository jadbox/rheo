# Phase 11 Neon prompt — Smart Personality response-law seam (11.0a)

Read-only design review for Phase 11 (Smart Personality, decision 0201) in Rheo.

Context:
- `rheo-effect` owns `Envelope` (`status`, `target`, `source: Basis`, `reason_code`, `reason`, `next`, `body: Rows | Artifact | Plan`).
- Decision 0201 proposes a flat `ResponseKind` table in `rheo-persona`: each row has `{ name, acts, guard over (intent, status, basis, has_next, frame), template over typed slots }`, selected by a total deterministic function (`no_response_kind` on miss). `Evaluate(Stance)` is tagged and never enters the ledger; `Solicit` renders only an existing `Next`.
- `personality-plugin` currently answers self-profile questions via `ProfileIntent` with declared strings.

One concrete question (cite exact files/lines):
Is the envelope-projected flat `ResponseKind` table in `rheo-persona` the right seam for 11.1–11.6, or should the response catalog be a `ComplexProgram` pack from the start? Name the first concrete falsifier that would force lifting `ResponseKind` into `ComplexProgram`.

Attachments: `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`, `docs/decisions/0201-smart-personality.md`.
