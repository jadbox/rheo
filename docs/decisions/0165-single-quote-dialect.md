# 0165 — A quote is a dialect fact; an attested span is not re-lexed

**Status:** proposed. The failing case is measured; the design is a choice
between three, and the first is recommended.

## Context

```ts
declarations.push('font-style: italic;');
```

The TypeScript sentence is `then `declarations.push('font-style: italic;')``,
and the shared block law refuses it: `` `'font-style: italic;'` is not one
inserted value ``. `code_source::is_expression` reads the `'` through
`closes_char` (a one-character literal) and then `lifetime_at` (a Rust
lifetime), so the `;` inside the string terminates the expression. In
TypeScript and Python a single-quoted run is a string; in Rust `'a` is a
lifetime. The same bytes are two languages.

Today `is_expression` is language-neutral, so it cannot be right for both.

## The three candidates

1. **An attested span is not re-lexed (recommended).** The clause grammar's
   operands are fenced spans. When the *adapter's reader* wrote the span, the
   adapter already checked its syntax; the shared law should not re-validate
   it with the engine's Rust-shaped lexer. The reader marks the operand
   `form = "attested"` (the same `Effect.form` carrier as `flat`, `else_if`,
   `copied`), and `block_statement` skips `is_expression` for it. A *request*
   operand has no such form and is still validated, so prose still refuses.
   This uses the project's own provenance law: the reader attests syntax; the
   projector does not second-guess it.
2. **Thread a dialect through the lexer.** Add `Dialect { Rust, TypeScript,
   Python }` to `code_source` and `is_expression_in(dialect, text)`. Every
   shared call site needs a dialect, and the shared law then carries a
   language — the Cartesian split the project avoids. It is correct but
   viral.
3. **Mask single-quoted strings in each adapter before validation.** Local,
   but the masked text is not what the sentence says; the writer must restore
   the spelling, and a placeholder that survives a refusal leaks into a
   message.

## Recommendation

Candidate 1. It is one flag, one skip, and it matches the law that identity is
provenance: a span from the source is attributed, not re-parsed. The engine's
lexer keeps its Rust reading for text it must truly lex (a request, a claim).

## Falsifier

- `fontStyleRules` in `tmpagent/real-ts/syntaxHighlighter.ts` is exact.
- A request whose operand is prose still refuses by name.
- The Rust corpus (4236+ exact, 0 wrong) does not move.
- A reader that attests a malformed span would be a soundness hole: the
  adapter's own read must have validated it, and a shape it cannot read is a
  named refusal, not an attested span.

## Boundary

`Effect.form` is set by the reader; `block::block_statement` reads it; no
adapter learns a new law. The lexer is unchanged.
