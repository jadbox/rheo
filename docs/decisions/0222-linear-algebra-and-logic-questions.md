# 0222 — Complex questions: exact linear algebra and logic-riddle binders

**Status:** Accepted (2026-12-16, measured).
**Context:** Prompt-only complex questions previously fell to library passage
search: a linear system loaded a calculus book, a logic riddle was refused as
an absent event kind, and a word problem matched a book mention. A riddle's
declarative premises are also stripped as session soft facts by the service
unless the turn is preserved.

## Law

1. **One exact algebra core.** `rheo-math::linalg` owns rational matrix
   parsing/formatting, RREF, determinant, rank, inverse, transpose, product,
   and `solve` (`Unique`, `Underdetermined`, `Inconsistent`). Matrices are
   bounded at 8x8; a singular/inconsistent/non-linear prompt is a named
   refusal, an underdetermined query is `Unknown`, never an approximate or
   guessed value.
2. **One linear-algebra plug-in.** `plugin-linalg` is neutral over `rheo-math`
   and registered as the `linalg` pre-plugin through the existing plugin API
   (`calc`, `math-lp`, `linalg`, then actions). It handles direct matrix and
   equation prompts and a closed set of linear word-problem templates (cost
   total+difference, sum/difference two numbers, consecutive integers, age
   relation+total). Each premise sentence is cited as a prompt span; the
   electron answer is verified by substitution. The reader and service use the
   same plug-in; no second solver exists.
3. **One inquiry engine for riddles.** `rheo-reason::logic_question` binds:
   deductive prompts to facts over declared `corpora/packs/logic.rhl`; ordering
   prompts to `greater/2` facts over `corpora/packs/order.rhl` (transitivity);
   and knights/knaves prompts to finite truth-assignment enumeration (at most
   8 entities), checking every assertion and every speaker's own type. A
   prompt outside the forms falls through; an unproved question is a
   `Disconnect` naming the missing premise/divergence/contradiction.
4. **Prompt-only routing and parity.** The CLI routes recognised prompt-only
   riddles before library/document resolution and before spec resolution; the
   service preserves a recognised complex prompt from soft-fact stripping and
   delegates logic riddles to the same CLI projection; MCP uses the same ask
   path. Every accepted answer cites prompt clauses; no LLM is in the answer
   path.

## Measurement

- `crates/rheo-cli/tests/fixtures/complex/{questions,questions_holdout}.tsv`:
  **51 rows** (dev 31: 21 answered, 5 unknown, 5 refused; holdout 20: 16
  answered, 3 unknown, 1 refused) across linear algebra, word problems,
  deduction, ordering, knights/knaves, and calculator non-applicability.
- `crates/rheo-cli/tests/complex_questions.rs`: all 51 rows pass through CLI
  JSON and MCP `ask`; linear/word rows assert `plugin: linalg` and
  `kind: linear_algebra`; answered complex rows assert nonempty prompt spans.
- `crates/rheo-read/tests/linalg.rs`: 3 passed (direct answer/proof/span,
  named refusal/unknown, ordinary questions fall through).
- `crates/rheo-serve/tests/serve.rs::complex_questions_answer_through_the_openai_service`:
  representative linear, word, deduction, ordering, knights, and refusal turns
  answer through the OpenAI service.
- Unit gates: `rheo-math` linalg 5; `plugin-linalg` 5; `rheo-reason`
  logic_question 6; all targeted clippy clean.

## Falsifiers

- A matrix or equation answer lacks a span, prints a float for an exact
  rational, or answers an underdetermined/singular/inconsistent system.
- A non-linear or out-of-bounds prompt is answered instead of refused; a
  normal document question is hijacked into math or a riddle.
- A deductive answer is not proven by the declared pack or a fallacy is
  reported as yes; an ordering answer ignores transitivity, cycles, or an
  incomparable pair; a knights answer skips a statement or entity bound.
- Any surface (CLI, MCP, OpenAI service) gives a different status or refuses to
  route the same prompt because soft facts stripped its premises.
