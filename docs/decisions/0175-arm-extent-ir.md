# 0175 — An arm's extent is an IR relation, not a bracket

**Status:** **adopted** — but as a site-scoped bracket, not an IR change. The first task below was run: the `if/else` site is exact.

## The question

What relation lets the sentence state a guard arm's extent, so `add` (a flat
composed arm) reads and the two bodies that a bracket re-spells
(`print_json`, `run_scope_branch`) stay exact?

## Evidence

- `add` (`regex-syntax src/error.rs:182`) is refused at projection. Its then-arm
  is a *block* with three statements and no value tail:
  `{ let i = span.start.line - 1; push(span); sort(); }`.
  The sentence the Rust reader emits is flat:
  `when c, binds `i` to `…`; appends `span` to `self.by_line[i]`; then `sort()`;
  otherwise [then `push`; then `sort`]`.
- 0173's grammar rule (read the run from the following clauses): `add` 11/11,
  corpus **4303 → 4287** (lossy 16, inconclusive 18); narrowed to a `binds` head,
  **4291** (lossy 12, inconclusive 14). Falsified.
- 0174's marker (bracket a composed arm) was run with a trace: both moving arms
  are composed `binds` arms, so no text gate can exclude them. Dropped.
- This turn: the bracket applied **only at the plain-`if` call site** (the `else`
  chain excluded). `add` is still refused (its arm is built at the `if/else`
  call site), and both bodies go not-exact: corpus **4301, lossy 2,
  inconclusive 2**. So the site that fixes `add` is the site that moves
  `print_json` and `run_scope_branch`.
- `run_scope_branch`'s arm is a *block* in the source (`if let Some(path) = cert
  { let facts = …; … }`). A bracket should therefore be exact for it, yet it is
  lossy. The divergence is not visible in the first 220 characters of the
  normalized pair, so the writer's rendering differs further in — unnamed.

## Constraints

- Corpus `4303 / 0 / 0 / 0`; clean gate `4165 / 0`; no new not-exact.
- Losers 13, 14, 15, 0173 and 0174 are not retried as text rules.
- One grammar for every language; the adapters own spelling.

## Voices

### Carmack

The cheapest next step is not a shape, it is an index: `check_rust` prints no
first-divergence position (Python's `check_py` does). Print it for the two bodies
under the bracket. If the divergence is a *writer* rendering difference (an arm
tail, an `else if` collapse), fixing that writer makes the bracket exact and
`add` follows at no cost. If the divergence *is* the bracket, the text lever is
dead and the IR pays.

### Hiley

An arm is a block: statements and, optionally, a tail. `Block { stmts, tail }`
already exists in the IR; what is absent is a sentence form that says where the
arm ends. The bracket is one spelling of "this is an arm", but a spelling only
when the writer emits the same spelling. The relation to add is *extent*, not
*delimiter* — and extent may be carried by the reader's knowledge (it parsed the
source block), which is a fact the sentence must state, not a guess.

### Data

The claim "the lossy divergence is past 220 chars" is unsupported: the
instrument slices, it does not index. The claim "`add`'s arm is built at the
`if/else` site" follows from the site test (excluding that site left `add`
refused). Both are checkable and neither has been fully checked.

## Decision

**Instrument, then decide.** Add the first-divergence index to `check_rust`
(normalized bytes, like `check_py`'s `DIAG`), re-run the bracket at the
`if/else` site, and read the index for both bodies.

- If the divergence is the arm's rendering (a tail, a chain collapse), fix that
  writer law and re-measure the bracket.
- If the divergence is the bracket itself, adopt the IR relation: an arm states
  its extent (`Stmt::When { then: Vec<Stmt> }` already allows it; the sentence
  gains a form that marks the arm's statements, not its delimiters), and the
  writers spell it per language.

## Falsifier for adopting the bracket

`add` 11/11 byte-exact, `print_json` and `run_scope_branch` byte-exact, corpus
`4303 / 0 / 0 / 0`, clean gate `4165 / 0`, suite green.

## Tasks

- [ ] `check_rust`: print the first normalized divergence index (parity with
      `check_py`'s DIAG)
- [ ] re-apply the bracket at the `if/else` site, read the index for both bodies
- [ ] fix the writer law the index names, or adopt the IR extent form

## Sources

`crates/rheo-rust/src/code_prose.rs` (`bracket_guard_body`, its two call sites);
`crates/rheo-host/src/update.rs` (`check_rust`, `check_py`'s DIAG);
`docs/decisions/0173-guard-run.md`, `0174-arm-extent.md`; `log.md` losers 13–15;
`regex-syntax-0.8.10/src/error.rs:182`.
