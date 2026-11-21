# 2026-11-21 — Rust as a second book: training or schema probe?

## Question
Should the Rust book train the model on top of Dzogchen, or should it serve as a
second-book schema and ownership probe for the symbolic engine?

## Evidence

- `/home/jdunlap/Downloads/books/rust_book.pdf`, 670 pages, text layer, Rust
  1.65. Ownership rules at PDF p84; references and borrowing at pp97–105;
  lifetimes at p206.
- The engine is exact and CPU-only: 188 tests, no training loop, no weights, no
  optimizer. One 100k-fact program closes in about 0.96 s.
- The P1 model arm lost to the deterministic control: **15/63** atoms versus
  **53/63**, with 4/4 probes refused. The model is a proposer, not an authority.
- The current composition is **300 declared facts, 439 total, 3 canonical
  rules, 0 contradictions**, but the fixtures were hand-namespaced. There is no
  cross-book entity resolution.
- The fragment is function-free Datalog: constants, variables, rules, intervals,
  scopes, aliases. No arithmetic, no nested terms, no general lifetime
  constraint solver.

## Constraints

- No heavy training in the default path; the proof is the authority.
- One logic, one algebra; no second execution model.
- Every rule cites a source span; a missing premise refuses.
- Do not rebuild rustc; do not pretend a fragment is a compiler.
- Dzogchen and Rust stay separate discourses unless a shared relation is proven.

## Voices

### Carmack

Training is the wrong lever. A 670-page book is a test corpus, not a weight
update. The Rust compiler already exists and is the oracle; the useful product is
a small explanatory layer, not a borrow checker.

The smallest measurable thing: **10 ownership/borrowing rules, 8 snippets, rustc
as oracle**. If each new snippet needs a new rule, the schema is a lookup table;
stop. If 10 rules cover 8 snippets and 5 held-out snippets, the law compresses.

The engine can help a user by citing the rule behind an error, but it must not
claim to replace rustc. Multi-book composition is cheap at the engine level; the
cost is lowering Rust source into facts and keeping the schema honest.

### Hiley

A book is an explicate order of a practice. Training on its sentences produces a
shadow of the wording, not the law. The whole here is the ownership relation:
one owner, moves invalidate, aliasing is either one mutable or many immutable,
a reference cannot outlive its referent.

If the schema reduces that relation to a flat `borrowed` flag, it has replaced
the relation with a label. The representation must preserve the distinction.

Dzogchen and Rust are different wholes. One engine can hold both, but forcing
one law across them would be a category error. The difference is the point: a
world logic model is a family of lawful domains, not one blended text.

## Dialectic

They agree: no heavy training; the Rust book is a second domain; provenance and
proof are the product.

They disagree on scope. Carmack wants a narrow ownership fragment with rustc as
the external oracle. Hiley wants the relation modeled so the explanation is
lawful, not a restatement of an error code.

The evidence that settles it: a 10-rule/8-snippet probe. Measure rule
compression, exact agreement with rustc, citation support, and whether a
held-out snippet needs a new rule. If the rule count grows linearly, Carmack
wins and the probe stops. If the relation survives with few rules and a cited
explanation, Hiley wins and the domain can grow.

## Critique

Both voices can miss the lowering problem. The hard part is not the Datalog
closure; it is turning Rust source into facts without building a second
compiler. The first probe should lower snippets by hand. A real parser is a
later decision, only if the hand-lowered fragment proves useful.

## Decision

**Reject training on the Rust book for now.** Run a measured **Rust ownership
reference-complex probe** instead:

- 10 rules from the Rust Book, every rule citing `rust:p84`, `rust:p100`,
  `rust:p105`, or `rust:p206`;
- 8 hand-lowered snippets;
- rustc accept/reject as the oracle;
- 5 held-out snippets not used to author the rules;
- one composed Rust + Dzogchen program to test namespace isolation, not analogy.

Defer a Rust parser, lifetimes, traits, and generics until the probe shows rule
compression. Keep the model out of the default path.

## How the logic model helps a Rust user

- It explains **why** a snippet is rejected, with the exact rule and book
  section, instead of only an error code.
- It answers narrow questions (“can I take a mutable borrow here?”) with a
  proof or an honest refusal.
- It checks API designs against documented aliasing and move contracts.
- It teaches the law, not a memorized pattern.
- It does not replace rustc; it is a cited explanatory layer over a fragment.

## Tasks

- [ ] Author `tests/gold/rust-ownership.rhl`: 10 rules, 8 snippets, page-cited.
- [ ] Lower the snippets by hand to facts; no parser.
- [ ] Compare accept/reject with rustc; record exact agreement and refusals.
- [ ] Run 5 held-out snippets; measure rules per snippet.
- [ ] Compose Rust and Dzogchen in one complex; assert no predicate or constant
      collision and no cross-domain derivation.
- [ ] If compression holds, add one `--say` explanation for a borrow error.

## Falsifier

- A new snippet needs a new rule; no compression.
- The engine disagrees with rustc on an accepted or rejected snippet.
- A rule's citation does not state the rule.
- Composition creates a false cross-domain derivation.
- The “explanation” is only rustc's error text with a citation pasted on.

## Sources

- *The Rust Programming Language*, Klabnik and Nichols, Rust 1.65: ownership
  p84, borrowing pp97–105, lifetimes p206.
- `docs/whitepaper.md`; `docs/philosophy.md`; `docs/testing.md`.
- P1 model result and composition measurement in `tasks.md`.
