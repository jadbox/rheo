# 0142 — Typed callee contracts for the round trip

**Status:** Proposed (2026-11-27). Design only; no code yet.
**Context:** The production round-trip gate is exact=0. The funnel:

```
explain_function -> project_prose -> synth -> evaluator comparison

exact=0  refused_explain=3202  refused_spec=260  refused_synth=185
         unchecked=21  wrong=0
```

The 260 spec refusals are dominated by bindings and sequences whose expressions
call functions the spec cannot type or synthesize:

```
`file_stem` binds `name` to `file_name(file)` and returns `name.split('.').next()…`
`leading_quote` binds `text` to `text.trim_start()`; binds `quote` to …
`join_command` binds `parts` to `vec![cmd.to_string()]`; then `parts.extend(…)`; returns …
```

The return conditional closed because it is self-contained: a literal value and
a comparison. Everything else needs a model of the surrounding code. More
sentence shapes will not fix that.

## Decision

1. **The spec gains types.** A bounded `Ty` (`I64`, `Bool`, `Str`, `String`,
   `Option<T>`, `Vec<T>`, `Path`) and a function signature
   `FnSig { name, params: Vec<Ty>, ret: Ty }`. Types come only from **declared
   source signatures**, never from inference or a model.
2. **A callee table is extracted from the file/workspace.** A call in a spec is
   admitted only when the identifier is a parameter or a callee with a declared
   signature. An unknown callee refuses by name; it is not guessed.
3. **`project_prose` carries expressions, not meanings.** `binds X to E` and
   `returns F` keep `E`/`F` verbatim. The spec's obligation is that every
   identifier in them is bound (a parameter, a prior binding, or a declared
   callee).
4. **`synth` emits typed bindings, calls, and returns.** The signature is the
   original function's (for `update`) or the declared callee's (for `add`). The
   synthesized body is checked by the original test and by the guarded LSP
   mutation; a body that does not compile or fails the test is a wrong.
5. **No borrow checker, no generics, no trait resolution.** A signature with a
   lifetime/generic/`impl Trait` refuses. This is a bounded adapter, not a Rust
   front end.

## First increment

Parse and synthesize the **single binding + return** shape:

```
`name` binds `x` to <expr> and returns <expr>
  -> pub fn name(params) -> Ty { let x = <expr>; <expr> }
```

with `<expr>` admitted only when every identifier is a parameter, the prior
binding, or a declared callee with a signature. Then a two-step sequence. The
round-trip gate is the measure: exact must rise from 0 with `wrong=0`.

## Measurement and falsifier

- Corpus: the production funnel (test functions, `cfg(test)` helpers, trait
  signatures, and duplicates excluded).
- Per row: explain → spec → synth → original test. `exact` means the generated
  body compiles and the original test passes; `wrong` means it compiles and
  fails or differs on the evaluator samples.
- Report exact/refused/wrong and the refusal class (`unknown callee`,
  `unsupported type`, `no signature`).
- **Falsifier:** if the typed model cannot raise exact above 0 on the 260 with
  `wrong=0`, record the boundary and stop widening the shape list. A larger
  exact count bought by loosening the check is not a result.

## Why this is the next step

The mission's two directions meet here. Prose → code needs the callee's
contract to write a call; code → prose already names the callee, so the
explanation is the specification only when the callee is typed. Without types,
the round trip is a restatement of literals — which is what the gate measured.
