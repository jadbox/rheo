# Tasks — rheo-llm

> **Keep this file under 300 lines.** It is an index, not a ledger: the state
> table, the next work in value order, the live contracts, one acceptance and one
> status line per program item, and the open defects. A dated record, a
> measurement narrative, an attempt or a loser goes to [`log.md`](./log.md);
> settled work goes to the current `docs/archive/tasks-YYYY-MM-DD.md`. A status
> names a measured figure **and its tree**; "in progress" without a number is not
> a status.

**North star.** Generalized intelligence over Rust, code in general, and prose:
a feature request becomes a checked program; a body becomes its contract in
prose; a document's claims are judged as clauses with spans. Commander Data
reasoning to the essential function — not a pattern matcher, not an LLM in the
answer path.

**Motto.** One complex, two projections, one order, one ledger. Form, not
magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the
package list, plus `cargo clippy --workspace --all-targets`, clean before a
commit — **from a clean checkout**, never only in the shared tree
([AGENTS.md](./AGENTS.md) rule 14). Format by explicit `-p` crate list, never
`cargo fmt --all`. Run the gate without `CARGO_TARGET_DIR` (the script scrubs
it) and with a raised `RHEO_LSP_READY_MS` when the machine is busy — see
[`docs/testing.md`](./docs/testing.md). A clean checkout has no git-ignored
lexicons: symlink `training/lexicons`, `training/books` and `corpora/text`, and
export `RHEO_LEXICONS`, or every WordNet/prose test fails under
`RHEO_REQUIRE_INPUTS`.

Archives: [`docs/archive/tasks-2026-11-29.md`](./docs/archive/tasks-2026-11-29.md),
[`docs/archive/tasks-2026-11-30.md`](./docs/archive/tasks-2026-11-30.md); every
dated record and loser is in [`log.md`](./log.md), including three "Moved from
tasks.md" blocks.

## Where we are (2026-12-01)

Rows marked **†** were re-measured at this commit; the others are from the run
named in `log.md` and are not re-measured here.

| surface | figure | note |
| --- | --- | --- |
| Rust corpus **†** | **4287 working tree · refused_synth 0 · refused_spec 0 · refused_explain 0 · lossy 0 · differs 0 · wrong 0** | working tree; gate 302 at `975d4ac4` measures **4149 / 0** clean |
| Reading the workspace **†** | **3926/3926 explained, 0 refused** (24 crates, working tree) | `audit crates/*/src`; 142 duplicate bodies were silently collapsed before 2026-11-30 |
| Prose claims **†** | README **15** · philosophy 5 · **0 contradictions over 252 documents** | claim gold **40 docs / 1795 render-exact**, subject-on-line 1795 |
| Prose golds | holdout 46/46 · judgment **11/11, false_answers 0** · register **12/12** | strict under `RHEO_REQUIRE_INPUTS` |
| Prose contrast **†** | **15/15 recall · wrong 0** · 446 claims · 298 skipped | 15 seeded + 15 consistent docs; each finding cites both lines |
| TS reading | **21/21 explained, 21/21 identical**; nanoid 20/20, tinyglobby 20/20; daily-ts2 **24/24**; real TSX **248/299** (`picoclaw` 207/249, `medeligo-web` 41/50) | class methods, async, generics, destructuring loops; a reduction tail after statements is byte-exact; TSX is the same language as TS (one grammar fallback) |
| Cross-language breadth **†** | **Rust 3/3, TypeScript 5/5, Python 17/17 exact, 0 refused**; comparison surfaces `===`/`!==`/`>=`/`<=` exact | `tmpagent/breadth`; `eaten * 10` is one canonical term; a Python loop is one fold |
| Python reading **†** | own package **17/17 exact**; real `packaging` **326/502 exact (190 byte-exact), 34 refused**; `filelock` 231/468, `httpcore` 267/429, `platformdirs` 344/413, `distro` 47/57 | `async def`; annotations survive; binder patterns; guard chains, multi-manager and binderless `with`, `try`/`except`/`else`/`finally`, `elif` at any depth, multi-line docstrings and one-line bodies are byte-exact; the refusals left are named shapes |
| Python docstrings **†** | **claims with absolute lines; a claim-free docstring refuses by name** | `audit <file.py> --docstring`; `"""`/`'''`, one-line, prefixed `r`; bytes/f-strings and exotic headers are named limits |
| Documented contract **†** | `explain` prints holds / violated / refused for `# Safety`/`# Panics`/`# Errors` | Rust first (`62d8b08`); the body's own requirements are the next gap |
| Body contract **†** | `explain` states an uncaught loop failure; the body does not undo earlier iterations | Rust: the `?`/`try!` expression (`2ee9822`); TS: any call, an exception is untyped; Python absent |
| Declared contract **†** | `explain` prints `takes N arguments; returns the declared type`; a Rust `where` clause is not the type | rust 35/35, TS 24/24 stated on the dogfood crates (`e61f9ca`); one parser (`declared`) |
| Audit contract **†** | `audit` states arity + declared return + mechanism; `map` keeps the replayable sentence | `mechanism_summary` lives in `rheo-code`, so `explain` and `audit` cannot drift; `--dead-code` is LSP-reference-aware with a labelled name-scan guard/fallback (0162) |
| Capability tails **†** | Rust `Option` 2/2, `Result<Vec<_>>` 1/1, `impl Iterator` 1/1 exact; TS `this.items.push` appends; `else if` chains byte-exact | one local `RetKind` table (one consumer); the `otherwise when` cue carries the chain form |
| Translator **†** | a natural phrase maps or refuses by name; only `NotAPhrase` reaches the clause projector | count classes map in Rust and TS; TS names the converted collection (`e8a69ac`) |
| Authored / published TS | 63/63 and 233/233 exact, 0 refused | `scripts/scan-ts.py`, `scripts/scan-published-ts.sh` |
| External Rust read-back | 493/495 exact · 2 refused | **itoa 11/11 byte-exact** (`let`+`return` block); `format` is the `unsafe {…}` arm |
| Optimizer | Rust 5 laws · TS 3 fire on a covered package · Python a loop becomes `sum`; the inline law fires on real `daily-ts2`; `simplify`/`optimize` preview, `and save` copies, `and overwrite` writes | a print is spliced only behind a closed round trip and a covering test; `audit --dead-code` reports, it never rewrites |
| Names **†** | a printed name resolves for `explain`/`write`/`check`, including a generic owner (`find<'a>` → `find`); a bare duplicate hints its qualified forms | repeated names print `Item.label`; `Item.label` resolves |
| Dogfood crates | `storefront`, `session-store`, `rate-limit(-ts)`, `unit(-ts)`, `opt-real`, `daily-*`, `breadth`, `adler2` 16/16, `itoa` 11/11, `stockroom` 26/26, `real-ts` 17/17, `pathe` 48/48; 20 registry crates **3113/3113** (measured sweep), 5 JS packages **78/78**. | each with its own tests; findings and losers in the log |
| Construct path | one sentence → Rust/TS/Python, each verified in the target's crate; a rejected body is reverted | `crates/rheo-cli/tests/revert.rs` |
| Gate **†** | workspace, **exit 0** (gate 303, `ad3dbc1b` clean checkout) | 253 binaries, 0 failures |
| Warnings **†** | clippy **0** · build **0** (working tree) | `--workspace --all-targets`; 42 → 0 in `2be5765` |

## Next work (value order)

1. **The prose half** (program item 10) — **(a)–(e) landed.** A document line
   is a `predicate` effect with a line span (40 docs / 1795 claims
   render-exact); the 30-doc contrast gold is **15/15 recall, wrong 0**; the
   bracket is a slot; `review <doc> against <code>` checks a function claim
   against its declaration and body payload (`35c368e`, `b1bbc61`); Python
   docstrings read with absolute lines or refuse by name (`cf691d2`), and a
   non-English document refuses. The claim relation now prefers the clause's
   auxiliary (`models are blind` is about `are`), so a plural noun that is
   also a finite form no longer becomes the relation; a wrapped subject is a
   named skip. Docstring limits: bytes/f-strings and exotic headers.
2. **Breadth for daily use.** The adapter registry landed (`2794276`): one
   `Verb`/`Adapter` table answers `read`/`check`/`optimize`/`rebuild`/
   `synthesize`, a Go file beside Rust is named and the directory fails, and
   Python says it reads. Python's exit guard + sequence (`b6053ea`), a
   try/except recovery (`acdcf16`), and a nested `def` as a declaration step
   (`9d40a60`) and a generator's yield as a quoted step (`ea40417`) landed:
   **17/17** on the real package. Remaining: wiring the registry into the
   service's own verb list.
3. **`refused_synth` is 0** (working tree and the clean gate). The last two —
   `collect_suggestions` and `field.rs:build` — read (`ecd7edd`): a guard or
   loop whose body is itself a clause form is bracketed, and a struct-literal
   `push` is an append. `interval` was built structurally (`15be2cf`). Struct
   patterns, lifetimes/closures, a two-control guard and a nested-loop guard
   also read. Blanket brackets were losers; keep the figure at 0 and name a
   new refusal as a target.
4. **External counterexamples** (`write_mantissa`, `vtable`, `macros`, bytes
   `drop`/`put`): the corpora are not local; re-run when they are.

## Live contracts

The standing review laws are [AGENTS.md](./AGENTS.md) rules 1–19; the design
contracts this file tracks are:

- **One condition grammar** — decision
  [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a
  clause list with a value tail; a condition is one grammar (code expression |
  prose comparison | pattern membership), normalized once; the writer's form is
  part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the
  form; an owned collect with no stated form refuses by name (`Vec<T>` has no
  `FromIterator<&T>`).
- **A value in statement position is a statement.** A terminated call or `return` is a step;
  a branch that ends in an exit is bracketed, and one scan (`split_clauses`)
  decides where a clause ends.

## The program (in working order)

Items 1–2 (reading authored code; refusals on published code) are done; their
records are in [`log.md`](./log.md). Do not start a later item to dodge a failing
earlier one; the numbers are stable identifiers.

| # | item | state |
| --- | --- | --- |
| 10 | The prose half (one grammar, judged) | numeric shapes only; no document is a `Spec` |
| 3 | The seam (a law → a template row) | complete: 5 program rows; `predicate` is a claim, not a program |
| 8 | Ergonomics (`tasks-erg.md`): A, E, F, B, C, R | **A1/A2 parser**; **A3 complete**; **A4 type + `where --json`**; ask/serve wiring blocked |
| 9 | Tooling (`docs/plantools.md`) | not started; needs item 8 (A1–A4, F1–F3, C1–C3, R1–R3) |
| 4 | Optimization (statement-sequence laws) | 5 Rust laws, 3 fire in TS |
| 5 | The translator (held-out sentences) | 40/41 |
| 6 | A prose plan is effects | phases 1–4 done; falsifier open |
| 7 | The crate split | phase 2 complete: `code_py` → `rheo-py`; `code_prose`/`reader_seq` → `rheo-rust` |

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
   **Status: (a)–(e) landed.** 40 docs / 2075 claims render-exact; the
   30-doc gold is **15/15 recall, wrong 0**; `review <doc> against <code>`
   checks a function claim against its declaration and body payload
   (`35c368e`, `b1bbc61`); Python docstrings read with absolute lines or
   refuse by name (`cf691d2`). The claim relation prefers the auxiliary
   (`models are blind` → `are`); a wrapped subject is a named skip. Design:
   [`docs/brainstorming/2026-11-30-prose-half-plan.md`](./docs/brainstorming/2026-11-30-prose-half-plan.md).

3. **The seam.** Acceptance: each law moves to a template row, so a language is
   two tables and two verbs. Falsifier: a second emitter (Python) reproduces the
   row without touching the shared IR.
   **Status: complete** — five program rows (`render`, `dispatch`, `fold`,
   `value-return`, `mutation`; one `state_call` table per adapter) and one
   non-program effect: `predicate` is a claim, rendered by `render_prose`, and
   has no statement template. The falsifier is a new program op touching only
   the adapter tables, not the clause grammar.

8. **Ergonomics.** Land [`tasks-erg.md`](./tasks-erg.md) in its stated order:
   **A1–A4** (one request model and envelope), **E1–E4 + F1** (typed effect IR,
   providers, renderer table, value/state split), **F2–F5**, **E5–E7** (clock,
   counter, capability policy — the first real effects and the seam's
   falsifier), **B1–B6 + A5–A10** (daily verbs, source targeting), **C1 + R1**
   (source session, backup, text edits), **R2–R4**, **C2–C4**, **E8**.
   Acceptance: each phase green under its own gate, with a fixture, a p95 and a
   falsifier; a phase without all three is not green. Falsifier: a verb that
   needs a second parser, or a target the one `Request` cannot name.
   **Status: A1/A2 parser; A3 complete; A4 envelope type, the `where --json`
   consumer, and the six-variant `Basis`**; ask/serve wiring blocked — HEAD still
   carries `page: String`, and the `Page`/`Effect` seed is another agent's
   uncommitted tree. The provider interface, renderer table, `clock`/`counter`,
   environment injection, and source sessions are not started.

9. **Tooling.** Implement the tooling proposal in `docs/plantools.md`.
   **Prerequisite:** item 8 — at minimum A1–A4, F1–F3, C1–C3, R1–R3. Plantools
   reuses the shared `Request`/`Intent` and envelope, the `rheo-code::transform`
   IR, the fragment/document resolver, and the source apply path; it does not use
   the effect catalog, and its Phase 0 is that seam.
   **Status: not started; needs item 8.** Re-read the document when it is
   worked, review it against the measured state, then implement with the usual
   gate. Do not let it displace items 1–2.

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
   both sides, and no new plan law gets its own test.

7. **The crate split.** Target: `rheo-reason` (IR, grammar, projector, laws),
   `rheo-rust`/`rheo-ts`/`rheo-py` (parse, project, emit), `rheo-code`
   (dispatch/audit/explain), `rheo-host` (files, tests, splice gates),
   `rheo-cli` (verbs). An adapter reaches the engine only through
   `rheo_reason::adapter`, and `tests/adapter_ratchet.rs` holds the count at
   zero. Acceptance per phase: every corpus digit identical, one commit, no
   logic change.
   **Status: phase 2 complete:** `code_py` → `rheo-py`; `code_prose` +
   `reader_seq` → `rheo-rust` (the core no longer calls an adapter).

## The surface (verbs)

A programmer says three things to a code tool: *check it*, *simplify it*, *tell
me about it*. The verbs follow those promises, not the implementation.

| axis | verb | target | writes |
| --- | --- | --- | --- |
| probe | `check <file\|dir>[:<fn>]` | file, directory, one function | no |
| action | `simplify <file\|dir>` | file, directory | yes (backup + covering test) |
| report | `audit <file\|dir>` | file, directory | no |

**Still to do:** none for the mode table; `simplify` and `optimize` share
preview/`and save`/`and overwrite` (0162).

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

## Open defects (open only; fixed records are in the log)

- **The LSP index budget is wall-clock.** `RHEO_LSP_READY_MS` (20 s default)
  bounds the wait for `cachePriming`; a cold graph on a loaded machine exceeds
  it. The refusal names the knob.

- **The claim review counts a noun-phrase summary as a claim.** `A quiet plan`
  is a `predicate` with a span, so a docstring report counts it while a
  sentence with no verb is a skip. It never produces a verdict; the count is
  inflated, not the judgment.
- **A wrapped claim is cited at its seam (0168).** A whole seam holds the
  subject tail, relation, and object head; a split seam cites the value's line
  (`form = "split"`). The gold is 2258 claims, no seam loss.
- **Python's `check` is the emitter's declared subset; `write`/`optimize` are
  behaviour-gated.** 17/17 on the breadth package (7 byte-exact); a write or
  rewrite needs a covering test (unittest or a bare-function `test_*.py`) and
  reverts on a new failure. A reduction after statements refuses by name; an `elif` chain is byte-exact (the else-if clause pair nests).
- **The prose audit runs the consistency law's classes, not only
  quantities.** `audit <doc>` reports pairs, temporal conflicts, and contrasts
  with both spans cited; a pair exits 2, a citation is one line, a fence's
  spans never reach a claim law, and a differing value without an instant is a
  **revision** (exit 1). A French doc still makes a false numeric finding.
- `stripLiteral`/`stripLiteralFromToken` refuse: bindings before an accumulator
  loop (the emitter reads the first bind as the seed), and a clause dump.
- An expression-bodied arrow and a ternary chain keep the writer's form, not the
  source's; the clause grammar has no spelling for either. `let`/`const` and
  loop-versus-fold are translation choices, not misses.
- ryu: `format64` (a destructuring binding), `format32` (`else-if is not the
  shape` after a partial `block_then_tail`), `d2d`/`s2d`/`s2f` (a braced arm).
- **One missing relation: a statement's terminator.** A one-binding loop body
  (`for i in 0..n { let x = f(i); }`) re-emits as the bare binding; a nested
  control statement is phrased `returns` (would emit `return total += …`);
  semicolon-free JS is rewritten with `;`. All three need the IR to say whether
  a statement was terminated — never a guess (`log.md`).

## Log

Entries are appended to [`log.md`](./log.md); this file stays the index.
