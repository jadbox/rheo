# Tasks — rheo-llm

> **Keep this file under 300 lines.** It is an index, not a ledger: the state
> table, the next work, the live laws, one acceptance and one status line per
> program item, and the open defects. Any dated record, measurement narrative,
> attempt or loser goes to [`log.md`](./log.md); anything finished and settled
> goes to the current `docs/archive/tasks-YYYY-MM-DD.md`. When a section grows,
> move its history out rather than adding a subsection.

**North star.** Generalized intelligence over Rust, code in general, and prose:
a feature request becomes a checked program; a body becomes its contract in
prose; a document's claims are judged as clauses with spans. Commander Data
reasoning to the essential function — not a pattern matcher, not an LLM in the
answer path.

**Motto.** One complex, two projections, one order, one ledger. Form, not
magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the
package list, plus `cargo clippy --workspace --all-targets`, clean before a
commit. Format by explicit `-p` crate list, never `cargo fmt --all`. Run the
gate without `CARGO_TARGET_DIR` (the script scrubs it) and with a raised
`RHEO_LSP_READY_MS` when the machine is busy — see [`docs/testing.md`](./docs/testing.md).

Archives: [`docs/archive/tasks-2026-11-29.md`](./docs/archive/tasks-2026-11-29.md),
[`docs/archive/tasks-2026-11-30.md`](./docs/archive/tasks-2026-11-30.md). Every
dated record, attempt, loser and status narrative lives in
[`log.md`](./log.md), including three "Moved from tasks.md" blocks.

## Where we are (2026-11-30)

| surface | figure | note |
| --- | --- | --- |
| Rust corpus | **4042 · refused_synth 9 · refused_spec 0 · refused_explain 0 · lossy 0 · differs 0 · wrong 0** | working tree; a clean checkout of HEAD measures **3905** — the gap is the untracked probability crate, not a regression |
| Authored / published TS | **63/63** and **233/233 exact**, 0 refused | `scripts/scan-ts.py`, `scripts/scan-published-ts.sh` |
| External Rust read-back | 493/495 exact · 2 refused | itoa lib.rs spot check: 7/8, `format` is the `unsafe {…}` arm |
| Prose golds | holdout 46/46 · judgment **11/11, false_answers 0** · register **12/12** | strict under `RHEO_REQUIRE_INPUTS` |
| Optimizer | Rust 5 laws · TS 3 fire on a covered package | each rewrite gated by the crate's own tests |
| TS reading | **21/21 explained, 21/21 identical**; nanoid **20/20**, tinyglobby **20/20** | class methods, async, generics, `+=`, terminated calls |
| Python reading | **3/3 + 3/3 explained** (values, owner names) | no `check`/`optimize` adapter yet |
| Reading the workspace | **3763/3763 explained, 0 refused** (23 crates) | `audit crates/*/src` |
| Names | a printed name resolves for `check`/`optimize`/`edit` | repeated names print `Left.get` |
| Dogfood crates | `storefront` (TS), `session-store`, `rate-limit`, `rate-limit-ts`, `unit`, `unit-ts`, `opt-real` | each with its own tests; the log holds the findings |
| Construct path | verified in the target's crate; a rejected body is reverted | `crates/rheo-cli/tests/revert.rs` |
| Gate | ~40 s, 201 binaries | `scripts/test-parallel.sh` |

## Next work

1. **The remaining 9 `refused_synth`.** The backtick class closed:
   `refuse_code_query`, `emit_verdict`, and `owner_only` are `identical`, and
   the leak gate was never the defect — a `{` in a macro argument was read as a
   block brace. Four rows left are harness artifacts (struct literals, closures
   picked up as functions); the rest are a guard arm that is a loop, and
   `interval`'s guard swallowing its tail. Two attempts are measured losers
   (log): bracketing a control-block arm and promoting the step law to nested
   bodies.
2. **Names and the missing Python verbs.** The owner law is in both adapters;
   open: a *bare* member name refuses without naming its qualified form, one
   refusal still says "optimize is declared for Rust only" while TypeScript
   works, and Python has no `check`/`optimize` path at all.
3. **Program items 3–10** below: the seam, the translator, the crate split,
   ergonomics (`tasks-erg.md`), the tooling that follows it, and the prose half.
4. **External counterexamples** (`write_mantissa`, `vtable`, `macros`, bytes
   `drop`/`put`): the corpora are not local; re-run when they are.
5. **Zero warnings.** `cargo clippy --workspace --all-targets` reports **69**
   (15 needless borrow, 8 unneeded `return`, 7 collapsible `if`, 3
   `useless format!`, 3 `?`-able blocks, 2 complex types, 2 items after a test
   module, …) plus rustc's dead code and unused deps (`ternary`, `reduction`,
   `tree-sitter*` in `rheo-ts`, `project_request`, `keyword`). Acceptance: 0
   warnings on that command and on `cargo build --workspace`, with the corpus
   digit and every guardrail unchanged; a removal is proved dead by
   `--all-targets`, never by eye.

## Laws that are live contracts

- **One condition grammar** — decision
  [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a
  clause list with a value tail; a condition is one grammar (code expression |
  prose comparison | pattern membership), normalized once; the writer's form is
  part of the law — a bracketed chain or loop must re-read to the same sentence.
- **A name the tool prints is a name it accepts.** One identifier with one
  separator style (`.`, or `::`); a slice a caller has already bounded *is* the
  function (`rheo_ts::explain_slice`); a repeated name is qualified by its owner
  (`Left.get`), because a bare duplicate would silently drop a body.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the
  form; an owned collect with no stated form refuses by name (`Vec<T>` has no
  `FromIterator<&T>`).
- **A branch's scope is stated, not inferred.** A composed run that ends in an
  exit (a returned value or a `return` statement) is bracketed, because spliced
  flat it would be read as the outer sequence's tail; the bracket is both the
  reader's form and the writer's, and one scan (`split_clauses`) decides where a
  clause ends.
- **A decline is not a fix when the next reading is wrong.** A shape the reader
  hands to another law must round-trip there, or stay refused.

## The program

Items 1–2 (reading authored code; refusals on published code) are done; their
records are in [`log.md`](./log.md). The live items follow, each with its
acceptance and falsifier. Do not start a later item to dodge a failing earlier
one.

| # | item | state |
| --- | --- | --- |
| 3 | The seam (a law → a template row) | 4 of 6 rows |
| 4 | Optimization (statement-sequence laws) | 5 Rust laws, 3 fire in TS |
| 5 | The translator (held-out sentences) | 40/41 |
| 6 | A prose plan is effects | phases 1–4 done; falsifier open |
| 7 | The crate split | phase 1 done |
| 8 | Ergonomics (`tasks-erg.md`): A, E, F, B, C, R | proposed; no workstream landed |
| 9 | Tooling (`docs/plantools.md`) | not started; needs item 8 (A1–A4, F1–F3, C1–C3, R1–R3) |
| 10 | The prose half (one grammar, judged) | numeric shapes only; no document is a `Spec` |

3. **The seam.** Acceptance: each law moves to a template row, so a language is
   two tables and two verbs. Falsifier: a second emitter (Python) reproduces the
   row without touching the shared IR.
   **Status: 4 of 6 rows** — `render`, `dispatch`, `fold`, `value-return`.
   Remaining: **predicate** (a claim, not a program; may need no row) and
   **mutation**, which is still inline.
4. **Optimization.** Laws are stated on the statement sequence and gated by the
   covering test. Acceptance: a law with a measured real-file win; a law that
   never fires on real code is recorded as a loser. The rewrite is a **line
   splice**, never a whole-body re-emission, so comments survive.
   **Status: five laws** (inline a returned binding, in both spellings; inline a
   single-use binding into the next condition; drop a dead write; fold an
   accumulator; inline an adjacent sole slot/field/call), each gated on ten
   registry crates; the effect-class laws (pure/idempotent callee, liveness,
   loop collapse) add four on Rust and TypeScript. Next lever: a published TS
   call-site win — the covering-test gate, not the recognizer, is the filter.
5. **The translator.** Held-out sentences, closed lexicon, refusal by name.
   Acceptance: mapping rate rises with no wrong program.
   **Status: 40/41** (`code_phrase_holdout`); only a bare `average` refuses,
   because its empty case is not stated.
6. **A prose plan is effects, not a private type.** The merge law runs on the
   effect sequence; `before` is declared, never inferred; the optimizer's
   dead-write law and the plan's supplies check share one predicate
   (`code_source::mentions`).
   **Status: phases 1–4 done.** Remaining: the falsifier — one predicate serves
   both sides, and no new plan law gets its own test. Falsifier of the design: a
   plan whose merge is unsound and the law allows it.
7. **The crate split.** Target: `rheo-reason` (IR, grammar, projector, laws),
   `rheo-rust`/`rheo-ts`/`rheo-py` (parse, project, emit), `rheo-code`
   (dispatch/audit/explain), `rheo-host` (files, tests, splice gates),
   `rheo-cli` (verbs). An adapter reaches the engine only through
   `rheo_reason::adapter`, and `tests/adapter_ratchet.rs` holds the count at
   zero. Acceptance per phase: every corpus digit identical, one commit, no
   logic change.
   **Status: phase 1 done** (`spec_rust` and `assemble` out; corpus gate in
   `crates/rheo-rust/tests/round_trip.rs`). Next: `code_prose` and `code_py`.
8. **Ergonomics.** Land [`tasks-erg.md`](./tasks-erg.md) in its stated order:
   **A1–A4** (one request model and envelope), **E1–E4 + F1** (typed effect IR,
   providers, renderer table, value/state split), **F2–F5**, **E5–E7** (clock,
   counter, capability policy — the first real effects and the seam's
   falsifier), **B1–B6 + A5–A10** (daily verbs, source targeting), **C1 + R1**
   (source session, backup, text edits), **R2–R4**, **C2–C4**, **E8**.
   Acceptance: each phase green under its own gate, with a fixture, a p95 and a
   falsifier; a phase without all three is not green. Falsifier: a verb that
   needs a second parser, or a target the one `Request` cannot name.
   **Status: proposed; no workstream landed.** The page/effect seed is in (Rust
   roll server 3/3 live); the provider interface, renderer table,
   `clock`/`counter`, environment injection, source sessions, and the shared
   `Basis` are not.
9. **Tooling.** Implement the tooling proposal in `docs/plantools.md`.
   **Prerequisite:** item 8 — at minimum A1–A4, F1–F3, C1–C3, R1–R3. Plantools
   reuses the shared `Request`/`Intent` and envelope, the `rheo-code::transform`
   IR, the fragment/document resolver, and the source apply path; it does not use
   the effect catalog, and its Phase 0 is that shared seam.
   **Status: not started; needs item 8.** Re-read the document when it is
   worked, review it against the measured state, then implement with the usual
   gate. Do not let it displace items 1–2.
10. **The prose half: one grammar, judged.** A body is read into clauses with
   spans; a document must be too. A claim is `(subject, relation, object, span)`
   in the same `Spec`/`Effect` the code path already uses — no second extractor,
   no English word tables. Acceptance: **(a)** every read claim is an effect
   with a span, and `claim → Spec → sentence` is byte-stable on 40 documents;
   **(b)** a gold document set (30 docs: 15 with seeded numerical or
   definitional contradictions, 15 consistent) gives `wrong 0` — every finding
   carries a checkable proof — with recall ≥ 0.9 on the seeded ones; **(c)** a
   bracketed annotation is a slot, so `20/20 (1.00)` is a claim, not a skip;
   **(d)** doc-vs-code: a claim about a function is checked against its body and
   either agrees or names the counter-clause; **(e)** a second surface (Python
   docstrings, a translated document) reads or refuses by name — no silent
   English-only branch. Falsifier: a finding a reader cannot check, or a claim
   that projects back to a different sentence.
   **Status: numbers only.** README 1 → 15 claims, 0 contradictions over 252
   documents, but no document is a `Spec` yet and there is no gold document set;
   (a)–(e) are open.

## The surface (verbs)

A programmer says three things to a code tool: *check it*, *simplify it*, *tell
me about it*. The verbs follow those promises, not the implementation.

| axis | verb | target | writes |
| --- | --- | --- | --- |
| probe | `check <file\|dir>[:<fn>]` | file, directory, one function | no |
| action | `simplify <file\|dir>` | file, directory | yes (backup + covering test) |
| report | `audit <file\|dir>` | file, directory | no |

**Still to do:** `compact` has two meanings (alias, dead-code audit) — keep one
and move the other to `audit --dead-code`; and the Python `optimize` refusal must
name which adapters have one, not "Rust only".

## The edit law (edit, not reprint)

A rewrite is a *patch over spans*; a generation is a *print of the IR*. The mode
comes from provenance: a spec from a source carries spans, so only the changed
spans are replaced and every unchanged byte (comment, spacing) survives; a spec
from a request prints the whole body. **Falsifier:** a body where a changed
clause's span cannot be found in the source without re-parsing the prose.
Remaining: a changed body in a language whose laws are not line-local.

## The form layer

One carrier, `Effect.form`; `tests/form_ratchet.rs` fails if a retired spelling
returns. Open: is `Effect.declaration` (`let`/`const`/`mut`) the same axis? Decide.

## The adapter API

`rheo_reason::adapter` is the one door, and `adapters_touch_only_the_adapter_api`
holds it. It is flat, so the ratchet stops reaching *around* the door, not
*into* it. Candidate: split by role (`span`, `body`, `sentence`, `spec`, `eval`)
so it can say "may project, not compose". Not done: no measured consumer yet.

## `Body` is a second tree

`Body` duplicates the statement tree. Route, each commit green: extract
`synth_body::from_spec_block`, re-point one emitter at a time (`spec_rust`, then
`code_ts`, then `code_py`) with the gold set unchanged, then keep `Body` only for
an *expression* row (`Fold`, `ValueDispatch`, `Quote`, `Compute`). The statement
writers are already `&[Stmt]`-shaped, which is what makes this cheap.

## Task tracking

Every program item carries a **Status:** line, updated in the same commit as the
work it describes. A status names a measured figure and its corpus; "in
progress" without a number is not a status. A new track (a proposal, a
migration, a corpus) gets its own `##` section and status line, so this list
stays the single index of what moves.

## Open defects (named, not fixed)

- **The LSP index budget is wall-clock.** `RHEO_LSP_READY_MS` (20 s default)
  bounds the wait for `cachePriming`; a cold graph on a loaded machine exceeds
  it. The refusal names the knob.
- **The tail form of a returned binding** (fixed 2026-11-30): `inline_returns`
  required `let x = v; return x;`, so the modern idiom `let x = v; x` was
  "already canonical". Both spellings are one law now.
- **A value chain of expressions renders** (fixed 2026-11-30): the claim render
  knew `if_value`/`if_default` but not the chain law's `arm`/`otherwise`, so
  `returns \`limit - used\` when \`used < limit\`; otherwise \`0\`` refused with
  "no action to render". One sentence, two producers.
- **A generated two-parameter test can be unsigned** (fixed 2026-11-30): the
  derived sample took `-7` for a `u32` and the verifier ran a plain
  `cargo check`, which does not compile `#[cfg(test)]`. The verifier now runs
  `cargo check --tests`.
- **A nested terminated call is stated as a value** (round trip green). Inside a
  loop or guard body, `out.push(x);` still reads "returns `out.push(x)`" — the
  enclosing law owns that scope, and promoting it cost 2 exact and 2 lossy
  bodies. The sentence is semantically wrong even though the round trip is
  measured exact; the function's own body is fixed.
- **The prose audit still refuses the parenthesised golds.** `audit README.md`
  reads **15 claims** (was 1) with 19 skipped, and the cap is a stated one: a
  sentence carrying `(`, `)`, `=`, `[`, `^`, `~` is rejected as non-prose, so
  `20/20 (1.00)` and the `46/46` row are never read. Relaxing that filter means
  reading equations; not done.
- **Compound place updates keep their spelling** (fixed 2026-11-30): `t += v`
  and `t = t + v` were one sentence (`sets t to t + v`) and the writer
  normalised both to `+=`, so a `=` source lost. A compound update on a place
  is now its own clause (`adds v to t`) with a relation per operator (`Add`,
  `Subtract`, `Multiply`, `Divide`); an operator outside those four is restated
  whole. `adapter::compound_update` no longer decides the emitted form.
- **A bare member name is refused without a hint.** `check file.ts:put` while
  `PriceCache.put` exists says "not a function"; the refusal should name the
  qualified form it can see.
- **Two miss messages for one miss.** `check` and `optimize` phrase the same
  unknown name differently; `optimize` also says "Rust only" while TypeScript
  works, and that a TS optimize needs a `package.json` is unstated.
- **Python has no `check`/`optimize`.** `explain` reads it; the write path and
  the name selector refuse by contract. Its reader now handles a plain value
  return (`return value`, `return 1`) and owner-qualified methods; the sharp
  shapes still refuse by name (`a conditional needs a returned tail`, `a
  multi-statement loop body is not the shape`).
- `stripLiteral` refuses: two bindings before an accumulator loop; the emitter
  reads the first bind as the seed.
- `stripLiteralFromToken` refuses: a clause sequence dump.
- An expression-bodied arrow and a ternary chain keep the writer's form, not the
  source's; the clause grammar has no spelling for either.
- `let`/`const` and loop-versus-fold are translation choices, not misses — which
  is why a hand-written TS accumulator loop reports `not identical`.
- `format64` (ryu) — a destructuring binding the clause grammar does not name.
- `format32` (ryu) — declines at `else-if is not the shape` after a partial
  `block_then_tail` sentence.
- `d2d`/`s2d`/`s2f` (ryu) — the clause grammar inside a braced arm.

## Log

Moved to [`log.md`](./log.md). Entries are appended there; `tasks.md` stays the
index of what moves.
