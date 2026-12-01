# Neon prompt — composable effect catalog as a foundation

Date: 2026-12-01. Repo: `rheo-llm`. Attach: `docs/whitepaper.md`,
`docs/philosophy.md`, `docs/testing.md`, `tasks-erg.md` (Phase E).

## Measured state

- The artifact/effect seam is a **seed only**. `crates/rheo-build` holds
  `Page { parts: Vec<PagePart> }`, `PagePart::{Text, Effect}`, and one
  `Effect::UniformDice`; `RustServer { route, page }`. `crates/rheo-effect`
  holds the A4 envelope (`Status`, `Basis { Library | Explicit | Attested |
  None }`, `Row`, `Artifact`, `Envelope`) and nothing of the effect IR.
- `plugin-api` is a **prompt-phase** plugin protocol (normalize/pre/fallback/
  refine/help), separate from the artifact IR. Plugin crates register through
  `CliRegistry` (`crates/rheo-cli/src/plugins.rs`).
- `tasks-erg.md` E2 states the intent: "one catalog with two definition
  bodies" (`EffectDefinition` and `FragmentDefinition`), "plugins register
  definitions, parsers, resolvers, and rows, not engine branches", "books
  supply rows and proposals; they do not add a live kind", "the catalog is
  closed at load … catalog hash in the artifact". E8 adds library-proposed
  **candidate** effects that must pass a gate before entering the catalog.
- Project laws: one complex, two projections; one law, many projections; no
  stringly effect registry; no LLM in the answer path; observed never
  upgrades; inference is labelled; unknown abstains. The engine is a symbolic
  Datalog-shaped fragment; books/plugins may propose but never be the
  authority.

## Questions (three, hard)

1. **Registry topology.** Is one catalog with two definition bodies (prompt
   capability vs artifact effect/fragment), one kind namespace and one
   catalog hash, the right foundation — or two registries with an explicit
   bridge? Which survives an ecosystem of third-party plugins while keeping
   "no engine branches" and an auditable, closed artifact? Name the failure
   mode of the design you reject.

2. **Learned effects.** For a library-proposed candidate kind to be admitted
   without an LLM in the answer path, what is the minimal *sound* promotion
   record: args schema + class + capability + fixed-input conformance cases +
   compiled rows + catalog/book hashes — or is a checkable proof/certificate
   required, as the `.rheom` certificate is for a rule step? What must the
   record contain so that a changed book listing cannot silently mutate a
   row?

3. **Authority.** E10 says the session stores the generated **source**, not
   runtime output; a clock effect is source (`format_utc(now)`), and two
   requests re-render with the same source. Is source-as-authority compatible
   with composable typed effects that must re-render, or should the typed
   artifact (spec + basis) be the session authority with source derived?
   Which boundary keeps edits, undo, and re-rendering sound without a second
   revision engine?

## Constraints for the reply

- Advisory; cite the law or a measured fact you rely on. No invented APIs.
- Prefer a simple law over a mechanism. If a proposed abstraction has no
  consumer and no falsifier, say so.
