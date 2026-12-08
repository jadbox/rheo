# 0204 — plugin-api is a shared API leaf the engine may link

## Decision

`plugin-api` is reclassified from "plugin" to shared API leaf, on the same
footing as `rheo-effect` (which already links it). The engine core
(`rheo-reason`) may depend on `plugin-api`. Plugin *implementations*
(`plugin-bash`, `plugin-lsp`) remain forbidden to the engine exactly as
before.

## Context

The strict dependency rule — “the engine does not link a plugin”
(whitepaper, architecture) — was enforced by an arch invariant
`rheo-reason ↛ plugin-api`. That invariant blocked two lawful folds:
`collapse_whitespace` (plugin-api ↔ `rheo-reason::block`) and `plural`
(plugin-bash ↔ `rheo-reason::code_phrase`), whose only shared homes sit
below the engine. `plugin-api` itself is neutral capability traits with no
runtime dependencies (`docs/whitepaper.md` crate table: “no runtime
crate”); it is an API, not a plugin. `rheo-effect` already links it
lawfully. The invariant's intent — no plugin *implementations* in the
engine — is unchanged; its letter misclassified the API leaf.

## Consequences

- The `rheo-reason ↛ plugin-api` NO_LINK entry is removed; the seeded
  violation tests for the remaining entries (rheo-read ↛ plugin-lsp/bash)
  are unchanged.
- `collapse_whitespace` and `plural` live once in `plugin-api`; engine
  callers delegate through the existing adapter/ re-export seams.
- Falsifier: a plugin implementation (`plugin-bash`, `plugin-lsp`) gains an
  engine-side dependent — the remaining invariants must still catch it.
