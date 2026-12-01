# 0167 — The artifact foundation: catalog, promotion, authority

**Status:** proposed. Adopted from the 2026-12-01 Neon review
(`docs/brainstorming/2026-12-01-composable-effects-neon-reply.md`); the plan
amendments are in `tasks-erg.md`. Implement after E1, before E2.

## 1. Two registries, one artifact catalog

A prompt-phase capability and an artifact effect are **different dispatch
laws**: prompt routing is ordered and first-wins (`ProbabilityPlugin` before
`CalcPlugin`), an artifact catalog is unordered and refuses two matches for
one placeholder. Folding them into one registry would give one type two
incompatible policies (0163: do not fold distinct predicates into one
abstraction).

- Keep `CliRegistry` (prompt) and the artifact catalog separate. One
  composition root registers each domain crate into both.
- A domain crate owns its law once and exports both projections
  (`world-plugin` owns `civil_from_days`, `rheo-probability` owns `SplitMix64`).
  **Falsifier:** a test that the composition root carries no per-effect branch,
  and that the prompt projection and the artifact projection call one
  implementation.
- Inside the artifact catalog: **one kind namespace, one closed load, two
  definition bodies** (`EffectDefinition`, `FragmentDefinition`). Splitting
  them would allow cross-catalog placeholder shadowing.
- **Hash what the artifact references.** Pin the per-kind definition and row
  hashes plus the closed catalog hash for audit; an unrelated third-party
  plugin must not invalidate an artifact (the `.rheom` precedent hashes the
  program's own rules, not the whole library).

## 2. A promoted effect is checked, not trusted

A book proposes; the catalog admits only a checked promotion. No deductive
proof is claimed — equivalence of emitted code is outside the decidable
fragment — so the certificate is a bounded claim, like `PlanCertificate`.

- A candidate enters as `Hypothesized` with `Basis::Book`; it is not in the
  live catalog and not on the answer path until promoted.
- The promotion certificate carries: unique `kind`, `class`, `env`; a typed
  args schema with **1:1 hole coverage**; capabilities **mechanically
  checked**, not declared (import/AST check; fixed-env execution; a sandbox
  profile for `NoNetwork`, and a refusal when the sandbox is absent);
  deterministic conformance cases (args, fixed `seed`/`now`/`state`, expected
  output) **plus refusal cases**; a toolchain/target profile.
- Anti-mutation: `book_hash`, `listing_hash`, verbatim row payload with
  `row_hash`; identity is `(kind, target, row_hash)`, never
  `(kind, target)`. `check --source` re-hashes and marks a row **stale**; it
  never silently re-promotes or mutates a live row.
- Keep the pinning invariants from E1 now. Build the candidate **pipeline**
  only when a real book-extracted row fixture exists — E8's falsifier — not
  before.

## 3. One authority, selected by provenance

E10 conflated two re-renders that are not the same:

- **Runtime** re-rendering (two HTTP GETs to a compiled clock/counter) is
  compatible with storing source: the effect is already lowered into code.
- **Construction-time** re-rendering (composing a second effect, editing args,
  removing an effect cleanly, refreshing a fragment) needs the typed artifact;
  raw source would require a reverse-parser or per-effect injectors.

So a session holds **one authority**, selected by provenance, with a one-way
transition and no sync hooks:

| state | authority | derived | edits |
| --- | --- | --- | --- |
| **Constructed** (`disk_hash == rendered_hash`) | typed artifact (`spec`, `basis`, `catalog_hash`) | `rendered = render(catalog, spec)` | compose/modify/remove a `PagePart`, re-render deterministically |
| **Detached** (opened file, or `disk_hash != rendered_hash`, or a raw edit) | source text + hash | prior `spec` demoted to read-only provenance | span patches, dead-code prune; typed composition refuses by name |

- Volatile effects are source in both states (`format_utc(now)`), never a
  frozen value.
- Undo is a snapshot or file backup; there is no revision-log replay engine.
- The transition is explicit and one-way; refusing a stale overwrite (C2) is
  the same law.

## 4. Vocabulary

- `EffectClass` already means the behavioral class (0159: pure / idempotent /
  observable / fallible / Unknown) in `rheo-reason`. The artifact's
  `Value | State` is **`RenderClass`**, not a second `EffectClass`.
- Drop R2's **contribution hints**: in *Constructed* a removal deletes the
  `PagePart`; in *Detached* pruning is the general dead-code law
  (`audit --dead-code`), not a per-effect hook.

## Falsifiers

- A *Detached* session asked to compose a typed effect refuses by name; a hand
  edit flips the state exactly once.
- A clock artifact rendered twice has identical bytes.
- A changed book listing marks the row stale and cannot enter the answer path.
- The composition-root test in §1.
