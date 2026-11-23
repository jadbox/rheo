# 0111 — One counterfactual shape: hypothesis before or after the question

**Status:** Accepted (2026-11-23, measured).
**Context:** `0095` split only a leading hypothesis (`If X had not…, who…?`)
with a hard-coded interrogative word list, so `What if X didn't die, could Z?`
missed `could` and `Could Z … if X had not …?` never split at all.

## Law (`rheo-reason::whatif_shape`)

One grammar, shared by the reader and the CLI, replacing the two copies:

- **Closed-class cues are data** (`0068`): `what if`, `in a world where`,
  `suppose/supposing/assume/assuming/imagine`, `if`, `had`, `unless`,
  `without`. `unless`/`without` are inherently negative; the others are
  hypotheses only when the clause is negated (`not`, `never`, `n't`).
- **Clauses split at top-level `?` `;` `,`** outside double quotes. Roles are
  decided, not positions: the hypothesis is the first cue/negated clause, the
  question is a different clause that is interrogative (WH word or auxiliary)
  or ended in `?`. Either order works.
- **Trailing subordinate form** (`Could Z … if X had not …?`,
  `Could Z work without X?`) splits at ` if ` / ` unless ` / ` without ` /
  ` assuming ` when the leading clause is a question and the tail is negative.
- **Main questions are normalized to one `?`**, hypotheses to no terminal
  punctuation, so `what-if:` and `main:` stay tidy.
- **Positive conditionals are a different shape.** `positive_conditional`
  recognizes a condition the engine cannot retract (`Could X if Y died?`,
  `If it rains, who…?`) and the reader refuses with
  `only a negated hypothesis is checkable` instead of answering the inner
  question on the base ledger.
- **Auxiliary-initial prompts are yes/no** (`classify`),
  using the same auxiliary list: `did/does/do`, `is/are/was/were`,
  `can/could/would/should/might/may/must/will/shall`, `have/has/had`.

## Measurement

| check | result |
|---|---|
| `rheo-reason` `whatif_shape` unit tests | leading, trailing, modal, no-cue (`X did not die, could Z?`), positive-condition, plain question |
| `crates/rheo-read/tests/what_if.rs` gold (`tests/gold/what-if.tsv`) | **12/12**, changed 12, unsupported 0 |
| new Dune integration cases | `What if Duncan had not seen Alia, could Jessica see Alia?` and the trailing `Could Jessica see Alia if Duncan had not seen Alia?` retract `e_see_…`, answer, 16-hex certificate |
| same prompt, only witness retracted | `changed: true`, `after: unknown` |
| positive condition (`Could Jessica see Alia if Paul died?`) | `refused: … only a negated hypothesis … is checkable` |
| workspace suite | **447 tests**, strict-green |
| daily / agent trials | 25/25; 36/36 citations, 0 false confirmations |

## Boundary and falsifiers

- Only a negative hypothesis is a retraction. A positive condition refuses.
- A plain conditional with no negation and no `without`/`unless` is not a
  counterfactual and does not enter the branch.
- The branch still retracts attested rows and re-runs the main question; it
  does not invent an event.

**Falsifiers:** a positive condition is answered on the base ledger; a leading
`What if …? Who…?` pair picks its own hypothesis as the main question;
`could` is treated as an entity; the reader and the CLI split the same prompt
differently.

## Sources

- `src/whatif_shape.rs` (grammar, `positive_conditional`, `auxiliary_initial`).
- `crates/rheo-read/src/query/whatif.rs` (uses the shared splitter).
- `crates/rheo-read/src/query/mod.rs` (`positive_conditional` refusal,
  `auxiliary_initial` yes/no).
- `src/bin/rheo-llm/ask.rs` (`looks_counterfactual`, conditional routing).
- `crates/rheo-read/tests/what_if.rs` (`modal_and_trailing_counterfactuals_share_one_grammar`).
