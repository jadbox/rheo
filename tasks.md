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

The previous ledger is archived at
[`docs/archive/tasks-2026-11-29.md`](./docs/archive/tasks-2026-11-29.md).

## Where the fragment stands (measured 2026-11-29)

| surface | figure | note |
| --- | --- | --- |
| Authored TS (authored corpus) | 58/63 exact · 58 token-equal · 0 refused | `scripts/scan-ts.py` |
| Published TS dist scan | 414/455 exact · 30 not exact · 11 refused | 20 files; methods counted. Function-only slice: 248/274 · 17 · 9 (`scripts/ts_scan3.py`) |
| Rust corpus | 3438 full / 3433 fast · wrong 0 | `RHEO_REQUIRE_INPUTS=1` |
| Gate | 36 s, 211 binaries | `scripts/test-parallel.sh` |
| Optimizer | 2 laws, both dogfooded | inline a returned binding; drop a dead write |
| Prose plan merge | merge + named blocker | `rheo ask "simplify …"` |
| Translator | 30/40 held-out sentences | `docs/decisions/0155` |
| Dogfood packages | nanoid · tinyglobby · pathe · cookie · escape-html (TS), itoa · adler2 (Rust) | read + write on all; optimize gated by each suite |

## The program

Ordered. Each item states its acceptance and its falsifier. Do not start a
later item to dodge a failing earlier one.

1. **Reading authored code.** Exactness on `tmpagent/*/src` is the falsifier;
   token equality is the honest floor (comments and blank lines cannot
   round-trip). Acceptance: no form class regresses, `wrong = 0`.
   **Status:** **58/63 exact · 5 not exact · 0 refused** (`scripts/scan-ts.py`).
   Unmoved; the authored corpus has no class, so the method work below cannot
   show here yet.
2. **Refusals on published code.** Each family is traced to one general cause;
   a per-class count is not evidence. Acceptance: the family's bodies move to
   exact or to a restatement, and the reason names one cause.
   **Status:** **414/455 exact · 30 not exact · 11 refused** across 20 files.
   Methods joined the inventory, so the denominator grew from 274: on the
   function-only slice the same run is **251/274 · 17 · 6**. Causes closed:
   regex literal as one value, the regex terminator, guarded-return fencing,
   statement-switch restatement, method bodies with a receiver.

   **The remainder is not one class.** A traced inventory found that **12 of
   the 13 remaining refusals fail after a successful read**, in the sentence to
   `Block` validation, not in a statement shape:

   | stage | count | examples |
   | --- | --- | --- |
   | a bound value `is_expression` rejects | 4 | `ViteNodeRunner.directRequest`, `CallSiteToString` |
   | a restated statement neither control head nor expression | 3 | `_resolveUrl`, `run` |
   | no declared mechanism cue in the sentence | 3 | `setByType`, `resetAll` |
   | a returned value that is not one expression | 1 | `stripLiteralFromToken` |
   | an assignment value that is not one expression | 1 | `Option.constructor` |
   | an expression outside the declared mechanisms | 1 | `Command.isGlobalCommand` |

   So the next law is a `block.rs` validation gap, not a reader shape.
3. **The seam.** Acceptance: each law moves to a template row, so a language
   is two tables and two verbs. Falsifier: a second emitter (Python)
   reproduces the row without touching the shared IR.
   **Status:** **3 of 6 rows** — `render`, `dispatch` (`cd87b83`, both
   vocabularies in `acbb6fd`), `fold` (`e7bc87d`). Inline: predicate,
   value-return, mutation. Value-return is measured blocked: routing it
   without block arms and a tail dropped the Rust corpus 3433 → 3414.
4. **Optimization.** Laws are stated on the statement sequence and gated by the
   covering test. Acceptance: a third law with a measured real-file win; a law
   that never fires on real code is recorded as a loser.
   **Status:** **2 laws** (inline a returned binding; drop a dead write), both
   dogfooded. **0 rewrites** on `itoa` 1.0.19 (6/6 read) and `adler2` 2.0.1
   (8/8 read); only the hand-written `tmpagent/rustdog` rewrites. That is a
   dogfood failure, not a win.
5. **The translator.** Held-out sentences, closed lexicon, refusal by name.
   Acceptance: mapping rate rises with no wrong program.
   **Status:** **30/40** held-out sentences (`docs/decisions/0155`). Static.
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
   `crates/rheo-rust/tests/round_trip.rs`. Next: `crates/rheo-ts`. `code_ts.rs`
   is still ~3.7k lines inside `rheo-reason`.

8. **Tooling.** Implement the tooling proposal in `docs/plantools.md`.
   **Status:** **not started.** The document is deliberately unread: read it
   only when this item is worked, then (a) review it against the measured
   state, (b) add a `tasks.md` category that tracks it, (c) implement the plan
   with the usual gate. Do not let it displace items 1–2.

## Task tracking

Every program item carries a **Status:** line, updated in the same commit as
the work it describes. A status names a measured figure and its corpus;
"in progress" without a number is not a status. When an item opens a new
track (a proposal, a migration, a corpus), it gets its own `##` section here
and its own status line, so this list stays the single index of what moves.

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

## Open defects (named, not fixed)

- `mapEvalOrigin` (vite-node) still refuses: a statement shape outside the
  grammar after the regex fix.
- An expression-bodied arrow and a ternary chain keep the writer's form, not
  the source's; the clause grammar has no spelling for either.
- `let`/`const` and loop-versus-fold are translation choices, not misses.

## Log

- 2026-11-29 — **Regex literals are lexed, not counted as syntax.** A `//` or
  `/*` inside `/…/` was read as a comment and its brackets as syntax, so
  `if (/a|b/.test(x))` refused as unbalanced and then as a dispatch. The
  adapter now skips regex literals in the comment stripper, the bracket
  scanners, and the pipe test (a pipe inside a fence is the code's). Dist
  exact 187 → 193, refusals 27 → 19; authored 43/46 unchanged.

- 2026-11-29 — **Third published package: pathe 2.0.3.** `dist/` copied into
  `tmpagent/pathe` (18 functions). Read/write: 6 exact, 12 not exact, 0
  refused. Two routing holes closed on the way, both the same mistake — one
  language decision applied in one place and not another:
  `optimize_path` sent `.mjs` to the Rust writer, and the covering-test
  collector only read `.ts`/`.tsx` test files.
  Then the dogfood caught a churn bug: `close_for` closed a bound function
  expression (`const join = function (…) { … };`) with `}` instead of `};`, so
  the optimizer rewrote `join` to an equivalent body and the suite passed
  anyway. Fixed by the binding's `=` before the parameter list; pathe went
  0 rewritten / 14 unchanged / 3 no test / 0 refused.

- 2026-11-29 — **Item 6, phase 1: a plan is an effect sequence.** `Plan` now
  holds `Spec`; each step is `Effect{kind: "visit", subject: "visit N",
  relation: place, object: items, span}`, and the plan's declared order is a
  `before` edge (`visit 0 before visit 1`). `Step` is a view (`Plan::steps`),
  and `simplify` rebuilds the effects from the merged visits, so there is one
  representation. No behaviour change: the two CLI cases print the same lines.
  Six plan tests, including the effect shape and a `from_steps(steps) == plan`
  round trip.

  The dist scan also moved, on the `close_for` fix from the previous commit:
  193 → 204 exact, 50 not exact, 20 refused. Authored 43/46 unchanged; Rust
  3424/3419 wrong 0; gate 51 s.

- 2026-11-29 — **Item 6, phase 2: the merge runs on the effects.** `simplify`
  now mutates the visit's `object` in place, removes the second visit, and
  re-derives the `before` chain, so no `Step` list is built for the rewrite.
  `plan.steps()` orders visits by the chain — a shuffled effect vector reads
  the same plan — and falls back to the effects' own order when the chain is
  broken rather than inventing one. Eight plan tests, including the shuffle
  and one-edge-per-visit after a merge. Output byte-identical: authored 43/46,
  dist 204/50/20, Rust 3426/3421 wrong 0, gate 54 s.

- 2026-11-29 — **Item 6, phase 3: a declared `before`, and the supplies
  relation.** The surface `before` splits its clause and upgrades the chain
  edge from `next` to `before`; the merge refuses to cross it and names the
  place (`bank must come before store`). The item/place substring guess is
  gone: a middle trip blocks only when it *brings* an item a visit names
  (`fridge supplies apples`), so a ladder nobody needs no longer blocks a
  merge that moves past it. A merged purchase of the same item appears once.
  Ten plan tests; four CLI cases (merge, supplies, declared before, unrelated
  supply). Authored 43/46, dist 204/50/20, Rust 3426/3421 wrong 0, gate 48 s.

- 2026-11-29 — **Item 6, phase 4: one dependency test.** `code_source::mentions`
  is now the only spelling: the optimizer's `reads` and the plan's supplies
  check both call it, and the predicate's own test states the two shapes it
  serves (`let x = 1;` names `x`; `ladder` supplies `ladder`). Behaviour
  unchanged: 356 lib tests, three CLI plan cases identical, authored 43/46,
  dist 204/50/20, Rust 3428/3423 wrong 0, gate 43 s. Item 6 is complete; the
  remaining prose debt is the crate split's precondition, not this law.

- 2026-11-29 — **Split precondition, first move, and the truth about it.**
  `spec_rust::split_statements` moved to `prose::split_statements` (a quoted
  block splits at `; ` outside a fence in every language). It was not the only
  engine→adapter call: `spec.rs` still names twelve `spec_rust` functions —
  `first_param`, `bind_parameter`, `signature_parts` on the reading side, and
  `infer_chain_signature`, `synth_rust_body`, `function_source` ×4,
  `signature_one_param` ×2 on the synthesis tail. The precondition in this
  ledger said "one function"; the grep says otherwise, and the tail is the
  real blocker: `project_prose` projects *and* emits Rust.

- 2026-11-29 — **The synthesis tail resisted the cut; the ratchet stands instead.**
  Attempted to move `synth_with`/`synth_inner` into `spec_rust` so `spec.rs`
  names no adapter. The move cascaded: the projector also hosts the verb entry
  points that synthesize (`request_loop`, `update_request`, `lsp_request`,
  `request_spec`) and the helpers they share with it (`render_prose`,
  `project_request`, `Generated`, signature parsing). Cutting part of that
  region left duplicated definitions and orphaned docs, so the tree was
  restored to `fa01d01` rather than left half-moved. The measured coupling is
  now in the precondition, and the number is enforced:
  `tests/adapter_ratchet.rs` fails if `spec.rs` gains a thirteenth adapter
  call. A ratchet is the honest artifact of a refactor that did not land.

- 2026-11-29 — **The split's precondition is met: `spec.rs` names no adapter.**
  The cut succeeded on the second attempt because it was designed as a verb
  boundary, not a file move. `synth`, `synth_with`, `synth_inner`,
  `body_shaped`, `request_loop`, `update_request`, `lsp_request` and `Update`
  now live in `spec_rust` (emission); `project_prose`, `project_request`,
  `request_spec`, `render_prose`, `normalize_mechanism` and `Generated` stay
  (projection). Two sentence laws went the other way, to `prose`,
  because they were never the emitter's: `split_statements` and
  `clause_separator_outside_fences`. Every caller now says which verb it
  wants: `spec_rust` for text, `spec` for a claim. `adapter_ratchet.rs` asserts
  zero and may not rise. Authored 43/46 unchanged; dist 204/50/20; Rust
  3428/3423 wrong 0; dogfood nanoid 4/4, tinyglobby 5/5; gate 35 s.
  Open: `cargo clippy --all-targets` reports pre-existing style warnings in
  `code_ts`, `code_prose`, `code_py` (redundant `&`, one complex type, one
  collapsible block). Named here rather than fixed in this commit.

- 2026-11-29 — **Empty bodies, a loop tail, a dropped operand, and a comment
  guard.** Four general causes, all found on published code:
  an empty body (`() => {}`, `function f() {}`) is `does nothing`, in either
  declaration form (dist 3 refusals); a loop followed by a statement that is
  not a return falls back to the sequence instead of refusing (2 refusals);
  `binary_return` took the first three tokens of `a + b + c`, silently dropping
  the last operand — a wrong rewrite, fixed by requiring exactly one operator;
  and `optimize` would splice a body over its comments, because the comparison
  is comment-insensitive. A rewrite that would drop a comment is now refused,
  and the comparison ignores terminators, so a body that differs only in `;`
  or blank lines is canonical. Dist 204 → 211 exact, refusals 20 → 14.
  Authored 43/46 unchanged; Rust 3428/3423 wrong 0.

- 2026-11-29 — **Fourth published package: cookie 0.7.2.** `index.js` copied
  into `tmpagent/cookie` with a three-case `node --test` suite written as a
  user would. Read/write: 7 functions, 2 exact, 5 not exact, 0 refused.
  Optimize: 0 rewritten, 3 unchanged, 3 no test, 1 refused — `parse` refused
  because its rewrite would drop the RFC citations in its comments. The
  earlier run of the same command rewrote `parse` and deleted them; that is
  the defect the guard answers.

- 2026-11-29 — **The file's indentation is the file's law; block comments are
  as invisible as line ones.** Three tab bugs, one law. `inline_returns`
  rebuilt the indent as `" ".repeat(n)`, so a tab-indented binding never
  matched its return; it now reuses the line's own whitespace. `GeneratedTs`
  gained `in_unit`, and `ts_synth` passes the file's unit, so an emitted body
  keeps tabs. And `strip_block_comments` moved to `code_source`, where the
  comparison and the Rust adapter both read it: `normalize_body` was blind to
  `/* */`, so any body with one could never be canonical. Dist exact
  212 → 220, not_exact 48 → 40. A tab-indented probe now rewrites with tabs.
  `optimize` also refuses a rewrite that is *taller* than the source: a
  returned ternary and a guard plus a return are one sentence, and the taller
  form is a translation choice. tinyglobby and cookie now report 0 rewritten,
  3 and 6 unchanged, no churn.

- 2026-11-29 — **The largest not-exact class was an arrow form the header
  cannot carry.** 4 of the 36 remaining dist bodies were expression-bodied
  arrows (`(v) => expr`) re-emitted as blocks. The header ends at `=>` for
  both forms, so a writer that guesses traded +4 authored for −6 dist: measured,
  then reverted. The fix is the boundary: `arrow_expression(slice)` reads the
  form from the span, `synthesize_spec_in` takes it, and `ts_synth` passes it
  along with the file's unit. Authored 48 → 52 exact, dist 220 → 224, and a
  braced arrow stays braced (probe 3/3).

- 2026-11-29 — **Fifth published package: escape-html 1.0.3.** Read: 1 function,
  not exact, 0 refused. Write: re-emitted and compared. Optimize, gated by a
  two-case `node --test` suite: refused — the body's per-case comments (" " & &
  …) would be dropped. Five packages now run check and optimize uniformly:
  nanoid, tinyglobby, pathe, cookie, escape-html.

- 2026-11-29 — **The `let` marker: measured, then reverted.** The largest
  remaining not-exact class was `let` emitted as `const` (6 dist bodies). The
  reader was changed to state the declaration's keyword inside the span
  (`binds `let x` to v`), matching the Rust convention for `mut`. Measured:
  authored 52 → 56 exact, dist 224 → 227 exact — but two authored bodies and
  one dist body moved from *read* to *refused*, because the projector's laws
  and the emitters assume a bare name. Splitting keyword from name at
  `sequence_spec` and recombining in `synth_body` was tried too; it cost four
  tests and dropped exactness back to 52/224. Reverted to `b7a3657`.
  The lesson is in the ledger, not the code: a clause *can* carry the
  declaration, but making it real is one normalization point plus every
  consumer reading a (keyword, name) pair — a wider change than the class is
  worth today.

- 2026-11-29 — **A loop is a statement in every spelling; the declaration
  normalization is still blocked.** Retried the `let`/`const` marker with the
  full split (shared `code_source::declaration`, normalization at the bind
  clause, recombination in `synth_body`, keyword-honouring emitter). It still
  moved bodies from read to refused with "no declared mechanism cue", and the
  accumulator's debug trace shows why the class is not one point: the
  mechanism laws parse the *sentence text* again, so a marker in the clause is
  re-read by a second parser. Reverted the marker; kept the gate widening it
  exposed: the sequence gate accepted `loop` but not `loop_sum`/`loop_product`,
  so a string accumulator over a call iterator refused. Both now read (probe:
  2 refused → 2 not exact). Corpus counts unchanged; the widening removes
  refusals only.

- 2026-11-29 — **Declaration normalization from the text side: measured, then
  reverted by the corpus gate.** Every text parser was taught
  `code_source::declaration` (`fold_spec`, `bind_return`, `loop_then_spec`, the
  bracketed loop body, the bind clause), the keyword rode in the effect's
  object slot, and the emitters recombined it. The TS scans improved and
  refusals stayed at zero, so it looked like the acceptance: authored 52 exact
  (not 56), dist 224 → 225. The full corpus rejected it: exact fell 3424 →
  2422 and **wrong rose 0 → 189**, because the same slot feeds the Rust
  emitter and `mut` moved with it. The gate did its job; the change is out.
  The lesson: this representation is shared, and a TS-form fix is a Rust risk
  until the corpus says otherwise. Next attempt starts from the Rust round
  trip, not from the TS scan.

- 2026-11-29 — **The Rust round trip is pinned; the new field is a refactor,
  not a codemod.** `tests/declaration_shape.rs` fixes the effect shape for a
  `mut` binding: the sentence carries `binds `mut n` to`, the projection
  re-emits `let mut n = 0`, and a plain binding carries no keyword. Three
  tests, green, and they fail before the corpus would.

  Adding the keyword as a *new* `Effect` field was attempted with two codemods
  (insert before the closing brace; insert after the `kind:` line). Both hit
  what a regex cannot tell apart: `Support::Rule` literals that also end in a
  shorthand `span`, multi-line `kind:` values, and struct *patterns*. The
  field needs 75–82 literal sites updated by hand or by a parser. Reverted; the
  corpus is untouched (3424 exact, wrong 0). The next attempt should add the
  field, let the compiler enumerate every site (it will), and fix them in one
  pass — that is a full turn's work, and it is the only way to carry the
  keyword without sharing the slot that broke Rust.

- 2026-11-29 — **`Effect.declaration`: the compiler pass worked, the unit
  tests did not.** The field was added and `cargo build` enumerated 77 literal
  sites (76 in `rheo-reason`, 1 in `rheo-simplify`), fixed in one pass — the
  codemods had failed exactly where the compiler is exact. Producers split the
  declaration (`sequence`, `loop_then_spec`, `bind_return`, `fold_spec`) and
  `synth_body` recombined it. The full round trip improved to **3432 exact /
  3427 idempotent / wrong 0** (from 3424), so the direction is right. But five
  test binaries went red (`rheo_reason` lib tests for branching and
  accumulating loops, `audit`, `code_logic`, `optimize_contract`,
  `update_apply`): the Rust unit tests assert the old sentence/body shapes, and
  the loop producer needs the same split before the suite agrees. Reverted to
  `237dc2c` rather than ship a red tree; the pinning test stays. Next attempt:
  the field, the compiler pass, then the Rust test expectations and the loop
  producer in the same commit — the corpus is already the easy part.

- 2026-11-29 — **Field pass validated end to end; the accumulator is the last
  gate.** Re-applied `Effect.declaration` with the compiler pass (79 literal
  sites across `rheo-reason` and `rheo-simplify`, three rounds), split the
  declaration in `sequence`, `loop_then_spec`, `bind_return` and `fold_spec`,
  and recombined it in `synth_body` (`restate`, `build_sequence`, the loop
  seed). At that point: lib 356 green and **`cargo test --workspace` green** —
  the five binaries that failed last time were the *test-expectation* edits,
  not the field. The full round trip reached 3432 exact / 3427 idempotent /
  wrong 0.

  Then the TS reader marker: authored 52 → 56 exact, dist 224 → 227, but
  `sumOf` and `initials` moved from read to **refused** — the accumulator
  sentences. The fix is known and small: `fold_spec` and `loop_then_spec` must
  drop the keyword from the accumulator, because the emitter spells it `let`
  anyway (a mutation is present). I attempted it with a regex that also ate a
  brace, broke `spec.rs`, and reverted rather than repair a file at the end of
  a turn. State: `1afa8bf` baseline, 3424 exact, wrong 0, green.

  Recorded for the next run, in order: field + compiler pass; producers;
  recombination; workspace tests; **then** strip the accumulator's keyword in
  `fold_spec`/`loop_then_spec` by hand; then the reader marker. Expected: 56
  authored with 0 refused, 227–228 dist, corpus ≥3424.

- 2026-11-29 — **The declaration normalization landed.** `Effect.declaration`
  is a field; the compiler pass fixed 79 literal sites in three rounds. The
  split lives in `code_source::declaration`, the producers (`sequence`,
  `loop_then_spec`, `bind_return`, `fold_spec`) store keyword and name
  separately, and `synth_body` recombines them for the emitters. Accumulators
  drop the keyword deliberately — the emitter spells `let` because the name is
  mutated — which was the last gate: with it, `sumOf`/`initials` read instead
  of refusing.

  Measured: authored **52 → 56 exact, 0 refused**; dist **224 → 228**; Rust
  corpus **3424 → 3432 exact / 3427 idempotent / wrong 0**; workspace tests
  green; gate 36 s, 207 binaries. Test expectations that encoded the old
  sentence (`binds `sum``) now read `binds `let sum`` in three files.

- 2026-11-29 — **First Rust package through check and optimize.**
  `tmpagent/rustdog`: two accumulator functions, `check` reads both (not exact,
  0 refused), `optimize` rewrites both loops to `values.iter().copied().sum()`
  and `2 * sum`, gated by the crate's own `cargo test` (2 passed). Matt's
  probe confirms the emitter spells `let mut` for a mutated accumulator.

- 2026-11-29 — **A conditional expression is a value.** The ~6-body ternary
  class was a writer guess: the reader collapsed `c ? a : b` into the guard
  chain `returns a when c; otherwise b`, so the writer could not know which
  form to spell and chose if/return. The reader now leaves the expression as
  the value it is and quotes it; the guard sentence belongs to the statement
  form. Measured: authored **56 → 58 exact** (5 not exact, 0 refused), dist
  **228 → 240 exact** (20 not exact, 14 refused). Two test expectations
  encoded the old reading and now assert the quoted form.

- 2026-11-29 — **A real published Rust crate, dogfooded.** `itoa 1.0.19` copied
  from the registry cache into `tmpagent/itoa` (Cargo.toml + `[workspace]` so
  it builds offline; its own 13 tests pass). Read: **6 functions, 6 exact, 0
  refused**. Optimize: 0 rewritten, 3 unchanged, 3 refused with "its comments
  would be lost" — the guard protecting the crate's documentation.

- 2026-11-29 — **The brace class needs a clause, not an emitter branch.** Of the
  20 dist not-exact bodies, 4-5 are a brace-less two-arm branch:
  `if (c) a(); else b();` is read as `when c [then a]; otherwise [then b]`, so
  the emitter brackets both arms. The reader has the form (it read a brace-less
  `if`), but `TsStatement::Branch` does not carry it. Extending the emitter to
  accept a flat alternative produced `when c, then then a` — the clause grammar
  has no flat `otherwise` for statements, only for values — and no metric
  moved. Reverted: the fix belongs in the clause language (a flat
  `otherwise <statement>`), not in the emitter.

- 2026-11-29 — **Two more published Rust crates read, none rewritable.**
  `itoa 1.0.19`: 6 functions, 6 exact, 0 refused. `adler2 2.0.1`: 8 functions,
  8 exact, 0 refused (its `[dependencies.core]` optional removed so it builds
  offline; its 10 tests pass). `optimize` rewrote nothing in either, and that
  is the correct answer: published code is already canonical, and the writer
  changes a body only when the sentence says something the source did not. The
  rewrite path is demonstrated on `tmpagent/rustdog` instead.

- 2026-11-29 — **The flat `otherwise` exists, but its arm is read as a value.**
  Implemented the brace-less two-arm branch end to end: `TsStatement::Branch`
  carries the source's `braced` flag, the clause renders flat
  (`when c, then `a()`; otherwise then `b()``), and the emitter spells
  `if (c) a(); else b();`. The scan moved the body from *not exact* to
  **refused**: `sequence.rs`'s flat-pair path sends the else arm through
  `clause_effects`, whose `otherwise X` branch is the *value* rule
  (`effect("return", …)`), so a statement arm never projects. The fix is to
  route the flat else through the same arm builder as the bracketed form, not
  to add an emitter branch. Two attempts, both reverted; the emitter and the
  reader changes are in the ledger, not the tree.

- 2026-11-29 — **The flat pair works on TS and disturbs Rust: within one body,
  reverted.** Third attempt, with the projector fix first: the flat-pair arms
  are built by `block_effects` (the bracketed arm's builder), the `when` effect
  states `object: "flat"` so the emitter keeps the form, and only a restated
  statement arm (`then `x``) takes the flat spelling. Result: dist **240 → 241**
  exact, 19 not exact, **14 refused** (within the bar); authored 58, 0 refused.
  But the shared clause change moved a Rust sentence — `code_prose`'s guarded
  block now reads flat — so one test failed and the corpus fell 3427 → 3425
  (wrong 0). Reverted: the flat pair must carry the form in the Rust reader too,
  or be made unambiguous for a two-clause arm, before it can land.

- 2026-11-29 — **The Rust reader already carries the form; the projector is the
  one that must not change it.** Checked `block_then_tail`: a multi-clause arm
  is already stated bracketed (`when `x > 0` [then `a()`; then `b()`];
  otherwise [then `c()`]`), and the test asserts exactly that. So the fifth
  attempt's premise was wrong: the reader was never the missing half. Changing
  the projector's *flat* arm builder alone still failed that test and cost two
  corpus bodies (3427 → 3425), which means `explain_function` re-projects its
  own sentence — the round trip is inside the reader, so any projection change
  is a sentence change for Rust. Reverted; baseline green.

  Consequence for the plan: this class must be solved without touching the
  shared projection of a bracketed pair, or accepted as a five-body ceiling.
  Five attempts, five reverts; the evidence now says the class is not worth a
  sixth without a design that separates the flat pair from the bracketed one
  before either is projected.

- 2026-11-29 — **The largest refusal family is a lone flat guard, and widening
  the gate costs a Rust body.** Traced the 5-body family `no declared mechanism
  cue`: `pushFileFilter` is `when `c`, then appends `x` to `paths`.` — a lone
  *flat* guard, which `sequence_spec`'s unit-body gate admits only when
  bracketed. Admitting `when c, then …` as a unit raised dist to **241 exact,
  13 refused** (from 240/14) with lib green — but the Rust corpus fell 3427 →
  3426 (`refused_synth` +2), because a Rust body that was exact now refuses
  through the same gate. Reverted under the ≥3427 rule. The gate needs to admit
  the flat guard *by its arm* (an append or a set, which only the TS reader
  emits here), not by its head, so Rust is untouched.

- 2026-11-29 — **A guard is a condition, not a slot; a lone flat guard is a
  unit body by its arm.** Two shared gates widened, each with its evidence:
  `sequence_spec` admits `when c, then appends/sets …` as a unit body by
  looking at the *arm* (a mutation only the TS reader emits here, so Rust is
  untouched), and both state-guard validators (`synth_body`, `block`) now
  accept any expression as the condition, not only a bare identifier. Measured:
  dist refusals **14 → 13** (`pushFileFilter` reads), exact unchanged at 240,
  Rust corpus **3427 → 3434 full / 3429 fast**, wrong 0, workspace green, gate
  36 s. The dist exact bar (>241) was not met on this axis; the gain is a
  whole-body loss turned into a read plus two corpus bodies.

- 2026-11-29 — **`||` is not composition.** `build$2` was refused because its
  condition `!options.resolveSymlinks || options.excludeSymlinks` contains a
  pipe, and the projector's pipe test rejects composition. A logical or is two
  bars; a closure (`|c| c == 's'`) and a union (`A | B`) are one. The test now
  skips a bar adjacent to another, so `||` passes and closures still refuse.
  Measured: dist refusals **13 → 12**, exact 240 (unchanged), Rust 3429 fast /
  3434 full with wrong 0, workspace green. `build$2` reads; its remaining
  difference is the braced guard the if_value branch always emits, which is the
  same form class as the brace-less branch.

- 2026-11-29 — **The guard form is source-dependent; a canonical choice trades
  one surface for the other.** Emitting a flat guard (`if (c) return v;`) from
  the if_value branch moved dist 240 → **242** exact (the bar's >240) and kept
  refusals at 12, but authored fell **58 → 55**: authored sources write the
  braced form, dist bundles write the flat one. A canonical choice cannot serve
  both; the form is a fact of the source and must ride in the sentence, as
  `braced` does for statements. Reverted; baseline 58/240/12/3429, wrong 0.

  The marker's path, for the next attempt: the flat `if (c) return v; return w;`
  reader produces `returns v when c; otherwise w`; the if_value emitter needs
  that sentence to say `flat`. A word in the clause, not a flag in the effect,
  because the emitter sees only the sentence.

- 2026-11-29 — **The guard form is a word in the clause, and it lands.** The
  flat `if (c) return v; return w;` reader now states `else` instead of
  `otherwise` (`guard_sentence_in`), the chain parser reads both words and
  carries the fact (`ExpressionChain.flat`), and the if_value emitter spells
  the arm it was told. Measured: authored **58 exact, 0 refused** (unchanged);
  dist **240 → 245 exact**, 12 refused (bar: >240, ≤12 — both met); Rust corpus
  **3429 → 3431 fast / 3436 full**, wrong 0; workspace green; gate 36 s.

  The order mattered: the clause change alone left the corpus at 3431 before
  the emitter was touched, so the shared path never regressed unseen. That is
  the sixth attempt at this class and the first to hold.

- 2026-11-29 — **A lone flat guard's arm may be an increment.**
  `pushFileFilterAndCount` is `when `c`, then `counts.files++`.`; the gate's
  cue list knew `appends`/`sets`/`writes`, and the arm's trailing fence hid the
  `++` from the test. The gate now strips the fence and accepts an increment.
  Measured: dist **245 → 246 exact**, refusals **12 → 11**; authored 58, 0
  refused; Rust 3431 fast, wrong 0; workspace green.

- 2026-11-29 — **Brainstorm recorded: the form layer is one law wearing four
  names.** `When.braced`, `object: "flat"`, the `else`/`otherwise` word and
  `Effect.declaration` all answer one question. The note
  (`docs/brainstorming/2026-11-29-form-layer.md`) proposes one `form` field,
  migrates the four carriers to it, deletes three, and orders the steps by the
  rule that worked: clause first, corpus, then emitter. Not landed.

- 2026-11-29 — **`Effect.form`: one field, and the migration moves nothing.**
  Added `form` (compiler pass, 79 sites), moved the value chain's flat fact out
  of `relation` (which is `otherwise` again, uniformly), and pointed
  `When.braced` and the if_value emitter at the field. The dead
  `object: "flat"` carrier is gone. Measured at the migration: authored 58,
  dist 246 (11 refused), Rust 3431 fast, wrong 0, workspace green, gate 35 s —
  identical to before, which is the point of a representation change.
  `tasks.md` gains a form-layer section with the remaining three steps: decide
  whether `declaration` is the same axis, move `spec_rust` out, and a ratchet
  against a fifth carrier.

- 2026-11-29 — **Form ratchet + the Rust adapter's surface crate.**
  `tests/form_ratchet.rs` fails if a retired carrier spelling returns or the
  guard stops reading `effect.form`. `crates/rheo-rust` now exists and
  re-exports `rheo_reason::spec_rust`; `rheo-host` depends on `rheo_rust` and
  its calls read `rheo_rust::…`. Workspace builds and tests green, corpus 3431
  fast, wrong 0. The implementation still lives in the engine because
  `assemble` calls it; that call is the last thing to move.

- 2026-11-29 — **The last engine-side adapter caller is out of the engine.**
  `assemble.rs` (981 lines: prose mechanisms → a whole Rust or TypeScript
  program) moved to a new `crates/rheo-code`, which depends on the engine and
  on `rheo-rust`. It emits both languages, so it was never an adapter and could
  not live in one; the engine no longer names an adapter in production code.
  CLI callers read `rheo_code::assemble::…`. Workspace green, corpus 3431,
  wrong 0, authored 58.

  Moving `spec_rust.rs` into `rheo-rust` was attempted and reverted: the
  projector's own tests compose through the emitter (`use
  crate::spec_rust::{…}`), and once the file leaves, `synth` resolves to the
  engine's unrelated function and the test imports clash. The move needs those
  40 test uses migrated to `rheo_rust` first — a test move, not a file move.
  Engine helpers used by adapters were made `pub` (`place`, `compound_update`,
  `block_statement`, `split_statements`, plus the spec helpers) — the adapter
  contract, now explicit.

- 2026-11-29 — **A dev-dependency cycle compiles the engine twice; the tests
  must move, not their import.** Migrating spec.rs's `use crate::spec_rust::{…}`
  to `use rheo_rust::{…}` failed with `expected `rheo_reason::spec::Spec`,
  found `spec::Spec``: with rheo-reason dev-depending on rheo-rust (which
  depends on rheo-reason), Cargo builds the engine twice — once for the lib,
  once for the test target — and the two `Spec` types do not unify. A dev-dep
  cycle is not a shortcut for a test move.

  The real migration: the ~40 test functions that compose through the emitter
  belong in `crates/rheo-rust/tests/`, where they link one engine build. Recorded
  as the next step; the tree stays green (3431, wrong 0).

- 2026-11-29 — **The projector's emitter tests moved to the adapter; the file
  did not.** spec.rs's whole test module (48 tests, 1155 lines) now lives in
  `crates/rheo-rust/tests/projector.rs`: one engine build links both sides, no
  dev-dependency cycle, 47 pass. `spec.rs` no longer names `spec_rust` at all,
  which is what the ratchet wanted.

  Moving `spec_rust.rs` itself was attempted again and reverted: ten
  integration test files in `crates/rheo-reason/tests/` import
  `rheo_reason::spec_rust::{synth_with, request_loop, …}` — including the
  corpus gate (`round_trip.rs`). From inside the engine they cannot import the
  adapter crate; each must move to `rheo-rust/tests/` (or the gate moves with
  the emitter). That is the next step and it is a test move, not a file move.
  State: workspace green, corpus 3431, authored 58, wrong 0.

- 2026-11-29 — **Crate split phase 1 lands: `spec_rust` is out of the engine.**
  The ten engine integration tests that compose through the emitter moved to
  `crates/rheo-rust/tests/` (raw_strings, prose_corpus, spec_dogfood,
  spec_synthesis, compiler_oracle, sentence_grammar, round_trip, spec_transfer,
  declaration_shape, mechanism_holdout), with two gold-path joins adjusted for
  the new crate root. Then `spec_rust.rs` (1,998 lines) moved whole. Every
  caller reads `rheo_rust::…`; the engine declares no adapter. Measured:
  workspace green, gate 36 s / 211 binaries, corpus **3436 full / 3431 fast**,
  authored 58, wrong 0 — the move changed no number.

- 2026-11-29 — **The seam's next row is `dispatch`, and the recipe is exact.**
  Read `docs/decisions/0158-front-end-seam.md`: it names six laws `synth_inner`
  still emits inline and says they need `Body` variants before a second emitter
  is data. Measured against the code: `Body::Dispatch` *already exists* in
  `synth_body`, `from_spec` has a `dispatch` frame, and `BODY_REQUIRED` already
  lists `dispatch` — but a dispatch *spec* carries `match_value`/`match_default`
  effects, which are absent from `BODY_KINDS`, so `body_shaped` is false and the
  inline law in `synth_inner` runs instead. Neither emitter has a
  `Body::Dispatch` arm.

  The row is therefore three edits, not a design:
  1. add `match_value`/`match_default` to `BODY_KINDS` (spec_rust's table);
  2. map those effects to `Body::Dispatch` in `from_spec`;
  3. add the arm to both emitters (`match` in Rust, `switch` in TS), reusing the
     inline builders that already produce both spellings.
  Then the inline law is dead and one variant is a row. Not attempted this turn:
  the emitters' arms are the part that decides text, and a half-landed arm would
  change the corpus without a measurement.

- 2026-11-29 — **The dispatch row is not three edits: the emitter arms must
  parse the signature.** Attempted the recorded recipe. The variant, the
  builder and the TS/Python arms went in, and the Rust arm failed where the
  inline law does not: `synth_inner`'s dispatch branch parses the declared
  signature (name, param, return) before it can spell a `match`, and a
  `Body`-driven arm has only `Option<&str>` to work with. So the row also needs
  a signature accessor on the Body (or the signature to travel with it) — a
  fourth edit, and the one that decides text. Reverted whole; tree green at
  3431 fast, wrong 0.

  Corrected recipe, for the next attempt: (1) `Body::ValueDispatch`; (2)
  `from_spec` builder; (3) `signature(body)` extended to return the dispatch's
  scrutinee type; (4) emitter arms built from `Signature` + `Body`, never from
  the raw `Option<&str>`.

- 2026-11-29 — **The dispatch row landed: one Body variant, two spellings.**
  `Body::ValueDispatch { scrutinee, arms, default }` is built by
  `sync_body::from_spec` from `match_value`/`match_default` effects; the Rust
  arm spells a `match` from the declared signature; TypeScript refuses by name
  (a pattern dispatch is not a switch of one-expression cases).
  `BODY_KINDS` now admits the two effect kinds, so `body_shaped` routes the
  sentence through the IR and the inline law in `synth_inner` no longer sees
  it. Measured: Rust corpus **3431 → 3432 fast / 3437 full**, wrong 0; TS scans
  unchanged (58 / 246 / 11 refused); workspace green; gate 36 s.

  This is the seam's first of the six inline laws to become a row: the variant
  is language-free and each emitter spells it — no shared code carries a
  language.

- 2026-11-29 — **Branch inventory of `synth_inner`, and why `fold` is not a
  `Reduce` row.** Live branches, in order, with what each still builds:

```
  predicate-only        refuse (a claim, not a program)
  body_shaped           the shared IR — the row path
  if_value/_block chain  text: an early-return chain
  match_value (one arm) text, and now unreachable for the pure dispatch case
                        that body_shaped admits (same kinds)
  case / default         text: a statement switch
  fold                   text, ~100 lines: signature parse, slice/return check,
                         method, and a tail composition
  string-predicate guard text
  value return           text
```

`fold` is the next genuine row but is not a `Body::Reduce`: the law composes a
*tail* (`let acc = xs.iter().copied().sum::<i64>(); 2 * sum`), and the
reduction's text is a spelling that belongs in the emitter while the
composition belongs in the IR. The shape that would carry both is a
`Body::Fold { iter, method }` variant that emitters spell, composed with the
existing `Restate` for the tail — two rows, not one. That is the design to land
next; a `Reduce` shortcut would silently drop the accumulator binding that the
inline law emits with an explicit `::<i64>`.

  corpus 3432 fast / 3437 full · wrong 0 · workspace green

- 2026-11-29 — **The fold row failed on the fenced values, not on the shape.**
  `Body::Fold { iter, method, init, acc, tail }` was built and the Rust/TS arms
  spelled it; the corpus rose 3432 → 3433 with wrong 0. But `from_body` (the
  Body → Block lowering the optimizer uses) emitted `let mut acc = `0`;` — the
  init is the sentence's *fenced* text, and the inline law cleans it with
  `ident`/`SpannedTerm` while a Body-driven lowering copies it. The optimize
  test refused: "the body is a sentence, not code".

  So a row whose values come from a sentence must clean them at the builder, as
  the inline law does, and `from_body` must lower to the same text the emitter
  would spell. Reverted whole; corpus 3432, wrong 0, workspace green.

  The dispatch row needed no such cleaning because its keys and values are
  spans the emitter writes verbatim; the fold's identity is a *term* the law
  interprets. That distinction is the row's real cost.

- 2026-11-29 — **Why the fold row keeps failing: the lowering sits on the path.**
  Traced the reverted failure instead of re-attempting. `Block::from_spec` is
  called on the synthesis path and it starts with `Block::from_body` — the
  Body → Block structure — *before* any emitter arm spells the body. So a Fold
  body became `Stmt::Fold` (a loop with a seed) and the reduction spelling was
  never reached; the fenced `init` then tripped the leak check.

  Consequence for every remaining row: a variant the emitter spells as an
  *expression* (fold, value return, render) cannot be routed through the IR
  while `from_body` runs first. The `Render` and `ValueDispatch` variants work
  because `from_body` refuses them and the emitter handles them ahead of the
  lowering. Fold must do the same: refuse in `from_body`, and let
  `synth_rust_body`'s arm spell it — the attempt failed because I lowered it
  instead of refusing it.

  No code change this turn; tree green at 3432 fast / 3437 full, wrong 0. The
  next attempt is the previous one minus the `from_body` lowering.

- 2026-11-29 — **The fold row landed: the lowering refused, the emitter spelled.**
  `Body::Fold { iter, method, init, acc, tail }`; `fold_body` cleans the
  sentence's fences (`init`, `tail`, `acc`) as the inline law did; `from_body`
  now *refuses* a fold ("emitted by its language") instead of lowering it to a
  loop; and `from_spec` takes the direct builder for `fold`/`match_value` so the
  Block round trip never runs first. Rust spells `iter.iter().copied().{method}()`
  with the `::<i64>()` tail composition; TypeScript spells
  `iter.reduce((a, b) => a + b, init)`; Python refuses by name.
  Measured: corpus **3432 → 3433 fast / 3438 full**, wrong 0; TS scans
  unchanged (58 / 246 / 11 refused); workspace green; gate 36 s.

  Two seam laws are now rows (dispatch, fold); four remain (render is shared,
  predicate/value-return/mutation are not).

- 2026-11-29 — **The value-return chain cannot be routed yet: the Guards arm
  does not reproduce the inline law.** Measured, not guessed: with
  `if_value`/`if_default` admitted to `BODY_REQUIRED`, the corpus fell **3433 →
  3414** (`refused_synth` 60 → 102) and `an_if_else_value_round_trips` failed.
  The inline law handles block arms and tails that `Body::Guards` (arms of one
  expression) does not carry, so routing it early *loses* bodies.

  Kept: `guards_body` now accepts both vocabularies (`arm`/`otherwise` and
  `if_value`/`if_default`) — a step toward one law with one shape — and the
  routing is off. The next attempt must first teach `Body::Guards` the block and
  tail forms (or route only the expression-only chain), then re-measure.
  Tree green: 3433 fast, wrong 0.

- 2026-11-29 — **The TypeScript fold arm is now exercised, and it is identical.**
  `code_ts`'s inline fold branch became a call to `synth_body::from_spec` plus
  `ts_expression(&body)` — the row, not a second law. Measured: TS scans
  unchanged at **58/63 authored · 246/274 dist · 11 refused**, workspace green,
  corpus 3433 fast, wrong 0, gate 36 s. The 'second emitter row' is no longer
  compiled-but-unproven: the same spec drives two spellings and the TypeScript
  text did not move, which is what a row must show.

  The value-return route stays off (measured at 3433 → 3414 last turn); its
  blocker is recorded: `Body::Guards` needs block arms and a tail before the
  chain can route.

- 2026-11-29 — **One dispatch row for both switch vocabularies.** The
  TypeScript adapter carried two inline switch laws — `case`/`default` and
  `match_value`/`match_default` — for one shape: a scrutinee, ground keys, a
  value per key, and a default. `value_dispatch_body` now accepts both
  vocabularies and skips the `name` declaration (the function's, not the
  dispatch's); `from_spec` routes `case` through the direct builder; and both
  TS branches became `ts_switch(&from_spec(spec)?)` — 84 lines out, 46 in.

  Measured: TS scans unchanged (**58/63 · 246/274 · 11 refused**), Rust
  **3433 fast / 3438 full**, wrong 0, workspace green (304 rheo-reason tests),
  gate 36 s. The row's TypeScript arm is now exercised, not merely compiled:
  `a_switch_round_trips_and_a_pattern_refuses` fails when `ts_switch` is made
  to refuse and passes otherwise.

  The label check stayed in the adapter — a case label is a JavaScript value,
  a Rust pattern is not — which is the split the seam requires: the row carries
  the shape, the arm carries the language.

- 2026-11-29 — **Two published refusals, three laws, both bodies exact.**
  Traced each live dist refusal to one general cause, not to a file:

  - **A regex literal is one value.** `statement_end` and `top_level` did not
    use the shared `opens_regex`/`skip_regex` law, so `[^(]` in a character
    class counted as an unbalanced bracket, the statement had no end, and
    `mapEvalOrigin` refused. Both scanners now know the law `matching` already
    had.
  - **A guarded return fences its value with the one fence law.**
    `when {c}, then `return {v}`` wrote raw backticks around a value that
    carries its own (a template literal), so the arm's span swallowed the rest
    of the chain and the emission leaked prose into code. It now fences the
    whole `return v`.
  - **A statement switch is restated whole.** A switch whose cases run
    statements (`break`, `await`) is not a value dispatch; instead of refusing
    it, the sequence law restates it with its span, as it already did for
    `do`/`try`.

  Measured: dist **246 → 248 exact**, refused **11 → 9**, not exact 17
  unchanged — both fixed bodies re-emit byte-identical. Authored unchanged
  (58/63). Rust 3438 full / 3433 fast, wrong 0. `rheo-reason` 304 → 307
  tests. Gate 36 s, 211 binaries.

- 2026-11-29 — **A method is reported unread, not silently skipped.** Dogfood
  on a fresh project (`tmpagent/ts-fetch-util`: env parsing with a character
  class, a retry dispatch, template formatting) returned 6/6 exact — but
  `client.ts`, a class with two methods, reported **“1 function, 1 exact, 0
  refused”**. The class was invisible: a silent omission that reads as a pass,
  the worst failure mode a daily tool can have.

  `code_ts::unread_names` now walks `class_declaration → method_definition` and
  names `Class.method` with its reason; `CheckReport` carries an `unread` list;
  `check` prints the count and each name. It is reported *beside* the existing
  counts, not folded into them, so exactness stays comparable.

  Measured: dist unchanged (248/274 · 17 not exact · 9 refused), authored
  unchanged (58/63), Rust 3438 full / 3433 fast, wrong 0, gate 36 s,
  `rheo-reason` 308 tests.

- 2026-11-29 — **Methods are read: the receiver stays in the header.**
  `collect_bindings` now walks `class_declaration → method_definition` and
  names `Class.method`; the body laws are unchanged, because the receiver is
  the method's own header text, not a fact the IR needs. `unread_names` now
  means what is genuinely unread: a class field that holds a function.

  Measured: the dist denominator grows from 274 to **455** because 181 methods
  were previously invisible — **411/455 exact · 30 not exact · 14 refused**.
  No function regressed: the function-only slice is unchanged at 248/274 ·
  **17 · 9**. `tmpagent/ts-fetch-util/src/client.ts` goes from *1 function,
  1 exact, 2 unread* to **3 functions, 3 exact**, constructor included.
  Authored 58/63 (no class in that corpus). Rust 3438 full / 3433 fast,
  wrong 0. Gate 37 s, 211 binaries.

  Also in this commit: every program item in this file now carries a
  **Status:** line (see [Task tracking](#task-tracking)), and item 8 records
  the tooling proposal `docs/plantools.md` as unread by policy until worked.

- 2026-11-29 — **The regex terminator: an off-by-one that swallowed bodies.**
  `skip_regex` returns the index of the *closing* `/`; the statement scanners
  resumed there, and `opens_regex` saw `/` after `+` or `*` and opened a
  second regex, so the body had no end. `skip = skip_regex(..) + 1`. Repro:
  `const t = s.replace(/x+/, "")` followed by any statement refused; `/x/` did
  not. Measured: dist **411 → 414 exact**, refused **14 → 11**;
  `magic-string:guessIndent` now reads with 0 refused. Authored 58/63.
  Rust 3438 full / 3433 fast, wrong 0. 309 `rheo-reason` tests. Gate 39 s.

  A traced inventory of the previous 13 refusals corrected item 2: **12 fail
  after a successful read**, in the sentence → `Block` validation (`block.rs`),
  not in a reader shape. The counts and example bodies are in item 2's status;
  the next law is there, not in `code_ts`.
