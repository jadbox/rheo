# Tasks — rheo-llm

**North star.** Generalized intelligence over Rust, code in general, and prose:
a feature request becomes a checked program; a body becomes its contract in
prose; a document's claims are judged as clauses with spans. Commander Data
reasoning to the essential function — not a pattern matcher, not an LLM in the
answer path.

**Motto.** One complex, two projections, one order, one ledger. Form, not
magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
`cargo clippy --workspace --all-targets` must both be clean before a commit.
Format by explicit `-p` crate list, never `cargo fmt --all`.

The ledgers are archived at
[`docs/archive/tasks-2026-11-29.md`](./docs/archive/tasks-2026-11-29.md)
and [`docs/archive/tasks-2026-11-30.md`](./docs/archive/tasks-2026-11-30.md)
(the completed plans, the form inventory, and the resolved decisions).

## Where we are (2026-11-30)

| surface | figure | note |
| --- | --- | --- |
| Rust corpus | **4012 fast · wrong 0 · refused_spec 0 · refused_explain 0 · lossy 0** | the gate runs the full set |
| Authored TS / published TS | **63/63** and **233/233 exact**, 0 refused | `scripts/scan-ts.py`, `scripts/scan-published-ts.sh` |
| External Rust read-back | 493/495 exact · 2 refused (last measured) | memchr 326/326, either 118/119, itoa 6/6, ryu 43/44 |
| Prose golds | holdout 46/46 · judgment **11/11, false_answers 0** · register **12/12** | separate files, strict under `RHEO_REQUIRE_INPUTS` |
| Optimizer | 5 laws; two fresh dogfood rewrites (guarded fold, search) | each gated by the crate's own tests |
| TS request door | constructs verify with `tsc`; signature types import as types | `tmpagent/inbox` 7/7 identical |
| TS reading | **21/21 explained, 21/21 identical** | `tmpagent/storefront`: class methods, async, generics |
| Dogfood | 23/23 byte-exact `check` across 14 packages | the dated record is in `log.md` |
| Construct path | verified in the target's crate; a rejected body is **reverted** | regression `crates/rheo-cli/tests/revert.rs` |
| Gate | ~40 s, 201 binaries | `scripts/test-parallel.sh` |

## Next work

1. **The remaining 16 `refused_synth`.** The dispatch class closed: a key is an
   identity (`S is K`), never a `==` comparison, and a dispatch matches the
   sentence's own scrutinee (`self.outcome()` included), with the key kind
   taken from the ground literal. What remains is an action match with a
   return and two flat-clause shapes. Each needs one measured law, not a patch;
   the log holds the attempts.
2. **Copy forms are stated, not guessed (done 2026-11-30).** `keeps each
   cloned note …` parses the cue out of the binder, carries it in `Transform`,
   emits `.cloned()`, and reads `.filter(…).cloned().collect()` back; `copied`
   likewise. A borrowed element into an owned `Vec<T>` with no stated form
   refuses by name (`Vec<T>` has no `FromIterator<&T>`). A `copied` filter with
   a pattern binder (`|&value|`) no longer doubles the `&`.
3. **Program items 3–9** below: the seam's last two rows, the translator's one
   refusal, the crate split, ergonomics (`tasks-erg.md`), and the tooling
   (`docs/plantools.md`, which follows ergonomics).
4. **External counterexamples** (`write_mantissa`, `vtable`, `macros`, bytes
   `drop`/`put`): the corpora are not local; re-run when they are.

Every body the reader accepts now round-trips; the only write-direction gap is
the 19 synthesise refusals above. Past statuses, decisions, and dated records
are in [`log.md`](./log.md).

## A name the tool prints is a name it accepts (2026-11-30)

The audit prints a TypeScript class method as `PriceCache.put`. Two defects
refused it: the selector's `is_function_name` rejected the dot, and the
rebuilder re-derived the range from the member's *slice*, which carries no
class, so the qualified name could not be rebuilt from it. The law: a
qualified name is one identifier with **one** separator style (`.`, or `::`),
and a slice a caller has already bounded **is** the function —
`rheo_ts::explain_slice` — so `check`, `refactor_ts`, and `optimize_ts_with`
resolve the printed name. A bare member name stays refused (the owner is what
makes it unambiguous).

**A repeated name is qualified by its owner (2026-11-30).** `function_names`
deduped by name, so a file with `impl Left { fn get }` and `impl Right { fn
get }` reported one function and **silently dropped a body** — the worst class
of loss. A name that occurs once stays bare (no caller moves); a name that
occurs more than once prints `Left.get`, and `function_slice` resolves the
member inside that owner's block. Rust now agrees with TypeScript, which
already qualifies class methods. Still open: Python's `code_py` dedups the
same way, and a *bare* member name still refuses without saying which
qualified name to use.

## One condition grammar: decision 0160 — the contract

The law is
[`docs/decisions/0160-condition-and-loop-grammar.md`](./docs/decisions/0160-condition-and-loop-grammar.md);
the six measured attempts and every loser are in [`log.md`](./log.md). The
contract: a body is a clause list with a value tail; a chain condition is one
grammar (code expression | prose comparison | pattern membership), normalized
once; a loop body uses the same clause producer and is flat only for one
append; the writer's form is part of the law — a bracketed chain or loop
re-reads to the same sentence.

## Compose/project closure — the self-corpus half is met (2026-11-30)

**Holding:** `refused_spec 0`, `refused_explain 0`, `lossy 0`, `wrong 0` over
3993 exact bodies. The last body (`ask_scope_branch`) closed with the
**nested-arm law**: a `match` in an arm keeps its expression position, so
`match_arms` declines the dispatch and the statement law restates the whole
match — spliced verbatim, sentence-stable. Attempt 1 (widen the projector to a
nested `dispatch` at any depth) was the loser: 3992 exact but `lossy 1`,
because the writer emits the nested match as a braced arm and the re-read
sentence gains a bracket. The external counterexamples remain below.

The invariant is one grammar, two directions:

```text
explain_sequence(body) = Some(sentence)  ⇒  project_prose(sentence) = Ok(spec)
```

Current counterexamples (external): `write_mantissa`, `vtable`, `macros`
(`not a single conditional`), bytes `drop`/`put` (`else-if`),
`advance_unchecked` (a comment inside a call), and the `unsafe { … }` writer
semicolon that leaves `s2d`/`s2f` not byte-exact. In the self-corpus: `print`
(a flat guard chain with unit `return`), `collect_fixes_from_spans` (a
`for each` whose plain body is a let-else plus a statement), and
`signature`/`body`/`bind_parameter` (a `match` value returned whole). The
uninitialized-declaration, labelled-loop, `matches!`, and wildcard-binding
laws closed `d2d`, `s2d`, `s2f`, `drop`, and the labelled memchr loop. The shapes are one or two rules, not per-function patches: a branch
with several statements needs one frame in the sentence and the same frame in
the writer (the loser below shows bracketing alone changes the source form),
and a `binds` value that is a Rust expression must be carried verbatim.

Acceptance: the corpus's `refused_spec` drops from 12 without an exact
regression and `wrong` stays 0; a corpus test asserts the implication above
for every composed sentence. Falsifier: a composer sentence that projects by
losing a clause, or a bracket that changes the source form.

This is a foundation invariant (the reader and writer must agree on the same
grammar), so it ranks above generation families and the remaining singleton
shapes. The `and` connective alone is a recorded loser; do not retry it
without the block-boundary rule.

**Loser: bracketing the branch in `block_then_tail` (2026-11-30).** Wrapping a
composed then/else body as `when c [ … ]` moved spec refusals 12 → 9, but the
Rust corpus dropped 3690 → 3620 exact and inconclusive rose 22 → 96. The
bracket changes the form the older law writes, so many bodies stop
round-tripping. Reverted. The closure needs the composer to emit the same
sequence the projector reads, not a different bracket around it.

**A final branch with no value chain is a statement (2026-11-30).** A
sequence ending in `if/else` was refused whenever the value-chain law
declined, so a unit body ending in a branch (`write_mantissa`) refused `not a
single conditional`. The value law keeps priority; when it declines, the block
is a statement and the clause grammar reads it. A bare block at statement
level is also a statement (`owned_drop_impl`). Measured: corpus **3768 → 3771**
exact, `refused_spec 0`, `wrong 0`; `ryu 1.0.20` **100 → 101/101**;
`bytes 1.11.1` **604 → 605/606** (1.12.1: 579 → 580/581); `rayon 1.11.0`
**1311 → 1312/1315**; prose holdout 46/46. The remaining `not a single
conditional` refusals are a block-shaped return value (`vtable`) and the
loop-body composer (`map_triples`); `put` is the else-if gap.

**Loser: else-if as a nested `otherwise` (2026-11-30).** Reading `else if` as
`otherwise [when …]` in `if_else_clause` closed `bytes::put` (**606/606**
explained) but dropped the corpus **3771 → 3696** (inconclusive 21 → 96); also
accepting a lone `if/else` body in `explain_sequence` reached **3668**. The
nested form re-emits `else { if … }`, not `else if`, so it is not the source
form — the same failure as the branch-bracket loser above. Reverted. The chain
needs the writer's **chain grammar to carry bracketed arms**: a run of
`when c [ … ]` closed by `otherwise [ … ]` must become one chained `When` list
(a `chained` flag), and the emitter collapses a sole chained arm to
`} else if`. That is the next foundation task, not a reader bracket.

**An imperative value chain (2026-11-30).** A request with no owner —
`returns `V` when `C`; otherwise `D`` — now projects (`expression_chain`
accepts an ownerless prefix) and renders (`render_prose` renders
`if_value`/`if_default`), so the request generates `if c { v } else { w }`.
Verified on a fresh crate (`pick`: `cargo check` 0, read back identical);
regression `crates/rheo-rust/tests/request_chain.rs`.

**The `action_verb` trace, and the loser (2026-11-30).** The bind effect's
value is `match verb { … } ``; then `return Ok(format!(…))`` — the *producer is
`bind_return`*, whose `clean` strips only the leading fence of a double-fenced
value, so the next `; then` clause is folded into the value and `restate_body`
refuses it as "not an expression". Declining that shape with a top-level `; `
test on the raw defs (fence-aware, before cleaning) reaches **4015 exact,
refused_synth 13**, but the sentence then falls to the sequence path, which
synthesizes a *wrong* body (`made.name = to_match_open`, body `true`) and sets
**`lossy 1`**. Reverted: a decline is not a fix when the next reading is wrong.
The next attempt must teach the sequence path the flat guard whose body is a
*bind run* (`when C, binds x to v; then …; binds y to w; …; otherwise D`), so
the clause separator survives the value's own fence.

## The program

Items 1–2 (reading authored code; refusals on published code) are done; their
records are in [`log.md`](./log.md). The live items follow, each with its
acceptance and falsifier. Do not start a later item to dodge a failing earlier
one.

| # | item | state |
| --- | --- | --- |
| 3 | The seam (a law → a template row) | 4 of 6 rows |
| 4 | Optimization (statement-sequence laws) | 5 laws |
| 5 | The translator (held-out sentences) | 40/41 |
| 6 | A prose plan is effects | phases 1–4 done |
| 7 | The crate split | phase 1 done |
| 8 | Ergonomics (`tasks-erg.md`): A, E, F, B, C, R | proposed; no workstream landed |
| 9 | Tooling (`docs/plantools.md`) | not started; needs item 8 (A1–A4, F1–F3, C1–C3, R1–R3) |

3. **The seam.** Acceptance: each law moves to a template row, so a language
   is two tables and two verbs. Falsifier: a second emitter (Python)
   reproduces the row without touching the shared IR.
   **Status:** **4 of 6 rows** — `render`, `dispatch` (`cd87b83`, both
   vocabularies in `acbb6fd`), `fold` (`e7bc87d`), and **value-return**
   (2026-11-29): `Body::ValueReturn { arms, default }` with a builder that reads
   `if_value`/`if_default`, a refusal in `from_body`, and one arm per emitter —
   Rust spells the `if`/`else` expression, TypeScript the early-return chain,
   Python refuses by name. Corpus 3512 → 3513; the earlier attempt failed
   because the row did not exist and the chain was routed to `Body::Guards`.
   Inline: predicate, mutation. Predicate is a *claim*, not a program, and may
   need no row at all.
4. **Optimization.** Laws are stated on the statement sequence and gated by the
   covering test. Acceptance: a third law with a measured real-file win; a law
   that never fires on real code is recorded as a loser.
   **Status:** **5 laws** (inline a returned binding; inline a single-use binding
   into the next condition; drop a dead write; fold an accumulator loop; inline
   an adjacent sole slot, field or one-argument call). The rewrite is a
   **line splice**, not a
   whole-body re-emission: a body with comments keeps every comment line, and
   only the code lines the law changes are replaced. The sole-field law is
   gated on ten crates — `itoa`, `dtoa`, `rand`, `ryu`, `rayon-core`, `roaring`,
   `memchr`, `oneshot`, `num-bigint`, `rayon` — each one rewrite, each own suite
   green. `adler2` is **0 rewritten, 13 unchanged**. The demo crate
   `tmpagent/opt-demo` rewrites a commented dead store and keeps the comment.
   Of 201 raw registry sites, 159 explain and project; coverage, not the
   recognizer, is the filter. The sole-field law's raw shape occurs in 258
   registry files.

   **The condition-binding law (2026-11-29).** A binding read once in the next
   `if`/`while` condition is the condition: `let inside = a > 0; if inside { 1 }
   else { 0 }` becomes `if a > 0 { 1 } else { 0 }`. The gate is the crate's own
   test suite; candidates without a test are refused. Measured on additional
   registry crates: `pxfm` 44 candidates, **13 rewritten**, 50 no-test, 151
   refused; `kurbo` 6 candidates, **1 rewritten**, 4 no-test, 37 refused;
   `tract-linalg` 5 candidates, **5 rewritten**, 5 no-test, 46 refused. All
   three suites stay green. `zerocopy`, `image`, and `safetensors` had no
   rewrite and are recorded as the no-candidate boundary. A fourth-crate
   attempt also returned 0: `smallvec` (`needs_move`), `bytes` (`owned_clone`)
   are **no-test**; `ryu` (`write_exponent3`), `bumpalo`
   (`round_mut_ptr_up_to_unchecked`), and `const_soft_float` (`floor`) are
   not a single conditional or lack a covering test. The covering test remains
   the dominant filter, not the recognizer.

   **The call-binding law (2026-11-30).** A binding read once in the next call
   is the call's argument: `let r = x.sqrt() / x; let drx = f_fmla(r, x, -rx);
   let h = f_fmla(r, rx, -1.0) + r * drx;` becomes `let h = f_fmla(r, rx,
   -1.0) + r * f_fmla(r, x, -rx);`. A later read, a self-reference, a mutable
   borrow, or a write to the name keeps the binding. Measured on `pxfm` 0.1.30:
   `src/pow.rs` `f_pow` has **4 call inlines** (plus 1 condition), and the
   crate's **233 tests pass**; `src/sin.rs` has 3 call inlines but no covering
   test, recorded as no-test. A second independent crate, `memchr` 2.7.6,
   rewrites **8 call sites** (`count` in the SSE2, AVX2, wasm SIMD, NEON, and
   generic backends; `find`/`rfind` in Rabin-Karp; `memmem::searcher::new`),
   with the suite at **141 + 24 tests passed, 0 failed**. A third independent
   crate, `base64` 0.22.1, rewrites **2 call sites** (`write::write` and a test
   helper), with **38 tests passed, 0 failed**; the production rewrite inlines
   `input_complete_chunks_len` into `cmp::min`.

   **The TypeScript boundary (2026-11-30).** `optimize_ts` now applies the
   source-text laws (`inline_returns`, `inline_condition_binding`,
   `inline_call_argument`, `inline_sole_field`, `drop_dead_stores`) to the
   function slice before the writer's print; a source rewrite is the candidate.
   Across `nanoid` (4 files), `tinyglobby` (4 src files), `pathe` (2 dist
   files), `reusify`, `fastq`, and the authored `report`/`ts-metrics`, the call
   law still rewrites **0**. The only candidate, `tinyglobby::getOptions`
   (source 1 called, print 1 called), is skipped because no test names it (the
   package test names `glob`). A fixture test (`draw`: `paint(w)` →
   `paint(width)`) proves the source path rewrites a covered binding. The
   authored packages whose tests *do* name their functions — `report`
   (`parseRow`) and `ts-metrics` (`percent`, `clamp`) — have **0 source-law
   candidates**; they are already canonical. No independent TypeScript
   call-site win is recorded; the law remains Rust-gated on
   `pxfm`/`memchr`/`base64`.

   **One predicate names the adapters (2026-11-30).** The CLI carried three
   extension lists that had already drifted: the optimize walker omitted `.py`
   while `map` and `rebuild` knew it. `rheo_code::code_reader` now owns
   `is_code_path` and `is_prose_path`; the CLI walks with those and `rebuild`
   dispatches on `language_of`. Measured: `simplify tmpagent/py` now names the
   two Python files and refuses each by contract ("optimize is declared for
   Rust only") instead of claiming the directory holds nothing; `map
   tmpagent/py` explains 5 of 9 (4 named refusals). Adding a language is one
   arm in the reader, not a list to update in four places. A single-file
   `audit`/`map`/`optimize` on a path outside the predicate now refuses "no
   code adapter" instead of falling through `language_of`'s Rust default.

   **The call law is gated on position, not on the last byte (2026-11-30).**
   Two soundness holes found by the TypeScript reach study are closed.
   `primary()` called a value primary when it merely ended in `)`, so
   `a ? b : f()` in `n.replace(…)` emitted `a ? b : f().replace(…)` and the
   member access bound to the false branch only; a top-level-operator scan now
   refuses that, and a value inside a call argument (a comma delimits it) keeps
   the bare form — the `base64` `cmp::min(len - …, max)` rewrite is unchanged.
   The read predicates now refuse a mutation site (`i--`, `++i`, `i += 1`):
   substituting `size | 0` there would write to a temporary. Falsifiers in
   `optimize::tests` (ternary member, binary member, mutating condition).
   Measured: the `tinyglobby::getOptions` miscompile is gone and the package
   reports **0 rewritten, 19 unchanged, 0 failed**; the Rust call-law test and
   its 233-test crate stay green.

   **Effect classes, first projection (2026-11-30).** `effect.rs` carries
   `EffectSet` (`pure` = empty), `Class` (`Unknown` absorbs), `Liveness`
   (`Live`/`Dead`/`Unknown`), and the `CalleeClass` seam. `drop_dead_calls`
   removes a statement that is one discarded call when the callee is pure; an
   unannotated call is kept. Adapters read the declaration: TypeScript
   `@pure` in the doc block, Rust `# Effects: pure`. Measured on two packages:
   `tmpagent/effects-cli` **1 rewritten** (`total`), second pass **0**,
   `node --test` 2/2, and the unannotated `noisy(3)` kept; `tmpagent/effects-rs`
   **1 rewritten**, its `cargo test` green. The class map is per file; a
   cross-file callee stays `Unknown`, and loop trips remain stated, not
   implemented.

   **The class map crosses files (2026-11-30).** A file reads its own
   declarations and, in TypeScript, names imported from a **relative** path;
   a bare import stays `Unknown`, and Rust remains local until a `use`
   resolver lands. A closed body with no call, member access, index,
   arithmetic, mutation, allocation, or async/exception operator is pure by
   construction. A name declared twice is `Unknown`. Measured: `tmpagent/effects-multi` removes both
   discarded `isPositive` calls in `countPositive` (**1 rewritten**, second
   pass **0**, `node --test` 2/2) while the arithmetic `double(x);` and the
   call-bearing `twice(x);` are **kept** — the boundary is in the same package.
   Pristine `pathe` stays **2 rewritten** (`join`, both dist variants) and
   `tinyglobby` **0**, suites 1 and 130 green. Inference adds no applied
   rewrite on those packages: no discarded call targets an inferred helper.
   The bounded-claim falsifier is a body whose comparison coerces and throws.
   The resolution falsifier is `tmpagent/effects-shadow`: `main.ts` imports
   `basename` from `node:path` (bare) while a local `basename` is pure; the
   discarded call is **kept** (**0 rewritten**), suite green. A same-name
   declaration in the package never authorizes an import the engine cannot
   see.

   **Liveness: a discarded value is dead (2026-11-30).** `let _ = f();` and
   `drop(f());` are removed when `f` is pure; the wildcard reads nothing, so
   the value is `Dead` by construction. A used binding (`let y = f();`) and an
   unannotated callee are kept; `drop(name);` is kept because a destructor may
   observe. Measured: `tmpagent/effects-discard` **1 rewritten** (the wildcard
   in `wildcard`), `used` and the `console.log` wildcard kept, `node --test`
   3/3; `tmpagent/effects-discard-rs` **2 rewritten** (`wildcard`, `dropped`),
   `kept` retains `drop(x);`, `cargo test` green. Boundary: a returned value
   whose type has an observable `Drop` is not modeled; the covering test is the
   oracle and that destructor is the falsifier.

   **Loop trips: repeat by class (2026-11-30).** `Class::IDEMPOTENT` joins
   `pure`; the adapter reads `@idempotent` and `# Effects: idempotent`.
   `collapse_loops` folds a literal numeric range (`for (let i = 0; i < 4;
   i++)`, `for _ in 0..4`) with one discarded call, loop-invariant arguments,
   and a pure or idempotent callee to one trip; a literal zero-trip loop is
   removed. An unproven bound, an index read, an observable or fallible callee,
   or a multi-statement body keeps the loop. Measured: `tmpagent/effects-loop`
   **2 rewritten** (`finite` collapses, `zero` removes), `observed` and
   `indexed` kept, `node --test` 4/4; `tmpagent/effects-loop-rs` **2
   rewritten**, `indexed` kept, `cargo test` green. Pristine `pathe` stays 2
   (`join`) and `tinyglobby` 0, suites 1 and 130 green: neither has a literal
   finite loop over an idempotent callee. Boundary: only literal numeric
   ranges and a one-call body; `..=` and a computed bound refuse.

   **A Rust `use` path proves a class (2026-11-30).** The crate map carries
   every declaration's class once; a file may use it only through an explicit
   `use crate::…`, `super::…`, or `self::…` path, and only when the name is
   declared once in the crate. A `std` or external path stays `Unknown`.
   Measured: `tmpagent/effects-use` removes `run`'s discarded
   `is_positive(x)` through `use crate::math::is_positive` (**1 rewritten**,
   `cargo test` 2/2) while `external`'s `use std::cmp::max` keeps
   `let _ = max(a, b);` even though the crate also declares a pure `max` —
   the path, not the name, is the proof. Boundary: glob imports and
   re-exports are not resolved; a name declared twice is `Unknown`.

   **A tail return runs after the existing laws (2026-11-30).** A body that is
   one terminated `return e;` is now read by stripping the keyword and reading
   `e` **after** every existing expression law has declined it, so no law is
   preempted (the earlier ordering fell 3743 → 3741; this ordering rises).
   A local item declaration is not an executable step: it may follow the tail,
   and it is restated as `then …`, never as `returns …`. Measured: corpus
   **3763 → 3766** exact, `refused_spec 0`, `wrong 0`; registry reading
   `rayon 1.11.0` **1284 → 1299 of 1315 explained** (refused 31 → 16), while
   `smallvec 1.15.1` stays **217/218** (its refusal is a statement arm with a
   loop, not a tail return). Boundary: `with_producer` still refuses — its
   local `impl` has a braced body and the `then` clause does not project; a
   block-shaped return value (`unsafe {…}`, `{ let … }`) refuses by name.

   **A declaration clause projects (2026-11-30).** `then `struct …``,
   `then `impl …`` and their siblings are declarations, so a return may be
   followed only by them; the projector accepts the run and the writer treats
   an item as a declaration statement. Measured: `rayon 1.11.0` reading
   **1299 → 1310 of 1315 explained**; `with_producer` now projects (it was the
   named refusal). Corpus **3766 → 3768**, `refused_spec 0`, `wrong 0`. The
   writer groups declarations before the tail, so `with_producer` is not
   byte-identical (order is a writer form); the five remaining rayon refusals
   are other shapes: an else-if chain, a binding body, two functions with more
   than one conditional, and a branch with no else.

   **A lone guard without a terminator is a body (2026-11-30).** An `if` with
   no `else` and no tail has type `()`: the arm's value cannot escape, so the
   arm need not end in `;`. `lone_guarded` drops that requirement, closing the
   `no else` refusal for `if i == PANIC { panic!("boom") }`. Measured:
   `rayon 1.11.0` reading **1310 → 1311 of 1315 explained**; corpus **3768**
   exact, `refused_spec 0`, `wrong 0`; prose holdout 46/46. Boundary: the
   writer emits the arm's terminator, so `check` reports `not identical` when
   the source omitted it (a writer form, 0146). Loser (measured): closing
   `map_triples` is not separable into one law. Accepting a lone loop body and
   a flat nested `for each` dropped the corpus **3768 → 3745**; adding
   bracketed loop bodies and a statement-position conversion for a loop's
   trailing value reached **3744** with `map_triples` byte-identical, and lost
   21 bodies. Causes, each a law of its own: `.append(…)` is read as an append
   but written `push`; `returns match …` inside a loop body is still emitted
   `return match` by the `explain_sequence` composer (statement position has a
   second projection there); a quoted block tail gains a `;`; a composed `if`
   arm stays unbracketed. Reverted. Prerequisite order: *statement position in
   both composers*, then *bracket a composed body*, then the loop fallback.

   **A read moves by position, not purity (2026-11-30).** A single-read binding
   may now carry a call when the header evaluates it exactly once at the
   binding's point: an `if`/`while` condition or a `for … of` iterable. A read
   behind `&&`, `||`, `??`, a ternary, or an arrow is lazy/deferred and keeps
   the binding, as does a read after an effectful earlier argument (the move
   would reorder). Falsifiers: short-circuit, deferred arrow, reordered call,
   plus the positive if/for-of. Measured on pristine `pathe`: `join` still
   rewrites in both dist variants; `relative` is now recognized (**1 guarded**)
   but no test names it, so the covering-test gate refuses it. `tinyglobby`
   stays **0 rewritten, 19 unchanged**. Suites green (1 and 130 tests). No new
   applied rewrite: the gate, not the law, is the binding constraint.

   **A directory verb dispatches by adapter (2026-11-30).** `simplify <dir>`
   carried a second, stale walker that collected `.rs` only and called the Rust
   optimizer, so a TypeScript project was refused as "holds no `.rs` file"
   while `optimize <dir>` handled it. There is now **one collector and one
   executor**: the verb delegates to `optimize_dir`, and `language_of` decides
   the adapter. Measured on the generated multi-module CLIs:
   `tmpagent/rheo-task-cli` **15 functions, 0 refused** (6 tasks, 2 stats,
   4 main, 2 store, 1 test), one prose doc consistent, exit 0;
   `tmpagent/rheo-report-cli` **9 functions, 0 refused**, 0 failed. Both suites
   stay green (`bun` 6/6 and 10/10). A Python file still refuses by name
   ("optimize is declared for Rust only"), which is honest: there is no Python
   optimizer yet.

   **Reach of the fold law (2026-11-29):** 827 matches in 827 files across
   `crates/` and `tmpagent/`, but **one distinct shape** (the same generated
   `lsp-client-*` fixture); `simplify` over `itoa` is 0 rewritten / 8 unchanged
   and over `adler2` 0 / 14 / 1 refused. The mapped and fallible folds are
   therefore **recorded losers**: no published body needs them.
   The earlier laws simplify a body the round trip *changed*; these crates
   round-trip exactly, so nothing is left to remove. The third law needed a real
   redundancy. Generic **single-use binding inlining** is not it: no published binding
   satisfies the lexical purity test, and inlining needs type, effect, and borrow
   facts the IR does not have. The sound narrow form is the **adjacent sole-field
   constructor**: one evaluation, one read, one shorthand field, same point.
   Falsifier: a changed evaluation order, an extra evaluation, or a second read.
5. **The translator.** Held-out sentences, closed lexicon, refusal by name.
   Acceptance: mapping rate rises with no wrong program.
   **Status:** **40/41** held-out sentences (`code_phrase_holdout`):
   the phrases above, the first-match law, the two-accumulator
   `smallest and largest` law, and the stated-empty average, all in Rust and
   TypeScript. Only the bare `average` refuses, because its empty case is not
   stated; the ratchet moved 30 → 40.
6. **A prose plan is effects, not a private type.**
   **Status:** phases 1–4 done (`3eb210b`: `Step` → effects; merge on the
   effect sequence; the `before` surface form and its block; one `mentions`
   predicate for the optimizer and the plan). Remaining: the falsifier — one
   predicate must serve both sides, and no new plan law may need its own test.

   `prose_plan::Step` carries
   `{place, items, span}` today and the merge law sits beside it. The plan must
   project into the one effect vocabulary, so the engine judges a plan the way
   it judges a body — the grocery merge and the optimizer are one algebra.

   **Shape.** Two effect kinds, no new engine:

   ```
   visit    Effect{kind: "visit",  subject: traveller,
                   relation: place, object: items,  span}
   before   Effect{kind: "before", subject: first visit,
                   relation: "before", object: second visit, span}
   ```

   A `before` is *declared* by the surface ("… before I …") and by the plan's
   own order. It is data, never inferred from adjacency, and it is the relation
   the IR cannot state today.

   **Law (one law, two consumers).** Two writes to one place merge into one
   when no step between them reads either write and no `before` edge crosses
   the pair. The dependency test is declared, and each clause names its
   blocker:

   - a step that mentions an item of either visit blocks; the refusal names it;
   - a step that *supplies* an item the second visit needs blocks (merging is
     unsound if the middle trip brings what the second purchase needs);
   - a `before` edge the merge would reorder blocks;
   - a non-trip step between them blocks — the read test is total only over a
     straight-line run of trips.

   Merging moves the separating travel after the merged visit. The rewrite is
   itself an effect on the plan, so the plan's diff is the ledger, not a
   sentence rewritten by hand.

   **The code side is the same law**, already landed: an adjacent
   `Mutate{Append}` on one collection is the plain-trip merge (nothing between,
   so nothing can observe the length), and a dead write is a write whose value
   no later step reads. The falsifier for the design is that both sides must be
   expressed by one predicate in `code_source`/the plan module — if the code
   law and the plan law need different tests, the abstraction is wrong.

   **Acceptance.** (a) `parse` produces a `Spec` of visit/before effects and the
   renderer reads it back with no text change; (b) `simplify` runs on the
   effect sequence and reproduces today's results plus one `before` case;
   (c) a plan whose merge is blocked refuses with the blocking step named;
   (d) `optimize` consumes the same predicate. **Falsifier:** a plan where the
   merge is unsound and the law allows it. **Refusal boundary:** a step outside
   the travel grammar refuses by name; an item the plan never spells is a
   mention and blocks conservatively.

   **Phases, each its own commit and each leaving the licence tests green:**

   1. project `Step` → `Effect` + `Spec` (no behaviour change; both paths read
      effects) — **done: `3eb210b`**;
   2. move the merge onto the effect sequence; `prose_plan` keeps only the
      surface grammar and the renderer — **done: the rewrite mutates visit
      objects in place, removes the second visit, and re-derives the chain;
      `steps()` now orders by the `before` chain, so a shuffled effect list
      reads the same plan**;
   3. add the `before` surface form and its block — **done: a `before` clause
      upgrades its chain edge from `next` to `before`, and the merge refuses
      to cross it; the item/place substring guess is replaced by the declared
      supplies relation (a middle trip blocks only when it brings an item a
      visit names)**;
   4. point the optimizer's dead-write law at the same predicate and delete the
      duplicate — **done: `code_source::mentions` is the one dependency test;
      `optimize::reads` and the plan's supplies check both call it, and its
      own test states the two shapes it serves**;
7. **The crate split** (below). Do not start until items 1–3 stop moving the
   IR; every phase is mechanical and must leave the corpus byte-identical.
   **Status:** **phase 1 done** — `spec_rust.rs` (1,998 lines) and `assemble`
   live in `crates/rheo-rust` / `crates/rheo-code`; the corpus gate moved to
   `crates/rheo-rust/tests/round_trip.rs`.

   **TS phase 0 done (2026-11-29):** `crates/rheo-ts` is the adapter's one public
   door (`pub use rheo_reason::code_ts::*`), every production caller names
   `rheo_ts::…` (`rheo-code`, `rheo-host`), and the two TS integration tests that
   lived in the engine (`render_join`, `ts_oracle`) moved to `rheo-ts/tests`.
   Corpus, authored and dist scans unchanged by the move — as phase 0 requires.

   **Adapter API declared (2026-11-29):** `rheo_reason::adapter` is the whole
   vocabulary an adapter may touch — `Stmt`/`Expr`, `place`, `block_statement`,
   `compound_update`, `is_expression`, `opens_regex`, `skip_regex`,
   `strip_block_comments`, the sentence constructors, `fence`/`flatten`/
   `split_outside_fences`, `Spec`/`Effect`/`project_prose`/`request_spec`, and the
   `Body` row vocabulary. Thirty items, seventeen promoted from `pub(crate)`.

   **TS phase 1 done (2026-11-29): `code_ts.rs` lives in `crates/rheo-ts`.** The
   order the inventory predicted held: `code_reader` (the dispatch, 88 lines) moved
   to `rheo-code` first — the layer that names adapters sits above them — and then
   `code_ts.rs` moved with no cycle, reaching the engine only through
   `rheo_reason::adapter`. `rheo-ts` gained the tree-sitter dependencies and
   edition 2024; the form ratchet reads the adapter from its own crate.

   Every digit unchanged: corpus 3514 fast, authored 58/63, dist 421/455 · 32 · 2,
   gate 48 s.

   **The boundary is a compiler check now (2026-11-29).** The ratchet was
   retargeted from "does not name `code_ts`" (vacuous once the module moved) to
   the real rule: an adapter may touch the engine only through
   `rheo_reason::adapter`. The Rust adapter obeyed it after one mechanical pass —
   `spec_rust` now reads `adapter` for fourteen items (`code_eval`, `code_mask`,
   `split_statements`, `SpannedTerm`, the spec helpers), so the API gained those
   and both adapters are covered by `adapters_touch_only_the_adapter_api`.

   Next: `code_prose` and `code_py` move on the same pattern. `code_prose` is the
   Rust *reader* and the largest remaining adapter body; its dependencies on
   `prose`, `reader_seq` and `block` must go through the API like the others.

8. **Ergonomics.** Land [`tasks-erg.md`](./tasks-erg.md) in its stated order:
   **A1–A4** (one request model and envelope), **E1–E4 + F1** (typed effect IR,
   providers, renderer table, value/state split), **F2–F5**, **E5–E7** (clock,
   counter, capability policy — the first real effects and the falsifier for
   the seam), **B1–B6 + A5–A10** (daily verbs, source targeting), **C1 + R1**
   (source session, backup, text edits), **R2–R4**, **C2–C4**, **E8**.
   Acceptance: each phase green under its own gate, with a fixture, a p95 and a
   falsifier; a phase without all three is not green. Falsifier: a verb that
   needs a second parser, or a target the one `Request` cannot name.
   **Status:** **proposed; no workstream landed.** The landed context
   (`17e9a64`, `8e4dca1`, `942d751`) improves B5/B6 exactness and completes no
   workstream. The page/effect seed is in (Rust roll server 3/3 live); the
   provider interface, renderer table, `clock`/`counter`, environment
   injection, source sessions, and the shared `Basis` are not.
9. **Tooling.** Implement the tooling proposal in `docs/plantools.md`.
   **Prerequisite:** item 8 — at minimum A1–A4 (request/envelope), F1–F3
   (document slots), C1–C3 (source session, backup, diff), and R1–R3 (source
   edits). Plantools reuses the shared `Request`/`Intent` and envelope, the
   `rheo-code::transform` IR, the fragment/document resolver, and the source
   apply path; it does not use the effect catalog. Its Phase 0 is that shared
   seam.
   **Status:** **not started; needs item 8.** The document is a follow-on
   design: re-read it when this item is worked, then (a) review it against the
   measured state and ergonomics, (b) add a `tasks.md` category that tracks it,
   (c) implement the plan with the usual gate. Do not let it displace items
   1–2.

## The surface (verbs) — opened 2026-11-29

A programmer says three things to a code tool: *check it*, *simplify it*, *tell me
about it*. The verbs must follow those promises, not the implementation.

| axis | verb | target | writes |
| --- | --- | --- | --- |
| probe | `check <file|dir>[:<fn>]` | file, directory, one function | no |
| action | `simplify <file|dir>` | file, directory | yes (backup + covering test) |
| report | `audit <file|dir>` | file, directory | no |

**Status (landed 2026-11-29):**

- `simplify <path>` is the action: a file runs the file-scope pass; a directory
  runs it per `.rs` file, sorted, and prints the totals. `simplify "<plan>"` (no
  path on disk) keeps the prose rewrite — the target decides, never the verb.
- aliases `clean up`, `reduce`, `tidy`, `compact` route to the same executor
  when a path exists.
- `rebuild` still works and prints `note: rebuild is now check <path>:<fn>`;
  `check <file>:<fn>` is the per-function probe (explain → project → synth →
  compare raw text).
- **Measured before the fix:** `simplify <file>` died in the travel grammar
  (`is not a travel step`), `clean up`/`reduce` classified as `Query` and
  refused, `compact` ran the dead-code audit, `check`/`optimize` rejected
  directories.

**Still to do:** `compact` currently has two meanings (this alias and the
dead-code audit); pick one and move the other to `audit --dead-code`. `optimize`
remains a Rust-only synonym; the action must reach TypeScript through the
package's test runner, not `cargo test`.

## The edit law (edit, not reprint) — opened 2026-11-29

The writer reprints: it rebuilds a body from the IR, so everything the IR does
not carry — comments, blank lines, spacing, line breaks — is lost. Measured: of
**2691 exact** bodies in rheo's own crates, **1** is byte-exact, and the
optimizer needed a bespoke comment-preserving splice to rewrite anything real.

**One law, two modes.** A rewrite is a *patch over spans*; a generation is a
*print of the IR*. The mode is chosen by provenance, not by a flag:

```text
spec from a source   every effect carries the span of the clause it came from
                     → the writer replaces only the spans whose text changed;
                       every unchanged span keeps its bytes and its comments
spec from a request  no spans (a feature sentence)
                     → the writer prints the whole body
```

**Consequences if the law holds:**

- `check` byte-exact becomes exactness by construction (no changed span → no
  edit), which retires the 1/2691 discrepancy instead of explaining it;
- the optimizer's splice stops being special code — it is the same patch with
  the dead-write span removed;
- `simplify` on a commented TypeScript file becomes possible without inventing
  formatting rules.

**First half — landed and measured.** The byte range on `Span` was not needed
for the property that matters first: `check` patches the source with the printed
body and asks whether anything changed, and a rewrite may not change bytes
without changing tokens. Measured: byte-exact went **1 → 956 → 2695 of 2695
exact** — every body the laws do not alter is written back as it stands, while
the printer's own text would have reflowed 2322 of them. What remains is the
changed-body case: an edit must be the *law's* diff, which the optimizer now does
by running the laws on the source. A span per clause is needed only for a
language whose laws are not line-local.

**Falsifier:** a body where a changed clause's span cannot be identified in the
source without re-parsing the prose — then the patch needs the writer's parse,
and the law is weaker than stated.

## The test loop (measured 2026-11-29)

The gate is ~50 s and 200+ test binaries; running it after every edit is what
made testing feel like the work. Three suites dominate it, all of them spawning
`cargo` inside their cases: `cli` 46 s, `live` 33 s, `code_apply` 26 s.

`scripts/check.sh` splits the loop by the risk of the change:

| tier | what it runs | warm time |
| --- | --- | --- |
| `fast` | library tests of the crates `git status` says you touched | **0.6 s** |
| `corpus` | the Rust round-trip corpus, `RHEO_FAST` | **1.3 s** |
| `gate` | the whole workspace in parallel (`test-parallel.sh`) | **48 s** |
| `all` | the three above | ~50 s |

Rule of thumb: `fast` on every edit, `corpus` after a reader/writer change,
`gate` before a commit. A change that only touches a template or a script needs
`fast` plus the one test it affects, not the gate.

**Next lever if the gate is still too slow:** merge the per-case cargo runs in
`optimize_contract` (three fixtures, three `cargo test`s) into one crate with one
run — the same treatment `build.rs` already uses for its cases.

## The form layer (opened 2026-11-29)

One question — *what shape did the source give this construct?* — was answered
by four carriers: `Stmt::When{braced}`, `Effect.object = "flat"`, the
`else`/`otherwise` clause word, and `Effect.declaration`. The brace-less branch
class was reverted five times because each attempt patched one carrier and
disturbed another through the shared clause.

**Landed:** `Effect.form` (one field, compiler pass over 79 sites); the value
chain records flat there instead of in `relation`; `When.braced` reads it; the
`object: "flat"` carrier is gone. Corpus and both scans unchanged at the
moment of migration (58/246/3431, wrong 0) — a refactor that moves nothing is
the goal.

**Landed 2026-11-29:** `tests/form_ratchet.rs` fails if a retired spelling
(`object: "flat"`, `object != "flat"`, `relation == "else"`) returns, or if
the guard stops reading `effect.form`.

**Remaining:**
1. fold `Effect.declaration` into `form` where it is form (`let`/`const`/`mut`
   are declaration words, arguably a different axis — decide, do not merge
   blindly);
2. the crate split — **phase 1 done:** `spec_rust.rs` (1,998 lines) lives in
   `crates/rheo-rust`, the engine no longer declares it, every caller reads
   `rheo_rust::…`, and the ten engine integration tests that compose through
   the emitter moved to `crates/rheo-rust/tests/` (including the corpus gate,
   `round_trip.rs`). `crates/rheo-code` holds `assemble` (both languages).
   Next phase: `rheo-ts` (the TypeScript adapter) on the same pattern, then
   `code_prose`/`code_py`.

## The adapter API (opened 2026-11-29)

`rheo_reason::adapter` is the vocabulary an adapter may touch, and
`adapters_touch_only_the_adapter_api` fails the build if an adapter reaches past
it. That is the boundary the seam needs: an engine refactor no longer costs one
edit per adapter.

**Open design question — the API can grow into a dumping ground.** Today it is
one flat re-export list of ~44 items, and the ratchet prevents reaching
*around* it but not *into* it: an adapter may use every item, including ones
meant for another role. The candidate structure is by role, not by module:

```text
adapter::span      Span and its text
adapter::body      Stmt/Expr, the row vocabulary, from_spec, signature
adapter::sentence  fence/flatten/split_outside_fences, the constructors
adapter::spec      Spec/Effect, project_prose, request_spec
adapter::eval      Value, evaluate          (only a test consumer today)
```

with the ratchet able to say "an adapter may use span, body and sentence, but
`spec` only to project" — which is the difference between a door and a lobby.
Not done: it is a naming exercise with no measured consumer yet, and the flat
list is honest about what is actually shared.

## The crate split

Target shape:

```
rheo-reason   IR (Effect/Spec/Stmt/Body), clause grammar, projector, laws
rheo-ts       parse + clause projection + emitter   (depends on rheo-reason)
rheo-rust     same
rheo-py       same
rheo-code     dispatch/audit/explain over the adapters (depends on all)
rheo-host     files, tests, splice gates (depends on rheo-code)
rheo-cli      verbs (depends on rheo-code)
```

**Precondition (blocks phase 1) — met.** The projector names no adapter. The
cut was not a file move; it was separating two verbs the engine had interleaved:

```
  spec.rs       projection      prose → Spec, and Spec → prose (render_prose)
  spec_rust.rs  emission        Spec → Body (shared from_spec) → Rust text,
                                plus the verbs that spell a body:
                                synth · synth_with · request_loop ·
                                update_request · lsp_request
```

`synth`, `synth_with`, `synth_inner`, `body_shaped`, `request_loop`,
`update_request`, `lsp_request` and `Update` moved to the emitter;
`project_prose`, `project_request`, `request_spec`, `render_prose`,
`normalize_mechanism` and `Generated` stay with the projector. Two sentence
laws left `spec_rust` in the other direction because they were never the
emitter's: `split_statements` and `clause_separator_outside_fences` now live in
`prose`. The call-site split is explicit — host, CLI, serve and every test ask
`spec_rust` for text and `spec` for a claim.

`tests/adapter_ratchet.rs` now asserts the count is **zero** in production code
and may never rise. The test module is excluded on purpose: a test of the
projector may compose through the emitter, because the split is about the
projection path, not about what a test may ask.

Phase 0 — freeze the surface. Write down every function `rheo-host` and
`rheo-cli` call on an adapter (`code_ts`, `code_prose`, `spec_rust`, `code_py`).
They are the contract; nothing else may leave the engine. Add
`crates/rheo-ts/src/lib.rs` as a re-export shim and switch callers to it.
Acceptance: corpus byte-identical, no import of `rheo_reason::code_ts` outside
the shim.

Phase 1 — move TypeScript. `code_ts.rs` and its tests move whole; the shim
keeps `pub use rheo_ts::*`. Acceptance: corpus identical, gate green, one
commit, no logic change.

Phase 2 — move Rust and Python. Same, one crate each, one commit each.

Phase 3 — `rheo-code`. Dispatch, audit, and explain across adapters move out of
`rheo-host`; host keeps files and splice gates.

Each phase is its own commit, and a phase that changes any corpus digit is
reverted rather than patched.

## `Body` is a second tree (corrected 2026-11-29)

An earlier note here claimed a guard with a statement body could not be
written back. That was wrong: `Block::to_body` maps a `Stmt::When` into
`Body::Sequence { stmts }`, and both emitters already print `Stmt::When`
(`spec_rust.rs:739`, `code_ts.rs:2859`). The `a statement block has no
state-step inverse` message is unreachable for `When` — it is gated by the
all-`Mutate` test.

What is real is the duplication. `Body` is a second tree over the same
statements: `Sequence` carries `Vec<Stmt>`, `Guards` carries value arms only,
and `While`, `Loop`, `Match` have block producers with no `Body` spelling.
The three dist bodies that refuse (`setByType`, `PromisifiedStore.resetAll`,
`stripLiteral`) fail in the writer path or at `block.rs:344` / `:566` — not on
a guard.

**Route.** Retire `Body` as the emitters' view, staged, each commit green:

1. extract `synth_body::from_spec_block(spec) -> Result<Block, String>` (no
   caller changes, no behaviour change);
2. re-point one emitter entry at a time (`spec_rust`, then `code_ts`, then
   `code_py`), asserting the gold set is unchanged at each step;
3. keep `Body` only where a language spells an *expression* — `Fold`,
   `ValueDispatch`, `Quote`, `Compute` — and delete the statement arms.

The statement writers are already `&[Stmt]`-shaped (`rust_sequence`,
`ts_sequence_with_tail`), which is what makes this cheap.

## Task tracking

Every program item carries a **Status:** line, updated in the same commit as
the work it describes. A status names a measured figure and its corpus;
"in progress" without a number is not a status. When an item opens a new
track (a proposal, a migration, a corpus), it gets its own `##` section here
and its own status line, so this list stays the single index of what moves.

## Open defects (named, not fixed)

- **The LSP index budget is wall-clock.** `RHEO_LSP_READY_MS` (default 20 s)
  bounds the wait for `cachePriming` to settle; a cold graph on a loaded machine
  can exceed it, and three `rheo-cli` tests then fail although each passes
  alone. The refusal now names the knob. Run the gate with a raised budget when
  other work is building on the same machine.


- `stripLiteral` (strip-literal) refuses: two bindings before an accumulator
  loop; the emitter reads the first bind as the seed, so the prelude needs a
  typed binding before the row can land.
- `stripLiteralFromToken` refuses: a clause sequence dump.
- An expression-bodied arrow and a ternary chain keep the writer's form, not
  the source's; the clause grammar has no spelling for either.
- `let`/`const` and loop-versus-fold are translation choices, not misses.
- `format64` (ryu) — a destructuring binding the clause grammar does not name.
- `format32` (ryu) — a long mixed shape; the reader declines at
  `else-if is not the shape` after a partial `block_then_tail` sentence.
- `d2d`/`s2d`/`s2f` (ryu) — the clause grammar inside a braced arm.

## Log

Moved to [`log.md`](./log.md). Entries are appended there; `tasks.md` stays the
index of what moves.
