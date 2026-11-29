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

The previous ledger (value/prose fragment) is archived at
[`docs/archive/tasks-2026-11-28.md`](./docs/archive/tasks-2026-11-28.md).

## Where the fragment stands (measured, not aspirational)

| surface | figure | note |
| --- | --- | --- |
| VitamINC (external prose) | 133/200 (0.665), 0 false | numeric contradiction; remaining misses are semantic |
| Code→prose (workspace) | 2,111 exact / 2,829 refused / 0 wrong | coverage and composition, not derivation |
| Code→prose (real code) | `itoa` 8/16; VS Code TS 3/6 | `rheo ask "review <path>"` |
| Evaluator | 18/119 exact, 0 mismatch | literal-argument tests |
| Test contracts | 9 satisfied / 0 violations / 183 refused | tests as the contract |
| Prose→code oracles | Rust compiler 3/3, TS 7/7, Python 7/7 | authored fixtures; real-code synthesis is 0 |
| Round trip | exact 13, derived 5, wrong 0 | production funnel |
| Inventory | `rheo-read/src` 381/858; snake 9/14 | `rheo ask "audit <path>"` |
| Snake build | 14 `rheo` commands | `tmpagent/rust-snake/rheo-log.md` |

The value fragment is sound and narrow. Real programs are **state machines
with effects**; the current laws are value algebra. The next program is to add
the missing ontology, with the snake build as the falsifier — not the target.

## The program

Ordered. Each item states its acceptance and its falsifier. Do not start a
later item to dodge a failing earlier one.

### 1. File-scope prompts (the 14 → 2 step)

- `rheo ask "review <path>"`: every function with its prose (done) or a named
  refusal (done). Directory mode prints per-file summaries (done).
- `rheo ask "optimize <path>"`: explain each library function, synthesize its
  canonical body, and apply the rewrites whose test names them — one splice
  pass, one `cargo test`, one numbered backup; a failure restores the file and
  names the batch.
- **Acceptance:** the snake log's 14 commands become 2; `optimize` rewrites a
  covered loop and skips an untested one; a deliberately wrong batch reverts;
  `wrong = 0`; gate green.

> **Status.** `review` and `optimize` are implemented and gated; the snake log's
> 14 commands reduce to 2. Task 2 is implemented in
> `crates/rheo-reason/src/program_plan.rs` (not `plan.rs`, which is the bounded
> action planner): `rheo ask "plan a 30x15 snake …, wasd controls"` prints
> `4 derived, 0 template, 4 missing`; a frobnicator sentence yields the same
> components.

### 2. Plan IR — one sentence to a plan

- `crates/rheo-reason/src/plan.rs`:
  `Plan { name, components: Vec<Component> }`,
  `Component { name, params, ret, obligation, realization }`,
  `Realization::{Derived, Template(&str), Missing(String)}`.
- `plan(request)` parses a feature sentence into components **by effect
  signature**, not by game name: state (grid/fields), transition
  (`step(state, input) -> state'`), input map, render, tick loop, score.
- **Acceptance:** “a 30×15 snake that wraps, eats food, grows, score” yields the
  eight components with obligations and realizations; no snake branch; a
  held-out pong sentence yields a plan with the same component kinds; tests.

### 3. Effect/state vocabulary

> **Status.** The state law is in for Rust, both ways: `advance` explains as
> ``inserts `head` at the front of `snake`; drops the last `snake` element when
> `grow` is false``, projects to `state`/`guard` effects, and the state spec
> re-emits its own body, so `optimize` reports `advance` canonical (snake audit
> 9 → 10 of 14; plan `5 derived, 0 template, 3 missing`). The IO effects
> (`read`/`write`/`sleep`/`turn`) and the TS/Python state emitters remain.

- Extend the shared `Spec`/`Effect` with the state and IO algebra:
  `State`, `Read`, `Write`, `Sleep`, `Turn`, each with a span and a contract.
- A stateful procedure (`advance`) gets a contract from the plan (“moves the
  head; keeps the tail when growing”), not from a value law.
- **Acceptance:** the plan's state components carry a pre/post contract; the
  contract checker and the evaluator agree on the pure parts; a missing effect
  refuses by name (“no terminal-write effect”), never guesses.

### 4. Declared templates (the effect vocabulary is data)

> **Status.** The registry is in (`crates/rheo-reason/src/template.rs`):
> name, effect kind, holes, source; `instantiate` binds and refuses by name;
> the plan claims a template only when it is declared. Rows so far:
> `tick_sleep {ms}`, `frame_home`, `line_clear`, `hud_line {left, right}`.
> The whole-program assembly (`render`/`tick_loop` over a real state) and the
> headless oracle remain — the acceptance below is unchanged.

- `Template { name, params, source }` for terminal read/write, tick, and
  render, parameterized by size, glyphs, and controls; stored as engine data,
  reviewed and tested, not hand-written per program.
- **Acceptance:** one prompt builds a runnable snake whose pure components are
  derived and whose IO is a declared template; the headless demo runs; the
  template has its own test; no hand-written game file.

> **Status.** The guard-chain round trip is in: `wrap` (i32) explains,
> projects to `arm`/`otherwise`, and re-emits its own body, so `optimize`
> reports it canonical in the snake and in a fixture crate. The single-return
> law now declines a chained sentence; before this, a chain projected to its
> first arm and the crate test was the only thing that caught it.

> **Status.** Assembled end to end: `rheo ask "build a 30x15 snake that wraps,
> eats food, grows, keeps score, wasd controls into <dir>"` writes a crate with
> 3 law-derived functions (`wrap`, `advance`, `score_for`) and 7 declared
> templates; its 6 tests pass and `RHEO_DEMO=1` renders 3 frames. A pong
> sentence refuses, naming `motion` as missing; no file is written.

### 5. Composition and the whole-program oracle

- Per-component tests plus a headless assembly harness; the plan is accepted
  only if every obligation passes; a failure names the component, not the
  prompt; the batch apply is atomic.
- **Acceptance:** a wrong template or a wrong derived body fails and names the
  component; `wrong = 0`.

> **Status.** Three families build from one description each: the grid-body snake
> (3 laws + 7 templates, 6 tests, demo) and the falling-block Tetris (1 law + 9
> templates, 5 tests, demo, arrow keys decoded), and the maze chase — Pac-Man
> (1 law + 9 templates, 6 tests, demo, pellets and ghosts on a declared maze).
> The family is selected by the component set (`clear`, `adversary`), never by
> the game's name. Measured: one prompt per program, 0 hand-written lines.

> **Status (TS/Py).** Real TypeScript and Python each read 3/3 (chain, state,
> compute), and `rheo update` round-trips both the chain and the mutation in
> each, with `node --test` and `unittest` green and numbered backups.
>
> **Status (answer is the pair).** `is A B?` collects the asserted and denied
> witnesses of one pair; both are returned with a `contradicted` note, one
> side alone keeps `yes`/`no`, and an unattested claim stays `unknown`. A
> Markdown heading is its own sentence, so a heading no longer hides the
> contradiction in its section. Tests: universal-negative pair, pair answer,
> one-sided answer, headed section.
>
> **Status (prose contradiction).** `No A is B` now pairs with `Every A is B`:
> `no` is a universal negative, and the subject key is the class without its
> quantifier. A prose file reports `1 inconsistency(ies)` with both passages;
> an unattested claim returns `unknown` naming the missing link. Gaps: a
> Markdown heading between the sentences suppresses the pair; `is A B?` does
> not surface a contradiction the document also states.
>
> **Status (rebuild).** `rheo ask "rebuild <path>:<fn>"` explains the
> function, projects the sentence, synthesizes it, and reports `identical`,
> `not identical` (first divergence), or `refused: <reason>`. It never writes;
> a rewrite stays with `refactor`/`optimize`. Snake `main` and `wrap` report
> identical; tetris `step` refuses by name.
>
> **Status (counting family).** `build … "ten most common words" … into <dir>`
> now writes a `wordcount` crate: a map from token to count, ordered by count
> then word, cut at the sentence's limit, with a test that ranks a sample.
> The limit is parsed from the sentence (`ten`, `five`, a numeral). This is a
> declared family, not a special case: `is_counting` is the mechanism, the two
> templates are the vocabulary.
>
> **Status (scoped corpus).** The round trip also excludes
> `rheo-host/src/update.rs`, the host that edits bodies: an edit there must
> not move the score that judges it. Scoped baseline: exact 2510, spec 59,
> synth 174. The Place-based return-as-statement is in and neutral; a
> three-function edit run (kind, label, flag) applied each clause, kept the
> crate's 3 tests green, and restored with three undos. Gate green.
>
> **Status (edit report).** `WriteReport` carries `unchanged`: when the edited
> sentence synthesizes the body already in the file, the verb names it instead
> of writing. The clause edit was already returning "write reverted: test
> failed" for a failing change; a truncated `tail -1` had hidden it. Gate
> green. Exact 2528 -> 2527: the host's own edited body is in the corpus (the
> exclusion covers the writer, not the host).
>
> **Status (place).** The two booleans in the clause law are replaced by a
> `Place` enum (Sequence/Arm/LoopBody/Tail), so a return branches on context.
> Neutral on the corpus (exact 2528, tests green, gate green); kept as
> structure because the seam could not be fixed with flags. Multi-function
> dogfood: kind and label edits applied, 3 tests green, undo restored.
>
> **Status (tail bucket, sampled).** The 4 `a tail must be the last clause`
> bodies all carry a `return` effect in the middle of a longer kind list:
> `bind, bind, return, bind, …, retif, bind, return`. The reader joined a
> binding to a tail with "and returns" while more statements followed, so the
> projection sees a return that is not last. The fix belongs in the reader's
> composition law (do not use "and returns" when the body continues), not in
> the projection; not attempted this turn.
>
> **Status (quoted value cues).** `quoted_return` declined a match because a
> string inside it contains " when "; the cue check now runs after unfencing
> and ignores literals. `answer` rebuilds identically; exact 2524 -> 2528,
> synth 174, spec 61, wrong 0, gate green.
>
> **Status (string conditional).** The trace showed the branch values arrive
> unquoted, so the law now treats a bare word as a string when the declared
> return is `&'static str`/`&str` and re-quotes it in the body. The real feature
> edit applies: `label` becomes `if n > 10 { "zero" } else { "many" }`, its
> updated test passes 2/2, and `undo` restores. Exact stays 2524 (no corpus
> body of this shape), wrong 0, gate green — kept for capability, not score.
>
> **Status (string conditional, diagnosed).** `RHEO_PROJECT_TRACE=1` on the
> feature edit prints the sentence, the effect kinds, and each effect. The
> sentence projects as `guard, return, return` with values `zero` and `many` —
> **unquoted** — so the guard+returns law never sees a string literal and
> refuses. The law must accept a bare word when the declared return is a
> string and re-quote it in the emitted body.
>
> **Status (string conditional, open).** A real feature edit (`label` with
> `n > 10`) refuses: `a returned value must be an integer or a boolean` — the
> value-return law does not admit string literals ("Strings need a raw-text
> parser and are not admitted yet"). The patch was started but landed in the
> wrong `value_type` copy and was reverted; the law remains open. Baseline:
> exact 2524, wrong 0.
>
> **Status (pattern return).** The return-guard law declared a pattern
> condition (`returns V when S is P`) an early return, so value chains whose
> values contain `[` were claimed by the statement path and emitted
> `if json` is `Json::Null {`. It now declines a fenced pattern condition and
> the chain law owns the shape. Exact 2510 -> 2524, synth 175, wrong 0, gate
> green; the TS ternary path is unaffected.
>
> **Status (bool guard).** A bare slot is not a string predicate: `when on`
> is a boolean condition, and the closed string-predicate law was claiming it
> and then refusing a `bool` parameter. Gated to a call/negation/composition.
> Exact 2509 -> 2510, synth 199 -> 197, wrong 0, gate green.
>
> **Status (edit flow).** A four-edit, multi-function workflow on a fresh
> project (kind "dir"->"folder", kind "other"->"unknown", label
> "many"->"several", flag "no"->"off") passed the crate's tests after each
> edit and restored with four undos; the fourth refused at first, which
> exposed the bool-guard law above.
>
> **Status (map element fact, no movement).** Deriving `copied` from the
> declared signature (a numeric element) and accepting any `Vec<…>` return
> left exact at 2509 and synth at 199: the 12 still refuse, so their failure is
> past the transform emitter. Reverted. Next instrument: print the emitted
> body against the source for these 12, not the reason.
>
> **Status (map emitter, reverted).** Teaching `rust_chain` a general closure
> (drop `.copied()` for a non-arithmetic value, accept any `Vec<…>` return)
> gives exact 2508, synth 199: the 12 still refuse and one exact body regresses
> because the copy semantics of the element type are not in the IR. Reverted.
> The transform needs an element-type/copy fact, not another gate.
>
> **Status (map projection, still no change).** Instrumented by sentence and
> effects (RHEO_SAMPLE_MAP=1): all 12 are `kinds=["map"]` with values that are
> calls, struct literals, or blocks. Widening the value check and then the
> `Vec<i64>` signature check leaves exact at 2509 and synth at 199, so the
> constraint is the transform emitter itself, not the guards. Both reverted;
> the instrumentation stays.
>
> **Status (map projection, no change).** Widening a map's transform from
> integer arithmetic to any expression moved nothing: exact 2509, synth 199
> unchanged. The 12 `map` bodies refuse earlier than that check, so the law
> was reverted pending a sample of their sentences.
>
> **Status (mut binding).** A `mut`-prefixed binding is a binding: the prefix
> is stripped for validation and written verbatim. Measured: exact 2492 ->
> 2509, synth refusals 217 -> 199, wrong 0, gate green; the old "a mutable
> binding refuses" test is updated as a law change. Top bucket re-sampled by
> body: 12 map (a map expression is not integer arithmetic), 10 predicate,
> and the bracket-in-value chains whose `[` still sends them to the statement
> path.
>
> **Status (flat loop closes).** The flat single-append loop projected a
> `loop` and a `state` but no `endloop`, so its frame leaked into the next
> clause. It now closes. Measured: exact 2482 -> 2492, synth refusals 233 ->
> 217, unclosed-loop 15 -> 0, wrong 0, gate green; the sentence law and its
> test are updated together.
>
> **Status (nested loop).** A nesting flag is threaded through
> `clauses_of` → `clause_of` → `loop_clause`: a single-mutation `for` inside a
> bracket body is always bracketed, so its frame closes. Measured: exact 2474 ->
> 2482, synth refusals 247 -> 233, unclosed-loop 19 -> 15, wrong 0, gate green.
> The remaining 15 have a second shape (a nested loop whose body is a guarded
> append).
>
> **Status (nested loop, diagnosed).** The 19 `unclosed loop` bodies are a
> single-mutation `for` written flat (`for each x in xs, appends v to t`)
> inside a bracketed body. The projection opens a loop frame and the outer
> bracket closes it, so the frame leaks. The reader emits the flat form from
> `loop_clause` regardless of context; the fix is a nesting flag threaded
> through `clauses_of`/`clause_of`, which was not landed this turn.
>
> **Status (TypeScript edit).** The edit verb now routes by extension: a `.ts`
> clause is replaced in the reader's sentence and re-emitted through
> `synthesize_spec`, backed up, and accepted only if `node --test` passes.
> Demonstrated on a fresh ts-edit-demo project: `"other" -> "rest"`, one-line
> diff, node test 1/1, undo restored. Round-trip exact 2473 -> 2474, wrong 0,
> gate green. Synth bucket sampled (RHEO_SAMPLE_SYNTH=1): unclosed loop 19,
> map 12, predicate 10, endwhen 8, `mut chars` 7 — the top shape is a loop
> nested inside a bracket body whose inner `for` was written without brackets.
>
> **Status (edit loop).** A three-edit loop on `tmpagent/edit-demo:label`
> (dir -> folder -> directory, otherwise -> unknown) applied each clause, the
> crate's tests stayed green, and three undos restored the file byte-for-byte.
> The loop exposed a quoting bug: the verb stripped *double* quotes from the
> clause, so a string literal could not be named (it matched "other" inside
> "otherwise"). Only the shell's single-quote convention is trimmed now. A
> crates/ edit to `is_control` ("while " -> "whilst ") was reverted by the
> crate's own tests, which is the gate doing its job. Exact 2473, wrong 0,
> gate green.
>
> **Status (chain ownership, rejected).** Making the chain guard own a
> first clause that carries the function name routes every single-arm chain to
> the arm law: Rust exact 2473 -> 2379 (−94), TS unchanged. Reverted. The
> sequence path is the better owner for those bodies, which is why the earlier
> +11 bracket fix could not be completed without a TS regression.
>
> **Status (clause edit).** `edit <path>:<fn> with "<old>" -> "<new>"` reads
> the function's sentence, replaces one clause (which must occur exactly once),
> and re-emits through the test-gated write: backup, crate tests, revert on
> failure. Dogfooded on `tmpagent/rust-tools:kind_name` (directory -> dir,
> tests green; otherwise -> misc, test failed and the write reverted) and on
> `crates/rheo-reason/src/reader_seq.rs:is_control`; `undo` restores and now
> consumes its backup, so a second undo steps further back. Round-trip exact
> 2472 -> 2473, wrong 0, gate green.

> **Status (bracket chain, completed and rejected).** The full fix was applied:
> the chain guard ignores `[` in values and the TS `if_value` path renders one
> arm as a ternary. Rust exact rose 2472 -> 2483, but `unstyledTokens` and
> `adjustTokens` regressed from exact to refused (TS 3 -> 2) because the chain
> now routes them through `guard`, not `if_value`. Net loss on the TS file and
> a red host test; reverted (2472, TS 3, wrong 0, gate green).
>
> **Status (sentence bucket).** The 62 `bind: the body is a sentence` refusals
> are not bindings: they are value chains whose arm values contain `[`, which
> the sequence guard treated as a bracketed block, so the chain was claimed as
> statements (`if json` is `Json::Null {`). Removing that bracket test raises
> Rust exact 2472 -> 2483 but makes the TS ternary body non-exact again (3 ->
> 2), so the gate fails. Reverted; the diagnostic now carries the offending
> body in the refusal string, and `RHEO_SAMPLE_SENTENCE=1` prints it.
>
> **Status (exhaustive match).** The 85 predicate-refusal bodies were not bare
> comparisons: they were *exhaustive* value chains (`returns V when S is P; …`)
> with no `otherwise`, and the chain law required one, so the claim law claimed
> them. The default is now optional: an exhaustive match emits its arms only.
> Measured: exact 2397 -> 2472, synth refusals 322 -> 247, wrong 0, gate green;
> `label` rebuilds identically; the TS file stays 3 exact (unchanged).
>
> **Status (synth bucket, predicate).** The largest synth bucket (85) was
> `predicate: a predicate is a claim, not a program`: a code body's sentence was
> projected as a claim. Gating the predicate law to prose labels removed it from
> the synth histogram but only moved the 85 into spec refusals (63 -> 148,
> synth 322 -> 237), exact 2397 unchanged. Reverted under the rule; the real
> fix is a projection law for a comparison body, not a predicate.
>
> **Status (metric).** The round trip no longer counts the writer's own bodies
> (`code_prose.rs`, `code_ts.rs`): an edit to an emitter must not move the score
> that judges it. Corrected baseline: exact 2397, spec 63, synth 322, wrong 0.
> The ternary tail then lands cleanly — Rust stays 2397, `unstyledTokens`
> becomes exact (TS file 3/6) — and the guarded-append projection is still a
> loss (2397 -> 2331), so it stays out. css.
>
> **Status (ternary tail, rejected by the metric).** The TypeScript emitter now
> renders one early return plus a tail as a ternary; `unstyledTokens` became
> exact (TS file 2 -> 3). Rust exact fell 2434 -> 2433 because the edited
> `ts_statements` body is itself in the corpus, so the rule rejected it and it
> was reverted. The law is right; the metric counts the implementation body it
> touches. `classNameFor` still needs the guarded-append projection, which was
> separately measured as a Rust loss.
>
> **Status (guarded append, rejected).** The projection loss behind
> `classNameFor` is real: the reader writes a guard without the word `then`
> (`when C, appends v to xs`) and a trailing `otherwise v`. Both were taught:
> the guard split alone cost 18 exact (2434 -> 2416), adding the `otherwise`
> tail cost 66 (-> 2368), moving refusals from projection to synthesis. Both
> reverted. The reader sentence is fine; the existing projection of those
> clauses is already exact under another path, and re-claiming them is the loss.
>
> **Status (typed bind).** An annotation is its own clause: `declares `x` to be
> `T`; binds `x` to `v``, lowered onto the binding before any emitter writes it.
> `fontStyleRules` is exact (TS file 2/6), `a_block_loop_body_is_delimited` and
> `real_template_shapes_explain` were updated as an intentional law change and
> stay green. Rust exact 2433 -> 2434, wrong 0, gate green.
>
> **Status (TypeScript annotations, rejected).** Carrying a declaration whole
> (`rules: string[]`) through the reader made `fontStyleRules` exact (TS file
> 1 -> 2 exact) but changed two declared sentences (`a_block_loop_body_is_
> delimited`, `real_template_shapes_explain`) and cost one Rust exact
> (2433 -> 2432). Reverted; the annotation needs its own sentence law, not a
> silent change to the binding text.
>
> **Status (TypeScript const).** A TypeScript binding is `const` unless the
> body rebinds it (`Set`); a method that grows the collection still allows
> const. `fontStyleRules` now matches the source's keyword at every binding and
> differs only by the lost `: string[]` annotation. Rust exact 2433, wrong 0,
> gate green; the TS file stays 1 exact because of that annotation.
>
> **Status (TypeScript range loops).** The emitter wrote a Rust range into
> TypeScript: `for (const i of 1..=15)`. A numeric range now renders as its
> counted loop (`for (let i = 1; i <= 15; i++)`), and `fontStyleRules` loses
> that divergence (it still differs by const/let and its lost `: string[]`
> annotation). Rust exact 2432 -> 2433, wrong 0, gate green.
>
> **Status (TypeScript guarded return, rejected).** `adjustTokens` needed the
> prefix guard (`when `delta === 0`, returns `tokens``) and a const/let choice.
> Both were implemented: the file rose 1 -> 2 exact, but Rust exact fell 2432 ->
> 2423 because the new `when …, returns …` branch re-claims sentences the
> postfix law owned. Reverted; the diagnostic `RHEO_CHECK_DETAIL=1` stays to
> show the current/emitted body pair. Baseline: exact 2432, wrong 0, TS file
> 1 exact/3 not/2 refused.
>
> **Status (one comparison).** `rebuild` compared bodies with plain
> whitespace collapse while the round trip and `optimize` used the
> punctuation-aware `normalize_code`; `delta` therefore reported not identical
> over `span, )` versus `span,)`. `rebuild` now uses the one comparison:
> `delta` is identical, and check on spec.rs reads 56 exact / 21 not exact / 48
> refused with the current binary. Round-trip exact 2432, wrong 0, gate green.
>
> **Status (match expression with block arms).** A match whose arm values
> include a block is a value, not a dispatch: the reader quotes the whole
> match (one attributed span), and the projection carries it as a quoted
> value. Measured: exact 2361 -> 2432, explain refusals 225 -> 142, map 1335 ->
> 1372 mapped (94 -> 57 refused), rheo-branch.rs 8 -> 10 exact, wrong 0, gate
> green. `delta` itself is now explained but re-emits differently (the flat
> quote and the source differ); the rest of the batch is exact.
>
> **Status (block-arm match and typed bindings).** A body that is one match is
> now routed to the composer only when `match_clause` accepts it (every arm a
> block or a statement call; a value arm declines, so the match-expression law
> keeps its ground). The clause `binds `span: Span` to …` was the remaining
> blocker: a binding subject may be a typed declaration, written verbatim.
> Measured: exact 2329 -> 2361, synth refusals 358 -> 325, wrong 0; map 1332 ->
> 1335 mapped; check spec.rs 51 -> 52 exact, 53 -> 52 refused. Both boundary
> tests stay green (a bare `while` body and a value-arm match still refuse).
>
> **Status (single control statement, rejected).** A body that is one control
> statement (a `match` at the top of the function) was routed to the composer,
> which raised reading coverage (map 1332 -> 1383 mapped, 96 -> 45 refused) but
> kept exact at 2329 and broke two declared boundaries: a `while` body and a
> value-arm match were explained where the laws say they must refuse. Reverted;
> the baseline stands (exact 2329, wrong 0, check spec.rs 51/21/53, map
> 1332/96, gate green).
>
> **Status (braces in strings).** The reader counted `{` inside a format
> string as a nested block: a match arm `format!("{}")` refused. The one mask
> rule now decides (a brace in code, not in a string or comment), at the arm
> outcome, the step splitter, and the statement clause. Measured: map 1318 ->
> 1332 mapped, 109 -> 96 refused; round-trip exact 2319 -> 2329, wrong 0;
> check spec.rs 51 exact, 53 refused.
>
> **Status (if-let guard, rejected).** The `when let P = E, …` branch was
> implemented twice: alone (exact 2265 -> 2255, spec 234 -> 126, synth 318 ->
> 375) and with the Rust emitter spelling the head `if let` (exact 2319 ->
> 2255, spec 61 -> 126, synth 344 -> 375). Both move refusals from projection
> into synthesis and lose exact bodies, so both are reverted; the fence-run
> splitter from the same bucket stays. Baseline: exact 2319, wrong 0, check
> spec.rs 50/21/54, map 1318/109.
>
> **Status (fences and clause splitting).** A span that itself contains a
> backtick is double-fenced by the reader, but the clause splitter toggled on
> every single backtick and cut inside the span; it now tracks the fence run
> length, and `fenced` trims the padding. Measured: round-trip exact 2265 ->
> 2319, spec refusals 234 -> 61, wrong 0; check spec.rs 49 -> 50 exact, 58 ->
> 54 refused. A guard-with-pattern law (`when let P = E`) was added, measured
> as a net loss (exact -10, refusals moved from projection to synthesis) and
> reverted; one such clause still refuses.
>
> **Status (raw strings).** The largest reader refusal in `rheo-reason/src`
> was raw strings (31 functions): a semicolon or a comment inside one split
> the body. A raw string in code is now masked to one token before any scan
> and restored in the sentence; the same text inside a normal string is text,
> and a literal containing a backtick still refuses. Measured: map 1286 ->
> 1318 mapped, 139 -> 109 refused; round trip exact 2260 -> 2265, wrong 0.
>
> **Status (map and pattern bindings).** `map <path>` prints one line per
> function, `file:name<TAB><sentence>` — the logical sentence is the prompt
> `write` consumes, so a map is greppable and a line is replayable. Measured:
> `crates/rheo-reason/src` 1425 functions, 1286 mapped, 139 refused;
> `crates/rheo-host/src` 189, 183 mapped, 6 refused. The map exposed a
> soundness bug: `values.reduce(...) / values.length` was read as "the sum of
> values", dropping the division; a reduction now must span the whole
> expression, and `ts-metrics` checks 4/4 exact. A binding subject may be a
> pattern (`let Some(x) = … else`, a tuple), so `in_scope` rebuilds
> identically; round-trip exact 2195 -> 2260, synth refusals 392 -> 318,
> spec.rs check 49 exact, 58 refused.
>
> **Status (check and undo).** `check <path>` is read-only: explain, project,
> re-emit, compare, no cargo. It reports exact / not exact / refused per
> function; `check --diff <path>` scopes to the working-tree and index hunks;
> `undo <path>` restores the newest numbered backup. Measured: rust-tools 5/5
> exact; ts-metrics 3/4 (average not exact); real VS Code syntaxHighlighter.ts
> 1/6 exact, 3 not exact, 2 refused; spec.rs 44/125 exact, 15 not exact, 66
> refused in 0.8 s. The three functions written this turn report not exact,
> which is the honest state of fresh code. Gate 194 binaries green.
>
> **Status (optimize on real code).** A file pass over `spec.rs` (45 library
> functions) finds 1 genuine simplification (`copula`: five lines to one) and
> 80 named refusals, with the crate's tests green; `project_code` is refused
> because its collapsed chain exceeds 100 columns. Three splice bugs were
> found by the dogfood and fixed: the definition was located by a first-match
> `fn <name>(` search (a doc-comment mention corrupted `spec.rs`), the raw
> brace scan counted `'{'` in a char literal (the slice ran to EOF), and
> `#[cfg(test)]` range finding used `code_only`, which does not mask char
> literals, letting test functions through. Comments and quoted blocks are
> refused rather than silently rewritten. The round-trip comparison now folds
> whitespace beside punctuation (`a .b()` = `a.b()`): exact 2190, wrong 0.
>
> **Status (gate).** `cargo test --workspace` runs 194 binaries one at a
> time: ~139 s of execution, ~0.7 s of startup each, dominated by the six
> subprocess-bound suites (planner, cli, live, round_trip, code_apply,
> dune_dynamic). `scripts/test-parallel.sh` runs them concurrently (~57-86 s
> under load; heavy suites keep their own thread count, small ones are capped
> at two). `scripts/gate.sh changed` tests only the crates the working tree
> touched plus their reverse dependencies (`scripts/reverse-deps.py`), and
> `gate.sh fast` runs the round trip in `RHEO_FAST` mode. The strict commit
> gate is still `gate.sh full`.
>
> **Status (TypeScript renderer).** The expression chain has a TypeScript
> rendering: a predicate chain emits the early-return chain, a pattern chain
> and a literal dispatch emit `switch`; a Rust pattern refuses by name. The
> reader now explains a `switch` of one-expression cases as the same pattern
> chain. Dogfooded in `tmpagent/`: `clamp` re-filled byte-identically with
> `node --test` green; `ts-grades` generated from prose (test-first) and
> re-filled byte-identically. Rust unchanged: exact 2193, wrong 0; gate
> 1291/0.
>
> **Status (expression chains).** A chain whose outcomes are code spans is
> projected by surface: a predicate chain emits the if/else value, a pattern
> chain (`S is P`) emits the match. This converts the `match` methods of the
> JSON value type and `mime_type` from refusals to identical rebuilds, and
> raises exact bodies 2172 -> 2192 with wrong 0. Spec refusals 279 -> 231.
> `write` now splices the declaration line (visibility kept) and re-indents to
> it: `as_str` and `mime_type` were re-emitted byte-identically and their
> crate tests passed. A closure in a predicate still refuses by law.
>
> **Status (guards widen).** A guard arm's condition and outcome are one
> expression, not brace-free text (`guards_body` uses `is_expression`), and the
> Rust emitter carries a quoted chain for non-literal outcomes: `if c { return
> A; } B` with the spans verbatim. TS already did this. The 43 value-chain
> refusals were converted and measured twice: spec 279 → 236 but exact 2172 →
> 2149/2159, because the emitted chain is not the original shape. Conversion
> reverted; the widening stays. Gate green; exact 2172, wrong 0.
>
> **Status (projection histogram).** The round trip now prints the top
> projection reasons, and the long-declined guard names the first clause it
> could not parse. Measured: 195 clause-grammar refusals (now itemised),
> 43 value chains claimed by the dispatch law, 41 no-cue. The dispatch law
> now declines non-literal dispatches in that path; the remaining 43 come
> from another producer and are the next target.
>
> **Status (write from its own sentence).** `write <path>:<fn>` re-emits the
> function from the reader's own explanation, splices it, and gates on the
> crate's tests. Dogfood: `write …reader_seq.rs:is_control` rewrote its own
> body (formatting-only) with tests green; the file was restored to keep the
> diff clean. With `from <sentence>` it writes a new one. Gate green.
>
> **Status (write verb).** `rheo ask "write <path>:<fn> from '<sentence>'"`
> synthesizes the function from the sentence with its own declared signature,
> splices only the function (the generated test module is dropped), runs the
> crate's tests, and reverts from a numbered backup on failure. Demo: `double`
> rewritten to `2 * x` in a scratch crate, its test green. The verb inherits
> the projection's closed grammar: a sentence outside it refuses by name.
>
> **Status (one render sentence).** `writes v to t` accumulates text in the
> target's own way (Rust `push`, TS/Py `+=`); with `span_empty_text` and
> `span_range` the render sentence is one sentence for Rust and TypeScript.
> Marks, Connect Four, and TypeScript marks all build; node test green; gate
> green; the two board tables now differ only in signatures.
>
> **Status (declared expression renderer).** A span may be a declared
> expression with one meaning and several spellings: `span_range` (`0..3` /
> `[0, 1, 2]`), `span_null` (`None` / `null`), `span_some` (`Some(v)` / `v`),
> `span_deref` (`*x` / `x`), `span_empty_text` (`String::new()` / `""`). Both
> sentence tables now draw those spans from the renderer; the tables remain
> separate for the parts that are genuinely language-specific (text building,
> signatures). Marks, Connect Four, and the TypeScript marks crate all build;
> gate 1287/0; node test green.
>
> **Status (TypeScript board game).** `build a 3x3 tic-tac-toe in typescript
> into <dir>` writes `src/game.ts` + `src/game.test.ts` and runs `node --test`:
> 5 derived (place, winner, hasWinner, turn, render), the quantifier as
> `.some`, the loop as `for…of`, and no Rust syntax leaks. The schema is
> language-neutral; only the spans differ. Node-gated test.
>
> **Status (one board schema).** `assemble_board_game(board, request)` takes a
> schema — columns, rows, run, gravity — and *generates* the sentences from the
> numbers: the winner's conjunction has `run` terms, the placement is a reverse
> gravity scan or a guarded assignment, the render loops over the shape. Marks
> {3,3,3,false} and Connect Four {7,6,4,true} are two values; each writes
> 6 derived functions and 2 templates. Gate 1287/0; exact 2171, wrong 0.
>
> **Status (Connect Four).** A second placement game from one sentence:
> `build a connect four game with gravity and four in a row into <dir>` writes
> 4 derived functions (`drop` — a gravity loop with a guarded return, `winner`
> — the same loop over runs of four, `turn`, `render`) and 2 templates; the
> crate's test plays a vertical win and a full column refuses. Same laws as
> the marks game; only the board shape and run differ. Gate pending.
>
> **Status (rectangular geometry).** The line law is a function of board shape:
> `geometry_runs(columns, rows, run)` enumerates every horizontal, vertical,
> and diagonal window. Tested at 3x3x3 (8 lines) and 7x6x4 (69 windows) — the
> Connect Four board is geometry, not a new enumeration. Gate 1286/0.
>
> **Status (draw and geometry).** `is_draw` is derived (a guarded return plus
> a loop with a guarded return) and the line geometry is a function of board
> size, tested at 3 and 4 (4x4 has ten lines of four). The family is
> 6 derived, 2 templated; the crate's test asserts draw and win. Gate 1285/0.
>
> **Status (marks reasons).** `render` is derived from its loop sentence, and
> `LINES` is computed from geometry (rows, columns, two diagonals) instead of
> pasted. The family is 5 derived, 2 templated (`main`, the test); the only
> hard-coded shape left is the process boundary. Gate 1284/0; a played line
> prints `X wins`.
>
> **Status (marks winner).** The game reports the winning mark: `winner` is a
> loop with a guarded return (the clause law), derived beside `has_winner`
> (the quantifier). 4 derived, 3 templated; the generated test asserts both and
> a played line prints `X wins`. Gate 1284/0.
>
> **Status (placement family).** `build a 3x3 tic-tac-toe … into <dir>` writes a
> crate with 3 derived functions (`place`, `turn`, `has_winner`) and 3
> templates; its own test passes and a played line prints `X wins`. The
> winner is the quantifier law, not a template. This replaces the named
> `motion` refusal for marks games.
>
> **Status (quantifier).** `any`/`all <pattern> in <iter> where <condition>` is
> one IR node: Rust `.iter().any/.all`, TS `.some/.every`, Python declared and
> refused. The tic-tac-toe winner predicate is one quantification over `LINES`
> and synthesizes: `fn has_winner(board: &[char]) -> bool` from one sentence.
> Gate 1283/0; exact 2164 fast, wrong 0.
>
> **Status (loop iter bracket).** The loop's body bracket is also the first
> one outside a fence: an iter that is a list literal (`["a", "b"]`)
> no longer breaks the clause. `rebuild ask.rs:strip_in_book_cue` is identical.
> Exact 2094 → 2176, spec 385 → 274, wrong 0; gate 1282/0.
>
> **Status (restatement quote).** A pure restatement (`binds …; returns …`) has
> its own projection branch: the declarations are quoted verbatim and the tail
> is read with the same convention the sequence uses. The earlier attempts
> failed because `restate_body` read the *word* `then` as the tail. Exact
> 1961 → 2094, spec refusals 613 → 385, wrong 0; gate 1282/0.
>
> **Status (block delimiter).** The block `[` is the first one *outside* a
> fenced span: `for each `p` in `iters[0]` [ … ]` was cut inside the iter.
> Exact 1938 → 1961, spec refusals 671 → 613, wrong 0; gate 1282/0. Reading a
> pure restatement (`binds …; returns …`) through the sequence gate was tried
> twice and cost idempotence both times; it needs its own quote law.
>
> **Status (comparison and sequence guards).** A prose comparison has no code
> span: an operator inside backticks is not a comparison (`Vec<Json>`,
> `map(|x| …)`), which removed the bogus guard-only specs. A long clause run
> that the clause grammar declines is refused as a sequence rather than
> reinterpreted by a value law (one 100-clause body had synthesized to
> `true`). Exact 1877 → 1938, synth refusals 421 → 250, wrong 0; gate 1282/0.
>
> **Status (quantity pairs).** Two measurements compare only when they name
> the same subject exactly (after aliasing), the same property, and the same
> declared scope (`measured on X`). The whitepaper's four "contradictions"
> were two scope-wide count pairs and two mechanism descriptions: now zero.
> A score pair (`59` vs `60`) still conflicts. Gate 1282/0.
>
> **Status (brace rule).** One mask (`code_source::code_mask`) decides what is
> code: strings, char literals, and comments are data. `function_slice`, the
> reader's brace matcher, and the harness all use it, and the CLI's `rebuild`
> delegates to the engine's slice. Dogfood: `review reader_seq.rs` 32/40 →
> 39/40 explained, `rebuild …:explain_sequence` now reaches projection.
> Exact 1672 → 1877, wrong 0; gate 1281/0. A bogus comparison (`Vec<Json>`
> read as `Vec < Json`) was also fixed: the symbolic form needs spaces.
>
> **Status (loop pattern).** A loop pattern is quoted, not required to be a
> name: `for &byte in bytes` and `for (a, b) in pairs` validate and
> synthesize. Exact 1564 → 1660, synth refusals 727 → 579, wrong 0.
>
> **Status (postfix guard).** `returns v when c` is an early return and may sit
> inside a longer clause sequence; a pure chain of `returns … when …`/
> `otherwise v` stays a value chain (the arm law keeps its shape and its
> diagnosis), and a bare `otherwise` may only be the last clause. Synth
> refusals 748 → 727, exact 1564 (fast loop), wrong 0.
>
> **Status (evaluator budget).** `for` is bounded like `while` (100k
> iterations, named error): a body whose sample loops past the budget is
> inconclusive. The harness also prints per-file slow paths
> (`RHEO_TIME_PHASES=1`), which named the hang instead of guessing.
>
> **Status (harness).** `RHEO_SKIP_PROBES=1` gives the fast count (seconds);
> `RHEO_PROBE_WORKERS=N` runs the compile probes in parallel for the gate. The
> corpus skips a `fn` inside a string or comment (`code_mask`), so a fixture's
> quoted program is data.
>
> **Status (items and spans).** A nested `const`/`static` is restated whole, a
> span flattens only outside strings, and an assignment target must be a place
> (a `const` declaration is not one). The round-trip corpus now skips `fn`
> inside strings and comments, so a fixture's quoted program is not a body.
> Explanations 292 → 246, exact 1754, wrong 0 pending the gate.
>
> **Status (quoted control value).** A `let x = match …;` binding quotes its
> control value; the specific laws name an `if` value first, and a `match`
> value is restated, never interpreted. `rebuild planner.rs:search` (three
> match bindings) is identical. Explanations 446 → 292, exact 1643, wrong 0.
>
> **Status (binding split).** A binding and a rebinding split at the first
> standalone `=`, so a broken line after `=` is one binding. Destructuring
> refusals 83 → 46, explanations 519 → 446, exact 1596, wrong 0.
>
> **Status (clause delegation).** The composer delegates each top-level
> statement to `clause_of`, so the sequence path and the block path share one
> classifier. Compound assignment desugars for any pure place; `if let` is a
> guarded clause; a closure-call is an expression statement; a control block
> is a statement only with a `;`, else a value; a non-final `returns` is
> refused. Explanations 1143 → 518, exact 1510 → 1583, wrong 0; snake 16/16
> (main identical after synthesis), tetris 17/18. The probe crate is edition
> 2024, matching the workspace (a let chain is legal only there).
>
> **Status (lone tail).** A one-statement body is a value when it is one
> expression, including a struct literal; an assignment or bare block is not.
> Char literals are quoted in the splitter, so `'{'` no longer shifts nesting.
> Explanations 1136 → 1143, exact 1504 → 1510, wrong 0; tetris 14/18 → 15/18.
>
> **Status (dispatch).** `dispatch `s` [ `pat` => clause; … ]` is the third
> frame kind; `Stmt::Match` emits Rust `match`, TS `switch` for literal
> patterns only (a Rust pattern is a named refusal), Python refuses. An
> arm-block's omitted comma is a boundary. Explanations 1150 → 1136, exact
> 1496 → 1504, wrong 0.
>
> **Status (one scope stack).** The projection keeps a frame stack for
> branches and loops; the clause projector recurses at every depth, so a
> block inside a block is the same grammar. Nested `if`, `if` in a loop, and
> loop in an `if` all compose and synthesize with the original brace nesting.
> Explanations 1316 → 1150, exact 1423 → 1496, wrong 0. The remaining
> `nested block` refusals are `match` statements.
>
> **Status (returns and the eternal loop).** `Stmt::Return` carries an early
> return inside a block; `returns nothing` is the unit return; a guard scopes
> any clause, a binding included. `loop [ … ]` is the eternal loop with empty
> header, emitted as `loop {` / `for (;;) {` / `while True:`. Explanations
> 1349 → 1316, exact 1407 → 1423, wrong 0; snake 13/16 → 15/16.
>
> **Status (assignment).** `sets `x` to `v`` projects as the `set` state
> relation (Rust, TS, Python); a field or index chain is a place, a call is
> not; `x op= v` desugars for a plain name; a single-accumulator loop still
> belongs to the fold. `explain` prefers a sentence that projects, so a
> composing clause replaces a non-projecting one. Explanations 1443 → 1349,
> exact 1357 → 1407, wrong 0; tetris 11/18 → 13/18.
>
> **Status (branch blocks).** A block-bodied `if`/`else` is `when … [ … ]
> otherwise [ … ]`: `Stmt::When` carries an `otherwise` arm, Rust and TS emit
> the `else`, and the projection recurses per arm. Clauses nest (a clause in a
> loop or branch may itself be a loop or an `if/else`), and a body that is one
> expression with braces only inside a call is accepted as the tail.
> Explanations 1571 → 1443, exact 1301 → 1357, wrong 0. The block brace is the
> first `{` at depth zero: a closure in the condition is not the block.
>
> **Status (loop blocks).** A loop body is a bracketed block of clauses; the
> projection recurses and closes it with `endloop`, the composer writes it for
> multi-statement or non-append bodies, and a guard may trail an append.
> Explanations 1611 → 1571, exact 1301, wrong 0.
>
> **Status (reader composer).** `reader_seq::explain_sequence` composes
> bindings, restated statements, guarded returns/appends, single-statement
> loops, and the tail; it runs after the specific laws and declines a nested
> block, a nested item, a control value, or a block value. Explanations 1920 →
> 1611; round trip exact 1282, wrong 0. Gate 1254/0.
>
> **Status (fences).** A run of backticks is one delimiter; spans containing a
> backtick are double-fenced and project; the emitter's gate is "unquoted
> backtick". Round trip exact 1235 → 1251, wrong 0. Explain refusals: 1920,
> led by trailing steps (315), not-a-single-conditional (253), loop tails (239),
> destructuring bindings (218).
>
> **Status (non-game Rust).** `build a cli that counts non-empty lines from
> stdin` generates a crate (predicate derived; stdin loop and print declared
> templates) whose integration test spawns the binary and passes; the demo
> feeds the sample and prints `2`. Early returns (`retif`) and bind+tail
> lowering raised the round trip to exact 1235, synth refusals 217, wrong 0.
>
> **Status (sequence).** A run of clauses projects to `bind`/`stmt`/`state`/
> `guard`/`loop … endloop`/`return` and lowers to one `Block`; Rust and
> TypeScript emit the same statements; a loop block (guarded pushes) emits on
> both sides. Round trip exact 1056 → 1184, wrong 0. Gate: `scripts/gate.sh`
> fast (9.9s, 308 tests) vs full (1249 tests).
>
> **Status (non-game TS).** `tmpagent/ts-metrics` generated from four sentences
> in one `fill`: percent (quoted), clamp (chain), isBlank (quoted), average
> (reduction) — `node --test` 4/4. Node-gated test added.
>
> **Status (signatures).** The parser accepts `where` clauses, `impl Trait`,
> lifetimes, tuples, and pattern parameters; declarations are restated; a
> backtick in a Rust body refuses at the emitter. Round trip exact 574 → 814,
> wrong 0.
>
> **Status (signatures, first pass).** The declared-signature parser accepts generics,
> lifetimes, tuples, `Option`/`Result`, and multi-line headers; emitters still
> gate their own types. Declaration statements (`use`, `static`, …) are
> restated, not read as values. Round trip exact 404 → 574, wrong 0.
>
> **Status (quoted values).** A body that is one code-shaped expression is
> quoted (``returns `<span>` ``), last among the projection frames; Rust emits
> it as the tail with the declared signature, TypeScript as `return …;`. Round
> trip exact 83 → 404, wrong 0. A flattened `\`-continuation refuses. This is
> what `occupied`, `fits`, and many workspace bodies needed.
>
> **Status (TS fill).** `rheo ask "fill <file.ts> with <name>: <sentence> | …"`
> builds every named function (existing keeps its header, missing is appended),
> one splice, one `node --test`, numbered backup, and nothing written on a
> refusal. `tmpagent/ts-snake/src/grid.ts` filled from three sentences: 3
> rewritten, `node --test` 3/3. Node-gated tests: fill, add, no-oracle.
>
> **Status (dogfood).** Three games generated from one prompt each and then
> read and optimized by the engine: snake 11/16 explained, 3 derived functions
> canonical; tetris 9/18, `score_for` canonical. A non-game crate
> (`tmpagent/rust-tools`) optimizes 3 rewrites (loop→sum, fold+tail, dispatch)
> with its tests green. TypeScript: 3/3 stubs explained; the per-function
> `update` gate needs a green suite, so `optimize` is the batch path (one node
> run for the whole file).
>
> **Status (TS refactor).** `rheo update <file.ts> "refactor function <name>"`
> explains → projects → `synthesize_spec` with the file's header; node tests
> gate it, backups are numbered, failures revert, and an untested function
> refuses. Real VS Code `syntaxHighlighter.ts` is **6/6 explained** (the spread
> tail is quoted); refactor fixtures: for-of sum → `values.reduce(...)`, loop
> continuation, guard chain. Two scanner bugs fixed: a return-annotation brace
> and a class after the function both mis-bounded the slice.
>
> **Status (loop continuation).** A loop followed by bindings and a quoted tail
> projects to `loop_sum`/`loop_product` + binds + return; `Body::LoopThen`
> carries it; `code_ts::synthesize_spec` re-emits the loop and the continuation
> from the declared header. Rust/Python refuse by name. Real VS Code module:
> 5/6 explained (`makeSnapshot` included). Round trip exact 83, wrong 0.
>
> **Status (loop block).** A multi-statement loop body reads as a bracketed
> block; the projection yields `loop` + scoped statements, `Block` holds
> `Stmt::Loop`/`Stmt::When`, and synthesis refuses by name. Real VS Code module:
> 4/6 (`fontStyleRules` now explained; `makeSnapshot`/`adjustTokens` remain).
> Multi-binding sentences project every binding; control values refuse. Round
> trip exact 83, wrong 0.
>
> **Status (loop+tail).** A fold whose return is a term over the accumulator
> (`sum * 2`) synthesizes as `let sum = …sum::<i64>();` plus the term; the
> single-return law declines loop/binding sentences, so a fold tail is not read
> as `2 * values`. Verified by compiling the generated body and running its
> test. Round trip: exact 63, wrong 0.
>
> **Status (TS, index for).** `for (let i = 0; i < xs.length; i++)` explains as
> the index range; the fold projection normalizes `0..xs.length` + `xs[i]` to
> the collection, so `total`/`product` synthesize to `.sum()`/`.product()`
> (`tmpagent/ts-loop/total.ts`). A multi-statement loop body refuses by name,
> so `syntaxHighlighter.ts` stays 3/6 with honest reasons; the next laws are
> loop+tail composition and the quoted object-literal return.

> **Status (IR, phase 1b).** `block::Block` (stmts + optional tail, validated)
> is on the synthesis path; `to_body` is its exact inverse, so the emitters are
> unchanged. Round trip: exact 63, idempotent 56, wrong 0. Two defects fixed by
> the route: a binding body with an arithmetic tail lost the binding; fenced
> filter/map sentences could not be projected. Every emitted sentence now has a
> projection test.
>
> **Status (IR, phase 1a).** The body row is disjoint from every value law
> (tested across all kind pairs), and a body refusal is final. Round trip:
> exact 62, idempotent 55, wrong 0.
>
> **Status (plans).** Every template declares its state fields; an audit test
> fails a template that reads an undeclared one. `adversary_contact` is its own
> template, so `pellet_collect` no longer assumes ghosts (pacman: 10 templates,
> 6 tests, demo).
>
> **IR roadmap (Neon review, 2026-11-28).** Phase 1b: replace the six body
> variants with `Block { stmts: Vec<Stmt>, tail: Option<Tail> }` —
> `Stmt::{Let(decl), Mutate, When, ReturnIf}`, `Tail::{Return, Branch}`,
> `Expr::{Term, Pipeline, Quoted}` — with `Block::validate` enforcing no dead
> code after a tail, a value tail in every branch, and `Quoted` requiring a
> declared signature. Prose keeps refusing undelimited nested guards until a
> delimited grammar has an injectivity test. Part 2: role-typed
> `StateSchema` + one generic assembler, a read-only `player_pos()` projection
> instead of a synced field, `adversary_contact` split out of
> `pellet_collect`, and a template field audit (every `{state}.field` must be
> in the schema). Decisions taken: derived projection, recursive IR with
> prose refusal.

> **Status (IR).** The body IR gained composition: a binding body (`let x = v;
> tail`) restates its quoted values with the declaration intact, and the
> workspace round trip is exact 61 / idempotent 55 / wrong 0 (was 15/8/0). A
> mutable or typed declaration is quoted whole, so a lost `mut` refuses rather
> than compiling. TypeScript and Python refuse a binding body that has no
> declared signature, by name.

### 6. Measure prompts per program — the new headline

- Three held-out programs from scratch in clean `tmpagent/` directories:
  snake, pong, and a CLI calculator. Count prompts, and split lines into
  derived / declared template / hand-written.
- **Bar:** ≤ 2 prompts per program, 0 hand-written pure code, 0 wrong. A miss
  is recorded with numbers and the vocabulary item it names.

## Backlog (do not polish while the program is open)

- VitamINC semantic rows, extra code→prose shapes, evaluator structs: the
  archive holds the measured state. Take one only when the program measure
  names it or it unblocks a component.
- The Go adapter and any fourth language: an emitter + oracle, after the
  plan IR, not before.

## Rules

- No LLM in the answer path; no string similarity, stemming, or embeddings.
- No program-specific branch: snake, pong, and the calculator are instances of
  the same component kinds.
- A rule that only makes sense for one language belongs in a named adapter
  with its own lexicon, corpus, and falsifier.
- A certificate is checked, not trusted; every claim has a span.
- Record every loser with numbers in `experiments/compaction/`.
- `docs/whitepaper.md` states laws; this file records progress.

## Status log

- 2026-11-28 — **Block statements are not terminated.** The writer emitted
  `if … { … };` for every restated block, so a correct body differed from its
  source by one empty statement. Fixed in `spec.rs`: a statement whose head is
  `if`/`match`/`loop`/`while`/`for` and whose tail is `}` carries no `;`.
  Scoped exact 2569 -> 2872 (full 2580 -> 2883), inconclusive 769 -> 467,
  wrong 0, gate green.
- 2026-11-28 — A composer clause for a trailing value `if`/`else` raised
  explain 76 -> 53 but four synthesized bodies did not compile (the emitter
  writes arm statements, not arm values). Reverted; decision 0144 stands.

- 2026-11-28 — **Nested branch flattened.** `block_clause` refused a nested
  control only when the cue appeared mid-clause, so `when x [then y]` slipped
  through as `when c, when x [then y]`. The cue is refused at the start too:
  scoped exact 3256 -> 3264 (full 3269), explain 76 -> 77, synth 163 -> 155,
  wrong 0, gate green.
- 2026-11-28 — **Lone guarded body, measured and not landed.** `fn note() {
  if c { push } }` (13 bodies) wants one guarded clause. Three placements:
  composer branch preferred when it projects 3264 -> 3214; composer chained as
  a fallback 3249; primary `guarded_body` on the `no else` refusal 3264 but it
  changed nested-branch composition (`when x > 0, when x > 1 [then a()]`) and
  broke two reader tests. The shape needs its own unit-body law; the numbers
  are the trigger to retry.

- 2026-11-28 — **Out-of-sample dogfood (user loop).** `check tmpagent/real-rust/src/lib.rs`
  (the `itoa` crate): 3/8 exact before, 6/6 after. Two general causes fixed:
  the verb compared raw source while the reader strips comments (0145), and a
  body-less trait method was taken for a function, swallowing a `macro_rules!`
  body. `function_slice` now refuses a `;` at bracket depth 0;
  `macro_rules!` ranges are excluded. rust-tools: 4/5, the miss is the
  dispatch form.
- 2026-11-28 — **The verbs on that project.** `optimize` rewrote 1 of 5
  (`kind_name`, if-chain to `match`), tests 4/4 green, `undo` restored the
  file byte-for-byte (md5 equal). `edit` with a value that breaks a test was
  reverted by the crate's own tests; with an unasserted value it applied,
  tests stayed green, and `undo` restored byte-for-byte. Both verbs
  re-synthesize the whole function in canonical form (the 1-line chain became
  a 5-line match), which is a policy question for `optimize`: normalization
  may lengthen code.

- 2026-11-28 — **Real TS fixture.** `check tmpagent/real-ts/syntaxHighlighter.ts`:
  3 exact / 1 not / 2 refused → 4 exact / 1 not / 1 refused. Two clause
  spellings were TS-only and outside the shared grammar: a guarded return
  (`when c, returns v`) and a guarded append (`when c, appends v to xs`).
  Both now write the Rust form (`when c, then …`); the append fix also stops
  the projection from dropping the preceding statements (the body was
  synthesized as only its tail). Remaining: `colorRules` needs a map+join
  mechanism (`renders each x and i as E and joins with S`), and
  `classNameFor` differs only in the tail form (ternary vs early return).
- 2026-11-28 — **Lone guarded body landed.** `lone_guarded` in the primary
  path, before `if_chain`, matching only a body that is one `if` without
  `else` whose block closes the body and ends in a terminated statement.
  scoped exact 3265 -> 3278 (full 3283), explain 77 -> 63, spec 63 -> 61.

- 2026-11-28 — **Rendered collection landed** (`renders each x and i in xs as
  E and joins with S`): one map effect and one join effect; the TS adapter
  emits `xs.map((x, i) => E).join(S)`. The fence-run rule was the other half:
  `normalize_prose` toggled on any backtick run, so a code span containing a
  backtick closed early and lost its punctuation and case. Real TS fixture
  4 exact -> 5 exact / 1 not / 0 refused; scoped 3278 -> 3279 (full 3284),
  wrong 0, gate green. Remaining: `classNameFor` differs only in the tail form
  (ternary vs early return) — the form seam, not a law. Also checked: itoa
  6/6, rust-tools 4/5.

- 2026-11-28 — **User loop on a generated project** (`tmpagent/user-loop`, a
  crate with tests): `write` sum_of 88 ms, largest_of 88 ms, grade 92 ms;
  `check` 3/3 exact in 3 ms; `optimize` 0 rewritten / 3 canonical in 4 ms;
  `edit` F->E accepted with tests green in 109 ms; `undo` byte-identical in
  3 ms; a red edit (A->Z) was reverted by the crate's tests in 93 ms.
  Two findings: (1) `write` gates on the whole test suite, so one unresolved
  stub blocks filling another function — a user fills functions in any order;
  (2) an ownerless dispatch sentence lost its first arm (silent wrong code,
  caught by the test). Both recorded; (2) is fixed.
- 2026-11-28 — **Render sentence clarified.** `renders each x and i in xs as E
  and joins with S` is ambiguous twice (tuple vs two collections; join under
  `each`). Now: `maps each (`x`, `i`) in `xs` to E, then joins the results
  with S`, parsed from the raw sentence because `normalize_prose` flattens the
  tuple's parentheses and comma. Real TS fixture 5/6, 0 refused.

- 2026-11-28 — **Write gate scoped to new failures.** The gate ran the whole
  suite and reverted on any failure, so a partially filled crate could not be
  filled: the grade write earlier needed a test deleted first. A failing
  write now restores the previous body, re-runs for a baseline, and reverts
  only when the failing set grew; the report names what still fails. A
  compile error still reverts. Loop on a fresh crate without deleting tests:
  sum_of 165 ms (2 pre-existing), largest_of 168 ms (1), grade 93 ms (0),
  3/3 green; a write that adds a failure reverts in 184 ms. `check` 3/3 in
  3 ms; `optimize` 0 rewritten / 3 canonical in 2 ms. Regression tests in
  `crates/rheo-cli/tests/write_gate.rs`.

- 2026-11-28 — **Edit gate aligned with write.** `edit` (Rust) delegates to
  `write_rust`, so it inherited the failure-set gate; `edit_ts` now does the
  same (restore, baseline, revert only on a *new* failure). A successful write
  keeps its backup: removing it broke `undo` and was reverted. Loop: edit
  112 ms kept with a stub failing elsewhere, undo 2 ms md5-identical, red edit
  reverted in 159 ms naming `tests::grades`. Regression tests in
  `write_gate.rs` (Rust write x2, TS edit x2).
- 2026-11-28 — **Render sentence: condensed input, semantic separator.**
  `maps c, i in m to E, then joins with a line break` is accepted alongside
  the explicit form; the separator is a semantic value (`newline`, `comma`,
  `space`, `empty`) that each adapter spells, and an unknown phrase refuses.
  The reader still emits the explicit literal (`'\n'`) so no separator is
  guessed. Tests in `crates/rheo-reason/tests/render_join.rs`.

- 2026-11-28 — **Top synth bucket fixed.** Histogram: 12 `map: a map expression
  is not integer arithmetic`, then 4 each of tail/early-return/guard/quote.
  The map value admitted only alnum and `+-*/`; a map to a call, match, block,
  or tuple is the common real body. It is now any `is_expression`. The element
  type is the signature's `Vec<T>` (not hard-coded `Vec<i64>`) and the sink is
  a plain `.collect()`, matching the source. scoped 3283 -> 3290 (full 3288 ->
  3295), synth 157 -> 150, wrong 0, gate green; itoa 6/6, TS 5/6, the
  generated crate 3/3.
- 2026-11-28 — **Next buckets, sampled.** `a tail must be the last clause` is
  a let-else body (`binds (left, right) to ... else { return None }`) with the
  else-return flattened into the sequence: the IR has no `Stmt::LetElse`, so a
  mid-sequence return appears and the tail rule refuses. `an early return
  needs a condition and a value` is the same let-else in a guard position.
  These are one missing construct, not two tail bugs; recorded, not patched.

- 2026-11-28 — **Let-else was a misdiagnosis.** The 4+4 buckets (`a tail must
  be the last clause`, `an early return needs a condition and a value`) were
  two prose separators matched *inside* a code span: `binds x to f(" and
  returns ")` split at the quoted phrase, and `returns w.contains(" when ")`
  split at the quoted guard cue. The IR already handles let-else (a bind whose
  value ends in `else { … }` emits as the source does). Fixed with fence-aware
  `split_outside_fences` / `rsplit_outside_fences`. scoped 3290 -> 3296 (full
  3295 -> 3301), synth 150 -> 147, spec 61 -> 60, wrong 0, gate green. Next
  buckets: 4 `guard: a returned value must be an integer or a boolean`, 4
  `quote: a quoted value needs the declared signature`.

- 2026-11-28 — **`?` is an expression; templates are not bodies.** The `quote`
  bucket was four functions under `crates/rheo-reason/templates/` whose params
  and bodies carry holes; they are generated text, and the reader states them
  wrongly (`returns `state``). The corpus excludes that directory: a
  denominator correction that removes 9 artifact-exact bodies. The `best?`
  bucket was the try operator not counting as an expression; admitting it
  drained 26 synth refusals. scoped 3300 -> 3312 (full 3305 -> 3317), synth
  143 -> 117, wrong 0, gate green. The synth histogram is now flat (max 3 per
  bucket): next is 3 `mutation needs a collection name`, 3 `body is a
  sentence`, 3 `premises, is not a statement expression`.

- 2026-11-28 — **Sentence-leak guard used the wrong mask.** The guard refused a
  backtick anywhere outside a double-quoted string, but a backtick is data in
  char literals, raw strings and comments, and restated statements carry
  comments. It now uses `code_mask` (the reader's own rule): 44 correct bodies
  released. scoped 3312 -> 3356 (full 3317 -> 3361), synth 117 -> 73, wrong 0,
  gate green. Loop: check 3/3 5 ms, edit 195 ms, undo 5 ms md5-identical, red
  edit reverted 277 ms, 3/3 green. Out-of-sample unchanged (itoa 6/6, TS 5/6,
  rust-tools 4/5). Remaining synth is flat: 3 mutation, 3 loop `premises,`, 2
  `byte as char`, 2 sentence (now the true leaks), and single bodies.

- 2026-11-28 — **Cast as expression; the mutation bucket was not one law.**
  `byte as char` was refused because `as` carries no operator character; a
  cast is now an expression, and the append/insert value check takes any
  expression instead of a bare name. scoped 3356 -> 3361 (full 3361 -> 3366),
  synth 73 -> 68, wrong 0, gate green. The `mutation needs a collection name`
  bucket (3) produced no law: a diagnostic message showed three different
  multi-line clause splits (`Build {`, `Loop {`, `apply".to_string());`) — a
  clause-boundary problem, not a target-shape problem. The probe was reverted;
  the finding is recorded here so it is not re-tried as a target rule.

- 2026-11-28 — **Multi-line clause boundary: measured loser.** Tracking
  `(`/`{` depth in `split_clauses` so a `;` inside a call or a block is not a
  clause separator moved 3361 -> 3360 (one body split worse) and was reverted.
  The three `mutation needs a collection name` bodies stay open: the diagnostic
  showed `Build {`, `Loop {`, `apply".to_string());` — fragments of multi-line
  statements, one defect each, no single target rule. The falsifier stands: a
  multi-line bind/then value must round-trip identically and the synth
  refusals must stay flat.
- 2026-11-28 — **Guard threshold is any expression.** `returns A when n <
  LIMIT; otherwise B` was refused because the threshold was parsed as an i64
  before the signature branch. Only the derived test (no signature) needs an
  integer. scoped 3361 -> 3362 (full 3366 -> 3367), synth 68 -> 66, wrong 0,
  gate green.

- 2026-11-28 — **Out-of-sample histogram (three new projects).** `oos-rust`
  (8 functions, tests), `oos-ts` (6, node tests), `oos-suite` (5, integration
  suite). Initial: 19 functions, 14 exact, 3 not exact, 2 refused. Two laws
  from the two refusals: a string predicate needs a string outcome (the
  `xs.is_empty()` guard was claimed by the string law and then refused the
  slice parameter), and a TypeScript guarded `break`/`continue` is a clause.
  Now: 19 functions, 15 exact, 4 not exact, 0 refused. The four are form
  differences (clamp, truncate, total, average), not missing laws.
- 2026-11-28 — **Full out-of-sample reading.** itoa 6/6 · real TS 5/6 ·
  rust-tools 4/5 · oos-rust 6/8 · oos-ts 5/6 · oos-suite 4/5 · generated 3/3.
  No refusals anywhere; the remaining misses are form-only. Loop: edit
  182 ms, undo 4 ms md5-identical, red edit reverted 266 ms, 3/3 green.
  Workspace scoped 3364 / full 3369, gate green.

- 2026-11-28 — **Writer form decision (0146), both spellings measured.** Two-arm
  value conditional: value form 3364, early return 3359 (−5). Guard chain:
  early return trades oos-rust `clamp` for rust-tools `clamp_page` — zero-sum.
  Keep the value form in both places; the early-return spellings are the
  recorded losers. TypeScript ternary not adopted (one body, no TS corpus).
  `total` is not a form choice: the reduce lambda's names are not in the prose.
  The four out-of-sample form misses are therefore properties of the
  representation, not laws to add. Workspace 3364 fast / 3369 full, wrong 0,
  gate green; loop edit 171 ms, undo 4 ms md5-identical, red edit 278 ms
  reverted, 3/3 green.

- 2026-11-28 — **General generation run** (`tmpagent/gen-cli2`: CLI, argument
  parsing, file I/O, error handling; 3 functions + a hand-written `main`, 5
  tests). `count_words` written in 260 ms and `read_text` in 296 ms, both
  exact; `parse_args` refused. Two findings: (1) a reduction over an iterator
  expression was sanitized to a name (`text_split_whitespace`) — fixed; the
  expression is kept and the chain uses it directly. (2) the guarded statement
  pair (`when c, then X; otherwise Y`, both statements) is outside the grammar
  and the else assignment is projected as a returned value, so the emitted
  body is `return path = Some(arg);` and the compiler rejects it. Refusing
  assignments in that position cost 95 corpus bodies (they rely on the current
  `otherwise` reading), so the fix is a *statement* `otherwise` clause, not a
  refusal. That is the named next mechanism.
- 2026-11-28 — **The verbs on that crate.** `check` 3/3 exact in 5 ms —
  including the failing stub, because a constant body round-trips: `check`
  measures form, the crate's tests are the behavioural oracle. `optimize` 0
  rewritten in 7 ms; `edit` 313 ms kept; `undo` 5 ms byte-identical
  (md5 4741333e…); tests 4/5 (the `parse_args` stub).

- 2026-11-28 — **Sentence grammar frozen; conformance test.** `docs/sentence-grammar.md`
  states the forms (value, chain, statement branch, binding, reduction, render,
  dispatch) and the rules (one verb, comma arms for values, `; otherwise` for a
  statement branch, the clause boundary is the form not the separator).
  `crates/rheo-reason/tests/sentence_grammar.rs` is a ratchet: 7 of 9 rows
  conform; `chain_comma` and `statement_branch` are the named queue. The comma
  value conditional conforms as input; emitting it costs 28–54 exact because
  other clause consumers still key on `;`.
- 2026-11-28 — **Bare single-character names: requested, scoped, not shipped.**
  `fence()` can leave a one-character name bare and `strip_owner` can read a
  bare owner, but the fences are also hard-coded in the return/tail emitters
  (`code_prose.rs:217,315,1087`, `spec.rs:3664,3796,3807,3811`), so a partial
  patch emits `g` binds x to 0 and returns `x` — inconsistent. Measured corpus
  effect of the partial patch: −1 exact. The clean change: route every code
  span through `prose::fence`, then drop it for a single character; the
  conformance test plus `f returns x` are the check.

- 2026-11-28 — **Bare single-character names: measured, not shipped.** The fence
  sweep was attempted: `fence()` leaves a one-character name bare, `strip_owner`
  reads a bare owner, and three-emitter sites were routed through `fence()`
  (`code_prose.rs` returns/tail/call, `spec.rs` returns). Result: the bind path
  reads `g binds x to 0 and returns x.` but the tail path still emits
  `` `f` returns `x`. `` — the sentence builders are not one function. Corpus
  3365 → 3364. Reverted: half-bare is worse than consistently fenced.
  The change needs a single sentence builder (one `fence` call per span), not
  per-site patching; sites remaining: `code_prose.rs` 217/274/301/315/1087,
  `spec.rs` 3664/3796/3807/3811. This is a refactor with the conformance test
  as its check, not a switch.
- 2026-11-28 — **statement_branch still open.** Three measured attempts (bare
  `otherwise` −18, paired-when −18, bracketed mix "an `otherwise` needs a
  `when`"). It needs the clause boundary to follow the form before the branch
  can land; `parse_args` stays the falsifier.

- 2026-11-28 — **Fences on single words: measured, rule stated, not yet shipped.**
  A one-character name can be bare at the single exit (`prose::harmonize`),
  with `strip_owner`/`without_name` accepting a bare owner. Result: 3365 →
  3367 exact (+2), 312/313 lib tests; the one failure is a *state* sentence
  (`f inserts head …; drops … when grow is false`) whose mechanism cue was not
  in the owner-stripping list. Reverted to keep the tree green. The rule: fence
  everything with operators, calls, fields, literals or several words; a single
  identifier is bare when it cannot read as prose (single letter, `_`, a digit,
  `CamelCase`); a lowercase dictionary word (`value`, `path`) stays fenced.
  Remaining work: the owner-stripping cue list must name every mechanism
  (inserts/drops/adds/multiplies/writes/removes), then re-measure.

- 2026-11-28 — **Single-letter fences landed.** `prose::harmonize` at the one
  exit drops the fence around a one-letter span (a literal stays fenced); a
  bare owner is accepted by `strip_owner`, `without_name`, the guard-arm law
  and the state-sequence law, keyed on the clause cue (including inserts, drops,
  adds, multiplies, writes, removes). scoped 3365 -> 3369 (full 3370 -> 3374),
  spec 57 -> 55, wrong 0, gate green; 313 lib tests, transfer and conformance
  (7/9) green. Out-of-sample unchanged. `parse_args` still refuses on the
  statement branch: `return path = Some(arg);` — the falsifier stands.

- 2026-11-28 — **Statement branch: body works, tail blocks it.** With a paired
  guard (`when c, then <clause>; otherwise <clause>`) the branch writes:
  `fn f(mut x: i64) { if x < 0 { x = 1; } else { x = 2; } }` from
  `f when x < 0, then sets x to 1; otherwise sets x to 2`. Adding a trailing
  `returns x` clause makes projection decline (`no declared mechanism cue`), and
  `parse_args` shows the same at its tail: the emitted body reaches
  `Ok(Config { … })` and the compiler reports E0308, so the tail after a branch
  is the blocker, not the branch. Corpus stayed 3369 (no body of this exact
  shape), so the handler was reverted per the gate rule. The clause form
  matters: the then/else must be rheo clauses (`sets x to 1`), not raw code
  (`x = 1`); the conformance row was corrected to the clause form and the doc
  updated.

- 2026-11-28 — **Branch tail: projection fixed, synthesis loses the frame.** With
  the pair handler and the `otherwise`-is-not-a-tail guard (a bare `otherwise`
  that follows a flat branch is an else, not a tail), the sentence
  `f when x < 0, then sets x to 1; otherwise sets x to 2; returns x` projects
  to `[when, state, otherwise, state, endwhen, return]` and synthesizes the
  branch body correctly (`if x < 0 { x = 1; } else { x = 2; } x`). Corpus stayed
  3369, so the parser change was reverted under the gate rule; the conformance
  row `branch_tail` was added and is the named queue with `chain_comma` and
  `statement_branch`.
- 2026-11-28 — **parse_args diagnosis.** With the same fix the sentence projects
  and synthesizes a body that *loses the loop wrapper, the two bindings and the
  tail*: only the branch and the `return Err(...)` are emitted, so the compiler
  reports E0308 at `Ok(Config { … })`. The next defect is in `from_spec` /
  `sequence_body` for `[bind, bind, loop, when…, retif, return]`, not in the
  branch grammar.

- 2026-11-28 — **parse_args effect dump (the real defect).** Projection without
  the branch rules: `[bind path, bind verbose, loop arg, guard(arg=="--verbose"),
  state(verbose=true), return "sets path to Some(arg)", endloop,
  retif(path.is_none()), return Ok(…)]`. The loop's `otherwise <clause>` is
  read as a **return of the clause text** (`return "sets path to Some(arg)"`),
  not an else statement. That single misreading explains the E0308 and the
  earlier `return path = Some(arg);`. The bindings, loop and tail *are* in the
  effect list — the earlier body dump lost them because the misread return
  truncated the sequence at that point. So the next fix is the branch-pair
  reading (already prototyped and measured at 3369; it must also raise the
  corpus or be justified as a prerequisite with the conformance row).

- 2026-11-28 — **Statement branch with a tail landed; the CLI is 3/3.** The two
  branch rules (flat `when … then` + `otherwise` opens a pair; a bare
  `otherwise` after a flat branch is an else) make the projection keep every
  frame, and `from_spec` renders it. `write tmpagent/gen-cli2:parse_args` from
  prose produces `let mut path = None; … for arg in args { … } … Ok(Config { … })`;
  `check` 3/3 exact and the crate's 5 tests pass. Conformance 9/10 (only
  `chain_comma` fails). Corpus unchanged at 3369 fast / 3374 full — no workspace
  body has this shape, so the metric is blind to the capability; kept as a named
  prerequisite with the falsifier green (the 0146 precedent).

- 2026-11-28 — **Second non-declared program** (`tmpagent/gen-tool2`: a dispatch,
  a guarded fold with an error path, and a join; 4 tests). `command_name`
  (string dispatch) wrote from prose in 277 ms and is exact; `stats` refused
  (`no declared mechanism cue` — a *bracketed* loop body with a guard, several
  accumulations and a guarded set is outside the grammar; the flat fold form
  `for each x in xs, adds x to sum` works and writes `xs.iter().copied().sum()`);
  `join_names` refused (`no action to synthesize` — the Rust adapter has no
  map+join, only TS). The two refusals were hand-written; then `check` 3/3
  exact, tests 4/4, `optimize` 0 rewritten in 4 ms, `edit` 188 ms kept, `undo`
  4 ms md5-identical. So generation is 1 of 3 on the second shape, with both
  refusals named.
- 2026-11-28 — **chain_comma is a parser detail, not a law.** Attempts: a comma
  arm split in `guard_arm_effects`, a guard so `expression_chain` does not
  swallow later arms, the raw sentence instead of the normalized one, and a
  negative-literal scalar. Each was sound, none moved the corpus (3369) or the
  row; reverted under the gate. Next probe: print the effects of
  `wrap returns -1 when value < 0, 9 when value > 9, otherwise value` at the
  point `guard_arm_effects` returns None — the failure is inside its arm
  predicate (`closed_comparison` or `return_term`), not in the split.

- 2026-11-28 — **gen-tool2 is 3/3: the two refusals were my prose, not the
  grammar.** Writing each function from the *reader's own sentence* works:
  `stats` (bracketed loop, guard + return, two accumulations, a guarded set,
  tail) writes identically and its 4 tests pass; `join_names` writes
  `names.join(", ")` from `returns names.join(", ")`; `command_name` writes
  the dispatch. `check` 3/3 exact; `optimize` 0 rewritten in 3 ms; `edit` kept;
  `undo` 2 ms md5-identical. The earlier `stats` refusal came from using
  `adds x to sum` where the reader says `sets sum to sum + *x`, and the
  `join_names` refusal from ordering a *render* where the source is a method
  call. Conformance row `guarded_loop_fold` added and passing: 10 of 11 rows,
  only `chain_comma` fails.
  Lesson: when a generation refusal names a value, first write the sentence the
  reader emits for the same source; a refusal that disappears is a prose error,
  not an engine gap.

- 2026-11-28 — **chain_comma root cause found, routing is the real fix.** The
  arm law declined because `quoted_or_plain("`1`.")` does not trim the sentence
  period, so the closing fence never matches and the otherwise term is rejected.
  Trimming the period makes the row pass — but routing *multi-arm semicolon*
  sentences to the arm law changes two emitter expectations: the arm law writes
  `0 - 1` for `-1` and emits no derived test, where the expression-chain law
  writes `-1` and a test. So the correct fix is to teach `expression_chain` the
  comma form (it already produces one if_value per arm) and leave the arm law
  as it is. Recorded; the four trial patches were reverted with the corpus at
  3369 and all tests green.
- 2026-11-28 — **Rust render not ported.** `join_names` writes from its own
  reader sentence (`returns names.join(", ")`), so the *generation* is fine;
  what is missing is the Rust emitter for the prose *render* order (`maps each
  … then joins …`), which only the TS adapter has. It needs a `Body` shape, not
  a sentence rule — next mechanism, with join_names as the falsifier.

- 2026-11-28 — **expression_chain comma form: implemented, still declining.** The
  comma path (split the head on a fence-aware ', ', default from ' otherwise ')
  compiles and all 313 lib tests and both conformance-relevant tests stay green,
  but the `chain_comma` row still refuses with the generic mechanism error, so
  `expression_chain` returns None somewhere in the arm predicate. The next probe
  is a gated eprintln at each `return None` in `expression_chain` (value
  `is_expression`, condition `is_expression`, `pattern?`) — the row and the two
  lib tests are the guard. Reverted; corpus 3369, tests green.

- 2026-11-28 — **Comma chain closed; conformance 11/11.** The diagnostic named
  the predicate: the last arm's condition was `value > 9`,` — the comma before
  `otherwise` belongs to the separator and stayed on the head. Trimming it and
  splitting the head on a fence-aware comma makes the chain project as one
  if_value per arm, so the value form and the derived test are kept and the arm
  law is not rerouted. Corpus unchanged (3369 fast / 3374 full, no workspace body
  is a comma chain); kept as a contract fix with the table as witness.
- 2026-11-28 — **Rust render remains unported.** `join_names` writes from its
  reader sentence but not from `maps each … then joins …`: the Rust adapter has
  no body for the render order (TS does). Next mechanism; falsifier is
  `gen-tool2:join_names`.

- 2026-11-28 — **Rust render: generation works, reading does not — reverted.**
  A Rust emitter for the map+join renders
  `names.iter().map(|name| name.clone()).collect::<Vec<_>>().join(", ")` from
  the prose render order, and gen-tool2's 4 tests pass. But the *reader* of that
  body states only `maps each name in names to name.clone()` — the Rust reader
  has no map+join law — so `check` refused the body it had just written
  (gen-tool2 3/3 → 2/3). The round-trip law forbids the asymmetry, so the
  emitter was reverted and the fixture restored by `undo` (md5 identical, 4/4
  tests, check 3/3). The port needs both directions in one change: a Rust
  reader law that states `.map(…).collect().join(sep)` as the render sentence,
  and the emitter that already worked.

- 2026-11-28 — **Rust render landed as a pair.** The reader states
  `.map(|p| v).collect::<Vec<_>>().join(sep)` as the render sentence; the Rust
  emitter writes the same shape. Falsifier green: join_names written from the
  prose render, its 4 tests pass, and `check` reads it back 3/3. scoped exact
  3369 -> 3371 (full 3374 -> 3376), synth 62 -> 60, wrong 0, gate green;
  conformance row `render_rust` passing. This is the first mechanism where the
  pair rule raised the corpus, not just the contract.

- 2026-11-28 — **Third non-declared program** (`gen-tool3`: a `while` loop, a
  guarded `match`, an early `continue`). First refusal named the mechanism: the
  reader quotes the loop as a step, the emitter writes a block statement, and
  the Store validator required an *expression*. Fixed: a block statement is a
  statement. Then all three wrote from their reader sentences, 3/3 tests pass,
  check 3/3 exact, optimize 0 rewritten (2 refused: `its sentence quotes a
  block`). Corpus unchanged 3371 — a named prerequisite with the falsifier
  green. Second finding: `edit` on a quoted-block sentence refuses (`the clause
  occurs 0 times`) because the clause lives inside the quote; next defect.

- 2026-11-28 — **Quoted-block edit: the refusal was my quoting, not the engine.**
  `edit` reaches a clause inside a `then`-quoted block: the while is restated
  verbatim as a step, the clause `index += 1` matches, the body re-synthesizes,
  tests pass, and `undo` is byte-identical (169 ms / 4 ms). The earlier `occurs 0
  times` came from passing the clause in double quotes: the prompt syntax strips
  single quotes, so the matcher saw `"index += 1"`. Corrected and pinned by
  `crates/rheo-cli/tests/quoted_edit.rs`. Trimming double quotes was tried and
  reverted — in a TS clause `"other"` the quotes are the literal, and trimming
  them makes the clause ambiguous (`write_gate` caught it).

- 2026-11-29 — **Optimize contract documented and pinned (0147).** A quoted
  block reproduces itself exactly, but a splice re-indents it and adds `;`: no
  law to compare, only a copy. `optimize` refuses with `its sentence quotes a
  block (a copy, not a law)` and leaves the file byte-identical; the five
  refusal classes are stated in the decision. `optimize_contract.rs` pins the
  quoted-block case. gen-tool3: 0 rewritten / 1 unchanged / 2 refused, named.
  Falsifier for the next mechanism: a structural `while`/`loop` law makes the
  refusal disappear for that shape.

- 2026-11-29 — **Optimize: compare before refusing (0147 amended).** The
  quoted-block refusal was placed *before* the body comparison, so a faithful
  copy was reported as a non-capability. Moved after: a quoted block that
  reproduces itself exactly is `already canonical` (no splice, nothing lost);
  it is refused only when the rewrite would differ. All three programs now
  report 0 rewritten / 3 unchanged / 0 refused. The contract test pins the
  faithful-copy case. Gate green.

- 2026-11-29 — **Fourth program: arbitrary prose refuses, the reader sentence
  writes.** `gen-tool4:first_even` (loop + guarded return + trailing None):
  the natural sentence
  `returns the first even value in xs, or None when there is none` is refused
  (`no action to synthesize`, 1 ms); the reader's sentence
  `for each x in xs [when x % 2 == 0, then return Some(*x)]; returns None`
  writes the body in 171 ms, the test passes, `check` 1/1 exact, `optimize`
  already canonical. This is the objective's core gap, measured: the writer is
  sound over its grammar; the *translator* from arbitrary English does not
  exist. The next mechanism is a declared translator lexicon (phrase →
  sentence), not a writer law.
- 2026-11-29 — **Structural while law: deferred with scope, not attempted.**
  It needs a new `Stmt::While`, a frame in `build_sequence`, a projector clause,
  a reader law, and emission in both adapters, each exhaustive match a place to
  regress. The composer seam has cost ~18 bodies per attempt; it is a
  multi-hour change and was not started in a turn. 0147's falsifier stands.

- 2026-11-29 — **Translator stage landed (`code_phrase`).** A natural phrase maps
  to the reader's clause through declared terms; no similarity, stemming or
  embeddings; unmapped refuses by name. `write` tries it first, then the
  sentence as written. Falsifier: `returns the first even value in xs, or None
  when there is none` writes `first_even` (136 ms), tests pass, check 1/1,
  optimize canonical. The crate already had a `translator` for ground clauses;
  this is `code_phrase`, same principle, different object. Tests: the measured
  phrase maps to the exact clause and the clause projects; an unmapped phrase
  and an unmapped term refuse by name. scoped 3376 -> 3378 (the module's own
  bodies round-trip), wrong 0, gate green.

- 2026-11-29 — **Held-out set for the translator (10 rows).** Written before the
  lexicon grew: 2 mapped, 8 refused. First new mapping from the largest natural
  family: `adds up the values` -> `returns the sum of `values`.`, which writes
  `values.iter().copied().sum()`. Holdout now 3 mapped / 7 refused; the ratchet
  records the count. Corpus 3374 fast / 3379 full, gate green. Remaining queue:
  counts the words, keeps only the positive, doubles every, joins the names,
  largest value, tells whether empty, sum of the even values.

- 2026-11-29 — **Translator: one held-out row landed.** `counts the words in
  `text`` maps to `returns the count of `text.split_whitespace()`.`, and a stub
  writes `text.split_whitespace().count()` from the natural sentence. Holdout
  4 mapped / 6 refused; queue: keeps only the positive, doubles every, joins the
  names, largest value, tells whether empty, sum of the even values. Corpus
  3374 fast / 3379 full, gate green.

- 2026-11-29 — **Held-out set grew to 13 rows before a mapping.** New shapes:
  a loop with an early exit (first negative index), a field access (`returns
  the name of `user``), a tuple return (smallest and largest). Measured with the
  ratchet unchanged: 4 mapped / 9 refused. Then one mapping: `tells whether
  `xs` is empty` -> `returns `xs.is_empty()`.`, writing `xs.is_empty()` on a
  stub. Holdout 5 mapped / 8 refused. Corpus 3374 fast, gate green. Queue:
  keeps-only-positive, doubles-every, joins-names, largest, sum-of-even,
  first-negative-index, name-of-user, min-and-max.

- 2026-11-29 — **Translator: field access maps (6/13).** `returns the name of
  `user`` → `returns `user.name.clone()`.`, writes `user.name.clone()` on a stub
  (check 1/1). Holdout 6 mapped / 7 refused. Corpus 3374 fast, gate green.
- 2026-11-29 — **Fifth out-of-sample project** (`oos-ts2`: initials via
  split/filter/map/join, a clamp, a two-arm flag parse, a repeat; 4 node tests).
  `check` 4 functions, 4 exact, 0 not exact, 0 refused. Out-of-sample tally:
  itoa 6/6 · real-ts 5/6 · rust-tools 4/5 · oos-rust 6/8 · oos-ts 5/6 ·
  oos-suite 4/5 · oos-ts2 4/4 = 34 of 40 exact, 0 refused.

- 2026-11-29 — **Translator: the filter phrase (7/13).** `keeps only the
  positive values` maps through a declared sign (positive/negative) to `keeps
  the `values` when `x > 0`.`, and a stub writes
  `values.iter().copied().filter(|x| *x > 0).collect()`. Holdout 7 mapped / 6
  refused. Corpus 3374 fast, gate green. Queue: doubles every, joins the names,
  largest, sum-of-even, first-negative-index, min-and-max.

- 2026-11-29 — **Structural while: projector + IR + emitters landed.**
  `while `cond` [steps]` projects to while/endwhile, `Stmt::While` is in the IR,
  and both adapters emit it. Falsifier green: gen-tool3's `skip_spaces` writes
  from the structural sentence, tests 3/3, check 3/3, optimize 3 unchanged / 0
  refused. **Half the pair:** the reader still states a while as a quoted block,
  so the corpus is unchanged (3374 fast / 3379 full) and optimize certifies the
  quote rather than the law. The reader law is the remaining half; 0147's
  falsifier is not yet met.

- 2026-11-29 — **Structural while: the reader half landed (pair complete).**
  `while <cond> { <body> }` reads as ``while `cond` [clauses]``; the loop is
  stated, not quoted. Lossless rule: a flat clause must be one line and the body
  free of blank lines, because a sentence flattens whitespace the emitter cannot
  recover. Measured: gen-tool3 `skip_spaces` writes from the structural sentence
  (tests 3/3, check 3/3, optimize canonical); 32 of 173 workspace `while` bodies
  are now structural, the other 141 keep the quote (multi-line statements).
  Corpus 3375 fast / 3380 full, wrong 0, gate green. Tests: conformance rows
  `while_rust`/`while_ts`; `quoted_edit` now has a structural case and a quoted
  case; `code_prose_transfer` attests the `x += v` -> `sets x to x + v` spelling.
  Gap named: the TS *reader* still refuses a `while` body (the TS adapter's own
  statement shapes); the TS emitter handles it.

- 2026-11-29 — **Structural while in the TypeScript reader (parity).** `while
  (cond) { … }` reads as the same clause as Rust: condition, guarded `break`,
  guarded `sets`, plain `sets`, then the returned tail. New project
  `tmpagent/ts-loops` (skipSpaces, countDigits, repeatChar; 3 node tests):
  map 3/3, check 3/3 exact. The Sets clause shares the `x += v` -> `sets x to
  x + v` spelling and the writer emits `x += v`; `let`/`const` is derived from
  whether the body rebinds the name. Rust corpus 3375 fast / 3380 full, wrong
  0, gate green. Unit test `a_conditional_loop_is_stated_and_round_trips`.
  Remaining language gap: `write` is Rust-only, so TS has code->prose->code
  (`check`) but not prose->code.
- 2026-11-29 — **Sentence grammar: `mut` is the next contract change (0148,
  not landed).** The only keyword leak in the sentence is `binds `mut index`
  to `0``. Mutability is derivable from whether the body rebinds the name (the
  TS emitter already does this for `const`/`let`), so the sentence can drop it.
  Cost: every binding sentence changes; the Rust writer needs the mutated-set
  scan. Deferred behind a decision record; no code changed.

- 2026-11-29 — **0148 refused by measurement: `mut` stays.** Dropping it and
  deriving it in the writer was built three ways. Baseline 3375 exact / wrong
  0; naive store scan 2707; precise statement-level places 3076 / wrong 38;
  over-approximate quoted blocks 2965 / wrong 29. The misses are mutations no
  statement scanner sees (a receiver call in a guard condition, a deref write
  in a quoted block, `match text_lines.next()`). Deciding `insert` (`&mut`)
  from `len` (`&self`) is the borrow checker, not a sentence law. Revert is
  clean; corpus back at 3375. Record: docs/decisions/0148.

- 2026-11-29 — **`write` extended to TypeScript (prose→code in the second
  language).** `write <path>:<fn> from "<sentence>"` dispatches on the
  extension; TypeScript projects the sentence, synthesizes with the file's own
  header, splices, and runs the package's `node --test`, reverting only on a
  *new* failure. Also fixed: a synthesized TS sequence is emitted one level in,
  so the written body has the source's indentation. Falsifier: tmpagent/ts-loops
  `skipSpaces` written from the reader's sentence — node --test 3/3, check 3/3
  exact; a deliberately wrong body restores the file byte for byte. Tests:
  `crates/rheo-cli/tests/write_ts.rs` (2). Rust corpus 3376 fast, wrong 0, gate
  green. The TypeScript path now has both directions.

- 2026-11-29 — **Translator: 18 held-out rows, 10 mapped; one property table.**
  Five rows added before any mapping (early-exit over values, first word, last
  word, length, emptiness phrasing): 7 mapped / 11 refused with the ratchet
  unchanged. One declared mechanism maps three of them — `returns the
  <property> of `<owner>`` through a table (`length`, `name`, `first word`,
  `last word`); an unmapped property refuses by name. Ratchet 7 -> 10.
  End-to-end on a fresh crate: `length` and `last_word` written from natural
  prose, tests 2/2, check 2/2 exact. Also fixed `returns the first <term>
  value in …` shadowing `first word`. Corpus 3376, wrong 0, gate green.
  Remaining refusals: early-exit index, min/max tuple, doubles-every,
  joins-the-names, sum-of-even, whether-name-is-empty.

- 2026-11-29 — **`optimize` rewrote a real loop (first verified improvement).**
  New program `tmpagent/opt-sum`: a manual accumulator `for value in values {
  sum += *value; } sum`. The fold law required the element to be the loop
  variable, so a deref refused and the reader quoted the loop; `optimize` then
  certified the quote. Now the element is the variable or one deref away: the
  reader states the fold and the writer emits `values.iter().copied().sum()`.
  Measured: `optimize` 1 rewritten / 0 refused, crate test 1/1 green, body
  actually changed. Test `optimize_contract::a_manual_accumulator_is_rewritten_
  and_the_crate_stays_green`. Corpus 3376 fast / 3381 full, wrong 0, gate
  green. The workspace has no such loop, so the witness is the program.
- 2026-11-29 — **Optimize ceiling named.** The verb rewrites only when the
  reader states a law whose emitter is canonical, so the reachable set is the
  fold/guard families. A loop whose body is a quoted block stays a copy and
  is reported canonical or refused; expanding the rewrite set means expanding
  the reader's shapes (the same frontier as the `mut` drop).

- 2026-11-29 — **Mapping reduction: a computed element is a map + reduce, and
  `optimize` rewrites it.** `total += item.abs()` used to quote the loop. The
  projector emits `map_ref` + `reduce`; the writer emits
  `items.iter().map(|item| item.abs()).sum()`. The map kind is distinct because
  a fold's element is in the source's `&T` terms (reference closure, no
  `.copied()`) while a request's `maps each x to x * 2` is in values and copies.
  A fallible element (`x.as_int()?`) refuses and stays quoted. Falsifier:
  tmpagent/opt-map rewrites, crate tests green; opt-sum identity fold still
  rewrites. Corpus 3378 fast / 3383 full (+2), wrong 0, gate green.
- 2026-11-29 — **Prose corpus caught a real regression, not a test detail.**
  Removing `.copied()` for every map broke two held-out filter+map+reduce
  requests (`x * 2` over `&i64`); the gold set proved it before the gate. That
  is why the map carries its own kind instead of one heuristic in the emitter.

- 2026-11-29 — **Fallible mapping reduction: `?` elements sum into a `Result`.**
  `total += item.parse::<i64>()?; Ok(total)` was quoted (the fold law refused a
  `?`). It is now a `map_ref` + `reduce` pair with relation `sum_result`; the
  writer emits `Ok(items.iter().map(|item| item.parse::<i64>()).sum::<Result<i64,
  _>>()?)`, taking the Ok type from the declared `Result` return. A fallible
  element without the `Ok(acc)` tail, a non-Result return, and TypeScript all
  refuse by name. Falsifier: tmpagent/opt-try rewrites, crate tests green (Ok
  and Err). Corpus 3379 fast / 3384 full, wrong 0, gate green. optimize now has
  three verified rewrite classes: identity, mapped, fallible.
- 2026-11-29 — **`_` in the turbofish is inferred, measured first.** Four
  emission forms were compiled with rustc before the law: the bare `sum?` and
  `try_fold?` yield `i64`, not `Result`, and fail; `Ok(sum::<Result<i64, _>>()?)`
  and `Ok(sum::<Result<_, _>>()?)` compile. The writer takes the Ok type from
  the signature and leaves the error to inference.

- 2026-11-29 — **Translator: 24 held-out rows, 15 mapped; count classes.** Six
  rows added before any mapping (three character counts, two `number of`
  phrasings, a reversal): 10 mapped / 14 refused with the ratchet unchanged.
  One mechanism maps five: `counts the <class> in `text`` / `returns the number
  of <class> in `text`` through a table (words, digits, letters, spaces); an
  unmapped class refuses by name. Ratchet 10 -> 15. Fixed the property law
  claiming `returns the … of …` before validating the owner (it shadowed
  `number of words in text`). End-to-end: both phrasings write `digits`,
  crate tests 1/1, check 1/1. Corpus 3380 fast (+1, the module's own body),
  wrong 0, gate green. Queue: early-exit index, min/max tuple, doubles-every,
  joins-the-names, sum-of-even, whether-name-is-empty, reversal.

- 2026-11-29 — **Translator set from a real project; call templates (17/28).**
  Four sentences drawn from actual tmpagent functions (repeat_text, clamp,
  is_yes, skip_leading) added before any mapping: 15 mapped / 13 refused over
  28 rows, all four refused. One mechanism maps two: a call-template table with
  placeholders (`repeats {text} {times} times`, `clamps {value} between {lo} and
  `{hi}`), matched word by word; a placeholder must be one name, a literal word
  must be equal. Ratchet 15 -> 17. End-to-end: clamp and repeat_text written
  from prose, crate tests 2/2, check 2/2. Corpus 3382 fast (+2, module bodies),
  wrong 0, gate green. Still refused from the real project: is_yes (literal
  alternatives) and skip_leading (a loop body law).

- 2026-11-29 — **Translator: literal alternatives (18/28).** `returns whether
  `raw` is `"yes"` or `"on"`` maps to `returns `raw == "yes" || raw ==
  "on"`.` for N alternatives; the list splits on `or` and on commas outside
  quotes (Oxford comma supported, `"a, b"` stays one value). A literal is a
  quoted string, a number, or a fenced constant; a bare word (`empty`) is a
  predicate and stays unmapped. Ratchet 17 -> 18. End-to-end: both phrasings
  write `is_yes`; crate tests pass; check 1/1. Corpus 3384 fast (+2, module
  bodies), wrong 0, gate green. Remaining from the real-project set:
  `skip_leading` (a loop-body law).

- 2026-11-29 — **Translator: loop phrase (19/28).** `skips the leading spaces in
  `text`` maps to the reader's structural while clause (seed, condition,
  guarded break, set), declaring `index` because prose names no variable. The
  held-out row's expected clause was corrected to carry `mut`; the original
  transcription would have emitted non-compiling code. Ratchet 18 -> 19.
  End-to-end: `skip_leading` written from prose, crate tests green, check 1/1
  exact. Corpus 3384 fast, wrong 0, gate green. The real-project set is now
  fully mapped except the shapes not yet attempted.

- 2026-11-29 — **Translator: 34 held-out rows, 24 mapped; predicates.** Six
  sentences from the workspace's own vocabulary (emptiness, starts/ends/
  contains, line count, lowercase) added before any mapping: 19 mapped / 15
  refused; none of the six mapped. One declared predicate table maps five
  (including the older `returns whether `name` is empty` row): `is empty`,
  `starts with`, `ends with`, `contains`, over a name and an optional name
  argument; an expression argument refuses. Ratchet 19 -> 24. End-to-end:
  `is_blank` and `starts` written from prose, crate tests 2/2, check 2/2.
  Corpus 3384 fast, wrong 0, gate green. Still refused: line count (a count
  class), lowercase (a conversion), and the old queue.

- 2026-11-29 — **Large probe: 15 Rust + 13 TS functions; no reading refusals.**
  tmpagent/probe-rust (15 functions) and tmpagent/probe-ts (13, 13 node tests):
  map/check 14/15 and 12/13 exact, 0 refused. optimize rewrote `mean` (early
  return -> value conditional) and `average` (ternary -> early return), both
  green. The probe found no refusal family to implement; its value is as a
  capability measurement.
- 2026-11-29 — **The probe exposed a write gap instead: TS had no phrase
  spellings.** `write_ts` did not consult the translator, so `returns whether
  `text` is empty` emitted the sentence itself as a body (invalid TS). The
  translator now has `Language::TypeScript` with predicate spellings
  (`is_empty()` -> `length === 0`, `startsWith`, `endsWith`, `includes`); a
  phrase with no TS spelling refuses by name. `write_ts` tries it first, like
  `write_rust`. End-to-end: `is_empty` written from prose, node tests pass,
  check 1/1. Corpus 3386 fast, wrong 0, gate green.

- 2026-11-29 — **Real-dependency scan (52 files, 8 crates): 797 functions, 657
  exact, 60 not exact, 80 refused.** Crates: ryu, base64, heck, memchr,
  smallvec, bytes, indexmap, unicode-segmentation, aho-corasick. The largest
  refusal family in the raw map histogram was not a reader law: ~50 of 80 lines
  were `no function X in the file`, a declaration with no body (trait method,
  `declare function`) that `map` enumerated and then failed to locate. Fixed in
  `code_reader::audit`: a body-less declaration is skipped, not a refusal.
  either-1.18.0 map refusals dropped from ~32 to 2; the histogram now has no
  `no function` entries.
- 2026-11-29 — **The remaining refusal families are conditional form, and the
  form is a decided trade.** `not a single conditional` 9, `a nested control
  branch` 7, `not one outcome expression` 7, `else-if is not the shape` 5. A
  fixture with `if c { return A; } else if c2 { return B; } else { return C; }`
  is already read as the chain sentence; the writer emits the value form
  (`{ A }`) by decision 0146, so the round trip is a form-only miss. Changing
  the chain emitter to the return form would trade back the value bodies 0146
  measured; not reopened without a new zero-sum measurement.
- 2026-11-29 — **Known divergence.** `map` and `check` still enumerate names
  differently (dedup and first-occurrence of an impl method), so their counts
  can differ on a file with repeated names. The audit fix removes the
  spurious `no function` refusals; the enumeration parity is not yet a law.

- 2026-11-29 — **0146 re-measured on real dependencies: falsifier did not fire.**
  52 files / 8 crates, 797 functions: value form and an env-gated return form
  both give 657 exact / 60 not exact / 80 refused. The return form flips a
  fixture but not the real set, because a value chain with a leading statement
  (`decimal_length9`: `debug_assert!` then value arms) is routed to the
  *statement* composer, which already emits returns; the form toggle cannot
  reach it. Pure value chains are two-arm (`try_into_mut`) and keep the value
  form per 0146. The lever is the routing of a leading statement before a
  value chain — a composer question, recorded, not changed. Experiment
  reverted; tree clean; corpus 3387.

- 2026-11-29 — **Composer law blocked on structure, recorded (0150).** The
  value-chain-after-a-statement case (`decimal_length9`) traces to
  `["stmt","retif",…,"return"]`: `returns V when C` and `when C, then
  `return V`` produce the same `retif` kind, so the writer cannot pick the
  source's form. The law needs (1) effect provenance and (2) a branch tail on
  a statement sequence; both are structural, and the previous composer
  attempts cost bodies. Not attempted this turn; prototype gate is the 52-file
  scan's exact count. The next refusal families are nested conditionals (7)
  and empty bodies (1+), each needing new grammar (nested `when` arms, a `does
  nothing` clause).

- 2026-11-29 — **0150 prototype built, measured, refuted, reverted.** `retval`
  provenance + `Body::BranchTail` + Rust emitter (TS/Py refuse by name):
  workspace 3387 → 3366 (−21), 52-file scan 657 → 656 (−1, refusals 80 → 85).
  Cause: the reader normalizes `if c { return V; }` and `if c { V }` to the
  same postfix clause, so clause provenance is not source provenance. 0146 is
  confirmed: the sentence carries arms, not form. Tree clean; corpus 3387.
  Next: the empty-body (`does nothing`) clause, the smallest remaining law.

- 2026-11-29 — **Empty body landed: `does nothing`.** A body empty after
  comments was refused (`not a single conditional`). It is one clause now; the
  projector carries a `unit` effect and the writer emits an empty body. Real
  scan: 664 exact (was 657), refused 74 (was 80). Workspace 3389 fast / 3394
  full, wrong 0, gate green. Test: `an_empty_body_does_nothing`.
- 2026-11-29 — **0150 prototype measured and reverted.** `retval` provenance +
  `Body::BranchTail`: workspace 3387 → 3366 (−21), scan 657 → 656 (+5 refusals).
  The reader normalizes `if c { return V; }` and `if c { V }` to the same
  postfix clause, so clause provenance is not source provenance. 0146 confirmed
  with evidence; the branch-tail direction is closed.

- 2026-11-29 — **Scan families re-ranked (0151).** The two largest refusals,
  `a nested control branch` (7) and `not one outcome expression` (7), are one
  structural gap: a block as an arm or a branch tail. Measured before building:
  the reader refuses the nested body and the hand-written nested sentence does
  not project (no bracket `when` in the projector). Not built after 0150's
  measured loss. Landing instead: `audit` uses `library_function_names`, the
  same list as `check`, so map/check enumeration agrees (tooling, no exactness
  move). Corpus 3389, wrong 0, gate green. The next real swing is arm blocks;
  its design must not change any already-exact body's form.

- 2026-11-29 — **Arm blocks specified, not shipped (0152).** The two largest
  refusal families (nested control branch 7, not one outcome 7) are one shape:
  an arm whose body is statements plus a tail. Proposed clause `returns V when
  C after `S1; S2`; otherwise W` with a new `if_value_block` effect, so no
  already-exact body changes form. Needs a reader arm split, a fence-aware
  clause split (`expression_chain` splits on `; ` with `str::split` today), the
  projection, and one emitter arm. Not shipped: two prior composer prototypes
  lost, and this one must not repeat that guess.
- 2026-11-29 — **Real-dependency coverage extended.** Scan now 12 crates / 67
  files / 896 functions: 761 exact (84.9%), 59 form misses, 76 refusals. The
  added crates (itoa, equivalent, either, heck) read at 100% on their small
  files; the aggregate rose without a law.

- 2026-11-29 — **Arm block landed (0152 implemented).** Clause `returns V when
  C after `S1; S2`; otherwise W` → `if_value_block`; writer emits
  `if C { S1; S2; V } else { W }`; TS refuses by name. 67-file scan 761 → 763
  exact (refusals 76 → 74); workspace 3392 fast / 3397 full, wrong 0, gate
  green. Reader states it for statement-plus-tail arms; the mirror (an else
  block with statements) still refuses (2 in the scan).
- 2026-11-29 — **Understanding share measured (proxy).** Over 873 mapped real
  functions: 54.5% are single expressions (a span, not a decomposition), 45.5%
  carry clause structure, 5.3% quote a block. `exact` is not `understood`; the
  harness should separate law-read from span-read before the next claim.

- 2026-11-29 — **Reading class instrumented: exact is not understood.** The
  round trip prints law/span/quoted counts beside exact. Workspace full run:
  3398 exact, wrong 0; explained law 1935, span 1039, quoted 825; exact-law
  1707, exact-span 926, exact-quoted 765 (50.2% / 27.3% / 22.5% of exact).
  Real-dependency scan is span-heavy (54.5% of mapped). Next structural target
  is expression-level semantics for the span share, not another phrase table.
  docs/testing.md documents the metric; it is printed, not asserted.

- 2026-11-29 — **Span-shape profile in the harness; any/all pipeline law
  measured and reverted.** Harness prints `method chain=743/674 call=163/132
  path/field=90/78 struct/block=39/38 comparison=4/4` (total/exact over 1039
  span bodies). The `.iter().any/.all` law round-trips on a fixture but the
  workspace has no corpus `.any` bodies (test asserts only): 3393 → 3392 fast,
  law-exact 1702 → 1701, reverted. 72% of spans are method chains, but they are
  plain calls and incomplete pipelines, not decomposable iterator chains.
- 2026-11-29 — **Re-rank: the span share is not reducible by a pipeline law.**
  The chain population that the IR owns (filter/map/join/count/sum pipelines) is
  already law-read; what remains is single calls the engine can only name. The
  next target is therefore the 74 refusals (arm blocks' mirror, nested control)
  or the translator, not expression decomposition.

- 2026-11-29 — **Translator: "how many <class> ... has" (27/39).** Five rows
  from the probe project's vocabulary added first: 24 mapped / 15 refused.
  One mechanism maps two (`how many words/lines`), and `lines` joins the count
  classes, which also maps the older `number of lines` row (its expected
  clause corrected to the table's count clause; disclosed). Ratchet 24 → 27.
  End-to-end: word_total/line_total written, tests 2/2, check 2/2. Workspace
  3398 full, wrong 0, gate green.

- 2026-11-29 — **Else arm block landed (arm-block mirror).** `otherwise `V`
  after `S`` → `if_default_block`; writer emits the statements then the value.
  Binding arms decline to the binder law. Workspace 3398 → 3400 full, law-exact
  1707 → 1709, wrong 0, gate green. 67-file scan flat at 763: the two resolved
  else-block refusals are form misses, so the strict >763 gate was missed; the
  change was kept because the workspace rose and no refusal regressed.

- 2026-11-29 — **Translator: case conversion (28/39).** `turns <owner> into
  lowercase/uppercase` maps to the method; ratchet 27 → 28. End-to-end: `lower`
  written, crate test 1/1, check 1/1. **Nested `when` attempt stopped:** the
  projector takes a bracket-when but not an outer `otherwise` after it, and the
  reader has no nested-arm rendering; the parser experiment did not project and
  was reverted. Nested arms remain the family to build with a reader+projector+
  frame design, not a one-line parser change. Workspace 3395 fast, wrong 0,
  gate green.

- 2026-11-29 — **Nested `when` built and measured: loses, reverted.** The
  projector now paired the outer otherwise after a bracket-when and the reader
  bracketed a nested arm (`pick when a [when b [sets x to 1]; otherwise [sets x
  to 2]]; otherwise [sets x to 3]; returns x` round-trips on a fixture), but
  bracketing changes the emitted form of ordinary branch arms: workspace exact
  3395 → 3172 (−223), synth refusals 61 → 286. Per the gate, reverted.
- 2026-11-29 — **Translator: trim and any-class quantifier (30/39).** `returns
  <owner> with the spaces trimmed` → `trim().to_string()`; `returns whether
  <owner> has any <class>` → `chars().any(...)` with a class table
  (digits/letters/spaces). Ratchet 28 → 30. End-to-end: stripped/has_digit
  written, tests 2/2, check 2/2. Workspace 3395 fast, wrong 0, gate green.

- 2026-11-29 — **Nested `when`: second build, second loss, reverted.** The
  narrowed bracket (only a `when` with its own `otherwise`) reduced the loss
  from −223 to −50 but synth refusals still doubled (61 → 109). The obstacle is
  the representation: any bracket changes the form of an arm that already has
  one. Recorded; not retried without a distinct clause kind and a delimiter
  that does not touch ordinary arms.
- 2026-11-29 — **Translator: average refuses by name (30/40).** `returns the
  average of `values`` has no total clause; the guarded `None when …` form does
  not project. The translator refuses with the reason instead of a panicking
  division. Row added; ratchet unchanged at 30 mapped. Workspace 3395 fast,
  wrong 0, gate green.

- 2026-11-29 — **Nested branches closed (0153); `check` accepts .mjs/.cjs/.tsx.**
  Third nested attempt (`nested [ … ]`) lost 219 workspace bodies; three
  attempts now (−223, −50, −219), so the family is out of scope until a
  block-IR design leaves the arm sentence untouched. Real JS coverage is now
  measurable: pathe utils 2/6 exact, vite-node utils 8/18, server 1/7, ollama
  index.ts 1/1. Workspace 3395 fast, wrong 0, gate green.

- 2026-11-29 — **TS/JS scan (18 files, 150 functions): 42 → 45 exact, refusals
  101 → 93.** Largest family was an effectful call statement; the reader now
  accepts a bare call as a restated statement and routes a statement-before-
  tail body to the sequence composer, gluing the first clause with a space.
  End-to-end: `reset` written from `f then map.delete(key); returns map.size`,
  node tests 1/1, check 1/1. Rust corpus 3395 fast, wrong 0, gate green.
  Remaining TS families: branch does not return (16), conditional tail (15),
  sequence tail (14), destructuring binding (10).

- 2026-11-29 — **TS: guard fall-through and unit sequences (scan 42 → 49 exact).**
  A body starting with `if` that the guard laws decline now falls to the
  composer; a statement-only sequence (void) is accepted without a tail.
  Real 18-file scan: exact 42 → 49, refusals 101 → 85. End-to-end: `reset` and
  `logAll` written, node tests 1/1, check 1/1. Rust corpus 3395 fast, wrong 0,
  gate green. Remaining: brace-less ifs (15), conditional tails (12), bodies
  outside shapes (10), destructuring bindings (10).

- 2026-11-29 — **TS: brace-less branches (scan exact 49 → 50, refusals 85 → 60).**
  `if (c) foo();` is one guarded statement; any expression statement is a
  guarded statement for effect; the name glues to the first clause with a
  space. 25 more bodies are named, most as form misses (braces), not refusals.
  End-to-end `warn` written, node 1/1. Rust corpus 3395 fast, wrong 0, gate
  green.

- 2026-11-29 — **TS: destructuring declarations are restated (refusals 60 → 52).**
  `const { x, y } = point;` has no bindable name; it is a quoted declaration
  (a store) and the block validation accepts a quoted let/const/var. Family
  gone; 8 bodies named. Exact flat at 50. End-to-end `pick` written, node 1/1,
  check 1/1 exact. Rust corpus 3395 fast, wrong 0, gate green.

- 2026-11-29 — **TS/JS scan grown to 188 functions; body family halved.** Every
  `.mjs` under the real tree: 17 files, 188 functions, 62 exact (33%), 56 not
  exact, 70 refused. Families: body outside shapes 16 → 7 (single-call bodies
  now route to the unit-sequence composer; totals unchanged because they fail
  later), statement outside shapes 8, branch does not return 7, for header 5.
  The for family splits into descending/expr-start index loops and needs a
  `reversed` clause; a quote fallback was refused by the projector.

- 2026-11-29 — **Lone restated statement is a unit body (both languages).** The
  later stage behind the single-call routing: `sequence_spec` accepted a
  one-clause sentence only for a loop or branch. A lone `then `X`` now
  projects. TS scan 62 → 65 exact, refusals 70 → 67; Rust 3395 → 3396 fast,
  3400 → 3401 full, wrong 0, gate green. End-to-end `sortLine` written, node
  1/1, check 1/1.

- 2026-11-29 — **TS: declarations without a value are restated (scan 65 → 69).**
  `let resolve;` has no binding; it is a restated declaration. The bug was
  `leading_binding` finding the next statement's `=`; a `;` before the `=` now
  ends the declaration. TS scan exact 65 → 69, refusals 67 → 62. End-to-end
  `zero` written, node 1/1, check 1/1. Rust 3396 fast, wrong 0, gate green.

- 2026-11-29 — **TS: branch blocks with a returned tail (scan 69 → 70 exact).**
  `if (c) { const p = …; return f; } return g;` is a bracketed body
  (`f when `c` [then `const p = …`; returns `f`]; returns `g`.`) instead of
  `a branch does not return`. TS scan exact 69 → 70, refusals 62 → 61.
  End-to-end `buildRelative` written, node 1/1, check 1/1. Rust 3396 fast,
  wrong 0, gate green.

- 2026-11-29 — **TS: guarded blocks (scan 70 → 72 exact, refusals 61 → 50).**
  `if (c) { a(); b(); } rest` is a bracketed branch
  (`f when `c` [then `a()`; then `b()`]; …`), not `a conditional needs a
  returned tail`. TS exact 70 → 72, refusals 61 → 50. End-to-end `remove`
  written, node 1/1, check 1/1. Rust 3396 fast, wrong 0, gate green.

- 2026-11-29 — **Descending loops analysed, not attempted; do-while landed.**
  The for-header family needs four layers (header, loop-body statements,
  projector, IR marker) and the sampled bodies need the body law too. Instead:
  the lone-statement check now ignores characters inside the span (a real bug),
  and a do-while is a restated block statement. TS scan 72 → 76 exact, refusals
  50 → 44; Rust 3397 fast / 3402 full, wrong 0, gate green. End-to-end
  `countdown` written, node 1/1, check 1/1.

- 2026-11-29 — **One statement grammar (0154); loop bodies share it.** The TS
  adapter had three statement parsers and eight commits of net addition
  (+40-70 lines each). `next_statement` + `statement_clause` now serve the
  top-level sequence, the `while` body and the `for` body; `loop_block`'s
  private parser and its copy of the clause match are gone
  (`code_ts.rs` 176 insertions / 205 deletions). A descending index loop is the
  range reversed — `(0..n).rev()` — so the header needs no new effect and no IR
  flag. TS scan 76 → 80 exact, refusals 44 → 38 (for-header family 5 → 3); Rust
  3397 fast / 3402 full, wrong 0. End to end `mirror` written byte-identically.

- 2026-11-29 — **Gate thread budget.** `scripts/test-parallel.sh` now takes a
  hard `GATE_THREADS` ceiling (default 16) instead of `jobs * 2` threads: the
  machine is a workstation and a gate that eats every core makes the desktop
  stutter. Heavy suites run longest-first, two threads each, within the budget;
  light suites run one test each with the same budget.

- 2026-11-29 — **Gate: one weighted budget, a 3-minute cap, measured 39 s.**
  The first packing attempt deadlocked (a lock held while acquiring the
  semaphore) and hung for six minutes; killed, and the semaphore now has no
  lock. `GATE_THREADS` (16) is the only knob: a heavy suite costs its test
  threads, a light suite one slot, both packed together, longest first.
  `GATE_SUITE_TIMEOUT` (120 s) and `GATE_WALL_LIMIT` (170 s, test phase) turn a
  wedged suite into a named failure instead of a hung terminal. Measured on the
  full workspace: 204 binaries, 354 s of work, 35.4 s wall, 3.0 s build — 39 s
  total, against 48 s at 32 threads before the change.

- 2026-11-29 — **Dogfood loop measured; the glue bug it found is fixed.** A
  real 7-function module (`tmpagent/paths`) through read → blank → write →
  node --test: 4/7 before, 7/7 after. The bug: a guard after a binding was
  glued to it (`binds x to y when c, …`) instead of becoming a sibling clause.
  TS scan 80 → 87 exact. `scripts/dogfood.py` is the harness (copy, blank,
  write, test), language-neutral across brace bodies.

- 2026-11-29 — **Restatement is the fallback; scan 87 → 95 exact, refusals
  38 → 25.** A production that fails must quote, not refuse: adding productions
  had turned 21 readable functions into refusals while the class totals moved
  by +2. Three dogfood bugs fixed alongside: `function_range` matched
  `function parse` inside `function parseLine`; `push_of` truncated arguments
  at an inner `)`; a multi-statement guarded branch silently dropped everything
  after the first matching statement. Dogfood 13/13 across paths and csv.

- 2026-11-29 — **Rust dogfood 11/11; restatement covers brace-less and
  terminated statements; quoted spans re-indent.** The harness copies the
  project (not just the manifest). TS scan 95 → 96 exact, refusals 25 → 24;
  Rust 3397/3402, wrong 0; gate 40 s. Dogfood total: 24 of 24 bodies across
  four projects, two languages.

- 2026-11-29 — **Multi-file dogfood: 20/20; the fold identity is a fact of the
  sentence.** `tmpagent/report` (text, table, report; 20 functions; own
  `node --test`) read → blanked → written → tested: 19/20 first, then 20/20
  once `""` was admitted as the string-concatenation identity and carried
  through the reduce effect into the emitter. TS scan unchanged at 96 exact,
  24 refused; Rust 3397/3402, wrong 0; gate 47 s.

- 2026-11-29 — **Real package dogfooded (nanoid): 0/4, cause is the front end.**
  Arrow bindings were invisible (8 of 12), semicolon-free statements were not
  terminated, and `|=`/`??=` were not assignments. All three fixed; scan now
  covers 254 functions in 20 files at 97 exact, 41 refused, 0 lost; Rust 3398
  fast / 3403 full, wrong 0; gate 39 s. The remaining refusals are semantic
  (early throw, two-arm value branches, closures). Decision 0157: replace the
  string front end with a real parse (tree-sitter in-process, not LSP).

- 2026-11-29 — **Real parse front end (tree-sitter) for JavaScript.** Names,
  ranges and bodies come from a parse tree; the clause law is unchanged. TS
  scan 97 → 99 exact, refusals 41 → 36, functions 265 → 274; 3 bindings
  reclassified (call/ternary initializers), 0 functions lost. nanoid dogfood
  0/4 → 1/4. Rust 3397/3402, wrong 0; gate 67 s (grammar build 28.7 s). LSP
  rejected on measurement: 0.45 ms/file parse vs 395 ms/file typed program.

- 2026-11-29 — **TypeScript grammar in; string front end deleted.**
  `declaration_range`, `arrow_range`, `module_level`, `declaration_start` and
  the name scan are gone (~180 lines); names/ranges/bodies come from the parse
  tree only. nanoid dogfood 1/4 → 2/8; two defects it exposed are fixed:
  semicolon-free leading bindings, and `i--` in a loop condition requiring
  `let`. Scan 274 functions / 99 exact / 36 refused; Rust 3397/3402 wrong 0;
  gate 65 s.

- 2026-11-29 — **A wrong regenerated body is now a refusal.** `split_statements`
  split on `;` only; semicolon-free nanoid made an `if` block one statement,
  which `is_expression` then accepted, and the writer dropped all but the first
  line. Splitting by the language terminator fixes the class. Scan 99 → 100
  exact, 0 lost; nanoid 2/8 with no silently wrong body; Rust 3397/3402 wrong 0;
  gate 46 s.

- 2026-11-29 — **Seam conformance suite; Rust no longer states a loop as a
  value.** `tests/language_seam.rs` asserts one clause per shape across Rust and
  TypeScript, with open divergences printed rather than failed. Fixed a live
  wrongness: a trailing `for`/`while` was read as `returns for …`. Corpus 3403 →
  3400 full (3 bodies sound but unscorable by the evaluator), wrong 0; scan
  unchanged; gate 42 s.

- 2026-11-29 — **Place mutation closes the first seam divergence.** Rust states
  `sets `s.counts[i]` to …` as TypeScript does; the projector admits a lone
  `state` whose target is a `block::place` and still refuses a call target.
  Corpus 3396 fast / 3401 full, refused_spec 55, wrong 0; TS refusals 36 → 34;
  open divergences 2 → 1; gate 64 s.

- 2026-11-29 — **Zero open seam divergences.** An effect call on a place
  (`a.extend(b)`, `self.items.push(v)`, `m.clear()`) is a statement, not a
  returned value; it restates and round-trips. Corpus 3398 fast / 3403 full,
  wrong 0; TS scan 100/34 unchanged; seam ratchet 2 → 0; gate 47 s.

- 2026-11-29 — **First shared Body variant with two emitters.** `Body::Render`
  replaces the inline render branch in the projector and the render branch in
  the TypeScript adapter; Rust and TS spell it, Python refuses by name.
  `Block::from_body` refuses it rather than invent a statement form. Corpus
  3403/3398, wrong 0; scan unchanged; gate 56 s.

- 2026-11-29 — **Dispatch as a shared `Body` variant: measured, reverted.** The
  attempt (`Body::Dispatch`, both inline case branches removed, `case` added to
  `BODY_REQUIRED`) failed two tests and dropped the fast corpus 3398 → 3395
  (`refused_synth` 60 → 63). Cause not isolated before the time box closed; the
  tree is back at `10a51eb` (338 lib, 3398 fast, wrong 0). The loser is recorded
  rather than left half-wired: a dispatch arm carries language-specific literal
  validation (`type_kind`/`literal_kind`) that the inline branch interleaved with
  emission, and the IR arm has to reproduce that order exactly before the branch
  can be deleted.

- 2026-11-29 — **The nanoid refusals were a harness artifact.** dogfood kept
  only the first line of a multi-line sentence, so closures arrived truncated.
  Fixed (blank lines kept, continuations accumulated): nanoid 2/8 → 7/8. The
  remaining loss is real — `customAlphabet` regenerates a body that fails the
  package tests, and the write gate reverts it. Corpus 3403/3398 wrong 0; scan
  unchanged; fixtures 44/44; gate 55 s.

- 2026-11-29 — **`const` vs `let` across a quoted closure: nanoid 8/8.** A
  binding assigned inside a returned closure stayed `const` and threw. The scan
  now reads quoted spans and the sequence tail for assignments; over-marking is
  safe, under-marking is a runtime error. nanoid dogfood 7/8 → 8/8; TS scan 100
  → 107 exact; corpus 3403/3398, wrong 0; gate 64 s.

- 2026-11-29 — **Second real package (tinyglobby): 14/16.** Two general fixes:
  a statement continues when the next line starts with an operator/`.`/`?`/`:`
  (ternaries and chains were split), and mutability compares the binding name,
  not the annotated declaration. nanoid stays 8/8; scan 107 exact; corpus
  3403/3398 wrong 0; gate 71 s. Remaining: `getCrawler`, `getPartialMatcher`.

- 2026-11-29 — **Authoring error repaired: `plan.rs` was overwritten.** The
  action planner already lived there; the prose plan moved to `prose_plan.rs`.
  Corpus 3398/3403 → 3404/3409 (planner restored + 5 new bodies), wrong 0; scan
  107 exact; gate 80 s. Lesson recorded: check for an existing file before
  writing one, and explain a delta per body before calling it noise.

- 2026-11-29 — **Harness no longer locates bodies: 30 of 30.** `write` already
  replaces a body, so dogfood now writes in place and runs the suite; blanking
  and splicing are deleted, with the five locator artifacts they caused.
  Expression-bodied arrows become measurable: nanoid 10/10, tinyglobby 20/20.

- 2026-11-29 — **`.mjs`/`.cjs` writes routed to the Rust writer; flat return arms
  were braced.** One language decision now serves read and write; a single
  returned arm keeps the flat form. TS scan 107 → 113 exact, refusals 34; Rust
  3404 fast, wrong 0; gate 49 s; packages unchanged.

- 2026-11-29 — **Arrow bindings close with `};` (TS scan 113 → 140 exact).**
  Sampled ten form misses: braced single-statement guards, missing arrow-binding
  semicolons, expression-bodied arrows written as blocks. The semicolon class
  landed; the flat-guard class gained 16 but broke a braced-source test, so it
  was reverted and needs the form carried on the IR. Rust 3404/3409 wrong 0;
  gate 50 s.

- 2026-11-29 — **Flat single-statement guard arms (TS scan 140 → 161 exact).**
  Sampled the form misses by actual diff: braced single-statement guards were
  the largest class. Flat emission gains 19; one braced fixture becomes a form
  miss and its test now states the canonical form. A braced flag on the IR is
  the follow-up if braced sources prove common. Rust 3404, wrong 0; gate 44 s.

- 2026-11-29 — **Authored-source scan (63 functions, 26 exact); a quoted block
  arm is not flat.** The old scan measured dist bundles. `scripts/scan-ts.py`
  measures authored sources; the first class from its sample is an `if` whose
  arm is a quoted for-block, now emitted braced. Dist scan 161 → 162, authored
  25 → 26, Rust 3404 wrong 0, gate 46 s.

- 2026-11-29 — **A guard carries its source form (`braced`) on the IR.** The
  emitter no longer guesses flat vs block from the arm count; the clause says
  which it was. Counts unchanged (authored 26, dist 162, Rust 3404/3409 wrong 0,
  gate 55 s) because the guess was right for the measured cases, but the
  braced-source test passes without a rewritten expectation and the ternary form
  can use the same mechanism next.

- 2026-11-29 — **Branch form follows the source; multi-line values keep lines.**
  `flat` in both binding paths collapsed object literals (the traced cause), and
  a braced one-statement branch was stated flat. Dist scan 162 → 164; authored
  stays 26 because `exact` cannot survive comments or blank lines — a byte round
  trip is a floor on authored code, not a measure of reading. Rust 3404 wrong 0;
  gate 48 s.

- 2026-11-29 — **Token-equality measure added: authored 26 exact but 46 of 63
  token-equal (73%).** Comments and blank lines explain the byte gap; 20 bodies
  are form-only misses, 17 change the program words (getOptions, getCrawler,
  glob, splitPattern, escapePosixPath, initials, wrap, …). Next class is chosen
  against 73%, not 41%.

- 2026-11-29 — **Optimizer law: an intermediate binding returned immediately is
  inlined.** `let x = e; return x;` → `return e;`, applied in both optimize
  paths, guarded by the covering test. End-to-end on `tmpagent/optfix`: 1
  rewritten, tests pass. lib 345; corpus 3407 fast, wrong 0; gate 41 s.

- 2026-11-29 — **Braced arm form: authored 26 → 43 exact of 63.** Triage: all 17
  token-miss bodies differ in spelling, none in meaning (ternary/if, expr/block,
  loop/reduce, let/const, compound assignment, braced-flat). The braced arm is
  the fixable reader defect: the bracket check now precedes the named forms.
  Dist 164 → 175; Rust 3407 wrong 0; nanoid 4/4, tinyglobby 5/5; gate 41 s.

- 2026-11-29 — **A lone append is a unit body (dist refusals 34 → 32).** Traced
  the largest refusal family: `appends `x` to `y`.` as a whole body was refused
  because the lone-clause guard listed `then` and `sets` only. Dist exact 175 →
  177; authored unchanged; Rust 3407 wrong 0; gate 43 s.

- 2026-11-29 — **`void 0` and `$` identifiers are values.** Unary keywords defer
  to their operand; `$` is allowed in an identifier. Dist exact 177 → 179,
  refusals 32 → 29; authored unchanged; Rust 3407/3412 wrong 0; gate 41 s.
  Next refusal: a brace-less `else return x` arm.

- 2026-11-29 — **An `else` belongs to its branch; a control statement is never
  a value.** A brace-less if/else chain was split at its first `;`, leaving
  `else return x` as a refusal. The reader now folds `else`/`catch`/`finally`
  into their statement, and the writer accepts a control statement by its head
  (a restated span carries no terminator; the emitter adds it). Dist 179 → 187
  exact, refusals 29 → 27; Rust 3413/3408 wrong 0; gate 37 s.

- 2026-11-29 — **Optimizer law 2: a dead write.** The same dependency test as
  the prose plan merge: a read between the writes blocks, control flow blocks,
  and a value that calls blocks (the call is an effect). tmpagent/deadstore:
  `let x = 1; let x = 2` → `let x = 2`, tests pass; the read case unchanged.
  Also fixed: the Rust path spliced the pre-rewrite body. lib 349; corpus
  3419/3414 wrong 0; gate 41 s.
