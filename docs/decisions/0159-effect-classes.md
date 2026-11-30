# 0159 — An effect class is declared; liveness is judged

**Status:** Accepted (2026-11-30). Implemented: a discarded pure call, a
wildcard binding, and `drop(<pure call>)` (`drop_dead_calls`,
`drop_dead_discards`), gated by the covering test; closed-body inference and
relative-import resolution; and a literal finite loop collapses by class
(`collapse_loops`). A named failure identity remains stated, not implemented.
**Context:** `tasks.md` records the proposal; the IR carries no class or trip
count, so `drop_dead_stores` refuses `let x = f();`.

## Decision: one law, three projections

An effect class is the set of ways a call is visible outside its caller's
returned value: `pure` is the empty set; `idempotent` repeats to the same state;
`observable` to another observation (N lines, N sends); `fallible` to another
failure opportunity. `⊔` is union; `Unknown` absorbs and is the default.

```text
class(call)    = declared(callee) ⊔ ⨆ class(argumentᵢ)
class(branch)  = class(then) ⊔ class(otherwise)
class(body)    = ⨆ class(statementᵢ)
class(loopⁿ)   = repeat(class(body), n)
repeat(S, 0) = ∅ · repeat(S, 1) = S · repeat(S, n) = S iff S ⊆ {idempotent}
```

The projections are the same law at three scales. **Call:** the callee's contract
joined with its arguments — `f(log(x))` is observable because of the argument.
**Body:** the join of its statements; pure only when every part is. **Loop:** the
body's class under repetition and a count; zero trips is `∅` by the law, not a
special case. Collapse is `repeat(S, n) = repeat(S, 1)`, so it holds only for
`S ⊆ {idempotent}`: an observable body is N observations, a fallible body N
chances to fail. A pure body with a live result still does not collapse: a
changing accumulator is not loop-invariant.

## Where the class comes from

Two sources, in order; anything else is `Unknown`:

| adapter | declared | closed body | default |
| --- | --- | --- | --- |
| Rust | `# Effects:` section, read like `# Safety`/`# Panics`/`# Errors` | every statement known; primitives from the std-path table; no opaque callee | `Unknown` |
| TS | JSDoc `@effects`/`@pure`; `// @__PURE__` on one call | ES/Node host table (`console.*`, `fs.*`, `fetch`, timers) | `Unknown` |

The tables are adapter data, like 0158's patterns and templates; the engine holds
no name. A path is resolved before the table is consulted: a local `println` does
not inherit the std path's class, and an unresolved path refuses. `#[must_use]` is
a liveness hint, never a class. Absence is not purity: the default is `Unknown`,
and the engine never guesses purity from a name.

## Liveness is a separate judgment

```text
Live(v)     a def of v reaches the body's return, an argument of a non-pure
            call, a store that escapes, or a call whose class is Unknown
Dead(v)     no such use
Unknown(v)  a use the dataflow cannot traverse: closure capture, reference
            escape, dynamic dispatch, eval, a macro
```

Removal requires `Dead`, not `¬Live`. The class is of a callee, body, or loop and
is declared once; liveness is of a value at a site and is derived per body. The
first asks "can the world see this call?"; the second "does this value reach an
observer?". An unused return from a pure callee is dead; from an observable one
it is not, because the effect is the call, not the value. A value fed to
`console.log` is live though it is not the return.

## IR

The smallest addition that supports the proof; function-free, no nested terms.

```rust
pub enum Class { Unknown, Set(EffectSet) }   // u8 tags; ∅ = pure
pub class: Class,        // every Effect; the callee's on a call
pub trips: Option<u32>,  // loop pair only; None = unproven
pub class: Class,        // on FnSig (0142): the callee's contract
```

1. `pure` is the empty set, not a fourth tag; join is union; `Unknown` absorbs.
2. Every effect and declaration keeps its span; a class without one is `Unknown`.
3. `trips` exists only on a loop pair; absent is `None`, never 1.
4. A call's class includes its arguments'; the block pipeline's `is_idempotent`
   becomes `class == {idempotent}`, one source and no second mechanism.

## Proof obligations and the certificate

Dead call (`let x = f(a);`, or a discarded result): `x` is `Dead`; `f` is `∅` by
declaration or a closed body; every argument is `∅` or its effects are preserved
by hoisting; `f` is total.

Loop collapse: `class(body)` is exactly `{idempotent}` or `∅`; `trips = Some(n)`,
`n ≥ 1`, with support; arguments are loop-invariant; no `break`, `continue`, or
early return; the result is `Dead` or pure. Zero trip: `trips = Some(0)` removes
the loop whatever its class, provided the condition is `∅` — `repeat(S, 0) = ∅`.

The certificate carries, per rewrite:

```text
spans     the replaced region; hashes of before and after
class     each class used and the span of its declaration
liveness  each dropped name, its verdict, the uses explored
trips     the count and its support (literal, length, declared)
trace     effects(before) − effects(after), equal to the law's prediction
```

`check` verifies each field and the delta: `∅` for a dead call, `n − 1` idempotent
effects for a collapse, `n` for a zero trip. A tampered field fails even when the
header is recomputed.

## Refusals

No class · two declarations disagree · an opaque callee with no contract · no
trip count · liveness `Unknown` · a collapse whose body class includes observable
or fallible · a non-invariant argument · an effectful argument with no hoist · a
condition with an effect at zero trips. A refusal keeps the code and names the
link.

## Falsifiers

1. **Removed `console.log`** — a bad table declares it pure; the trace test must
   still see the line.
2. **Zero-trip writes once** — `None` read as 1; the test counts zero outputs.
3. **Dead pure call whose callee logs** — wrong contract: `Unknown`, kept.
4. **`f(log(x))`** — dropping `f` keeps the log line, or refuses.
5. **N = 3** — idempotent collapses to one; observable emits three; fallible
   emits three failure opportunities and refuses collapse.

The covering test reads the effect trace (count, order, failure identity), not
the return value; each certificate field is mutated and `check` must reject it.

## Rejected

- **Name lists** (`console.log`, `println!`) or **embeddings**: a rename, alias,
  import, or wrapper defeats the first and a fresh name logs silently; a
  probabilistic score cannot justify deleting a log.
- **Liveness as effect**: makes "unused" mean "removable", drops observable calls,
  and calls a logged value "impure" — a category error.
- **A boolean `is_idempotent`**, **`#[must_use]` as purity**, **absence means
  pure**: each loses a distinction the set keeps, or removes an observation.
- **Reading a foreign body**: invisible across crates; refuse, do not infer.

## Open questions

1. **Totality.** This paper folds it into `pure`: a diverging body is `Unknown`.
   The alternative is a `diverges` tag, so removal needs a termination proof.
2. **Failure identity.** `fallible` adds an opportunity, not *which* failure;
   collapse at `n > 1` refuses. Naming the trip needs a support field.

## Rulings (2026-11-30)

1. **Keep the conservative fold.** A possibly-diverging body is `Unknown`, so
   removal is safe without a termination analysis. A `diverges` tag waits until
   a rewrite needs it and a consumer measures it.
2. **Keep the refusal at `n > 1` for `fallible`.** A failure-identity support
   field is added only when a proof must name the failing trip; none does yet.
