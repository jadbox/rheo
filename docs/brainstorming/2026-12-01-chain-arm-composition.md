# 2026-12-01 — One chain arm is a clause list

## Question
Should the two reader laws that build an `if`/`else if` chain agree that an arm
is a clause list — a run arm one bracket, `; `-separated, cued by `else when` —
or keep two arm compositions and a guard law that owns the shape first?

## Evidence

Two laws build one clause and disagree on the same arm.

- `code_prose::if_chain_clause` → `chain_arm` → `then_chain`
  (`code_prose.rs:2611`): `format!("then \`{step}\`")`, `.join(", ")`, so a run
  arm is `` when `c`, then `A`, then `B` ``; `otherwise_chain` (2644) is the
  same join with the `otherwise` cue.
- `reader_seq::guarded_clause` (`reader_seq.rs:462`) and `if_else_clause`
  (478–482) bracket: `format!("when {} [{}]", …, clauses.join("; "))`, so the
  same arm is `` when `c` [then `A`; then `B`] ``.

`block_then_tail` brackets the comma form (`bracket_guard_body`, 1449) and
still refuses the chain: `return Err("else-if is not the shape")` at 2384.

The projector takes exactly one fenced span per flat arm (`sequence.rs:432-441`;
`branch_effects` → `fenced(then)`), while `split_clauses` inside a bracket
splits only on `; `. A `, then `-joined arm never splits: it survives as one
`stmt` whose text still carries backticks, and `synth_with` refuses `the body is
a sentence, not code` over `` `dst.push(kind)`, then `dst.push(…)` `` —
`aho-corasick` `nfa/contiguous.rs::write`, 655/655 exact before the else-if
change, refused after.

The cue already exists on both sides: `sequence.rs:255-302` reads
`when c [..]; else when d [..]; otherwise [..]` as one chain and marks
`form = "braced-chain"`; `synth_body.rs:1479` makes `Stmt::When { chained }`
(`block.rs:65-75`); `spec_rust.rs:1159-1175` writes `chained: true` as
`} else ` (`else if`) and a braced else as `} else {`. `spec.rs:31-34` already
names the answers: `flat`/`braced`/`else_if`, one field for one question.

Measured today: `/tmp/opencode/elif`'s `c` refused, corpus **4263 / 0**, `mask`
1/1 byte-exact.

## Constraints
- One law: the reader states the arm; the projector never splits a sentence to
  recover structure (`AGENTS.md` 16).
- No new IR: `Stmt::When.chained` and `Effect.form` already carry the relation.
- No per-language arm spelling in a reader; the writer owns `else if`/`elif`.
- The tail after a chain must not be dropped (`aho-corasick write`).
- Corpus 4263 / 0 and `refused_synth = 0` hold.

## Voices

### Carmack
Delete a join, not add a branch. One arm composition — the clause list the
bracketed arm already is. The `else when` cue is one token the projector already
reads, so the chain costs nothing new. A law that cannot state a shape returns
`None` and lets the chain law own it; do not reorder laws around it. Falsifier:
`c` still refuses, or `write` refuses again.

### Hiley
The whole is *a chain arm*, and the two laws project it differently: one as a
comma run, one as a block. A comma inside an arm replaces the relation (scope)
instead of preserving it; the bracket is that relation. `else when` and
`otherwise [when c [..]]` are two forms of one relation, and `chained` is its
shadow. Falsifier: a source's `else { if … }` comes back as `else if`.

### Data
A body that was byte-exact and is not is a regression with a name, not a
preference. The claim "one arm is a clause list" is checkable on three bodies
(`c`, `write`, `mask`) and refutable on the corpus. Before the refactor,
reproduce `write` and print the arm — the log says it is a run; the note should
not assume it. Falsifier: any corpus delta, or a `chained` arm with no `else`.

## Dialectic
All three agree the comma join loses and the bracket is the arm. They disagree
on ownership: Carmack wants `guard_chain` to decline, Hiley wants the cue
carried by `else when`, Data wants the `write` arm printed first. The evidence
settles it: `guard_chain` (`code_prose.rs:1223-1265`) accepts an arm only as one
`return`, breaks on a run, and claims the body anyway — so `if_chain_clause`
never sees the chain. The ordering is right; the decline is missing.

## Critique
Unexamined: that the chain needs two spellings at all. `if x { } else if y { }`
and `if x { } else { if y { } }` differ by a keyword, and the source's keyword is
the sentence's business. So this note adds no shape; it removes one and lets
`chained` carry the keyword. Also: `block_then_tail`'s else-if error stays only
as an unreachable assertion once the chain law answers first.

## Decision
**Accept one law.** An arm is a clause list; a run arm is one bracket with `; `
separators; the chain cue is `else when` on every arm after the first, closed by
`otherwise [..]`. `chained` is the relation the writer needs — no new IR field,
no per-language branch. Concretely: `if_chain_clause` emits
`when c1 [then `A`; then `B`]; else when c2 [then `C`]`; `guard_chain` returns
`None` on any chain; `block_then_tail` keeps the else-if error only as that
assertion; the chain's tail composes through `explain_with_tail` (2658).

## Tasks
- [ ] `chain_arm`: a multi-step arm is `[step; step]`; drop the comma joins.
- [ ] `if_chain_clause`: prefix each arm after the first with `else when`.
- [ ] `guard_chain`: `None`, not `Err`, on a chain shape.
- [ ] `write` tail: compose through `explain_with_tail`, not an early return.
- [ ] Fixtures: `elif` `c` byte-exact, `else2` 3/3, `mask` 1/1; gate:
      `aho-corasick` 655/655, corpus 4263 / 0, `refused_synth` 0.

## Falsifier
`elif` `c` still refused; `aho-corasick write` or `mask` off exact; corpus
4263 / 0 moves; or `else { if }` comes back as `else if`.

## Losers (kept)
- **Comma-joined run arms**: `synth_with` refuses `the body is a sentence, not code`.
- **An early return from the else-if branch**: fixed the fixture, cost
  `aho-corasick` 655 → 654 + 1 refused; it dropped the tail.
- **`guard_chain`-first ordering patched by dropping `multi`**: `mask` read 0
  bodies; two changes at once, reverted (`log.md`, 2026-12-01).

## Sources
`rheo-rust/src/code_prose.rs:1223-1265, 1449, 2169-2271, 2371-2384, 2611-2650`;
`rheo-rust/src/reader_seq.rs:415-490`; `rheo-rust/src/spec_rust.rs:1159-1175`;
`rheo-reason/src/{sequence.rs:255-302,432-441,469-505; block.rs:65-75; spec.rs:31-34;
synth_body.rs:1479}`; `log.md` 2026-12-01 (three entries); `tasks.md:56, 278`.
