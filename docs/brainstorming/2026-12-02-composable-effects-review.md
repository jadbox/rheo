# 2026-12-02 — Is the composable-effects design ready for mixed effects and learned rows?

## Question

Does the landed page IR (`Effect::UniformDice`, one renderer arm, a literal
`[roll ` prompt scan) carry `tasks-erg.md`'s composable-effects design into a
prompt that mixes kinds and into a learned catalog row — or must the closed enum
become a catalog-keyed effect before the next kind lands?

## Evidence

- The document's target IR is explicit: `Effect { id, kind, args }`, a closed
  catalog of `EffectDefinition`/`FragmentDefinition`, `PagePart::{Text, Effect,
  Fragment}`, a declarative renderer table, `RenderClass { Value | State }`
  (`tasks-erg.md` E1–E4). Neon's 2026-12-01 review and decision 0167 endorse it
  and add: two registries, a checked promotion certificate, one
  provenance-selected authority, and `RenderClass` naming.
- The landed seed is narrower than the document:
  - `crates/rheo-effect/src/lib.rs:10-21` — `PagePart::{Text, Effect}` and
    `enum Effect { UniformDice { dice, sides } }`. No `kind`, no `args`, no
    `Fragment`, no basis on a part.
  - `crates/rheo-build/src/lib.rs:983-1002` — `render_effect_server` matches
    `PagePart::Effect(Effect::UniformDice { .. })`. This is the per-effect branch
    that E2's falsifier forbids.
  - `crates/rheo-build/src/lib.rs:1683-1714` — `parse_page` scans the literal
    `"[roll "`. A second kind has no entry point, and the composition surface is
    an effect phrase, not a placeholder.
  - The builder's page tests compose **two dice effects** (lines 2167–2209), so
    multiple parts and one RNG stream work; they do not compose two kinds.
  - `render_effect_server` draws sequentially from one `Rng`, so two effects on a
    page are independent draws; that part of the design is already right.
- Page signatures are chosen per template: `page(seed)` (`:1054`),
  `page(views)` (`:1159`), `page()` (`:1254`). E4 proposes one
  `page_at(seed, now, state)`; the templates show the real risk is a ladder of
  signatures per goal, not a union.
- Bounds drift: `parse_page` allows 1–100 dice and 2–100 sides; the probability
  engine allows 1–64 dice and 2–1 000 000 sides (`rheo-probability/src/space.rs`
  `MAX_TRIALS`, `MAX_SIDES`). One space, two laws.
- A4's `artifact { spec, rendered, basis }` carries **one** `Basis`
  (`tasks-erg.md` A4). A page with a declared roll and a book-attested clock has
  two bases.
- E8 (book-proposed candidate kinds) is correctly deferred until two built-ins
  and one real book row exist (0167 §2). With an enum, a learned row would be a
  Rust variant — code, not data — so the type is E8's precondition.

## Constraints

One law, many projections; no engine per-effect branch; a closed catalog refuses
an unknown kind by name; observed never upgrades; a volatile effect is spec, not
a frozen value; `.rheom`-style hashing pins what an artifact references; the
answer path admits only attested/declared rows.

## Voices

### Carmack

The enum is the smallest thing that shipped and it proved the server path. But it
buys that proof by putting the effect's identity in a `match` arm — precisely the
cost E2 exists to avoid. With one variant and one consumer, replacing it is one
type, one catalog row, and one loop; after `clock`, `counter`, and a learned row
it is a rewrite of every constructor, the renderer, and the session. Do it now.
Keep the generated source byte-identical for the existing roll server: that is the
measurement. Defer `id`: no law reads it until removal (E10), and the project's
rule is no field without a consumer. Add it with E10, with removal as the trigger.
Falsifier: after the change, `rheo-build` still contains a `match` on a specific
kind.

### Hiley

The page is the whole; a part is a role in it, not a rung on an enum ladder. A
closed enum makes the whole's vocabulary part of the code, so a learned row is a
new variant and the "catalog" is a fiction. `{ kind, args }` is the right
projection: the catalog is the vocabulary, the renderer is a table, and adding a
kind adds a row, not a branch. Two consequences the document understates:

1. **The signature is derived from the whole.** The environment a page needs is
   the union of its parts' declarations. A static page stays `page()`; a roll
   page is `page(seed)`; a roll-plus-clock page is `page(seed, now)`. Choosing
   `page_at(seed, now, state)` for every page pays for effects that are not
   present, and choosing among three templates is the same per-effect ladder one
   level up.
2. **The basis is a join, not a member.** A mixed page is not "book" or
   "declared"; it is both. The artifact's provenance is the join of its parts'.

Falsifier: a page whose parts declare different envs renders with exactly the
union; a page with no effects keeps its zero-argument signature.

### Data

Two claims are not checkable today. First, a part has no `Basis`, so a page
mixing a declared roll with a book row cannot cite either — one `artifact.basis`
would over-attribute. Second, an unknown placeholder must refuse *by name*; an
enum makes it a compile-time absence, which is fine for a closed set but cannot
be the refusal the catalog promises, and it cannot report which kind was unknown.
The promotion certificate stays exactly as 0167 states it; the only thing missing
before it can exist is a row that is data. Also: the two bound tables disagree;
a build that accepts `100d6` and a CLI that refuses it is one law with two
answers. Pick the engine's bounds and have the builder call them.

Falsifier: a page with one declared and one book part names both bases; a
placeholder for an unknown kind refuses with the kind in the message; the
builder and the engine reject the same spaces.

## Dialectic

Agreement: the document's target (catalog, table, `PagePart::Fragment`,
per-part provenance, deferred E8) is right; Neon's review and 0167 remain the
architecture. The seed is not the design.

Disagreement is about timing and identity. Carmack would ship the enum and
replace it when a second kind needs it; Hiley says the type *is* the ontology and
the second kind is already the consumer; Data says the missing basis is already a
false claim for any mixed page. The evidence settles it: the document's own E2
falsifier is violated today, and E1's gate "a page with text and two effects
parses" passes only for two dice. There is no version of the next kind (clock,
counter, learned) that does not require the type change first.

## Critique

Both missed the **prompt surface**. The document designs the artifact IR and
mentions an `EffectParser`, but the user's phrase is "in a `rheo ask` prompt".
Today the prompt scans `[roll `; the composition syntax must be the placeholder
(`[[…]]`), one scanner, every provider, ambiguity refuses. Otherwise a clock
needs a second phrase parser inside the builder — a second law.

Also unexamined: the builder's roll bounds are its own. A page and a CLI roll
are the same space; they must share one bounds table, or a user can build a page
the engine would refuse.

## Decision

**Accept the target IR now, with four amendments, before E5.**

1. `Effect { kind: CatalogKey, args: Args }` replaces the enum; `UniformDice`
   becomes the `chance` row. No `id` until E10 (trigger: removal of one part from
   a constructed session). The renderer is a row lookup; `rheo-build` keeps no
   `match` on a kind.
2. `PagePart` carries its basis: `Effect` the row's `Basis`, `Fragment` its own.
   A4's `artifact.basis` is the **deduped join**; when parts differ, the envelope
   lists each part's basis (a page is not one source).
3. The page's **env is the union** of its parts' declarations; the writer derives
   `page()` / `page(seed)` / `page(seed, now)` / … rather than choosing a
   template. One signature law.
4. The prompt's composition surface is the placeholder (`[...]`, the reader's
   existing surface), not `[roll `. One scanner hands the inside text to every
   provider; an unknown kind or an ambiguous match refuses with the text. The
   builder calls the probability engine's bounds; there is one space law.
   `[[…]]` as a second surface is dropped: an unknown bracket already refuses,
   and a second syntax buys nothing.
5. Rename the artifact type to `PageEffect` (or always qualify it): `Effect` is
   already the program-analysis clause in `rheo-reason` (0159). Neon's warning
   becomes a one-line rename now, a vocabulary drift later.

Defer E7's full lattice and E8's pipeline exactly as 0167 says; the amendment
above is their precondition, not their implementation.

## Tasks

- [x] **E1a.** `PageEffect { kind, args }`, `Args`/`ArgValue`, `RenderClass`; the
      `chance` row; renderer table lookup. Gate: the existing roll server's
      generated source is byte-identical; `rheo-build` has no kind `match`; an
      unknown kind refuses by name. **Landed `18272e26`.**
- [x] **E1b.** Per-part basis; the envelope join rule. Gate: a mixed page names
      both bases; a single-source page still names one. **Landed `e2ca857c`:**
      `EffectDefinition.basis`, `PagePart::Effect { effect, basis }`,
      `Page::bases()` (deduped; text-only `None`), artifact `basis` array.
- [x] **E1c.** `PagePart::Fragment` + a resolver stub with a basis. Gate: a
      fragment without a basis refuses. **Landed:** `Fragment`/`FragmentDefinition`,
      one `PageCatalog` namespace for effects and fragments (a cue cannot be
      both), `catalog.part()` as the one placeholder surface, `PageCatalog::validate`
      refusing an unattributed part, and the rust-server writer refusing a
      fragment by name; `bases()` folds both roles.
- [x] **E2a (surface).** The single-bracket placeholder is catalog-driven: the
      cue and the argument parser are rows; an unknown cue refuses with the
      vocabulary. Gate: `hello [Roll 2d6]` and `hello [Dice 1d6]` build; an
      unknown cue refuses with the kind. The clock composition waits on E5.
      **Landed `cbb58e9f`; `[[…]]` dropped (see the decision).**
- [x] **E4a.** The env union and the derived signature. Gate: static, roll, and
      roll+clock pages each render with exactly their union; fixed `now`/`seed`
      tests. **Landed:** `EffectDefinition.env`, `Page::env` union in `ENV_AXES`
      order, the `page(seed, now)` signature/prologue/call derived, the roll
      server's source byte-identical.
- [x] **E5.** The clock row — the first second kind and the mixed-page
      falsifier. **Landed:** the `clock` row (`[server UTC NOW]`, word args),
      a `now` the page receives, the ISO formatter embedded from the file this
      crate tests, and the mixed roll+clock page.
- [x] **E6.** The counter as a `State` effect and the composition falsifier.
      **Landed:** `StateRow` and the class-keyed load; the writer collects a
      state part's imports, statics, one handler, and fragment; the page's own
      markup picks POST (form) or GET (no form); both counter variants and
      templates deleted. `hello [Roll 2d6] and visitor [[views]]` is
      `page(seed, state)` with a fresh roll and a counted POST.

## Falsifier

After E1a/E2a, a page `hello [[Roll 2d6]] and [[server UTC NOW]]` composes; the
generated source has one independent draw and one fixed-`now` clock; rendering
twice at the same `(seed, now, state)` is byte-identical; `rheo-build` contains no
`match` on a specific kind; `[[frobnicate]]` refuses with the name. Any failure
means the design is not yet carried.

## Loser

The closed `Effect` enum. It shipped the first effect and proved the server and
RNG path (two dice compose, independent draws), but it cannot express a second
kind, a learned row, or a part's basis. Recorded, with its one measured win, so it
is not revived as "simpler".

## Sources

- `tasks-erg.md` E1–E10, A4; `docs/decisions/0167-artifact-foundation.md`.
- `docs/brainstorming/2026-12-01-composable-effects-neon-reply.md` (Neon,
  gemini-4-neon, 2026-12-01).
- `crates/rheo-effect/src/lib.rs`, `crates/rheo-build/src/lib.rs:983-1002,
  1683-1714, 2167-2209`, `crates/rheo-probability/src/space.rs`.
- The landed stream commits `52da8a4c`, `b35494ef`; gate 386 `1fd1f123`.
