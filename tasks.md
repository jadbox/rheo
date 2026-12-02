# Tasks — rheo-llm

> **Keep this file under 300 lines.** An index, not a ledger: current status, the
> next work in value order, one acceptance and one status line per program item,
> the live contracts, and the open defects. A dated record, a measurement
> narrative, an attempt or a loser goes to [`log.md`](./log.md); settled work
> goes to `docs/archive/tasks-YYYY-MM-DD.md`. A status names a measured figure
> **and its tree**; "in progress" without a number is not a status.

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
`RHEO_REQUIRE_INPUTS`. The gate caps itself at 13 threads (40% of this
workstation) and `.cargo/config.toml` caps an ad-hoc `cargo test` the same way.

Archives: [`docs/archive/tasks-2026-11-29.md`](./docs/archive/tasks-2026-11-29.md),
[`docs/archive/tasks-2026-11-30.md`](./docs/archive/tasks-2026-11-30.md); every
dated record and loser is in [`log.md`](./log.md).

## Status (2026-12-01)

Rows marked **†** were re-measured at this commit; the rest are from the run
named in `log.md`. "clean" is a clean checkout, "tree" the shared working tree.

| surface | figure | note |
| --- | --- | --- |
| Rust corpus **†** | **4376 / 0 wrong · 0 refused_synth/spec/explain · 0 lossy · 1 differs · 1 inconclusive** (a canonical form, sentence preserved) | the corpus is this workspace's own functions; tree at the gate 406 HEAD |
| Reading the workspace **†** | **4146/4146 explained, 0 refused** (every crate's `src`) | `audit crates/*/src`; a per-crate spot check agrees |
| Prose claims | 40 docs / **2258 claims render-exact**, binding-on-line; **0 contradictions over 252 documents** | `audit`, claim gold; contrast **15/15 recall, wrong 0** (446 claims) |
| TypeScript | 21/21 · nanoid 20/20 · tinyglobby 20/20 · daily-ts2 24/24; **real TSX 290/299** (`picoclaw` 240/249, `medeligo-web` 50/50), 0 refused; `pathe` 48/48 | TSX is the same language as TS (one grammar fallback); a silent zero refuses by name; real-world probe (189 files, 971 bodies): **962/971 exact**, 39.4% of signatures now state `no declared return` instead of refusing; **`a statement` summaries 47.4% → 1.0%** (465 → 10 of 980) by naming the statement's operator; an object-literal namespace (`export const X = { show() {} }`) binds its callables as `X.show` (measure: **0** file-level "names functions but none was read" refusals over 210 real `.ts` files, 980 explained body lines) |
| Python **†** | 8 installed packages **5725/5727 exact (99.96%), 2730 byte-exact, 0 refused, 2 not-exact** (canonical `else: if` → `elif`); **`packaging` 502/502 exact, 0 refused** | a comment is a step; a note above a `case` arm belongs to the arm; a local `def`/`class` is a declaration step; a nested docstring keeps its blank lines and indent; `match` reads 12/12 statements; multiline docstrings, `try/except/else/finally`, `elif` at depth, binderless `with`, loop `else`, one-line bodies, destructuring targets |
| Probability | **25 unit + 7 gold tests; the two HIGH audit defects fixed** | exact rational spaces, seeded SplitMix64; a range is one predicate (`between 2 and 4` on a d6 = 1/2, not 0); a narrative is not a roll; a malformed space or an unparsed event refuses by name |
| Dogfood `tmpagent` **†** | **1813/1813 exact, 1747 byte-exact, 0 not-exact, 0 body refusals** (315 dirs, including this session's probe crates) | real agent-written code, Rust + TypeScript + Python; decision 0178 names callables at their binding sites; **a declaration source (`.d.ts`) is a skip, not a refusal** — its functions are `declare` signatures, so there is no body to read (the nanoid pair now reports `0 functions, 0 refused`); a directory that reads nothing still refuses by name; 12 `.go` files error by name |
| Registry | 20 published crates **3113/3113**; 5 JS packages **78/78** | measured sweep; causes closed in `log.md` |
| Optimizer **†** | 9 crates: **79+ proposals, 170+ refusals, 0 failed**; every rewrite proves it erases no step; self-run on `rheo-rust/src`: **3 proposed, 152 unchanged, 15 refused (each names the binding it would erase), 0 failed** | Rust and TypeScript; a rewrite needs a covering test, a backup, and a closed round trip |
| Gate **†** | workspace **exit 0** (gate 425, `eac751e1` clean) | 260 binaries; 13-thread cap |
| Warnings **†** | clippy **0** · build **0** | `--workspace --all-targets` |
| Daily dogfood **†** | Rust function **generated, compiled, test green**; TS function **generated, `tsc --strict` exit 0**; optimizer on an agent-written probe **1 rewritten, 1 unchanged, 0 refused** (loop → `iter().sum()`, backup + covering test) | `tmpagent/daily-probe`, `tmpagent/opt-probe` (git-ignored); **a `.ts` construct now routes to the adapter, writes the named file, and passes `tsc --strict`; `parse_tags(text: &str) -> Vec<&str> … text.split(",") … part.trim()` builds and compiles**; and **a join builds with or without an element law**: `parts.join(", ")` and `text.split(",").map(…).join(", ")`, both `rustc` clean; targets: the literal-template grammar still refuses `… contains … joined by commas`; the render read-back is a certificate capability, not a global reader widening |
| Construction (prose→code) | **demoed**: `build … into <dir>` writes a CLI, runs its tests and a demo; `add a function … to <file> --yes` appends the function and its test, `cargo check`/`cargo test` green, layout kept; **recognition 19/20 · 9 accepted · 3 misread · 7 slot-frame refusals** | decision 0177: slots, not phrase frames |

## Next work (value order)

1. **The refusal tails, by class.** Each class is one law, never a name list.
   - Python **†**: 8 installed packages **5725/5727 = 99.96%**, **0 refused**,
     **2 not exact** (canonical `else: if` → `elif`); `packaging` **502/502
     exact**, 0 refused. The denominator
     fell by 39 because a `def` line inside a docstring was counted as a
     function of the module; it is the string's text, and the reader now says
     so. Closed this session: the `=`-in-string pair, the triple-quote
     return/call forms, the `with` binder/resource family, the
     single-quote/lifetime pair, the note before a later `except`, the
     `while … else` completion arm (one law, shared with `for`), the bare
     word-operator value (decision 0180), the `divides … to` spelling (the
     reader and the clause grammar disagreed), a `for … else` nested in a loop
     body (it became a sibling `otherwise`), and an assigned triple-quoted
     value (the body's line range ended at the string's own line).
     The last refusal was a tuple of comprehensions read as one comprehension
     (the bracket must pair at the value's last character); the class is closed.
   - Probability **†**: the two HIGH defects from the audit are fixed — a range
     (`between 2 and 4` on a d6) answered `0` with a proof and now answers
     `1/2`; a narrative (`The character rolled the dice and lost.`) was claimed
     as a roll and is not. A malformed space (`0d6`, `2d`, `1d1`, `100d100`)
     refuses by name instead of loading a book, and an unparsed event
     (`roll 2d6 banana`) refuses instead of answering without it.
   - Rust: `regex-syntax` `error.rs` **11/11 byte-exact**; `add` is closed by the
     site-scoped bracket (0175).
   - TS/JS **†**: decision 0178 landed. A callable bound at a call is named by
     its binding site (`test("label")`, `bench.add('x')`, a line qualifier on a
     repeat), a `describe` nests, and a callback with no literal label is not a
     body; the writer re-emits the call. The 56 file-level refusals are gone;
     the remaining 24 are body shapes (14 benchmark loops with an indexed
     assignment, 7 assert statements, 2 tail-`if` runs, 1 group). The last
     not-exact, a TS fold's `(sum, x)` binders, is closed: the sentence states
     the pair (decision 0181), and a fresh TypeScript sweep is **966/966 exact**.
     The Rust `else if` was fixed earlier (`9860c7f2`).
   - Construction: routing is sound, recognition is 19/20; the **slot readers**
     are the bottleneck (3 misread artifacts, 7 frame refusals). Decision 0177
     replaces the frames with a goal catalogue and slot readers. The effects
     seam landed (E1a/E2a): a page effect is a catalog row.
2. **A4, one envelope (landing).** `check --json` is one envelope
   (`446538d2`): status/target/source/reason/rows, with a refused body as
   `status: refused` and a canonical difference as `ok` + `reason_code:
   not_exact`. The answer body is decided (0179: the answer is `rows[0]`, the
   witnesses are later rows), and the library answer landed (`4bdd11d8`): the
   **reader** is the one writer, the CLI passes the bytes through, a refusal is
   an empty body plus `reason`, and the support gate/cert read the envelope.
   The service wrapper landed (`3732df6b`): `response_format: json_object`
   asks the reader for `--json` and passes the envelope through. The
   profile/ledger path landed (`63a6b866`): the headline is `rows[0].detail`,
   the table is witness rows, a proof/support failure is one `failure` row with
   its evidence, and the early refusals use the same envelope. **Construction
   is folded**: a mutating construct's `--json` is `rows[0]` (applied/reported/
   confirmation_required) with the plan's steps as witnesses, a refused
   mutation is an empty body plus `reason`, and an error on a mutating request
   is that refusal, not stderr prose. **Scope, branch and suggest are folded**:
   a scope answer is `rows[0]` plus one witness per member document, a branch is
   the hypothetical state plus `before`/`after` witnesses, and `--suggest` (which
   once printed nothing) answers with the count plus one witness per suggested
   question; the attested-template fallback is the same envelope. **What-if
   and overview are folded too**: a counterfactual is the after state as
   `rows[0]` with its rows as witnesses and the before state as one witness
   (a refused after is an empty body), and `--overview --json` is the overview
   text as an answer row. Remaining: the service has no profile path (it reads
   through `rheo-read`).
3. **Composable effects: E1c → E6.** E1a landed (`18272e26`): an effect is
   a catalog key and typed args (`PageEffect`), the `chance` row is data, and
   the renderer looks it up with no kind `match`; the roll server's source is
   byte-identical (now pinned by a fixture). The placeholder surface landed
   (`cbb58e9f`). **E1b**: a part carries its row's `Basis` and the artifact
   lists the deduped bases. **E4a/E5**: `Page::env` is the union of the parts'
   axes, the writer derives `page(seed, now)` (prologue, call, helpers,
   imports) instead of a template ladder, and the `clock` row formats the
   `now` the page is given with a formatter file the crate compiles and the
   generated program embeds — the mixed `[Roll 2d6]` + `[server UTC NOW]` page
   is the falsifier. **E1c**: one `PageCatalog` kind namespace holds effects and fragments; a
   fragment resolves at construction time and a part with no basis refuses.
   **E3**: rows are keyed by target and their holes are checked at load;
   a target with no row refuses before emission. **E6**: the counter is a
   `State` effect with a `StateRow` (imports, statics, handler, fragment); the
   page's own markup picks POST or GET, both old counter variants and templates
   are gone, and `hello [Roll 2d6] and visitor [[views]]` takes
   `page(seed, state)` — measured live. Review:
   `docs/brainstorming/2026-12-02-composable-effects-review.md`; design:
   `docs/brainstorming/2026-12-02-counter-state-effect.md`.
4. **The residue proposal — probed and closed (loser).** Phase 0 fired its
   own stop rule on 2026-12-02: every current refusal names a **binding** or a
   **mechanism clause**, never a byte span (`optimize` on `rheo-rust/src` is 15
   "erases the binding" refusals; Python and tmpagent have none; TS refusals
   name a pattern or a clause). L6 has nothing to freeze, so `partial_yield` is
   0 by construction and Phases 1–6 are not built. The proposal is archived in
   place with the result and the reopen condition. The L7 lift law stays as a
   design option, not work. The next effort is the clause/mechanism tables and
   binding-preserving rewrites.
5. **The optimizer's remaining churn, after the use-coverage law.**
   (a) **Done:** `in <file>` is now a path-shaped tail (one token with an
   extension), not a language list; a `.ts` destination splits. (b) **Done:**
   `erased_binding` implements the whitepaper's single-read substitution — a
   binding used once on the immediately following line, whose covered line the
   rewrite carries with the initializer (bare or parenthesised), is not an
   erasure. Measured on `crates/rheo-rust/src`: **15 refused → 4**, proposals
   **1 → 12**, and the rest move to `no test` (the covering-test gate is the
   remaining limit, by design); `spec_rust.rs`: 5 refused → 1 (5 proposed). The
   law accepts only an exact line substitution; a reorder, a duplicate, a use
   under a guard, a closure that may run later, a destructuring pattern, or a
   name that is a prefix of a longer token still refuses. End-to-end, an
   agent-written `first_word` in `tmpagent/opt-probe` was rewritten by the law
   with its covering test, tests green, and re-optimised to canonical. (c)
   **Done:** a reduction's integer type is the declaration's. (d) **Done:** a line law is its own witness; a borrowed computed initializer
   keeps its owner, and a Rust `const` is a named item (not a local), so no batch
   reverts and no constant disappears. Clean-checkout probe: **8 applied, 0
   reverted, 8 refused** (4 by the borrow law). External crates: **itoa 1.0.19
   → 3 rewritten, 4 unchanged, 3 refused, 0 failed** (`const SIG` preserved),
   13/13 tests. External TS: the ASI binding and the pure-tail fold now fire —
   **`secret-placeholder.ts` 1 applied** (`${first}***${last}` → `${secret[0]}***${secret[secret.length-1]}`),
   `redact.ts` 0 (canonical), 0 refused, 0 reverted; 5/5 and 2/2 `node:test`
   green. (e) **Done:** the builder claims only what it types, and the literal wrapper
   `returns a string that contains X` → `returns X` delegates to the adapter, so
   `Make a rust function named join_tags(tags: &[&str]) -> String that returns a
   string that contains the tags joined by commas` writes `tags.join(", ")`;
   without a signature it refuses by name (`a join needs the declared
   signature`), never a guessed split.
6. **Item 9 (tooling).** Needs item 8's F1–F3, C1–C3, R1–R3; only the A road is
   done. Re-read `docs/plantools.md` against the measured state before starting.
7. **`Body` is a second tree.** Extract `synth_body::from_spec_block`, re-point
   one emitter at a time with the gold set unchanged, keep `Body` for an
   expression row only.

## The program (in working order)

Items 1–2 (reading authored code; refusals on published code) are done; their
records are in [`log.md`](./log.md). Do not start a later item to dodge a failing
earlier one; the numbers are stable identifiers.

| # | item | state |
| --- | --- | --- |
| 10 | The prose half (one grammar, judged) | (a)–(e) landed; design in `docs/brainstorming/2026-11-30-prose-half-plan.md` |
| 3 | The seam (a law → a template row) | complete: 5 program rows; `predicate` is a claim, not a program |
| 8 | Ergonomics (`tasks-erg.md`): A, E, F, B, C, R | A1–A3, `Basis`, and the page/effect seed landed; A4 next; E5–E8, B, C, R absent; **not complete** (status at the top of `tasks-erg.md`) |
| 9 | Tooling (`docs/plantools.md`) | not started; needs item 8 |
| 4 | Optimization (statement-sequence laws) | 5 Rust laws + 4 effect-class; the proof obligation is shared; a probe-first proposal (`docs/proposal-gratification.md`) would change the unit to the span — not accepted before Phase 0 |
| 5 | The translator (held-out sentences) | 40/41 |
| 6 | A prose plan is effects | phases 1–4 done; falsifier open |
| 7 | The crate split | phase 2 complete: `code_py` → `rheo-py`; `code_prose`/`reader_seq` → `rheo-rust` |

**Acceptance, one line each.**

- **10.** A claim is `(subject, relation, object, span)` in the same
  `Spec`/`Effect` the code path uses; `claim → Spec → sentence` is byte-stable;
  a seeded-contradiction gold gives `wrong 0` at recall ≥ 0.9. Falsifier: a
  finding a reader cannot check, or a claim that projects back differently.
- **3.** Each law is a template row; a second emitter reproduces the row without
  touching the shared IR. Falsifier: a new program op that edits the clause
  grammar instead of the adapter tables.
- **8.** One `Request`, one envelope, one effect IR, names for targets. Falsifier:
  a verb needing a second parser, or a target the one `Request` cannot name.
- **9.** A tool that suggests, edits and verifies over the shared request/apply
  path. Falsifier: a second parser or a private request type.
- **4.** Each law has a measured real-file win and a covering test; a law that
  never fires is a recorded loser. The rewrite is a **line splice**, so comments
  survive. Falsifier: a rewrite whose bytes are not a patch over spans.
- **5.** Held-out sentences, closed lexicon, refusal by name; the mapping rate
  rises with no wrong program.
- **6.** The merge law runs on the effect sequence; `before` is declared, never
  inferred; one predicate serves the optimizer and the plan. Falsifier: a new
  plan law with its own test.
- **7.** An adapter reaches the engine only through `rheo_reason::adapter`; the
  ratchet holds at zero; every corpus digit identical per phase.

- **The sentence is a projection, and it re-reads.** `sentence::of_block` must emit a sentence `project_prose` accepts back to the same `Block`; a string difference is spelling, a Block that does not return is lost structure. `ir_coverage` prints `projection re-read: ok 5231 · lost 0`; equal **4343 · differ 888 · unrepresentable 105** (0176: closure compares structure, layout is canonical).

## Live contracts

The standing review laws are [AGENTS.md](./AGENTS.md) rules 1–19; the design
contracts this file tracks:

- **One condition grammar** — decision
  [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a
  clause list with a value tail; a condition is one grammar (code expression |
  prose comparison | pattern membership), normalized once; the writer's form is
  part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the
  form; an owned collect with no stated form refuses by name.
- **A value in statement position is a statement.** A terminated call or
  `return` is a step; a branch that ends in an exit is bracketed; one scan
  (`split_clauses`) decides where a clause ends.
- **An arm belongs to its owner.** `try … else …` and `for … else …` are the
  construct's own arms, parsed inside its clause; a sibling `otherwise` attaches
  to whatever `when` is open, which is a measured bug, not a design.

## Open defects (open only; fixed records are in the log)

- **An assigned triple-quoted value refuses; a tail return is not exact.** The
  try/else-return and call forms now read and re-explain. `x = f"""…"""` in a
  nested assignment is still cut at the string, and a function whose whole body
  is one `return dedent(f"""…""")` (the tail-value writer) is not exact because
  its continuation lines are not padded. Both are the same span law, not a new
  one.
- **A `let` with a braced struct-literal value loses its terminator.** `let
  page = Page { parts };` followed by a statement is read as one quoted step and
  re-emits without the `;`, so the next statement is absorbed. `parse_page` now
  returns `Ok(Page { parts })` directly; the law is still open (the same family
  as "a statement's terminator is not in the IR").
- **The LSP index budget is wall-clock.** `RHEO_LSP_READY_MS` (20 s) bounds the
  wait for `cachePriming`; a cold graph on a loaded machine exceeds it. The
  refusal names the knob.
- **A noun-phrase summary is counted as a claim.** `A quiet plan` is a
  `predicate` with a span, so a docstring report counts it while a sentence with
  no verb is a skip. It never produces a verdict; the count is inflated.
- **A statement's terminator is not in the IR.** A one-binding loop body
  re-emits as the bare binding; a nested control statement is phrased `returns`;
  semicolon-free JS gains `;`. The IR must say whether a statement ended — never
  a guess.
- **No spelling for two shapes.** An expression-bodied arrow and a ternary chain
  keep the writer's form; `let`/`const` and loop-versus-fold are translation
  choices, not misses.


## Pointers

- Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions:
  [`docs/decisions/`](./docs/decisions/). Method:
  [`docs/brainstorming.md`](./docs/brainstorming.md).
- Measurements and losers: [`log.md`](./log.md). Test plan:
  [`docs/testing.md`](./docs/testing.md). Second opinions:
  [`skills.md`](./skills.md).
- `audit`/`explain`/`check`/`optimize` are the four verbs this file measures;
  a failure in any of them over this repository is an engine gap, not a special
  case.
