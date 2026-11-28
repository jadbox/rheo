# The `rebuild` prompt: make the round trip a user command

Status: design note, not yet implemented. Written 2026-11-28 after clause
delegation (exact 1583, wrong 0, snake `main` identical).

## The gap

The engine can already do the loop, but only tests can see it:

```text
explain_function(slice)      code → prose
project_prose(&prose)        prose → effects
synth_with(&spec, Some(sig)) effects → code
flat(synthesized) == flat(original)
```

A user has `review` (code → prose) and `build … into <dir>` (prose → new
crate). There is no verb for *this function, from its own sentence, again*.

## The prompt

```text
rheo ask "rebuild src/lib.rs:parse_range"
```

One prompt, one function, one of three answers:

```text
identical      the sentence recomposes the same body (modulo whitespace)
refused        the reader declined: <its named reason>
not identical  the sentence recomposed, but the body differs; show the first
               divergence, so the gap is a measured target, not a hunch
```

## Why it is the honest dogfood surface

- It uses no test harness, no corpus list, no hidden fixtures: a user points at
  their own file.
- It makes every reader gain directly checkable. `exact=1583` becomes "run
  rebuild on your file".
- It closes the loop a user actually wants: read my code, say what it does,
  and prove the sentence is the code by rebuilding it.

## The law it must obey

`rebuild` is a *report*, never a silent rewrite. It prints; it does not write
the function back. A rewrite belongs to `refactor function <name>`, which is
already node-gated with a backup and a revert. Mixing the two would let a
prose-to-code misfire overwrite source.

## Falsifiers

- A body whose sentence cannot be synthesized must report the projection's
  reason, not "not identical".
- Whitespace-only differences must be `identical`, or the report is noise.
- A function with no declaration (a closure, a macro) must refuse by name.

## Order

1. `code_prompts::maybe_rebuild` over `explain → project → synth → compare`.
2. A test over `tmpagent/game-snake/src/main.rs` (identical) and one over a
   refused function (named reason).
3. Then the counting mechanism, so `build … into` has a second family and the
   ten-words sentence stops being a refusal.
