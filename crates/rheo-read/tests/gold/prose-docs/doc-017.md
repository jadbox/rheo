# Program IR robustness — Neon prompt (2026-11-28)

## Context

`rheo-llm` maps prose ⇄ code through one closed IR. Today there are two IRs:

**1. Body IR (`synth_body::Body`)**, selected from a flat `Spec { effects:
Vec<Effect> }` where each `Effect` is `{kind, subject, relation, object, span}`.
Kinds in use: `bind`, `return`, `state`, `guard`, `arm`, `otherwise`, `compute`,
`reduce`, `filter`, `map`, `fold`, `case`, `default`, `eval`, `name`,
`predicate`, `action`. The body variants are `Compute`, `Transform`, `Reduce`,
`State(Vec<StateStep>)`, `Guards { arms, otherwise }`, `Restate { steps, tail }`.
`synth_with` then dispatches on *the presence of an effect kind* through an
ordered chain of `if`s, with body mechanisms delegated to
`synth_body::from_spec`; a spec that the body IR owns must return that IR's
refusal rather than fall through to the next law.

Measured today (workspace round trip over ~5,000 functions in
`crates/rheo-read/src` and `crates/rheo-reason/src`): exact 61, idempotent 55,
compiled 13, refused_explain 2276, refused_spec 705, refused_synth 615,
inconclusive 1, **wrong 0**. Top synth refusals: `eval` call needs a
signature (212), `bind` restatement without a declared signature (116),
`predicate` (72), `guard` with no action (50), `eval` method-on-parameter (48).

**2. Program plan IR (`program_plan::{ProgramPlan, ProgramComponent}`)**, a list
of components (`Board, Motion, Spawn, Growth, Collision, Clear, Adversary,
Input, Score, Render, Loop`) each with an obligation, a realization
(`Derived(law) | Template(name) | Missing(reason)`) and template hole names.
`assemble` selects a *family* by the presence of one component (`Clear` →
falling; `Adversary` → maze; else grid-body) and binds fixed role names
(`game`, `snake`, `food`, …). Three families build from one sentence each:
snake (3 laws + 7 templates, 6 tests), tetris (1 + 9, 5 tests), pacman (1 + 9,
6 tests). Each generated crate is written, `cargo test`ed, and demo-run.

## The hard question

The IR is sound (`wrong = 0`) but narrow: it represents a body as one of six
shapes, a spec as a flat unordered-by-kind effect list, and a program as an
exclusive family. Complex real code (nested guards, a bind + state + tail, two
spawns, a game with both falling pieces and enemies, a UI with panels) has no
representation, and the dispatch chain has already produced two precedence bugs
(bind vs fold; guard vs bind) caught only by tests.

**Question 1 (body IR).** What is the minimal *compositional* body algebra that
keeps the exactness guarantee — "a body recomposes from its own explanation or
refuses by name" — while representing sequences, nested guards, early returns,
and bindings with declarations? I am considering `Seq(Vec<Body>)` +
`Let{decl, value}` + `Guard{arms: Vec<(Cond, Body)>, otherwise: Option<Body>}` +
`Return(Expr)` with an `Expr` sub-language, and a mechanism table that declares
each law's owned effect kinds and precedence, replacing the `if`-chain
dispatch. Is that the right decomposition, or is there a smaller one that does
not reintroduce ambiguity (two laws claiming the same effect set)?

**Question 2 (plan IR).** Should a program plan be a *set of components with
roles and a state schema*, composed by a single generic assembler, rather than
three exclusive families? Concretely: components declare the state roles they
read/write (`extent`, `position`, `velocity`, `collection`, `spawn`, `scalar`,
`flag`), the plan derives one `StateSchema`, and templates bind to roles. What
breaks first at that level of generality (collision between two families,
template hole explosion, state-field naming), and what is the smallest
falsifier that would show the generic assembler is better than three families?

## Constraints

- No LLM in the answer path. No string similarity, stemming, or embeddings.
- Soundness before features: a smaller exact fragment beats a larger guess.
- Every claim carries a span; every refusal is named.
- One law, many projections; no per-language branches in the engine.
- Measured gates: `RHEO_REQUIRE_INPUTS=1 cargo test --workspace`, clippy clean,
  round-trip `wrong = 0`, and the three generated programs' own tests.

Please answer with the decomposition, the invariants it must hold, and the
order of migration that keeps the gate exact at every step. Two questions
maximum; be concrete about what to delete.
