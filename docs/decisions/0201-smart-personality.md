# 0201 — Milestone 11: Smart Personality (Data-like responses)

**Status:** planned; renamed from Milestone 10 when Super-Compiler Codegen became phase 10. Activates only after the remaining milestone 9 items (9.2–9.5) are closed.
**11.0 (this plan) may land early.** The later tasks depend on the shared
envelope and tool harness that 9.0–9.6 establish.

## The question

`personality.md` specifies a deterministic-formal profile: no contractions,
exact numbers, literal interpretation, exhaustive enumeration, zero social
latency, flat prosody, clean turn termination. The current
`personality-plugin` implements the *self-profile* half with declared strings
(name, identity, traits, likes, feelings, purpose, courtesies).

The missing half is the **general answer surface**. A bare `$X` answer to
*“How much is this coffee?”* is literal but socially incomplete; a human turn
is several dialogue acts at once: informing (`starts at $X`), evaluating
(`our wonderful coffee`), and soliciting (`what would you like?`). Rheo must
be able to choose the right act pattern without inventing facts and without a
language model.

## Assessment of `personality.md`

**Keep (it is already the right character):**

- literal interpretation; exact values and units; full lexical forms;
- zero filler, sycophancy, apologies, and emotional hedging;
- explicit signposting; clean termination;
- honest about limits, which the envelope already expresses as a named
  refusal or `Unknown` with `next`.

**Gaps this milestone closes:**

1. It is a *style spec*, not a response law. It says what tokens to avoid, not
   which acts a turn may contain.
2. “Exhaustive enumeration” conflicts with the smallest-distinctions core and
   with user length limits. The law must bound enumeration by intent and the
   requested scope.
3. “No trailing conversational prompts” conflicts with mixed initiative. The
   resolution: a **solicitation is legal only when it renders an existing
   `Next`** (a concrete command or question), never a social prompt with no
   action behind it.
4. It has no no-new-claim guarantee: a stylistic layer could add a number, a
   name, or a stance the answer does not support.
5. It has no measurement: act selection, filler absence, and latency are not
   gated.

## The law: a response is a projection of the answer

One law, many projections.

> A response is a deterministic projection of an `Envelope` (status, basis,
> rows, reason, `next`) plus a request context. It may add **acts** and
> **frames**; it may not add a claim.

A “claim” is a fact atom: a subject, a predicate/value, a number, a name, or a
span. The personality layer is structurally incapable of adding one because it
renders only typed slots taken from the envelope. Every non-slot token is a
declared **act token** (function word or signpost) with no factual content.

This is the prose/code analogue of `Observed never upgrades`: the answer is the
ledger; the response is a view.

## Response IR

Extend `rheo-effect` with a projection type; the envelope remains the answer.

```rust
pub enum Act {
    Inform,              // the cited answer
    Derive,              // a labelled inference (basis: Inferred)
    Refuse,              // the named refusal and its `next`
    Clarify,             // an ambiguity and the options that resolve it
    Solicit,             // a legal next action, rendered from `Next`
    Acknowledge,         // a closed courtesy (greeting/thanks/farewell)
    Evaluate(Stance),    // a persona stance; never a claim, never in the ledger
}

pub struct Response {
    pub acts: Vec<Act>,
    pub text: String,
    pub cited: Vec<Basis>,   // the envelope bases the text projects
    pub next: Vec<String>,   // the envelope `next`, unchanged
}
```

`Stance` is a closed, declared predicate (`Cordial`, `Neutral`) supplied by a
host policy. It is tagged as stance and excluded from every ledger and fact
check. The default is `Neutral`: no evaluation.

## The response catalog

A **`ResponseKind`** is a named act pattern with a guard and a slot template.
It is data, not a code branch.

```rust
pub struct ResponseKind {
    pub name: &'static str,
    pub acts: &'static [ActKind],
    pub guard: Guard,        // over intent, status, basis, next, frame
    pub template: &'static str, // slots only: {answer} {basis} {next} {reason}
}
```

Selection is a **total, deterministic function** over a small closed context:

```text
context = (intent, status, basis, has_next, frame)
```

The table is consulted in declared order; the first guard that holds wins. No
match is a named refusal (`no_response_kind`), never free text. A new kind is a
row. A guard is a conjunction of closed predicates (`status == ok`,
`basis == attested`, `has_next`, `frame == service`, ...), not a phrase table.

If a second surface ever needs to *query* the catalog (for example, “which
kinds can follow a refusal?”), the same rows lift into a `ComplexProgram` and
the selection becomes a query. That is deferred: the table already composes
the five context fields, and a rule engine now would be a second execution
model.

### The default table (first slice)

| Kind | Guard | Acts |
|---|---|---|
| `answer` | `ok`, any basis | `Inform` |
| `answer_with_next` | `ok`, `has_next` | `Inform`, `Solicit` |
| `inference` | `ok`, inferred basis | `Derive`, (`Solicit` if next) |
| `refuse` | `refused` | `Refuse` |
| `clarify` | `unknown` with options | `Clarify` |
| `courtesy` | courtesy intent | `Acknowledge` |
| `profile` | profile intent | `Inform` (declared facts) |

`Solicit` is the only act that uses `next`; `Evaluate` is never in the default
table.

## The coffee example

- Literal default: `The coffee is $X.` — `Inform`.
- Service frame with a concrete next action: `The coffee is $X. Would you like
  one?` — `Inform`, `Solicit(Next::question(...))`. The invitation is the
  envelope’s `next`, not a new claim.
- Promotion (`our wonderful coffee`) is `Evaluate(Cordial)`: a stance, not
  evidence. It never enters the ledger. The default Data register suppresses
  it (`personality.md` §3, zero social latency).
- A solicitation with no `next` is refused by construction: there is nothing
  to render.

## Gates and falsifiers

Each task lands with one gate and one falsifier:

1. **No new claim.** A seeded template that injects `$5`, a name, or a number
   fails; a response built from slots passes. A stance is allowed only when
   tagged and excluded from the fact set.
2. **No filler.** A token check over the rendered text: no contractions, no
   apology/hedge/sycophancy token, no emotional word unless the frame declares
   a stance. The list is a closed vocabulary, not a substring guess.
3. **Legal solicitation.** `Solicit` without a non-empty `Next` refuses by
   name; `Next` is never invented.
4. **Deterministic.** The same envelope and context produce byte-identical
   text; no model call, no I/O. Measure the renderer, do not claim “instant”.
5. **Catalog totality.** A grid of `intent × status × basis × has_next ×
   frame` selects exactly one kind or `no_response_kind`; no branch reads a
   document type, a genre, or an entity name.
6. **Profile parity.** The existing `personality-plugin` answers render through
   the same `Inform` projection with `Basis::Declared`; its strings are
   declared facts, not template hacks.

## Second opinion (Neon)

Before 11.1, ask Neon (the Hydrogen model, `skills.md`) whether the
envelope-projected `ResponseKind` table is the right seam, or whether the
catalog should be a `Complex` pack from the start. This is a design question,
not an implementation one; the reply is advisory and must be confirmed against
the source or a measured gate.

```bash
agy -p "<one concrete question>" --model gemini-4-neon --mode plan
```

Give it `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`, and this
decision. Save the prompt and reply under
`docs/brainstorming/2026-12-06-milestone-11-neon-{prompt,reply}.md`. At most
one or two hard questions per prompt.

## Tasks

- **11.0 Plan (this decision).** Assess `personality.md`; write the response
  law, catalog, and gates; add the milestone to `tasks.md`. Lands now.
- **11.0a Neon second opinion (before 11.1).** Ask Neon via `skills.md` whether
  the response-projection seam is right: the envelope-derived `ResponseKind`
  table versus a `Complex` pack from the start. Record the prompt/reply under
  `docs/brainstorming/2026-12-06-milestone-11-neon-{prompt,reply}.md`; accept
  or refuse the advice with a stated reason. Advisory only.
- **11.1 `Response`/`Act`/`Stance` in `rheo-effect`.** The envelope carries a
  response projection; the CLI and service share it. Gate: one answer renders
  one `Response` with the envelope’s `next` and bases unchanged.
- **11.2 `ResponseKind` catalog + deterministic selection.** `rheo-persona`
  owns the table and the total selector. Gate: the context grid selects one
  kind or `no_response_kind`; a new kind is a row.
- **11.3 No-new-claim + stance gate.** Render only typed slots; a stance is
  tagged and excluded. Gate: injected numbers/names fail; a stance never
  enters the ledger.
- **11.4 Data register renderer.** Full forms, exact numerals, bounded
  enumeration, signposts, clean termination. Gate: the token gate (no
  contractions/filler), exact numbers, byte-identical determinism.
- **11.5 Pragmatic frames.** `Frame::{Literal, Service, Document, Repair}`;
  `Solicit` only with `Next`; `Evaluate` only from a declared stance. Gate:
  the coffee fixture; a solicitation without `Next` refuses.
- **11.6 Personality gate.** A frozen prompt×context corpus with expected
  kinds, acts, bases, and `next`; a seeded filler and a seeded uncited claim
  both fail; no contradictions introduced. Gate: `RHEO_REQUIRE_INPUTS=1` +
  clippy.

## Non-goals

- No LLM in selection or rendering.
- No persona that asserts feelings, sentience, or preferences beyond the
  declared profile.
- No evaluation treated as evidence; no solicitation without a concrete next
  action.
- No change to the answer’s truth value, bases, or ledger.

## Placement

`rheo-effect` holds `Response`/`Act`/`Stance` (the envelope contract).
`rheo-persona` holds the `ResponseKind` table, the selector, and the renderer.
`personality-plugin` becomes its first consumer (profile intents as declared
facts). The CLI and service call the same renderer; neither owns a second
table.
