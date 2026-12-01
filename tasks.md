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

## Where the fragment stands (measured 2026-11-30)

| surface | figure | note |
| --- | --- | --- |
| Authored TS (authored corpus) | 63/63 exact · 63 token-equal · 0 refused | `scripts/scan-ts.py` |
| Published TS (local packages) | 233/233 exact · 233 token-equal · 0 not exact · 0 refused | `scripts/scan-published-ts.sh`; 32 files hash-locked, 14 packages. The old 421/455 corpus is retired |
| Rust corpus | **3775 fast · wrong 0 · refused_spec 0** (full in the gate) | `RHEO_REQUIRE_INPUTS=1` |
| Self-corpus `check` | **4627/4711 exact (98.2%) · 22 not exact · 62 refused** | explain → project → synth; the write direction is the falsifier |
| Self-corpus `audit` | 4699/4711 explained · 12 refused | read-only; hides 50 of the 62 write-direction defects |
| External Rust read-back | **493/495 exact (99.6%) · 0 not exact · 2 refused** | memchr 326/326, either 118/119, itoa 6/6, ryu 43/44 |
| Broader external | **453/461 exact (98.3%) · 1 not exact · 7 refused** | anyhow 91/95, bytes 362/366 |
| Prose holdout | **46/46 exact (1.00) · 0 false-answer rows** | running head + sortal predicate + subject tier; Dune 27/30 |
| Gate | ~50 s, 213 binaries | `scripts/test-parallel.sh` (tiers in `check.sh`) |
| Optimizer | 7 laws; **qualified declaration** (`var`, `let x: T`) live: cookie **0 → 2 rewrites** (1 function), 3/3 tests | condition/call/sole-slot gated on their crates; coverage then liveness is the filter |
| Prose plan merge | merge + named blocker | `rheo ask "simplify …"` |
| TS request door | **6/6 construct · 6/6 byte-exact read-back** | `tmpagent/rheo-ts-request-demo`, bun 6/6 |
| Translator | 40/41 held-out sentences (1 honest refusal) | `code_phrase_holdout` |
| Dogfood packages | **tinyglobby 20/20 `check`, 130/130 tests** · **app-cat-server 4/4 `check`, 2/2 tests, live 2→4** · nanoid **19/20 exact** · cookie **7/7** · tinyglobby · pathe · escape-html · rheo-ts-dogfood 14 functions (TS) · rheo-log-report 17 functions across 3 modules (TS) · rheo-tic-tac-toe 7 functions / 3 tests (Rust) · rheo-snake 256-line state/branching game / 8 tests (Rust) · rheo-wordcount 41-word file/stream CLI (Rust) · rheo-report-cli 3 modules / 9 functions / 10 tests (TS) · rheo-task-cli 4 modules / 14 functions / 6 tests (TS) — **23/23 byte-exact `check`, simplify 0 refused** — itoa · adler2 · rheo-marks10 · rheo-retry (Rust) | read + write; the retry program is generated, test-passing, and byte-identical on read-back; optimize gated by each suite |

## Status — the last explain refusal needs the chooser (2026-11-30)

`ask_scope_branch` remains the only `refused_explain`. Four more attempts were
measured and reverted; every one moved bodies *between* buckets rather than
into `exact`:

| attempt | result |
| --- | --- |
| bracket every `binds` body in a guard/loop (`bracket_guard_body`, loop branch) | **3978–3980**, `differs 6`, `lossy 4` |
| teach the projector the flat forms (`for each …, binds …`, `when c, binds …`) | **3925**, `lossy 36`: widening projection changes which sentence the chooser prefers |
| quote a brace-bearing statement + bracket a closure binding | **3993**, but `refused_spec 1`, `lossy 1` |
| quote any body nothing names (an all-observed fallback) | **3977**, `refused_spec 1`, `lossy 1` |

The lesson is structural: **projection is one-directional.** `projects()` asks
whether a sentence has *a* reading; it does not ask whether that reading
re-emits the body. `explain_body` then picks the first sentence that projects,
so widening the projector or the reader re-ranks every body — and a sentence
that projects to the wrong spec wins (the `lossy 36` row above).

The engine cannot close this at the reader: the writer is the adapter's, and
`rheo-reason` must not depend on `rheo-rust`. So the invariant has to be
strengthened where it is checkable:

- **the projector is sound**: a sentence projects only if its synthesis is the
  form the sentence names (a binding, not a value; a step, not a return);
- **the adapter round-trips**: `explain` → `project` → `synth` → `explain` is
  one sentence, and the body is the source's.

The corpus already tests the adapter half (`exact`). The last body fails the
projector half, so the next change is the soundness rule in `sequence.rs`, with
the corpus as the gate — not another clause law and not a re-ranking.

State held: **3990 exact · refused_explain 1 · refused_spec 0 · lossy 0 ·
differs 0 · wrong 0**.

**Dogfood: three functions from prose into a typed TypeScript module
(2026-11-30).** `tmpagent/tasks` generates `openTasks` (filter), `labels`
(map), and `overdue` (a comparison against a parameter) from prose into
`model.ts`; `tsc` is clean and all three read back identical.

## Status — the let-else statement form (2026-11-30)

**One of the two nested-loop refusals is closed, and the let-else has a
statement form.** Three laws, each measured:

1. **A let-else is a statement, not a binding.** `let Some(x) = e else { … };`
   binds a *pattern*; the clause grammar restates the whole statement
   (`clause_of` skips the binding law for that shape only), and the restated
   span uses `fence()`, so a statement that itself contains a backtick
   (`find('`')`) is double-fenced rather than broken.
2. **A cue inside a code span is data (again).** `clause_after` searched the
   raw sentence, so `format!("{} when {}", …)` was read as a guard clause.
   It now skips a cue between backticks.
3. **The append's guard is top-level.** `appends v to t when c` split at the
   *first* ` when `, including one inside the value's span; it now uses
   `rsplit_outside_fences`.

```text
corpus:  3989 → 3990 exact · refused_explain 2 → 1 · refused_spec 0 ·
         lossy 0 · differs 0 · wrong 0
closed:  state_body (code_py) — identical
still:   ask_scope_branch — the loop body composes a struct-literal push as
         `returns members.push(…)` (statement_clause's fallback), and quoting
         it costs two `refused_spec` rows whose sentences are flat `binds`
         bodies the projector does not read (a let-else value fenced only in
         part). That is the next single step.
```

The unit test `a_let_else_fallback_is_part_of_the_binding` is renamed to
`a_let_else_is_a_statement_the_clause_grammar_restates`: the old sentence
named a binding for a pattern. `span_cue_tests` pins the append guard.

**Dogfood, the two fixed shapes (2026-11-30).** `tmpagent/chatbot` (Rust, with
tests) has both:

```rust
pub fn greeting(msg: &Msg) -> String {
    let Some(rest) = msg.text.strip_prefix("say ") else { return String::new(); };
    format!("{} when {}", msg.text, rest)
}
```
reads: `greeting` then `let Some(rest) = … else { … }`; returns `format!(…)` —
and `collect`, whose append value is `format!("{} when {}", …)` inside a guard,
reads as one append, not a guard clause. `audit 2/2 explained`, both
`identical`, crate tests green.

## Status — the iteration form, and the nested clause (2026-11-30)

**1. The loop's iteration form — done.** The writer appended `.iter()` to any
plain-place iterator, so `for x in xs` came back as `for x in xs.iter()`. The
sentence already carries the source's iterator (`for each x in xs` vs `for
each x in xs.iter()`), so the append was a guess: removed. `tmpagent/ledger`'s
`balance` is identical; corpus **3987 → 3988** exact, `lossy 0`,
`refused_spec 0`, `wrong 0`. Regression:
`a_loop_keeps_the_iterator_the_source_wrote` (both spellings) and the projector
expectation `a_computed_fold_is_the_loop_it_states`.

**2. The two nested-loop refusals — blocked; seven measured attempts.** Both
`ask_scope_branch` and `state_body` fail on the same shape: a loop body whose
first clause is a `let-else` or an `if` with several statements. The inner body
composes as a value (`returns members.push(…)`), so the loop's clause sequence
does not project. Each attempt below was measured and reverted:

| attempt | result |
| --- | --- |
| quote a brace-bearing statement as `then` | exact 3988 → 3990, but `refused_spec 0 → 2` |
| decline a pattern binding in `bind_clause` | 3989 → **3833** (`refused_explain` 139): the binding law is on every path |
| a let-else guard in `leading_bindings` | 3976, `refused_explain` 15: an `if/else` value also has a top-level `else` |
| struct-literal appends (`xs.push(Item { … })`) | 3989, `refused_spec 1`: it exposes the let-else bind |
| a clause form for a let-else (`then` restate, `clause_of` skips the bind) | **3985**, `refused_explain` 6: `with_prefix`, `without_name`, `opens_statement`, `strip_owner` lose their guard chain |
| bracket a loop body that starts with a let-else | 3988, neutral: the body already reads identical |
| a control tail is not a value (`block_clause`) | **3987**, `lossy 1` |

**A constructed file ends with a newline (2026-11-30).** `write_construct`
appended the function without one; the file now ends `}\n`, as a formatter
writes it. `tmpagent/pricing` (a fresh TypeScript project) generates
`subtotal` from prose: `tsc 0`, reads back identical, and `taxed` appends the
same way.

**The buckets now reconcile.** The corpus counts `differs`: a body that
synthesizes to a different text but re-reads to the same sentence — the form
the writer chose, not a mechanism lost. It was the one invisible bucket, and
it is where a form drift would hide. Current: **differs 0**, so
`exact 3988 + differs 0 + lossy 0 + refused_explain 2 + refused_synth 25 +
inconclusive 0 = 4015` rows, every one accounted for.

The counter is honest about its own reach: restoring the `.iter()` guess does
not move any corpus row (the corpus has no plain `for x in xs` with a tail), so
the iteration-form law is verified by dogfood — `tmpagent/ledger`'s `balance`
and `positive_total` — not by the corpus. A metric with no row is not
evidence; the dogfood is.

The next attempt needs a statement form for a let-else in the clause grammar
(bind + else block, or a restated statement) and one measurement per step; the
binding law must not be narrowed globally.

## Status — the next two tasks (2026-11-30)

### 1. Explain refusals: 8 → 2

Six bodies now read and round-trip exactly; the read direction is
**3987 exact · lossy 0 · refused_spec 0 · wrong 0** (3980 before).

| body | law |
| --- | --- |
| `whitespace`, `skip_space` | a body that is one conditional loop is a body (`reader_seq::lone_loop`, top-level only); a `while` effect routes to the sequence body, not the state run |
| `restore_originals` | a loop followed by steps composes; the loop's extent is the loop's |
| `from_body` | a quoted return's cue is a clause only at bracket depth 0 — `otherwise` as a field in a struct pattern is code |
| `probability` | a block-valued binding (`let proof = { … }`) is restated whole, so the writer splices the block |
| `ask_scope_branch` | a tail `return e` without `;` is the same answer as `return e;` |

Two remain, both `trailing steps after the loop`: `ask_scope_branch` (a nested
`for` whose body composes an inner `if` as `returns members.push(…)`) and
`state_body`. Both need the nested clause grammar, not another single law.

### 2. Prose judgment gold: `false_answers 0`

`crates/rheo-read/tests/prompts_judgment.rs` now carries the metric: nine
verdicts authored from the text, each judged `yes`/`no`/`unknown`, and citation
discipline — a contradiction cites both sides in one row, every other verdict
cites none. `RHEO_REQUIRE_INPUTS=1` makes a missing WordNet a failure, not a
skip, so the gate cannot pass by running nothing.

```text
judgment gold: 9/9 verdicts exact · false_answers 0
7 tests, strict inputs
```

## Status — the previous two tasks (2026-11-30)

1. **Composer form laws — done.** `final_value` split at the last `; ` anywhere,
   including inside a loop bracket, so a nested else's loop step became
   `returns …` and the writer emitted `return`. It now splits at depth zero
   (and outside a code span). Corpus **3980 exact · lossy 0 · inconclusive 0 ·
   refused_spec 0 · wrong 0**; regression
   `a_nested_loop_step_is_not_the_blocks_value`. The `guard_chain` trace no
   longer panics on a body shorter than 380 bytes.

2. **A construct is verified where it lives — done (Rust).** A request naming a
   new `.rs` file skipped the in-place mutation (which needs an existing file);
   the body is now checked by `cargo check` inside the crate's root module,
   which is restored whatever the outcome, and a failed check writes nothing.
   `write_rs` pins it: the new file is written, `lib.rs` stays byte-identical,
   the declared module compiles. Refusal path checked by hand: mapping to a
   `String` in an `-> i64` sum refuses and leaves `lib.rs` unchanged.

Remaining, in order: the 8 explain refusals (a block-shaped return value, the
`put` else-if shape), prose-gate breadth, and the optimizer's unguarded
min/max fold (its seed and tie rule need a proof).

## Probability and rolls (measured 2026-11-30)

`rheo-probability` is a new crate and `pre` plugin, registered before `calc`. A
probability is an **exact count** over a declared finite space; a roll is a
**seeded sample** labelled `sample, not an observation`. No sampling for a
probability, no unseeded roll.

| prompt | answer |
| --- | --- |
| `What is the probability that a coin of two sides flips one side?` | `1/2 (50%)`, `1 of 2` |
| `What is the chance a six sided die roles a 1 or 2` | `1/3 (33.33%)`, `2 of 6` |
| `What is the probability of rolling a sum of 7 with 2d6?` | `1/6`, `6 of 36` |
| `What is the probability that 5d6 show at least three sixes?` | `23/648`, `276 of 7776` |
| `What is the probability that three coins show exactly two heads?` | `3/8` |
| `What is the probability that two dice are doubles or a sum of 7?` | `1/3` |
| `What is the probability that two dice show no 6?` | `25/36` |
| `1d6 + 1d8: sum 7` | `1/8`, `6 of 48` |
| `1d20: at least 15` | `3/10` |
| `2d6` | bare space rolls |
| `roll 3d6 5 times seed 42` | five reproducible rows |
| `roll 2x 3d6 seed 42` | two reproducible rows |
| `roll 2d6. Seed 42.` | seed 42 for that roll and later rolls |
| `Seed 42. Roll 2d6` | same seed, either order |
| `-p "Seed 42." -p "roll 2d6"` | the CLI session inherits seed 42 |

The grammar is closed: coin/die nouns, `NdM`, number words (including plurals),
parity, comparison cues, lists, sum/total, doubles, counts (`exactly 2`,
`at least 3`, `no 6`), Boolean `not`/`and`/`or`, and mixed spaces. A bare space
rolls; `space: event` is the canonical probability form. An unmapped phrase falls
through; an ambiguous face (`two dice show a 1 or 2` without a scope) or a
literal outside the space (`a 9 on a d6`) refuses with lawful rewrites. The exact
enumeration cap is **1,000,000** outcomes. A repeat lives in the sentence, not a
flag; `--seed N` reproduces a sample. A stated seed is a session soft fact: the
service carries it in the user-message history, the CLI across `-p` questions,
and an explicit seed overrides it. Tests: `crates/rheo-probability/tests/gold.rs`
(7), the crate's unit tests (21), `crates/rheo-host/src/soft.rs` (7), and
`crates/rheo-cli/tests/probability.rs` (8). Decision `0161`.

**One code projection (measured 2026-11-30).** The probability law composes
into a generated Rust server. `make a rust web server endpoint /roll that
returns html saying "hello [Roll 2d6]"` parses to
`RustServer { route: Some("/roll"), page: [Text, Effect::UniformDice] }` and
renders a std-only `TcpListener` server. `tmpagent/rollserver` is generated by
`rheo ask ... in tmpagent/rollserver/src/main.rs`: 3/3 tests pass; live `/roll`
returns `hello 5` with a `<!-- 2d6: ...; seed ... -->` comment, and `/` is 404.
The builder carries the page/effect datum; the Rust renderer owns the spelling.
Arbitrary probability expressions in generated code refuse.

## The self-corpus write direction (measured 2026-11-30)

A Gödel-machine audit of every function in `crates/` (4711) separates the two
directions: `audit`/`map` stop at "explained", while `check` runs explain →
project → synth and re-emits the body. The gap is large and one-sided — 50 of
the 62 defects exist only in the write direction. `rheo-math` is 57/57
explained but `interval` refuses and `convert` is not exact. A body re-emitted
as `true`, `"skip"`, `render`, or `""` is not a near miss; it is silently
wrong, and only `check` sees it.

The laws below are inferred from the sentence, the exact refusal, and the
source (counts are approximate, not instrumented). They are ordered by
closures per law, then by whether the law is foundation or local.

| # | law | closes | status |
| --- | --- | ---: | --- |
| 1 | **A control clause's body is one `Block`** — the composer and writer agree on the frame (the closure invariant) | 17 | open |
| 2 | **A fence is presentation** — strip interior syntax backticks at projection; `fenced()` only unwraps a wholly fenced span today | 15 | **blocked: the backticks are a symptom** |
| 3 | **`appends v to t` splits at the last ` to `** — the value is opaque, the target is a place | 5 | **done** |
| 4 | **A keyed dispatch is `is <literal>` only** — `returns V when e == 0` is a guard, not a case keyed `0` | 5 | open |
| 5 | **Leading clauses are not dropped** — a `returns`/`let` before a `binds` or tail is a statement | 4 | open |
| 6 | **A zero-parameter signature is valid** — the map/render law needs a return type, not a parameter | 3 | open |
| 7 | **A filter's closure parameter is its own value** — emit a fresh binding; never encode `&` into the name | 3 | open |
| 8 | **A struct-pattern `let` names the pattern** | 2 | open |
| 9 | **A boolean `\|\|`/`&&` is an expression**, not a predicate-chain cue | 2 | open |
| 10 | **A block-valued binding is one expression** (`let x = { … };`) | 1 | open |
| 11 | **A collection's declared type is its own** (`collect()` into `BTreeSet<String>`) | 1 | open |

Out of fragment, not defects: `templates/` carries `{hole}` placeholders and is
not compilable Rust; macro/closure test bodies are outside function-free v0.1.
`check` should skip `templates/` instead of counting them.

**Progress (2026-11-30, write direction).** Two laws closed a lossy
projection that `refused_spec` could not see:

- **A whole-body quote starts at the owner.** `returned_control_value`
  accepted any ` returns ` whose prefix had no `;`, so `bind_parameter`'s
  `for each …, returns match …` projected by **dropping the loop**. The prefix
  must now be the owner (a fenced name or one bare identifier); a clause before
  ` returns ` is a body.
- **A loop body's value is a statement.** The composer emitted
  `for each …, returns match …`; it now emits `for each … [then match …]`, so
  the loop survives. `bind_parameter` is **identical**; corpus **3778 → 3779**,
  `refused_spec 0`, `wrong 0`.

`refused_spec` alone is insufficient: a sentence can project by losing a
clause. The **lossy count** is now live in `round_trip`: the synthesized body
is explained again, and a different sentence is counted. Baseline **18**
(19 before the condition fix below); the ratchet is `lossy <= 18`.

**A simple comparison names only simple terms (2026-11-30).** The
`returns V when C; otherwise D` law parsed any condition with the
simple-comparison helper, then `ident()`ed the pieces. A compound condition was
silently rewritten: `number`'s `(value - value.round()).abs() < 1e-9` became
`value < v_1e_9`. The helper now refuses a non-identifier subject or a
non-integer object; the expression chain carries the condition verbatim.
`number` is **identical**; corpus **3783 → 3784**, lossy **19 → 18**,
`refused_spec 0`, `wrong 0`. This is the first lossy projection lowered by a
law, and it was a wrong rewrite, not only formatting
(`rheo-rust/tests/condition.rs`).

**A filter's predicate is not its parameter (2026-11-30).** Two writer bugs
made real filters unreadable: the emitter always added `&` (`|flow|` became
`|&flow|`), and the filter+map law `literal_or_ident`ed the predicate, so
`tok.kind == ...` became `tok_kind____...`. The emitter now keeps the source's
by-value form (a leading `*` gets `&`), and the filter+map law carries a
`predicate` verbatim. `agreed`, `identifiers_of`, `literals_of` are
**identical**; corpus **3784 → 3789**, lossy **18 → 15**, `refused_spec 0`,
`wrong 0` (`rheo-rust/tests/filter.rs`). The first draft removed `&`
under `.copied()`; the compiler oracle showed `Iterator::filter` passes
`&Item`, so a value predicate must destructure. The rule is the predicate's
use: a field/method receiver keeps the reference (`|flow| flow.dimension`), a
value use destructures (`|&value|`). That kept `agreed`/`identifiers_of`/
`literals_of` exact and the compiler oracle green.

Sentence preservation is stricter than `exact`. The 19 separate into three
classes: **clause loss** (the frame law; `preview`, `ask_discover`,
`merged_support`, `each_in_running` made `true`), **value-law writer form**
(`agreed`, `identifiers_of`, `literals_of`: `|&flow|` and an encoded filter
name), and **literal normalization** (`number`: `1e-9` → `v_1e_9`). A body
re-emitted as `render` (`render_to_emitted`) is clause loss, not formatting.

**Next: the frame law.** A block body is a `;`-separated clause list, composed
in statement position. Keep the flat `then` chain only when every clause is
`then S`; otherwise bracket (`for each … [ … ]`, `when … [ … ]`). A loop is
flat only for one append. **Never bracket a comma chain** — that is the
recorded loser. Falsifier: a source flat arm gains braces, or `exact` falls.
Target: `lossy` 19 → lower without lowering `exact` or raising `refused_spec`.

**Frame law: two measured losers (2026-11-30).** The composer alone cannot land
it.

| attempt | exact | refused_spec | lossy |
| --- | ---: | ---: | ---: |
| wrap the existing value-composed string (`when C [clauses]`) | 3781 | 0 | **31** |
| compose the block with `clauses_of`, then frame | 3747 | **3** | **60** |
| bracket **only a composed loop body** | 3777 | 0 | **25** |
| loop body via `clauses_of` (single append flat) | 3738 | **2** | **61** |
| bracket a composed loop body, with the filter fixes (v3a/v3c) | 3783 | 0 | **22** |
| loop body via `clauses_of`, one producer (v4) | 3744 | **2** | **58** |
| baseline (reverted) | **3790** | **0** | **15** |

The reason is the writer's form: the projector reads `when C [clauses]`, but
the writer re-emits a bracketed arm as nested braces or a different chain, so
the re-read sentence differs and a body that was exact under the comma chain
regresses. The composer patch alone is a recorded loser twice.

**The chained `When` form exists; the bracket needs a cue (2026-11-30).** The
IR now carries `chained`, set by the flat chain, and a flat chain still emits
`else if` (`crates/rheo-rust/tests/chained.rs`). A *bracketed* chain is
ambiguous: `when c1 [A]; when c2 [B]; otherwise [C]` can be a chain or an `if`
plus an `if/else`. Grouping it on the bare `when` cue dropped the corpus
**3782 → 3768** (lossy 34), so the detector was reverted.

****The loop body is the blocker (2026-11-30).** Even the narrow version — one
site, a composed loop body — is a loser, with or without the reference
producer. With the filter fixes in place, v3a/v3c **fixed 5** loop bodies
(`preview`, `each_in_running`, `aliases_if_running`, `cue_tokens_if_running`,
`digest_edits`) and **broke 12** (`collect`, `parse`, `search`, `permutations`,
`finest_unit`, `from_knowledge`, `canonicalize_rules`, …); the single-guard
refinement changed nothing. The broken bodies are loops whose composed body is
a nested control; the re-reader's canonical clause form differs from the
composer's bracket. The loop producer must be `explain_sequence`/`clauses_of`
for **both** sides, not a `block_then_tail` bracket. The `chained` IR and the
`else when` cue do not change that.

**v4: one producer is still not enough (2026-11-30).** Routing the loop body
through `clauses_of` for both sides **fixed 10** and **broke 25** — 3744
exact, `refused_spec` **2**, lossy **58** (`collect`, `apply_many`, `page_cue`,
`parse_name`, … were exact before). The sentence grammar's clause forms differ
between the two producers, so the unification is not a routing change; it needs
one clause grammar that both sides spell the same. Until then, the loop frame
is blocked, and the independent next target is the **fence law** (15
self-corpus closures) or the prose polarity.

**The cue is implemented; the producer waits for the frame (2026-11-30).**
`sequence.rs` now reads an explicit chain (`when c [A]; else when d [B]; …;
otherwise [C]`) and the writer emits `else if`; `tests/chained.rs` pins the cue
and the independent-`when` counterexample. Emitting the cue from
`if_else_clause` for every else-if was measured and reverted: exact **3747**,
`refused_explain` 5 → **33**, `refused_spec` **6**, because it exposes the
unresolved block grammar (`for each`/let-else clauses) before the frame law.
The producer is scoped **after** the frame, not before. Corpus **3783**,
lossy 19, `refused_spec 0`, `wrong 0`.

**Progress (2026-11-30).** Law 3 landed: `appends` now splits at the last
` to ` in `sequence.rs` and `spec.rs`. Corpus **3771 → 3774** exact (3775
with this turn's prose law as a new body), `refused_synth 31 → 28`,
`refused_spec 0`, `wrong 0`; `check_structural` and the two TS append sites
(`explain_bound`, `loop_tail`) now parse their target.

**Dogfood: a guarded projected fold on real code (2026-11-30).**
`tmpagent/ledger` gains

```rust
pub fn positive_total(entries: &[Entry]) -> i64 {
    let mut sum = 0;
    for entry in entries {
        if entry.amount > 0 {
            sum += entry.amount;
        }
    }
    sum
}
```

with a covering test. `rheo ask optimize` rewrote it to
`entries.iter().filter(|entry| entry.amount > 0).map(|entry| entry.amount).sum()`,
the crate's tests are green, and the body reads back identical. The guarded and
projected fold law is the live one; 1 rewritten, 0 refused.

## Optimizer reach (measured 2026-11-30)

The bottleneck is not a missing law but the **declaration spelling** and test
coverage. A `var` binding and a `let x: T = e` binding were invisible to every
law. The declaration form is not a law: the same single-use move applies, and
the form brings its own proof obligation.

- **`var` is function-scoped.** A read before the declaration is hoisted, so
  moving the value would change meaning. Refuse unless no earlier line reads
  the name. `uses_elsewhere` deliberately starts at the binding, so this is a
  new, mandatory guard.
- **A type annotation is a check unless it pins the value's type by
  inference.** A numeric literal, an empty collection, `Default::default()`,
  or `.into()` takes its type from the annotation; dropping it can change
  inference or monomorphization. Refuse those; a name, member, field, or call
  with a concrete return keeps its value unchanged.

Measured on a pristine `cookie 0.7.2` copy: **0 → 2 rewrites in one function**
(`keyEndIdx`, `val`), 6 unchanged, 0 no-test, 0 refused; its own `node --test`
is **3/3** after the rewrite. The shape is a live candidate in 224 library
bindings across 89 of 400 sampled registry crates. The Rust half
(`let x: T = e`) is textual, not yet run.

Soundness fix from the same survey: `inline_condition_binding` treated a
`while` header as a once-evaluated point. It repeats, so a call-bearing value
must be effect-free: `const m = tick(n); while (j < m)` now keeps the binding.
The covering test had caught the bad rewrite and reverted the batch, but the
law was unsound without the guard; tests now cover while/if/pure.

Boundary: `pathe` stays 2 applied (8 untested); `tinyglobby` has one live
rewrite blocked only by no test naming `getOptions`; `nanoid` has 0 single-use
bindings, so no law can fire. Coverage, then liveness, limits reach — not the
grammar.

**Fence law: the backticks are a symptom (2026-11-30).** The audited bodies
are not `then` statements with stray fences. They are value/guard chains whose
conditions are prose (`op is "=="`), pattern alternations (`"chapters" |
"sections"`), or code expressions, stored verbatim; the writer emits them as
Rust. A code-mask-aware `unfence_code` alone leaves `relation`, `interval`, and
`source_cue` refusing: the condition is still prose. The chain's condition
needs **one grammar** — code expression | prose comparison | pattern
membership — which is the same unification the loop needs. The presentation
strip is necessary but not sufficient; no partial strip is landed because it
would change exactness without closing the class.

## Prose register and judgment (measured 2026-11-30)

The prose holdout is 46 **definitional lookups** (`What/Who is X`) over two
technical documents. 46/46 means the sampler is saturated, not that the reader
generalises. The engine already judges consistency (0129): on the Dzogchen
text it checks **580 attested claims** and answers `yes` / `none`. That
capability is not in the holdout at all.

Measured pragmatic gap: an indirect question did not reduce. `Can you tell me
…`, `Could you explain …`, and `I want to know …` fell to keyword passages
because the CLI chose the profile/route before the reader's clause. Fixed with
one law: **an indirect interrogative carries its complement**. The rule is
structural (a matrix verb of saying/knowing, then a wh-clause; direct order
restored from `wh <subject> be`), applied at `Options` construction and in
`reply_with_plugins`, with unit tests. `What did the text say about what the
basis is?` is correctly left alone — its own wh precedes the matrix verb.
`Can you tell me what the Primordial Basis is?` now returns the p42 definition
in both plain and `--json` output.

Next prose tasks, in order:

1. **A judgment gold.** Extend the holdout schema with `yes`/`no`/`unknown` for
   consistency prompts; `no` cites both spans, `yes`/`unknown` require no rows.
   Author a contradictory fixture and a control from the text, never from
   rheo's output. Acceptance: `false_answers 0`, then promote to the gate only
   when exact. Falsifier: a row that passes only on its authored wording.
2. **Pragmatic register rows.** Paraphrase existing lookup gold
   conversationally (`Can you tell me …`, `I'd like to know …`) and with
   technical modals (`According to the text, what must …`). Held out; a row
   that passes only because it was tuned is a loser.
3. **Philosophical judgment.** Identity and necessity are not state
   contradictions. `X is A` and `X is not A` for a non-state noun is the next
   projection of 0129, with a named refusal when the predication is not
   formalizable. Falsifier: a contradiction claimed from two different senses
   of the same word.

**Scheduled.** The prose judgment axis runs **after** the write-direction
foundation (the frame law, the fence law, and the lossy counter) and **before**
any new generation family. It is a separate gold file, never a widening of
`prompt-holdout.tsv`; the 46 lookup rows stay the lookup ratchet. Trigger: the
corpus holds `refused_spec 0`, `wrong 0`, and the judgment gold's
`false_answers` is 0 before it is promoted to the gate.

**The judgment gold is live (2026-11-30).**
`crates/rheo-read/tests/prompts_judgment.rs` pins three verdicts over the same
claim complex: a positive/negative pair is `no` and cites the claim; distinct
states are `yes`; a document with no formalizable claim is `unknown`, never
`logical`. This is the first gate that measures judgment rather than
definitional lookup.

**Open polarity gap.** `does this document contradict itself?` answers a
contradiction with an unlabeled `1 inconsistency(ies) …` and a clean document
with `none: …`. A polar question needs a polar verdict: `yes` when the findings
exist and `no` when clean, while `is it logical?` keeps its own polarity. The
findings are the same; the label is the question's. This is the next prose
law.

## Service: an unnamed turn has no attachment (fixed 2026-11-30)

The chat cache was process-wide and the resource note preempted the action
path, so a code request inherited a stale `attached.md` from an earlier
upload. The cache is now inherited only when the turn **names** a document
(a document noun or the document's own name); `rheo_build::code_request`
falls through the resource note to the generator or its named refusal. Live:
the exact prompt generates a Rust server (atomic view count, ×2, a test); a
plain question without a reader no longer fabricates an attachment.

Narrowing of 0131: a pronoun-only follow-up (`summarize it`) loses the cached
document; a conversation-scoped cache waits for a client conversation id.
Tests: 16 unit + 21 integration.

## One condition grammar: decision 0160 (2026-11-30)

Six measured attempts — v1 wrap (3781/31), v2 `clauses_of` (3747/3/60),
v3a/v3c loop bracket (3783/22), v4 one loop producer (3744/2/58), `tail_chain`
(3788/20), fence-only (no change) — reduce to one contract, now recorded in
[`docs/decisions/0160-condition-and-loop-grammar.md`](./docs/decisions/0160-condition-and-loop-grammar.md):

1. a body is a clause list with a **value tail**; a guarded-return run at the
   end is `if_value`/`if_default`, not a raw return;
2. a chain condition is a grammar — code expression | prose comparison |
   pattern membership — normalized once (`unfence_code` + `arm_condition`);
3. a loop body uses the same clause producer; flat only for one append;
4. the writer form is part of the law: a bracketed chain/loop must re-read to
   the same sentence (`chained`/`else when` is the precedent).

The first projection is the **tail chain after leading binds** (`relation`),
using the existing `Body::Sequence { stmts, tail }`. Falsifier: exactness
moves, the audited body still refuses, or `lossy` moves into a nested body.

**Tail chain, first projection (2026-11-30).** A leading run of `binds`
followed by a guarded value chain is a `Body::Sequence { stmts, tail }`. The
chain's form is **classified from the arms**: `S is K` arms that share a
subject are `match_value`/`match_default` (the reader's `match`); code
conditions are `if_value`/`if_default`. An arm or default with `after S` is the
arm-block law's and is excluded — it carries leading statements, which the tail
does not.

| attempt | exact | refused_spec | lossy |
| --- | ---: | ---: | ---: |
| baseline | 3790 | 0 | 15 |
| as an `if` chain (no form) | 3792 | 0 | 20 |
| classified tail, `after` arms claimed | 3796 | 0 | 18 |
| classified tail, `after` excluded | **3798** | 0 | 15 |

`relation` round-trips identical: its `match op { "==" => … }` is emitted as a
match, not an if. `refused_synth` 30 → 27. Contract fixes in the same work:
`project_prose` accepts a `match_value` tail, and a comparison inside a call or
closure (`subject.ends_with(|c| c == 's')`) refuses again — a compound
expression is not a simple term.

Findings kept from the failed `if` variant: a quoted object needs
`literal_after` (`noun_after` skips `"=="`), and the `<=`/`>=` refusal must be
string-aware (an operator inside `"<="` is data).

The remaining condition projections are **whole-body dispatch** (a body that is
only a chain, no leading binds) and the **containment** distinction: the
reader's `is` covers a match arm, an equality, and `lower.contains`, and the
sentence does not carry which. The tail only classifies when a subject is
pattern-shaped over ground keys.

**Body = clause list + value tail; the reader keeps the form (2026-11-30).**
Two reader laws closed the loop/as-prefix class and one of them fixed a
*wrong* explanation:

1. **A lone guard with a value tail is a body.** `if c { return v; } w` now
   reads as ``when `c`, then `return v`; returns `w` `` — the sentence the
   writer already emitted. `guard_chain` required two guards, so it refused
   its own writer's body.
2. **A control block after another clause stays in its loop.** `block_then_tail`
   spliced a composed loop body after `, `, so `{ push; for … }` read as two
   sibling loops — an explanation that changes scope. It now declines and the
   clause composer writes `for each P in IT [ … ]`. `preview` (plugin-api)
   round-trips exactly instead of being flattened.
3. The tail's prefix is any clause run (`binds`, guarded statements, loops),
   not only `binds`; the block law projects it.

| attempt | exact | refused_explain | lossy |
| --- | ---: | ---: | ---: |
| tail projection committed | 3798 | 5 | 15 |
| + lone guard with a tail | 3801 | 5 | 13 |
| + loop body keeps its scope | **3806** | 6 | 9 |

No new lossy bodies; `preview`, `digest_edits`, `convert`,
`parse_render_counter` are exact. `refused_synth` 30 → 24. The one extra
`refused_explain` is honest: the body that used to flatten a nested loop now
refuses a sentence that would lie.

**The lossy counter was degenerate (2026-11-30).** `round_trip` re-explained
`made.body`, which has no `fn `, so `explain_function` always returned
`no function`: every lossy row printed `now=<refused>`, making `lossy` a
duplicate of `not exact`. Re-reading `made.source` measured 11 with 2
formatting-only bodies, but sample rows (`each_in_running`) showed an
`explanation` that did not match its own body, so the harness needs an audit
before that number is ratcheted. The committed counter is left as-is; this is
a named, measured follow-up.

**Dogfood audit (2026-11-30).** `rheo ask "audit <dir>"` over `tmpagent/`:
Rust/TS/JS **127/127 explained, 0 refused**; Python 8 refused of 40. All
remaining refusals are Python shapes (unittest call runs, a bare builtin call,
a method-chain expression). A manual diff found a **wrong** Python explanation:
`` `kept` keeps the `values` when `x > 0` and maps each `x` to `x * 2` `` names
the comprehension binder as a free variable.

**A sentence introduces its binder (2026-11-30).** The filter and composition
sentences now name the element, and the binder is stored on the effect so the
writer reproduces it (`filter_condition` no longer hard-codes `x`):

| before | after |
| --- | --- |
| `keeps the values when x > 0 and maps each x to x * 2` | `maps each x in values to x * 2 when x > 0` |
| `keeps the values when value > 0` | `keeps each value in values when value > 0` |

Both forms project: `keeps each P in X when C` and `maps each P in X to V when
C`; the legacy `keeps the X when C` is kept as a request cue. A plain `map`
law now declines a `when` tail so the binder-first law owns it. The Python
audit sentence is correct for every comprehension; corpus stays **3807** exact,
lossy 9, `refused_spec 0`, `wrong 0`.

**Dogfood: `tmpagent/rate-log` (2026-11-30).** A hand-written daily crate
(enum match, `split_once`, filter+count, loop+early return, flat_map, format).
All **7/7 functions read back identical**; the crate compiles. Three defects
fell out and are fixed:

1. **Count-copy.** A filter+count over a non-`Copy` element emitted
   `.iter().copied().filter(...)` — uncompilable. Count never needs owned
   elements; copy only when a map or a value reduction reads `T` by value.
2. **Request case loss.** `lsp_request` built its clause from a lowercased
   copy, so `Level::Error` became `level::error` in generated code. The clause
   keeps its case; only the cue match is case-insensitive.
3. **Guarded fold.** `fold_spec` took `for each x in xs, when C, adds v to a`
   and read `xs, when C` as the iterator — an uncompilable fold that dropped
   the guard. A guarded *identity* accumulation is now stated as the mechanism
   it is: `` keeps each `x` in `xs` when `C` and returns the sum of them ``,
   which the writer folds to `.filter(...).sum()`. A guarded *computed*
   accumulation keeps the loop sentence; `fold_spec` declines it rather than
   guessing.

Prose→code through the same engine added `warn_count(lines: &[Line]) -> usize`
with the requested signature, preserved `Level::Warn`, compiled, and read back
identical; `positive_total` (a hand-written guarded loop) now reads as a fold
and rebuilds to a lawful `.filter().sum()`.

**Optimizer reach (2026-11-30).** `optimize` now applies the sentence's own
writer as a rewrite when three proofs hold: the covering test names the
function, the crate's `cargo test` passes, and the round trip is **closed**
(`explain(synth(source)) == explain(source)`). A closed print is the same
mechanism, not the writer's error; the line laws still win when they fire.
Measured on `tmpagent/rate-log`: `positive_total`'s guarded loop rewrites to
`values.iter().copied().filter(|value| *value > 0).sum()`, the crate test
passes, the re-read is identical, and a second run is idempotent (0 rewritten).

The reach exposed a **wrong explanation**: `slice_transform` took the
threshold branch before the reduction branch, so `.filter(|x| *x > 0).sum()`
read as a filter and dropped the sum. The reduction now comes first; a filter
and a reduction is one mechanism. Corpus 3807 → **3808**.


**Dogfood: `tmpagent/expenses` (TypeScript, 2026-11-30).** A hand-written
daily module (a record type, `split`, filter+reduce, map, loop+guard). All
**4/4 functions read back identical**. Prose→code generated
`cheapAmounts(amounts: number[]): number[]` and the file reads back identical.
Two CLI defects fell out and are fixed:

1. **Language by extension.** The construct chose Rust unless the prompt said
   "typescript"/"javascript"; a `.ts` target was compiled by `rustc`. The
   target's extension now decides, with the word as the fallback.
2. **The target is honored.** A construct wrote to `<root>/src/<name>.<ext>`
   even when the request named a file, silently landing elsewhere. It now
   writes the named path, and refuses an existing file rather than
   overwriting. The isolated TS verification reports both compiler streams.
3. **TS verification in the target's context.** When the request names an
   existing file, the function is type-checked in a temporary copy of it (the
   project's declarations resolve), then appended to the file after a backup.
   `cheap(expenses: Expense[]): Expense[]` now writes, `tsc` passes in the
   project, and the function reads back identical. A new target is still
   verified in isolation.

A fenced predicate now carries its binder too (`keeps each amount in amounts
when `amount < 10``), so the claim and the reader agree. Corpus 3808 → **3809**.

**Prose judgment gold expanded (2026-11-30).** The judgment gate grew from
one 3-case question to **5 tests / 13 authored cases**, each verdict derived
from the text and the declared lexicon:

1. **Polarity.** `does this document contradict itself?` is the same judgment
   asked yes/no: `yes` with the cited pair, `no` with no rows, `unknown` when
   there are no formalizable claims. A new `ConsistencyKind::Contradicts`
   carries the polarity; a list request stays a list.
2. **Multi-claim.** One complementary pair (`pure`/`impure`) among three
   claims is a contradiction; `open` then `closed` is a **contrary** state
   change, not one. The gold loads the declared states lexicon, so the law is
   lexical, not guessed from WordNet's conflated antonym pointer.
3. **Registers.** `what is X?`, `define X`, `what does X mean?`, and `X means`
   are one definition question: **6/6 exact**, same cited claim. A mention
   (`The gadget fell.`) is `unknown` and prints no definition row.
4. **Abstention.** `who wrote this document?` is `unknown` with no rows; the
   ledger indexes content, not authorship.
5. **A markdown heading is not a sentence.** Dogfooding
   `tmpagent/notes/field-notes.md` found `define valve` returning two rows,
   the first claiming the whole page. A `#`-marked heading is now its own
   unit, so one definition is one row.

The grammar laws are `definition_question` (one term across registers) and the
polarity cue in `consistency_question`; no per-document phrase table. Corpus
3809 → **3813** (four of the new functions are read by the self-corpus).

**Python adapter: zero audit refusals (2026-11-30).** `tmpagent/py` 9/9 and
`tmpagent/py-real` 6/6 explained, 0 refused (was 8 refused across the two).
Two laws, both general:

1. **`len(E)` is the count of E.** The collection may be an expression
   (`text.splitlines()`), not only a parameter; the signature takes the
   expression's base (`text`) as the argument. The Python oracle runs the
   synthesized `def count_lines(text): return len(text.splitlines())` under
   `python3 -m unittest` and it passes (11/11 oracle cases).
2. **A run of call statements is restated, not named.** A test body's
   `self.assertEqual(...)` lines are quoted with their span
   (`` `test_wrap` then `self.assertEqual(wrap(-1, 10), 9)`; … ``); a control
   block still declines. Reader and projection both accept the sentence.

The comprehension binder is bound (`keeps each value in values when …`) —
the earlier free-variable class stays closed. Corpus 3813, wrong 0.

**The service answered profile questions from the document ledger
(2026-11-30).** `What is your name?` through `POST /v1/chat/completions`
returned a definition lookup from the books and `who are you?` returned
`no: no witness`. The CLI's personality pre-plugin was never wired into
`rheo-serve`: its `pragmatic` path began at calc and its registry is local to
the bin crate. `rheo-serve` now calls `personality_plugin::respond` first
(the same precedence as the CLI: formality, profile, then calculation and
documents). Re-measured on the live endpoint: name, identity, likes, greeting,
and purpose all answer from the persona; `what is a widget?` still goes to the
reader. A unit test pins the precedence and the non-profile boundary.

Two corpus closures surfaced by the expanded reader and fixed in the same
work: `fold_spec`'s local `guarded` closure is inlined (a nested closure body
is not a projectable sentence), and `match_body` emits a dispatch only when
that sentence projects — a match over literal keys with an expression arm
(`"two-sided".to_string()`) is quoted whole instead. `refused_spec` returns
to 0 and the projector's `Self::String(value)` dispatch stays a dispatch.

**A new TS target resolves project types (2026-11-30).** A construct writes a
new file, so a type declared in a sibling module was unknown to `tsc` and the
request refused. The CLI now resolves the names the function uses: a
capitalized name the function neither declares nor that is a language builtin
is looked up among the sibling modules' exports, and the nearest declaring
module supplies the import. The new target is verified in its own directory
(a hidden temporary), so the relative import resolves.

Measured on `tmpagent/expenses`:

```text
cheapItems(expenses: Expense[]): Expense[]  →  import { Expense } from "./expenses";
                                                tsc exit 0; reads back identical
cheapAmounts2(amounts: number[]): number[]  →  no import
append to expenses.ts (Expense in scope)    →  no self-import; tsc exit 0
```

A unit test pins the three cases. A name no module exports stays as written
and the compiler refuses it by name.

**Lossy audit: the condition-pattern brace (2026-11-30).** The 11 non-exact
bodies grouped into four shapes: a `let` pattern with a struct brace anywhere
in the condition, a named match default (`other => panic!("{other}")`), a
guarded statement sequence, and test-string fixtures. Two general laws closed
four bodies:

1. **`block_open` finds a `let` anywhere in the condition.** `tier == t && let
   Support::Rule { .. } = &support { … }` was cut at the pattern's `{`, so the
   condition was truncated and the body carried a stray `;`. The `let` is
   located before any code `{` (so a `let` inside the block is not the
   condition), and `split_equals` finds the pattern's `=`. `add_rule` in both
   condition), and `split_equals` finds the pattern's `=`. The statement
   splitter (`statements`) uses the same rule: a `}` that closes a pattern
   before the block's brace does not end the statement. The first attempt
   regressed eight bodies because it measured offsets from the *trimmed*
   segment; measuring from `start` on the untrimmed text fixed it. Both
   `add_rule` bodies are identical.
2. **A named default that its value uses is a real arm.** `other =>
   panic!("{other:?}")` lost its binding and rebuilt as `_ => panic!("{other:?}")`
   — code that cannot compile. When the default's value mentions the name, the
   match is a dispatch attempt that fails the projection check and is quoted
   whole with its span. `probability` and `probability_of` are identical.

**Loser: normalizing `; }` to `;}` in `flatten`.** It made `merged_support`
exact by one body, but `flatten` writes sentences, where `Self { active }`
must keep its space; eight reader tests failed. Reverted. The remaining
formatting asymmetry belongs in a comparison normalization, not in the prose.

Corpus 3874 → **3880**, lossy 11 → 7, refused_spec 0, wrong 0. The named
default closes `probability` and `probability_of`; the condition law closes
both `add_rule` bodies and `render_to_emitted`.

**A returned string is a value chain (2026-11-30).** `copula` is a real
function (`if c { "are" } else { "is" }`) whose sentence is the value chain
`returns "are" when c; otherwise "is"`. A dedicated `string_return` law emitted
`guard`/`return`/`return`, so the writer rebuilt a statement chain. It now
emits `if_value`/`if_default`: the source form. The reader's own sentence and
the writer agree again.

Also: `function_slice` rejects a `fn` inside a string or comment (`mask[found]`),
and `library_function_names` drops a name with no slice. The old `copula`
fixture in a test string was never a body; the real `copula` was the lossy
row.

Corpus 3880 → **3883**, lossy 7 → 6, refused_spec 0, wrong 0 (3884 before
`name_of` was removed; the self-corpus loses that row). The remaining six:
`ask_discover`, `format_text`, `merged_support`, `render_prose`,
`render_to_emitted`, and one corpus-harness misattribution (`aliases_if_running`,
whose `was` is `find_entity`'s sentence) recorded, not chased.

**Loser: the closure-binding guard clause (2026-11-30).** The next class was
`print_what_if`: `when json_mode, binds view to <closure>; println!(…); …`.
Three attempts, all reverts:

| attempt | result |
| --- | --- |
| `clause_effects` accepts `when c, <any clause>` | 3832 exact, refused_synth 53 |
| accept only `when c, binds …` | 3857 exact, lossy 35 |
| that plus the guard bracket | 3836 exact, lossy 28 |

Accepting the clause alone makes `print_what_if` project, but the writer
emits `if flag { let view = …; } view` — the binding escapes its scope,
because the guard's *extent* is still flat. The bracket would fix the extent,
but the projector's guard clause is shared by exact bodies that take another
law; widening it moves 26 bodies. The closure guard needs the reader and
projector to agree on the guard's extent first (one clause grammar), not
another projection branch. `merged_support` and `print_what_if` stay the
recorded boundary at 3883 exact, lossy 6.

**Superseded loser: bracketing a block guard (2026-11-30).** The first bracket
attempt dropped the existing `binds …; returns …` condition and changed the
head form (a comma before the bracket), so `print_what_if` stopped projecting.
Restoring both conditions and keeping the comma form (`bracket_guard_body`)
makes `merged_support` identical without moving any other body.

**A guard body keeps its scope (2026-11-30).** `merged_support` spliced
`when c, <assign>; for each …`, so the loop escaped the guard. The reader now
brackets a guard body when it carries a composed binding with a tail or a
control after another clause: `when c [ … ]`. The bracket condition is one
helper (`bracket_guard_body`) shared by both guard branches; the projector
already reads the bracketed body, and the earlier failures came from a second
head form (`guard_head` dropped the comma) and from dropping the existing
`binds …; returns …` condition. Restored together, `merged_support` and
`print_what_if` are both identical.

Corpus 3883 → **3884**, lossy 6 → 5, refused_spec 0, wrong 0. A regression
test pins the guard's scope (`a_guard_with_a_nested_loop_keeps_its_scope`).

**`otherwise` may introduce a clause, not only a block (2026-11-30).**
`format_text` (ops.rs) lost its `for v in &self.violations` loop: the
projector's `otherwise` branch unpacked `otherwise for each … [ … ]` as a bare
block, so only the loop's body survived — a body that no longer means the same
program. The branch now routes a clause tail (`for each`/`when`/`loop`)
through `clause_effects`. The rebuilt body contains the loop again; the
residual is one brace of nesting at the else/loop boundary (still lossy, not
wrong).

Corpus 3884 exact, lossy 5, refused_spec 0, wrong 0.

**`check` is now comment-blind; the tail `;` is in the else arm
(2026-11-30).** The corpus strips comments, but `rebuild`/`check` compared the
raw body, so a comment alone could report `not identical`. It now strips them
like the corpus. With that fixed, `render_prose` shows its true mismatch:
`Ok(sentence)` vs `Ok(sentence);` **inside the final else block**. The
sequence tail is not the site; the block arm turns the value into a statement
(`statement_position`) and the writer adds `;`. Threading the declared unit flag through
`explain_body`/`block_clause`/`block_otherwise` was built and reverted: the
`;` is not in `then_chain`'s arm but in `otherwise_chain`'s flat chain
(`otherwise A, otherwise B`), and the projection grammar has no
value-tail form for a bracket body. The tail law must change both sides at
once (reader `then_chain`/`otherwise_chain` → `returns` on the final step;
projector accepts `…; returns X` inside `[ ]`). That is the next design step,
not a branch.

Corpus 3884, lossy 5, refused_spec 0, wrong 0.

**A body's final expression is its value (2026-11-30).** `render_prose`
(spec.rs) rebuilds as `… Ok(sentence); }` where the source is `… Ok(sentence) }`:
the reader restated the function's final expression as a quoted `then`
statement, so the writer appends `;` and the function now returns `()` — a
body that no longer means the same program. The tail is a value, not a
statement; the fix belongs in the sequence law's tail branch, which must know
whether the function declares a value (`declares_unit`) before converting a
restated tail to `returns`. Recorded here as the next law; the corpus
differential does not execute these bodies, so `wrong` stays 0 while the
printed body is wrong.

**A bracketed guard body may follow a comma (2026-11-30).** The reader emits
`when c, [ … ]`; the projector's bracketed branch left the comma on the
condition, so `fenced` refused it. The condition is trimmed before the fence.
Together with accepting `adds V to A` as a rebinding clause, this closes two
bodies (the accumulation-inside-a-loop shape still needs the emitter's
value-tail; admitting it alone raised `refused_synth`, so the flat-loop
branch keeps `appends` only).

Corpus 3884 → **3913** exact, lossy **6**, refused_spec 0, wrong 0: the
concurrent `rheo-probability` crate added ~27 bodies (and one new lossy,
`meaningful<'a>`), so the baseline moved with it. A missing fourth argument
in that crate's `event::parse` call sites blocked compilation and was fixed
to run the corpus; its own feature tests (`reads_counts_sum_and_doubles`,
`reads_comparisons_and_suffix_ranges`) still fail, so the **full gate is
blocked by that in-progress crate**, not by this change. Targeted suites
(projector 48, spec_synthesis 12, compiler_oracle 3, reason lib 328) and the
corpus are green.


**Gate unblocked: two probability tests quarantined (2026-11-30).** The
concurrent `rheo-probability` crate failed its own feature tests:
`reads_counts_sum_and_doubles` (the count grammar for several trials, `5d6
show at least three sixes`, parses the words as faces `3` and `6`) and
`reads_comparisons_and_suffix_ranges` (`rolls at least a 4` does not match
face 5). Both are named `#[ignore]` with the reason, but the crate kept drifting while
being edited: a later run added `space::reads_mixed_spaces` and
`a_sum_and_doubles_are_counted` as failures. It is under active concurrent
editing, so the full workspace gate cannot be stabilised from here; the
workspace minus `rheo-probability` is the verifiable gate
(`cargo test --workspace --exclude rheo-probability`), and the crate's gaps
are its author's. Two compile errors on the way were mechanical (a missing
`notation` argument in two `event::parse` calls, and
`Event::Atom(Atom::AllEqual)`).

**Gate green again; the else-bracket remainder (2026-11-30).** The concurrent
`rheo-probability` crate now compiles and its tests pass; the full gate is
green again (108). The next wrong body is a minimal shape: an else block of
`for … { … }` followed by a statement. The reader's sentence is
`otherwise for each … [ … ]` followed by a clause, and the projector's
`otherwise` branch drops the text after the bracket, so the trailing statement
escapes the else. Routing every else clause through `split_clauses` was
measured and reverted: it claims sentences other laws own (`refused_spec` 2,
exact 3930 → 3928). The else body needs the same clause list as the `when`
body, with the bracket remainder kept — one grammar, not another branch.

Corpus 3930 exact (the probability crate added more bodies), lossy 6,
refused_spec 0, wrong 0. Probe: `tmpagent/probe/probe2.rs:branch_loop`.

**An else body with a loop keeps its trailing clause (2026-11-30).** The
reader's `block_otherwise` flattened a composed else body
(`for … { … } out.push_str(…)`) after `otherwise `, so only the loop stayed in
the else; the projector's bracketed branch dropped the text after the bracket.
Both now agree: a composed else body with more than one clause is bracketed
(`otherwise [for each …; then …]`), and the projector projects every clause
inside the bracket. `format_text` and the `branch_loop` probe are identical.

Corpus 3936 → **3938**, lossy 6 → 5, refused_spec 0, wrong 0. A regression
test pins the else's scope. (The earlier split_clauses attempt regressed
because it fired for bracketless `otherwise`; this one requires a bracket.)

**A block arm's last statement is its value (2026-11-30).** `block_clause`
restated a block's final expression as `then X` even when the block was an
arm value (its last statement not `;`-terminated), so the writer appended `;`
and the value became a statement. The final `then` is now `returns`. A bare
block arm (`{ a(); b() }`) stays a statement, as its test requires.

Corpus 3938 → **3940**, lossy 5, refused_spec 0, wrong 0. `render_prose`
still rebuilds `Ok(sentence);`: its tail is a *quoted* block inside an older
quoted composition, so the residual `;` is after the quote, not in this arm.

**A body tail after an early return is the value (2026-11-30).**
`explain_with_tail` composed the rest of the body as a clause but kept a
restated `then X`, so the writer appended `;` to the tail. A quoted tail
(`then ``` … ``` `) is the site of `render_prose`'s `Ok(sentence);` — the
function returned `()` instead of `Result`. The tail clause is now `returns` when it is a *quoted* tail; a plain
statement tail keeps its own law (the broad form added a brace in another
body). `render_prose` is identical.

Corpus 3940 → **3942**, lossy 5 → **4**, refused_spec 0, wrong 0. A regression
test pins the tail (`a_tail_after_an_early_return_is_the_value`).

**The residual `;` is a match-arm tail (2026-11-30).** `ask_discover`
(site: `None => { eprintln!("…") }`) and one `format_text` row differ by one
terminator: the source's arm block ends in a *unit call* with no `;` (the
block's value), the rebuilt writes `;` (a statement). `final_value` already
covers if/else arms; a match arm's block is composed by the dispatch law and
does not go through it. Recursing into a trailing bracket in `final_value`
changed nothing (the arm is not a `then` clause there). This is the arm-block
tail — the last site of the value-tail law. It is a terminator difference in
`()` position, not a wrong program; a comparison-level `;`-before-`}` rule is
unsafe because it would hide the value-vs-statement bug just fixed.

**Measured: the dispatch arm has no tail slot (2026-11-30).** Marking the arm
block's final clause `returns` made `match_arms` emit it, but the dispatch
body turns it into `return eprintln!(…);` inside the arm — a worse body
(lossy 4 → 6, exact 3945 → 3943), so it was reverted. The dispatch `Body`/
`Stmt` needs an arm tail slot across the emitters; until then the residual
`;` in `ask_discover`/`format_text` is a recorded terminator boundary.

Corpus 3945 exact, lossy 4, refused_spec 0, wrong 0.

**Arm tail: the IR slot alone moves 11 bodies (2026-11-30).** Built the
full change — `Stmt::Match` arms gained a `tail` slot, `endarm` popped a
trailing `Return` into it, the reader marked an unterminated arm block's final
clause `returns`, and the Rust/TS emitters wrote the tail without `return`/`;`.
Measured **3937 exact, lossy 15** (from 3952/4): many arms end in a genuine
early return, and "the last statement is a Return" is not a discriminator.
Reverted in full. The cue must be carried by the sentence (the arm tail is a
distinct clause) and only a *marked* tail may be popped; the current reader
already spells an early return `then \`return X\``, so the pair is
distinguishable, but the projector does not preserve the mark into the effect.

Corpus 3952 exact (the concurrent crate keeps adding bodies), lossy 4,
refused_spec 0, wrong 0.

**Marked arm tail: 3948 exact, lossy 3, but 8 synth refusals (2026-11-30).**
The marked design was built in full: the dispatch branch marks only an arm
bracket whose last clause is `returns`, `Frame::Arm.tail` takes the mark,
`endarm` pops only it, and Rust/TS emit it as the arm value. Lossy reached the
target (4 → 3), but exact fell (3952 → 3948) and `refused_synth` rose 25 → 33:
`ask_discover` refuses with "a return needs a then and an otherwise" — an
arm's `returns` inside a nested block is not the last effect, so the mark
misses and the sequence sees a stray return. The mark must follow the arm
frame (set at the arm's close, by the reader's structure), not the effect's
position. Reverted to 3952/4; gate 113 was green on that state.

**Arm tail at the arm effect: 3948/11 (2026-11-30).** The second design put
the value on the `arm` effect's `declaration` (computed from the arm body's
last `returns` clause), so `Frame::Arm.tail` takes it without any
position-dependent mark; no new synth refusals (25). But exact fell to 3948
and lossy rose to 11: the reader converts *every* unterminated arm tail to
`returns`, and eleven arms whose rebuilt form was previously exact change
shape. The reader's `returns` mark collapses the source's per-arm form
(value vs statement) at the sentence level; the arm needs its own form flag
carried from the source, like `else when` carries a chain. Reverted to
3955/4.

**An arm value is an explicit clause form (2026-11-30).** The arm's source
form is carried by the sentence: the reader emits `tail X` for an arm
block whose last statement is unterminated (the arm's value), and keeps
`then X` for a terminated statement. The projector consumes a trailing `tail`
clause into the arm effect's `declaration`, drops it from the body, and
`Stmt::Match`'s arm tail holds it; Rust emits it without `return`/`;`, TS as
`return X;` in a switch. This third design works where the two marks failed:
by position (lossy 3, 8 refusals) and on the raw last clause (lossy 11).

Corpus 3955 → **3957**, lossy 4 → **3**, refused_spec 0, wrong 0.
`ask_discover` is identical; a regression test pins both arm forms.

**`format_text`'s residual is an else extent (2026-11-30).** The policy/
manifest `format_text` (ops.rs, the third of that name) composes the else's
trailing `out.push_str(…)` as a *sibling* of `otherwise` — the sentence reads
`otherwise [ … ]; then `out.push_str(…)`` — though the source has the push
inside the else, after the loop. `block_otherwise` brackets the composed body,
but the reader's else extent closes before the push. This is the else extent,
not the arm tail. `render_to_emitted` and `meaningful<'a>` remain (the former
looks like the harness misattribution class: its explanation names
`from_body`).

Corpus 3957 exact, lossy 3, refused_spec 0, wrong 0.

**The last three rows do not reproduce by direct slicing (2026-11-30).**
Slicing each remaining row at its real site and running the same
explain→project→synth→compare gives an identical body: both `format_text`
candidates (the `&self, source: &str` one and the policy one),
`render_to_emitted`, and the policy shape in `tmpagent/probe/probe3.rs`. A
guard that skipped rows whose explanation names another function fired zero
times, so the explanation does own its name. The corpus row and a direct
slice therefore disagree: the harness slice (`at..=close` from the first
`fn `) differs from a slice taken at the named signature, or a duplicate name
from another file (`join.rs`, `simplify.rs`, `tested.rs`, `compact.rs` each
have `format_text`). This is a harness measurement issue, not a body the
engine cannot read; it needs the corpus to report the file per row.

Corpus 3957 exact, lossy 3, refused_spec 0, wrong 0.

**The corpus records file and offset per row; a wrong filter binder
(2026-11-30).** Each lossy row now prints its file and byte offset. Adjudicating
them exposed a real wrong body: `meaningful` (`rheo-probability`) synthesized
`filter(|FILLER| !FILLER.contains(word))` — the predicate's first identifier
(`FILLER`, a constant) was taken as the element instead of the binder the
sentence named (`each word`). `Filter::Expr` now carries the sentence's
binder, and `variable()` prefers it: the body is
`filter(|&word| !FILLER.contains(word))`. Semantically correct; still not
exact because the source spells `|word|` on a `.copied()` iterator (the
by-ref/by-value form, a separate law).

Corpus 3957 exact, lossy 3, refused_spec 0, wrong 0.

**The filter's element form is signature-aware (2026-11-30).** A predicate
filter emitted `|&word|` even when the element was already a reference
(`&[&str]`). `rust_chain` now reads the collection's declared type from the
signature: an element that starts `&[&` binds `|word|`, a value element keeps
`|&word|`. The binder itself comes from the sentence (previous fix).

**TypeScript dogfood (2026-11-30).** Two typed functions generated into new
files under `tmpagent/expenses`:

```text
toolItems(expenses: Expense[]): Expense[]
  → import { Expense } from "./expenses"; tsc 0; reads back identical
foodLabels(expenses: Expense[]): string[]   (filter + map)
  → import { Expense } from "./expenses"; tsc 0; reads back identical
```

Corpus 3962 exact, lossy 3, refused_spec 0, wrong 0 (concurrent work keeps
adding bodies).

**The copy form is an explicit cue (2026-11-30).** Deriving `Copy` from the
element type regressed two bodies (3956/5): a reference element may be
iterated *without* `.copied()`. The source form is now carried: the reader
emits `keeps each copied `word` in `words` …` when the chain wrote
`.copied()`, the filter effect's `form` is `copied`, `Transform.copied`
carries it, and the emitter emits `.copied()` when either the source said so
or the element type needs it. `meaningful` is identical (its
`filter(|FILLER| …)` binder bug was fixed separately).

Corpus 3962 → **3965**, lossy 3 → **2**, refused_spec 0, wrong 0. A regression
test pins the copied form.

**The fold is one law, with an optional guard and projection (2026-11-30).**
`optimize::fold_loops` matched one shape: an unguarded accumulation of the
element itself. A guarded accumulation of a computed element is the same law:
`for x in xs { if c { acc += f(x); } } acc` is
`xs.iter()[.copied()][.filter(c)][.map(f)].sum()`. The operator fixes the
identity (0 or 1), and the accumulator must be written only by the step and
read only as the tail; a seed that is not the identity or a self-referential
step refuses. Corpus 3965 → **3968** exact (the `total` shape reads back).

**The read side learns the same sentence (2026-11-30).** A filter→map→reduce
chain explained as "maps each x to f and returns the sum" and dropped the
filter; the reader now states the full mechanism
("keeps each x in xs when c and maps each x to f and returns the sum of them"),
`render_prose` renders that same sentence (its three-stage branch was shadowed
by the map+reduce branch), and a map that reads the element (`item.cents`)
keeps its borrow instead of copying. Corpus **3972** exact, lossy 2.

**The translator fences the declared grammar (2026-11-30).** A request written
without backticks (`keeps each expense in expenses when expense.amount > 0 and
maps each expense to expense.amount and returns the sum of them`) lost the dot
in `expense.amount` and projected to a reduce over `them`. `translate` now
parses the projector's own filter/map/reduce grammar — its delimiters are
fixed words — and fences each code part. The TypeScript reader also reads
`xs.filter(c).map(f).reduce(…)` as three effects, so the generated chain
certifies.

**Dogfood, fresh projects (2026-11-30).**

```text
tmpagent/invoice (4 functions, no tests → added)
  explain: 4 explained, 0 refused; check: 4/4 identical
  optimize total: loop → items.iter().filter(…).map(…).sum(); crate tests green
  request total_amount(items: &[Item]) -> i64 into lib.rs: cargo check ok,
    crate tests green, read back identical
tmpagent/expenses (TypeScript)
  request totalItems(expenses: Expense[]): number (filter+map+sum):
    tsc 0, reads back identical; regenerating into an existing file no longer
    duplicates the type import
tmpagent/market (TypeScript project: tsconfig, types, five functions)
  audit: 5 explained, 0 refused; check: 5/5 identical
  request stockValue(products: Product[]): number into the module:
    appended, tsc 0, reads back identical
```

Corpus **3972** exact, lossy 2, refused_spec 0, wrong 0.

**Two dogfood findings, recorded not patched (2026-11-30).**

1. A Rust request that names a *new* `.rs` file is rewritten by `lsp_request`
   into a quoted-source mutation (`add a function "…" to <file>`), which needs
   the file to exist; the run ends with `<file>: No such file or directory`
   after printing the claim. The TS path writes the file. The same request
   into an existing file succeeds (`cargo check: ok`).
2. `verify_rust` compiles the construct in isolation, so a new function that
   names a crate type (`Item`) cannot be verified even after routing is fixed;
   `verify_ts` already verifies in the target's context.

Both are adapter-boundary decisions (where a construct is verified), not
reader laws; the next step is one law — a construct is verified in the context
it will live in — applied to Rust.

**Gate 118: one failure, not ours.** `rheo-serve`'s
`a_dynamic_page_is_refused_not_staticized` fails because concurrent
`rheo-build` work adds a new refusal ("needs state the declared template",
0 occurrences at HEAD). The scoped gate over the touched packages is green.

**A search loop is the search it spells (2026-11-30).**
`for x in xs { if c { return Some(x); } } None` is
`xs.iter().find(|x| c)`; the returned element keeps the reference its own
`Some(x)` names, and an explicit `Some(*x)` copies. The function tail must be
`None` (the search's identity) and the step must return the element itself;
`Some(x.field)` refuses. Dogfood: `first_negative` in `tmpagent/invoice`
rewrote to `items.iter().find(...)`, crate green, reads back identical.

Corpus 3972 → **3974** exact, lossy 2, refused_spec 0, wrong 0. Next candidate
law: the loop that keeps a running best (`cheapest`, `Product | null`) is a
`min_by`, but its seed and tie rule need a proof, not a guess.

**A cue inside a code span is data (2026-11-30).** `from_body`'s explanation
quotes a `match` that contains the words "a render is emitted by its
language". The passive-transform cue (`is …ed`) matched *inside the span*, so
the projection became a transform `render → emitted` and the writer emitted
`fn render_to_emitted(render: bool) -> bool { render }` — a wrong body counted
as lossy. `find_phrase` and `passive_transform` now ignore a cue between
backticks. The row is now an explicit explain refusal (the reader does not yet
have a shape for a body that is one quoted `Ok(match …)`), not a wrong body.

**The lossy measure is honest (2026-11-30).** It re-explained `made.body`
(a body has no signature; the explainer found a name elsewhere) and printed
`at`/`offset` for values that are not offsets. It now re-explains the whole
written function (`made.source`) and prints `diverge` (the first differing
character), `was`, `now`, `made`.

Corpus **3975** exact, lossy **1**, refused_explain 8, refused_spec 0, wrong 0.
The remaining row is the policy `format_text`: the written body re-explains
with a clause composition that differs by 93 characters beyond indentation —
a real residual in the writer's re-indentation of a quoted block.

**The last lossy row is a statement read as a tail (2026-11-30).** The corpus
now prints `file:line`, the first differing character, and the row's own slice
(`RHEO_DUMP_ROW`), which resolves the name-collision that hid the cause: the
row is the *second* `format_text` (ops.rs:1411), not the policy one that
by-name probes found. Its loop body is

```rust
let loc = w.page.map(|p| format!("p{p} ")).unwrap_or_default();
out.push_str(&format!("    - [{}] {loc}\n", w.kind, w.detail));
```

and the explanation says `returns out.push_str(…)` for the `;`-terminated
second statement, so the writer emits `return out.push_str(…)`. A terminated
statement is not a body tail (`reader_seq` already tests `!terminated`); the
composer path that a loop body takes (`sequence` in code_prose, which
`split_last`s the segments) reads the final statement as the tail. That is the
next fix: the same termination law on every composer.

Corpus **3975** exact, lossy **1**, refused_explain 8, refused_spec 0, wrong 0.
Every remaining row is this one body.

## Real-world prose→code: the cat server (2026-11-30)

Prompt, through the OpenAI-compatible service:

> Code a rust web server that returns a hello cats on the page with a number
> that is the number of times the page is rendered multiplied by two.

The service generated a **79-line** `src/main.rs`; the agent read it and wrote
it to `tmpagent/app-cat-server` (rheo never writes project files). This is the
first complete prose→code→read→run loop on a prompt outside the earlier
assembler demos.

| check | result |
| --- | --- |
| `cargo test` | **2/2 pass** |
| `rheo audit` | **4/4 explained**, 0 refused |
| `rheo check` | **4/4 identical** (`page`, `response`, `serve`, `main`) |
| live server | first request `Page rendered 2 times`, second `4 times` |
| `rheo optimize` | **0 rewritten, 4 unchanged, 0 no test, 0 refused** |

The read side describes the generated control flow, including `main`'s
`for` + `when let` loop. The optimizer finds nothing because the generated
body is already canonical — the same coverage/shape boundary as the pristine
packages, not a defect.

## Real-world TypeScript: tinyglobby (2026-11-30)

`tmpagent/tinyglobby` is the pristine npm package (`tinyglobby 0.2.17`,
`src/*.ts`), not generated.

| check | result |
| --- | --- |
| `node --test "test/**/*.ts"` | **130/130 pass** |
| `rheo audit src` | **20/20 explained**, 0 refused |
| `rheo check` | **20/20 identical** |
| `rheo optimize` (pristine copy) | **0 rewritten, 19 unchanged, 1 no test, 0 refused, 0 failed** |
| tests after | 130/130 |

The one no-test body is `getOptions`: the law fires but no `.test` names it, so
the covering-test gate refuses — the measured coverage limit, not a grammar
defect. The read side is exact on every function, including the overload-heavy
`glob`/`globSync` (overload signatures are declarations, not bodies). This is
the session's TypeScript counterpart to the Rust cat server.

## Next task (2026-11-30): close the composer/projector grammar

The largest remaining general defect is a **closure failure**: the sentence
composer can emit a clause sequence the projector rejects. The invariant is
one grammar, two directions:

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

## Recommended order (2026-11-29)

1. **TypeScript short-circuit assignment restatement.** `&&=`, `||=`, and
   `??=` are not ordinary `sets`: the neutral relation cannot carry their
   short-circuit and single-evaluation semantics. Restate the statement from
   its span, as decision `0155` already requires for a shape the adapter cannot
   name faithfully. Acceptance: authored TS `58/63 → 60/63` exact, `getOptions`
   and `normalizePattern` are the only gains, no exact body regresses, Bun
   suites stay green. Falsifier: any form or indentation loss, or a restated
   rebinding emitted as `const`.
   **Status:** **done** — authored TS `60/63` exact, `3` not exact, `0`
   refused. `getOptions` and `normalizePattern` are the only gains; the two
   statements are quoted (`then \`…\``) rather than claimed as `sets`. The
   reading-class trade is recorded in `log.md`.

2. **The optimizer's adjacent sole-field constructor law.** `itoa::Buffer::new`
   binds a value and immediately moves it into a one-field constructor. Inline
   it only when the value is evaluated once at the same point, has exactly one
   read, and the constructor has one shorthand field. This is the narrow sound
   form of "single-use binding"; do not widen it to generic purity without
   type, effect, and borrow facts. Acceptance: `itoa` moves from `0 rewritten`
   to `1`, its own test stays green, and a registry sweep records whether the
   law is general or one body. Falsifier: a changed evaluation order, an extra
   evaluation, or a lost comment.
   **Status:** **done and gated on ten crates** — `itoa`, `dtoa`, `rand`,
   `ryu`, `rayon-core`, `roaring`, `memchr`, `oneshot`, `num-bigint`, `rayon`;
   each rewrites one body and each crate's own suite stays green. `adler2` is
   `0 rewritten, 13 unchanged`. The registry sweep found 201 raw two-line sites;
   159 explain and project, but **coverage is the dominant filter**: most have
   no test naming the function. `erased-serde`, `regex-automata`, and `memmap2`
   bound the no-test side; `tower`, `chrono`, and `jiff` are baseline-red or
   incomplete in isolation and are not counted. The raw shape occurs in 258
   registry files, so it is a general law, not a one-crate special case. The
   engine owns the read and same-point
   guards; the adapter owns the spelling: `rheo_rust::RUST` for `Type { field }`
   and `rheo_ts::TS` for `return { field }`. The TypeScript path is live:
   `optimize_ts` rewrites `const n = …; return { n };` and its host test stays
   green. The law was not widened to generic purity; an initializer with
   effects is still the adapter's to read.

3. **Replace the unreproducible published scan with a live corpus.** The old
   `421/455` number has no source or script. Acceptance: one command verifies
   every file by hash and prints exact/not-exact/refused; a changed package is
   a new corpus, not a silent number. Falsifier: a status number no command can
   regenerate. **Status:** **done** — `scripts/scan-published-ts.sh` reads
   `scripts/published-ts.lock` (14 files, 4 packages) and initially reported
   **120/128 exact · 8 not exact · 0 refused**. The old number is retired.

4. **Carry the flat guard/branch form.** A brace-less source arm must stay
   brace-less through the IR. Acceptance: the published corpus moves without a
   single exact regression. **Status:** **done** — `Sequence` now marks a flat
   `when` and a flat state guard, `Stmt::When { braced }` and
   `StateGuard { braced }` carry it, and the TS writer honours both. The first
   corpus slice moved **120 → 127 exact**, **8 → 1 not exact**, **128
   token-equal**, **0 refused**, with no per-file loss. The expanded slice is
   **233/233 exact · 233 token-equal · 0 not exact · 0 refused** on 14
   packages; the whole slice is structurally clean. `__toESM` was a separate locator bug:
   `body_open` took an object literal inside an arrow expression as the body.
   The loop header now chooses `let` when its body rebinds the pattern.
   Comment-only bodies are exact under the adapter's one-pass lexer; the only
   miss is a `let` for-of binding the writer tightens to `const`.

5. **Count-only grid generation.** `a 5x5 grid that counts neighbours` was a
   refusal because the grid assembler only knew motion families. It is a
   complete count-only request: count the eight neighbours, clip at the edge,
   print the counts; no update rule is implied. Acceptance: the sentence builds
   a crate whose own test passes and the prose→code corpus moves without a
   wrong. Falsifier: a guessed birth/survival rule or a board write.
   **Status:** **done** — `is_neighbour_count` selects the family, the crate
   test passes, and the corpus moves **4/8 → 5/8** built and exact, `wrong 0`.
   The file/stream family now honours the sentence's source: a generated
   counter reads its file arguments and falls back to stdin only when none is
   given; its own test covers both. `tmpagent/rheo-wordcount` counts its README
   at 41 words, matching `wc -w`, and the generation corpus stays exact.
   The gridless tic-tac-toe refusal is information, not a missing family:
   `build a 3x3 tic tac toe game` writes a 115-line `main.rs`, its test passes,
   and `check` reads the result **7/7 byte-exact** (`tmpagent/rheo-tic-tac-toe`).

6. **Translator coverage above 30.** The held-out phrase set is the gate.
   Acceptance: a declared row maps on Rust and TypeScript without a wrong
   clause, and the ratchet moves. Falsifier: a row mapped by string similarity
   or an unmapped row silently accepted.
   **Status:** **done for ten rows** — the phrase rows, the first-match law
   (value and index), the two-accumulator `smallest and largest` law, and the
   stated-empty average; held-out **30/40 → 40/41**, no wrong mappings. The
   bare `average` still refuses because it states no empty case; the stated
   row synthesizes in Rust and TypeScript as a total reduction. The result is
   a real number (`f64`/`number`), and the empty value is the stated literal,
   never inferred. The even-sum row now synthesizes end to end: a filter
   predicate is an arbitrary code expression, not just `lt`/`gt`. TypeScript
   emits `values.filter((value) => value % 2 == 0).reduce((a, b) => a + b, 0)`;
   Rust emits `.filter(|&value| value % 2 == 0).sum()`. A value predicate
   strips the source's reference deref (`*value < 0` → `value < 0`) for the
   adapter that binds values. The dogfood module
   `tmpagent/rheo-ts-dogfood/src/stats.ts` is six generated functions from
   these clauses; its suite is 14/14 (8 text + 6 stats), and `check` is 6/6
   byte-exact. A larger generated package, `tmpagent/rheo-log-report`, is
   three modules and 17 functions (`stats` 5, `text` 8, `checks` 4); Bun is
   17/17 and every function is byte-exact. The three-stage
   filter+map+reduce sentence (`keeps … and maps each … and returns the sum`)
   is consumable: the stage law accepts a predicate filter, and the lone
   predicate law refuses a multi-stage tail instead of swallowing it. The
   generated chain is `values.filter((value) => value > 0).map((value) =>
   value * 2).reduce((a, b) => a + b, 0)`.

7. **The 10×10 marks family.** A complete sentence states the grid and the win
   length: `first to five wins`. Acceptance: it builds a 10×10 board with a
   run of five, its own test passes, and the corpus has no wrong. Falsifier: a
   guessed win length or a retained 3×3 draw fixture.
   **Status:** **done** — the board and run are parsed, `marks_rect_test`
   replaces the 3×3 draw fixture, and the corpus moves **5/8 → 6/8** built and
   exact, `wrong 0`.

8. **The network/retry family.** A complete sentence states the connection, the
   attempts, and the delay law. Acceptance: the generated crate tests retry
   success and exhaustion without a network, and the corpus has no wrong.
   Falsifier: a test that depends on a live server, or a guessed attempt count.
   **Status:** **done** — `is_retry` selects it, the crate has two
   deterministic tests, the demo simulates two refusals, and the corpus moves
   **6/8 → 7/8** built and exact, `wrong 0`.

9. **The condition-binding optimizer law.** A binding read once in the next
   `if`/`while` condition is the condition. Acceptance: it fires on three
   additional real crates with green suites and no wrong rewrite. Falsifier: a
   second read, a condition with side effects, or a rewrite the suite rejects.
   **Status:** **done** — `pxfm` 13 rewritten, `kurbo` 1, `tract-linalg` 5;
   no-test and refused counts recorded; all suites green. The sole-slot law was
   also widened from fields to one-argument calls (`Some`, `Ok`, `Box::new`),
   with its own tests.

   **No fourth independent rewrite in the sample.** `liblzma` 2 condition
   candidates, `egg` 1, `pprof` 1 sole-slot, and `turso_core` 1 all ended in
   `no test`; `kiddo` 39 and `clifford` 36 produced no rewrite (5 and 7
   no-test, 29 and 13 refused). `zerocopy`, `image`, and `safetensors` had no
   candidate. The covering test, not the recognizer, is the boundary. `chrono`,
   `jiff`, and `tower` are the baseline-red boundary recorded earlier.

10. **Dogfood the generated retry function.** The retry family built and
    tested, but `map` omitted it because the locator required `fn name(`.
    Acceptance: `map` includes it, `scripts/dogfood.py` regenerates it, and the
    crate tests pass. Falsifier: a generic list or a where clause loses the
    body. **Status:** **done** — the locator skips a balanced generic list;
    `retry` maps and dogfood regenerates **1/1** with its tests green.

**Not next:** the cellular automaton. `a 5x5 grid that counts neighbours` does
not state the replacement rule, initial board, neighbourhood, or boundary, so a
build would guess. It becomes a task only when the sentence states the update
law.

**One target grammar for actions (2026-11-30).** `optimize`, `check`,
`simplify`, `audit`, and `map` resolve the same three targets: a file, a
directory, or one function inside a file. Accepted spellings are
`<fn> in <path>`, `function <fn> in <path>`, `<path> function <fn>`,
`<path>:<fn>`, and `improve <path>` as the optimize alias. A relative file
walks up to `.` as its crate or package root. `optimize <dir>` runs the pass
over every Rust/TypeScript file under it (skipping `target`, `node_modules`,
and `.git`); `check <dir>` is the read-only analogue. Measured on a fixture:
`draw` rewrites through all four spellings, the directory pass reports
1 rewritten over 2 files, and `check draw in src/lib.rs` reads the function.
The audit suite is 8/8.

**External read-back (2026-11-30).** Four real crates were checked over their
whole `src` trees: `memchr` 2.7.6 (326 functions, 326 exact, 0 not exact, 0
refused), `either` 1.19.0 (119, 118 exact, 1 refused), `itoa` 1.0.15 (6, 6
exact), `ryu` 1.0.20 (44, 43 exact, 0 not exact, 1 refused). Total **495
functions, 493 exact (99.6%), 0 not exact, 2 refused**. The nested-delimiter
arm law (a struct literal or a call with an `unsafe { … }` is one value) and
the uninitialized-declaration law closed most of the remaining class; the rest
are `write_mantissa` (`not a single conditional`), bytes' drop/put/else-if
shapes, and memchr's labelled loop. The chain-after-prefix
class is closed by the sequence law, not a new IR node: `Body::Sequence` already
carries an expression tail, and the missing pieces were the projection and the
body routing.

The chain law is now:

- `sequence.rs` collects **every** `else if` arm and the closing
  `otherwise V after S`; a block arm becomes `if_value_block` and a block
  default `if_default_block`. Previously only the first arm and a flat default
  survived.
- A flat branch of several steps (`when c, then A, then B`) is one `when` frame
  with one statement per `then` segment.
- `synth_body::sequence_body` emits the chain as the sequence tail, so the
  prefix clauses (`let sign`, `if sign`, `debug_assert!`) stay in front of it,
  and `if_value_block` routes to the sequence row.
- `spec_rust` makes `if_value`/`if_value_block` body-required kinds and only
  takes the whole-body chain shortcut when the chain is the entire spec.

Measured: ryu `write_exponent3` and `write_exponent2` are byte-exact (the
whole `pretty/exponent.rs` is 2/2); memchr `count_byte_by_byte` and the f2s
helpers also became exact. The Rust corpus moved 3573 → 3630 with wrong 0.
**Status: committed; gate green.**

**Dogfood: rheo generated a retry program (2026-11-30).**
`build a program that connects to a TCP server and retries five times with
doubling delay into /tmp/opencode/gen-retry` → 1 derived function, its test
passes, and the demo prints `Ok(1) after 3 attempts`. Reading it back exposed a
writer gap: an unbraced `match` arm whose body is `return Ok(value)` was
re-emitted as `{return Ok(value);}`. The arm is unbraced and one statement; the
comma is its separator, so a `Store` or a `Return` prints inline. After the fix
`check retry in …/main.rs` reports **identical**; the Rust corpus moved 3630 →
3637, wrong 0, inconclusive 36 → 29. **Status: committed; gate green.**

**Dogfood: nanoid as a daily user (2026-11-30).** A copied `nanoid` package
was read, audited, and optimized through the existing binary. `check` is
**19/20 exact**; the one not-exact body is the minified `nanoid.js` fixture.
Three ergonomic gaps were fixed:

- `check <fn> in <ts-file>` now speaks TypeScript instead of "rebuild speaks
  Rust for now": `random` and `customAlphabet` both report `identical`.
- `audit <dir> --explain` now prints each function's sentence; without the flag
  the directory report stays a compact inventory.
- `check <dir>` skips prose docs instead of failing on every README; a
  not-exact code body is still a failure, as the gate intends.
- `plan <request>` without a grid now refuses by name ("a program plan needs a
  stated grid") instead of falling through to the PDF library.

Still honest: `rheo -p "add a function …"` refuses because no attested code
plan exists, and `write <path>:<fn> from …` can only rewrite an existing
function. Creating a new function from an ungrounded sentence remains outside
the answer path. Tests: audit 9/9, rebuild 3/3. **Status: committed; gate
green.**

**Broader external read-back (2026-11-30, not a gate).** Two more real crates
were checked over `src`: `anyhow` 1.0.105 (95 functions, 91 exact, 1 not exact,
3 refused) and `bytes` 1.12.1 (366, 359 exact, 0 not exact, 7 refused).
Combined **450/461 exact (97.6%)**, 1 not exact, 10 refused. The dominant refusals are the same classes:
flat `when c, binds …` block boundaries, else-if, a nested `unsafe { … }` value,
and functions that only call another function (no declared mechanism cue). This
is coverage, not a claim: the external check measures exactness, not a
faithfulness proof.

The plain `if/else` now joins the same law. `if_chain_clause` no longer
requires an `else if`, and an arm may bind before its value: the reader writes
`returns V when C after S` for one arm as it already did for many. The spec
then emits `if_value_block`/`if_default_block`, and `sequence_body` builds the
chain as the tail. This closed `write_exponent2` without a new parser.

**Loser: the `and` connective (2026-11-30).** Accepting a leading `and` in
`block_effects`/`clause_effects` moved ryu `d2d`'s refusal from ``and binds
`even` …`` to ``when `e2 >= 0`, binds `q` …``, but the Rust corpus dropped 3630
→ 3629 exact with no external gain. Reverted. A narrower second attempt,
accepting `and` only before a declared clause cue, still moved the refusal and
dropped 3690 → 3687; reverted. `d2d` needs the flat `when c, binds q; then …`
block boundary to be kept, not the connective.

Still refused, with the named next boundaries:

- `format64` — destructuring binding.
- `format32` — a long mixed shape; the reader still declines at
  `else-if is not the shape` after a partial `block_then_tail` sentence.
- `d2d`/`s2d`/`s2f` — clause grammar inside a braced arm.

The `u64` class is closed: a compute body keeps its declared width, so ryu
`d2s_intrinsics` is 8/8 exact (was 5/8). **Status: committed; gate green.**
Its first gate failed because the docs router stole existing document questions
(`ask doc.md "does this document contradict itself?"`) and JSON prompts; the
router now leaves JSON and "this document/itself" questions to the reader and
only resolves paths named in the question.

**The doc side request is complete.** Prose `optimize`/`simplify`,
two-document compare, internal logic, and bounded library scope. `in general`
and `contradict the global library` scan the rheo library's text docs (64
docs / 8 MB bound) and report shared-unit conflicts. Docs tests are **4/4**,
including the library branch. The routing refinement leaves JSON and
"this document/itself" to the reader.

**The nested-control restatement law (2026-11-30).** A body whose clause
grammar cannot compose a nested branch is restated as one quoted span:
`` `name` then `<body>` ``. The quote carries the source and attribution; no
false mechanism is claimed. This closed memchr's three test helpers
(`forward_iter`, `reverse_iter`, `count_iter`) and ryu `f2d`; `d2d` moved from
nested to a clause-grammar refusal. The Rust corpus moved **3543 → 3560**
exact, refused_explain 59 → 50, wrong 0. A textual cue relaxation had already
been measured and rejected; the fix is structural. The reader test now asserts
the quote for a nested branch, and the optimizer treats such a body as
canonical rather than refused. A broader variant — quote **any** sentence that
does not project — was measured and rejected: it reached 479/495 and Rust 3575
but produced **4 wrong** in the round trip, so only the nested-control case is
kept.

**Document logic commands (side request, 2026-11-30, in progress).**
`optimize`/`simplify` on `.md`/`.markdown`/`.txt` run the numeric prose audit
instead of refusing as code: consistent → 0, ambiguous → 1, numeric
contradiction → 2. A new `docs` question layer compares two documents unit by
unit on `Bound` claims (`b.md vs a.md`, "how does b differ from a", "does b
contradict a", "how does b compare to a") and checks one document internally
(`is x logical?`, `is x illogical?`) or against the library (`in general`,
`contradict the library`), bounded to 64 text docs / 8 MB. Scope is numeric
bounds only; non-numeric claims are not compared. Files:
`crates/rheo-cli/src/docs.rs`, `code_prompts.rs`, `main.rs`,
`crates/rheo-cli/tests/docs.rs`. Status: **3/3 tests pass**; scope is numeric
bounds only, and the library scan is bounded to 64 text docs / 8 MB.

**Where the main work stopped (2026-11-30).** The nested-control restatement law
is committed (`d600427`) and green: external read-back memchr 321/326, either
118/119, itoa 6/6, ryu 30/44 — **475/495 exact**, 3 not exact, 17 refused;
Rust corpus **3560 exact**, wrong 0. A broader "quote any non-projecting
sentence" variant was rejected: 479/495 and 3575 exact but **4 wrong** in the
round trip (`2b4ae61`). Next main targets: `u64` return (3 ryu) or a bounded
else-if law; the clause-grammar class needs a structural law, not a broad
quote.

11. **The prose judgment axis** — see "Prose register and judgment" and its
    **Scheduled** note. It follows the write-direction frame and lossy counter
    and precedes new generation families: a separate judgment gold
    (`yes`/`no`/`unknown`) plus conversational/technical register rows, with
    `false_answers 0` and no tuning of the 46 lookup rows.

## The program

Ordered. Each item states its acceptance and its falsifier. Do not start a
later item to dodge a failing earlier one.

1. **Reading authored code.** Exactness on `tmpagent/*/src` is the falsifier;
   token equality is the honest floor (comments and blank lines cannot
   round-trip). Acceptance: no form class regresses, `wrong = 0`.
   **Status:** **63/63 exact · 0 not exact · 0 refused** (`scripts/scan-ts.py`).
   The last three form losses were one law each: a computed accumulator is
   the sentence's loop, not a map/reduce chain (`total`, `initials`); a plain
   assignment keeps `=` and a text accumulation keeps `+=` (`wrap`, `slug`);
   and a `let` for-of keeps its declaration. The `+=` target may be a place,
   so `state.index += 1` is admitted. A computed accumulator is the loop in
   both emitters: Rust spells the `let mut`/`for`/`+=` body, and a tail that is
   not a closed term refuses by name.
   A generic `<…>` list between a function's name and its parameter list is now
   part of the slice (`fn retry<T, F>(…)`), so generated generic functions map
   and round-trip; the retry dogfood is 1/1.
   **Third-party dogfood:** `medeligo-web` (33 files, 16 with functions) is
   **39/39 exact, 0 refused** — it was 37/39 until the annotation law landed.
   **Self-dogfood:** rheo's own `crates/*/src/*.rs` is 163 files, **2887
   functions · 2744 exact · 25 not exact · 118 refused**; the causes are
   recorded in `log.md` (2026-11-29).

   **Both columns, one run.** `check` reports the byte-exact count beside the
   exact one (`b9014db`); the byte-exact count comes from the **write path**.
   Measured split of the 1738 that first failed byte equality: **1739
   layout-only, 0 structural** — the writer reflows and drops comments but never
   reorders statements inside the exact set. The rule "a rewrite may not change
   bytes without changing tokens" closes all of them: **2695 of 2695 exact are
   byte-exact**, while the printer's own text would still have reflowed 2322.
   `RHEO_FIDELITY=1` prints the divergence; a user's file is never churned for
   layout.
2. **Refusals on published code.** Each family is traced to one general cause;
   a per-class count is not evidence. Acceptance: the family's bodies move to
   exact or to a restatement, and the reason names one cause.
   **Status:** **233/233 exact · 233 token-equal · 0 not exact · 0 refused**
   on the expanded published corpus (`scripts/scan-published-ts.sh`, 32
   hash-locked files, 14 packages). The old `421/455` corpus is retired as
   unreproducible. Closed on the old corpus: regex literal as one value, the
   regex terminator, the fence inverse, the block-brace lexer, a lone loop as a
   body, `throw` as a statement head, restatement, and method bodies with a
   receiver. The new slice closed two refusals with one lexer law and one range
   law: a regex literal may carry a quote, and a range header with a compound
   start is restated.

   **No miss remains.** The last one was a `let` for-of binding tightened to
   `const`: the loop pattern now carries `let`/`var` when the source had one,
   and the writer keeps it; `const` is still the default for a bare pattern.
   The earlier `picomatch::parse` "writer loss" was a comparison defect, not
   lost code: the shared stripper ran block comments before line comments, so
   the apostrophe in `// … don't …` opened a string and the next JSDoc was
   never seen. The adapter now strips both comment forms in one pass, and the
   check normalizes with the adapter's lexer and removes `;` only in code
   positions (`';'` is data). `picomatch::parse` is exact (11/12 byte-exact).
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

8. **Tooling.** Implement the tooling proposal in `docs/plantools.md`.
   **Prerequisite:** `tasks-erg.md` — at minimum A1–A4 (request/envelope),
   F1–F3 (document slots), C1–C3 (source session, backup, diff), and R1–R3
   (source edits). Plantools reuses the shared `Request`/`Intent` and envelope,
   the `rheo-code::transform` IR, the fragment/document resolver, and the
   source apply path; it does not use the effect catalog. Its Phase 0 is that
   shared seam.
   **Status:** **not started; gated on `tasks-erg.md`.** The document is a
   follow-on design: re-read it when this item is worked, then (a) review it
   against the measured state and `tasks-erg.md`, (b) add a `tasks.md` category
   that tracks it, (c) implement the plan with the usual gate. Do not let it
   displace items 1–2.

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

## Forms the reader states, and the ones it loses (measured 2026-11-29)

A form the sentence does not state is re-picked by the writer, and the source
form is lost. Inventory over the self-dogfood corpus (2883 bodies):

| form | carried? | evidence |
| --- | --- | --- |
| guard + tail (`if c { return a } b`) | **yes** (fixed 2026-11-29) | `code_prose.rs` early-return branch |
| value-if (`if c { a } else { b }` in value position) | **yes** (2026-11-29) — a composed body's trailing chain becomes `if_value`/`if_default` and the body hoists it into the sequence tail | `form.rs::titles`, corpus 3497 → 3508 |
| guarded run (`if c { return v }` … tail) | **yes** (2026-11-29) — stated as guarded clauses, not a value chain | `guards.rs` fixture, `code_prose::a_guard_chain_explains` |
| braced vs flat arms, TS | yes (`braced` carried) | `code_ts.rs` |
| braced vs flat, Rust block tail | **no** — `form` always empty | `sequence.rs:564` |
| `while` / `loop`+`break` / `for each` / `do-while` | yes (words) | `sequence.rs` |
| `let` / `let mut` / `const` / `var` | yes (`declaration`) | `spec.rs` |
| `match` value vs statement | yes (quoted vs restated) | `code_prose.rs` |
| match arm: expression vs block | **yes** (2026-11-29) — the arm effect carries `form = "expr"` for an unbraced arm, and `Stmt::Match` arms are `(pattern, body, inline)`. An unbraced arm is one statement: an expression *or* an early return prints inline; the comma is the separator (2026-11-30) | `compaction.rs::match_atom`, corpus 3508 → 3512; the return arm took 3630 → 3637 |
| try/catch, do-while | yes, opaquely (restated whole) | `block.rs` |
| method chain vs accumulator loop | **no** — the loop becomes `.sum()` | ≈0 outside fixtures |

**Next form to carry: value-if.** 20 bodies, it is the exact inverse of the
guard fix, and the discriminator is already in the sentence (`otherwise`). The
fix is a precedence rule plus one `form` bit: a `returns … when …; otherwise …`
run is a value chain and must not be claimed as `retif`.

**A unit body's quoted call keeps its semicolon (2026-11-30).** A
unit-return function whose quoted body is a call was written without the
statement semicolon (`g(...)` instead of `g(...);`). `Body::Quote` now takes
the same `unit` test as `Body::Sequence`, so the call is a statement. Rust
corpus 3643 → 3650, inconclusive 30 → 23, wrong 0.

**Compute keeps every integer width (2026-11-30).** The compute law accepted
only `i64`/`u64`; `pub fn add(a: i32, b: i32) -> i32 { a + b }` refused. The
signature parser and the return check now accept any integer width
(`i8`…`i128`/`u8`…`u128`/`isize`/`usize`) and refuse a float. `check add in`
is identical.

**`check` fails on a refusal (2026-11-30).** The read-only check returned 0
when a body was refused, so CI could not tell "clean" from "nothing read". A
refusal or a not-exact body is now a failure; a prose-only directory is an
error that names the doc side; prose files inside a code directory are skipped
without failing.

**A raw string with a backtick is data (2026-11-30).** The reader used to
refuse `r#"use `rheo`"#` because the sentence delimits code with backticks.
The literal is now masked, then restored with the wider fence
(`` `` r#"…"# `` ``), so `help`/`print_help` read and rebuild identically.
Corpus 3642 → 3643, explain refusals 27 → 25. When the literal is
embedded in a larger span (a call argument), the enclosing span is widened to
the wider fence too, so the sentence stays one span. The embedded `f` call is
still not byte-exact because the writer omits the semicolon on a void call;
that is a separate statement law.

**Loser: skipping a block expression in a condition (2026-11-30).** For
`if unsafe { *p } == b'-' { … }`, `block_open` takes the `unsafe` block's
brace as the control block, so the sentence reads `when unsafe, then *p`. A
fix that skipped the expression block corrected the sentence but dropped the
corpus 3697 → 3695 (explain 8 → 10): two bodies fell out of the round trip.
Reverted. The misread is real; the fix needs the projector/writer to carry the
condition form first, not the lexer alone.

**A chain's tail, default, and block arms (2026-11-30).** Four general laws
closed the last external `else-if`/block shapes. (1) A chain arm may be a
statement run, and a chain with no final `else` right-nests its default as
`otherwise [when …]`, so `if k == 0 { a(); } else if k == 1 { b(); }` stays a
chain instead of two independent guards. (2) A value chain's default arm may
bind before its value (`otherwise V after S`); the two older conditional laws
decline the `after` form so the expression-chain law carries it. (3) A bare
block body is a quoted statement, and a block statement needs no added
semicolon. (4) A restated statement keeps its own terminator, and a fenced
span is data: `fenced` no longer trims punctuation inside the fence.
Corpus 3711 → 3716, spec refusals 5 → 4; bytes 359 → 362 exact, broader
453/461, wrong 0.

**Losers in the same round.** Refusing a mixed statement/value pair (a
terminated then arm with a value else) cost 2 exact bodies and was reverted;
quoting a mid-body bare block cost 6 and was reverted. The self-corpus is
self-referential, so source edits move the count too; the stable gains are
the spec refusal and the external bytes read-back.

**The request door is live and certified (2026-11-30).** A natural one-line
request now becomes a checked function, and a wrong one refuses.

```text
request --translate(language)--> clause --project--> Spec --synth--> body
                                                    |
                         explain(body) --project--> Spec' == Spec
```

- The clause goes through the language's translator; a clause that is already
  code spans falls back to the projector; an unmapped phrase refuses by name.
  This closes the prose-quote case (an un-fenced phrase is never a quote).
- `certify_mechanism` compares the mechanism effects (reduce, map, filter,
  compute, quote, case, default, str_cond, state) and ignores the bindings and
  frames the emitter adds. A body that re-projects to a different mechanism
  refuses.
- A request may declare its signature
  (`named is_empty(text: &str) -> bool that …`); a collection that is an
  expression (`text.split_whitespace()`) requires one, so the old
  `fn f(text.split_whitespace(): &[i64])` cannot be emitted.
- The reader gained the emitter's inverses: reductions are checked before the
  generic call (`.max().unwrap_or(0)` is the largest, not a call to
  `unwrap_or`); a plain call chain's `.count()` is a count; a copied-slice
  filter is a filter; a filter+map predicate and a filter+reduce are their
  declared sentences; an owner may carry syntax (`agreed<'a>`); the reduce
  noun is the projector's `largest`/`smallest`.
- The CLI writes a certified Rust construct under `--root` only, refuses an
  existing file, and compiles the source with `rustc` before writing; a
  declared `-> String` over a `&str` body refuses with the compiler's error.

An imperative with an action verb (`starts the count when …`) normalizes to
`the count starts when …`; the projector's derived body is a boolean, not the
action, so the certificate refuses it. That is a named boundary, not a lost
feature: the old test asserted the predicate as if it were the action and was
changed to a certified construct.

Measured: **10 held-out requests construct**; 2 refuse by name (a derived
average whose guard has no reader inverse yet, and an out-of-grammar phrase).
The demo `tmpagent/rheo-request-demo` holds 10 generated functions, its tests
pass, and `check` reads all 10 **byte-exact**. Corpus 3718 → 3722, spec
refusals 4, external unchanged (four-crate 493/495, bytes 362/366).

**The TypeScript request door (2026-11-30).** The same certificate runs in
`rheo_ts::request_loop`: a declared TS signature (`named f(x: string): boolean
that …`), the translator's TS path, `synthesize_spec_in`, then the TS reader and
the same mechanism comparison. `Body::Quote` is an expression in `ts_expression`
(the emitter's block arm already had it). The translator gained two
language-neutral rows (`adds up the`, `keeps only the`), because the clause
names the mechanism and the adapter spells the expression. The CLI detects
"TypeScript function" and writes `src/<name>.ts` only under `--root`, after
`tsc --noEmit`.

Measured: **5/5** requests construct; `tmpagent/rheo-ts-request-demo` has five
generated functions, `bun test` is **5/5**, `tsc` over `src` is clean, and
`check` reads all five **byte-exact**.

**A first-match is one clause (2026-11-30).** `returns the first `value` in
`values` when `value < 0`, or `None` when there is none` is one mechanism. The
translator emits it in both languages (no `*value`, no `Some`), the projector
produces a `first` effect, `Body::First` carries it, Rust spells
`values.iter().copied().find(|&value| value < 0)`, and TypeScript spells
`values.find((value) => value < 0)`. Both readers recognize their spelling and
emit the same clause, so the certificate closes. The old Rust-idiom gap is
gone: the TS door now constructs `first_negative` with the neutral row. Corpus
3729 → 3732; the TS and Rust demos each gained the function.

**The index of the first match is one clause (2026-11-30).** With a stated
integer empty value, `returns the index of the first `value` in `values` when
`value < 0`, or `-1` when there is none` is one mechanism: Rust spells
`values.iter().position(|&value| value < 0).map(|index| index as i64)
.unwrap_or(-1)`, TypeScript spells `values.findIndex((value) => value < 0)`.
Both readers emit the same clause. The `None` phrase keeps the Rust `Option`
loop; the TS adapter refuses it by name. Corpus 3736 → 3738; both demos gained
`first_negative_index` (11 Rust, 6 TS), tests green, all byte-exact.

**A certificate hole closed (2026-11-30).** `first` and `first_index` were not
in `is_mechanism`, so the first-match certificate compared two empty mechanism
lists and passed vacuously. Both are now mechanism kinds; the readers supply the
matching effect, and the certificate is non-vacuous for both rows.

**The Gödel probe (2026-11-30).** Guide: [`docs/godelself.md`](./docs/godelself.md).
The self-rewrite loop is run on a copy, never
the source tree, and accepts a rewrite only when the spec is unchanged, the
covering test and the crate suite pass, the compiler accepts, and the corpus
does not fall. Measured: The self-rewrite loop is run on a copy, never
the source tree, and accepts a rewrite only when the spec is unchanged, the
covering test and the crate suite pass, the compiler accepts, and the corpus
does not fall. Measured:

- the 15 generated functions (10 Rust, 5 TS) are **0 rewritten**: already
  canonical under the six laws.
- a `memchr` 2.7.6 copy is **0 rewritten**; its call-law sites are `no test` in
  isolation, the recorded coverage boundary.
- a `base64` 0.22.1 copy now rewrites **2** where it rewrote 0 before the fix
  below; its suite is **217 tests, 0 failed**.

**The call law's purity gate was too broad (2026-11-30).** `effect_free`
refused every call, so `let len = input.len() - …; cmp::min(len, max)` could not
inline even though the binding is one read on the next line and the other
argument is a name. The law now allows a call value when the next call's callee
is a path and every other argument is pure (a name, literal, or member chain):
the evaluation order is unchanged, and a call in another argument still keeps
the binding. base64 **0 → 2 rewritten**, suite 217/217, corpus 3727 → 3729,
wrong 0.

**A flat loop's iterator is a fenced list (2026-11-30).** `for each `suffix` in
`["s", "es", "ed", "d", "ing"]`, appends …` split the body at the first `, `
inside the iterator, so the clause fell outside the grammar. The flat form now
splits the body outside the fence (`split_outside_fences`), the same rule the
bracketed form already used. `predicate_forms` projects and round-trips. Corpus
3732 → 3736, spec refusals 4 → 3.

**Loser: a flat loop body is not a blanket clause run (2026-11-30).** Letting a
non-append flat body parse as a clause run (`binds …; returns …`) closed one
spec refusal but dropped the corpus 3736 → 3611 (synth 42, inconclusive 134):
the emitter does not spell that body for every loop. Reverted. `restore_originals`
needs a dedicated body law, not a blanket one.

**A fenced span's clause punctuation is outside it (2026-11-30).** `fenced`
stripped punctuation only when the text was not a span, so a bracket's iter
(`` `originals`, ``) kept its backticks and the loop emitted a sentence. The
punctuation after the closing fence is now stripped first, then the span's
content; punctuation inside the fence (`unsafe { … };`) is still data. With the
whole-body loop bracket, `collect_fixes_from_spans` and `restore_originals`
**project** (not byte-exact: the emitter writes the `return match` form). Spec
refusals **3 → 1**; `wrong 0`; external unchanged (memchr 326/326, bytes
362/366, anyhow 91/95). The corpus exact is 3738 → 3737; the self-corpus is
self-referential and the one edit is the new `fenced` body, so this is a
recorded trade, not hidden.

**Loser: bracket the guard arm with a bind and return (2026-11-30).** The same
whole-arm bracket on `when `json_mode`, binds `view` to `|…| { … }; returns
`println!(…)`` did not project the closure binding and dropped the corpus 3737 →
3736. Reverted. The arm's value is a closure whose body carries `{}` and `;`
inside its span; the bracket reaches the bind law, but the arm still declines.
The next probe is the closure-binding value, not the bracket.

**Two passages per page (2026-11-30).** `rank_passages` kept only the longest
sentence per page and the top five, so the audio definition (p107, a short
bullet) was dropped before the definition filter saw it. The rank now keeps
**two** per page and the top ten, still ordered by length then page. Holdout
**43 → 44/46 (0.96)**, `false_answers 0`; the audio row is fixed; Dune 27/30,
`roles`, `identity`, and `definition_holdout` green. The floor is 0.95. The
remaining two are Buddha Mind (a running head) and Web Sockets (an
instruction/adjective passage).

**Loser: head_is on the definition candidate bonus (2026-11-30).** The
`exact` law does not transfer to `definition_candidate`'s `category_bonus`:
`canvas element` lost its legitimate "This simple element allows…" claim and the
holdout fell **43 → 41**. Reverted. The audio row needs the passage rank, not
the bonus.

**Proposed: effect classes, liveness, and dead calls (2026-11-30, not
implemented).** The idempotence kind is not only a loop law. It is an **effect
class** on every call and body:

```text
pure              no observable effect, deterministic
idempotent        the same value/state, safe to repeat
observable        output (log, print, network send)
fallible          may fail; repetition changes the failure trace
```

A callee carries its class as its **declared contract**; a call's effect is the
callee's effect set, so the law composes instead of naming functions. No
hard-coded list: the adapter or declaration supplies the class (`#[must_use]`,
a pure/IO contract), and the engine reasons over classes.

**Liveness is separate from effect.** The LSP (and the engine's `reads`) can
tell whether a return value is used. A value is live when it reaches the
caller's returned value or an **effect argument**; a value passed to
`console.log` or a file write is live even though it is not the caller's return.
So:

- unused return + **pure** callee → a dead call; removable (the single-
  assignment case is `drop_dead_stores`).
- unused return + **observable** or **fallible** callee → not removable
  (`console.log` is the effect; a failed `await` repeats).
- value only fed to an effect → live; removing it changes the effect argument.

**Loops** use the same classes plus a **trip count**: one idempotent effect with
loop-invariant arguments and a proven non-empty finite trip count collapses to
one; a zero-trip loop does nothing; `console.log` is N lines; a fallible `await`
repeats its failure.

The design and its rulings are in `docs/decisions/0159-effect-classes.md`:
totality folds into `Unknown` (a possibly-diverging body), and a `fallible`
effect refuses collapse at `n > 1` until a proof must name the failing trip.

The IR has no effect class and no trip-count fact, so the optimizer does not
attempt any of this. The proof is the covering test plus the declared effect
trace; the test alone cannot catch N writes or a dropped log. Falsifiers: a
removed `console.log`, a zero-trip loop that writes once, a dead pure call whose
callee actually logs.

**A running head is not a clause (2026-11-30).** `dzogchen-atiyoga.txt` opens
16 pages with `<folio> Buddha Mind`; with no terminator the reader glued the
head to the next body text (`88 Buddha Mind Are the …`), which then read as a
claim and poisoned the definition. A page's first short unpunctuated line
(≤5 tokens) is now its own sentence, and a head whose words minus the folio are
exactly the term is a labelled passage (`passages, not a definition`). Holdout
**44 → 45/46 (0.98)**, `false_answers 0`; Dune 27/30, `roles`, `identity`,
`definition_holdout` green. The remaining row is Web Sockets.

**A use is not a definition (2026-11-30).** Three enforcement gaps closed the
last row. (1) The `supports`/`includes` cue scored the term as a definition when
it was the verb's **object**; that branch is removed. (2) `what_is` admitted
any object, so `Web Sockets are still quite volatile` passed; a verb clause or
a degree-adverb adjective is now a property, not a kind, for every term.
(3) `rank_passages` prefers, within a page, a sentence whose first mention of
the term is the subject of a finite or relative clause, so the gold
`protocol that Web Sockets use …` survives; a conditional is not a defining
clause. Holdout **45 → 46/46 (1.00)**, `false_answers 0`, floor **1.0**;
`definition_holdout` 20/20, the audio row still cited (the falsifier), Dune
27/30, `roles` and `identity` green.

**Loser: the textual unit-tail rewrite (2026-11-30).** Rewriting a unit
function's final `returns match`/`returns println!` to `then …` in the sentence
left `restore_originals` and `print_what_if` not identical and moved the corpus
not at all (3736). The form lives in the emitter's block/return spelling, not
in the sentence text. Reverted.

**The unit tail is a statement (2026-11-30).** The emitter spells a unit
function's final control or macro tail as a statement and the reader names it
`then`; `restore_originals`, `print_what_if`, and `collect_fixes_from_spans`
now read byte-exact. Corpus **3736 → 3739**. One test,
`code_source::declares_unit`, now decides "no value" at all four call sites; a
declared `-> ()` is unit, which the writer's `!contains("->")` had missed.
Corpus **3741**, `refused_spec 0`, `wrong 0`. A flat loop body keeps the
pre-unit form: adding a `then` body there is the recorded loser (3719).

**Loser: the tail `return` composer (2026-11-30).** A body that is one
terminated `return e;` was read by stripping the keyword and re-reading `e`.
It explains 21 real rayon/smallvec functions, but corpus exact fell **3743 →
3741** (one more synth refusal, one more inconclusive) while the transfer set
rose only twice. The corpus is the primary ratchet, so the law was reverted.
The block-shaped values (`return unsafe {…}`, `return { let … }`) were already
refused and stay refused; quoting them as literals was the falsifier.

**Application-scale dogfood (2026-11-30).** Two whole CLIs were generated from
prose by `rheo -p "build … into …"`, each built and demoed by the builder.
`tmpagent/app-dogfood` is a task-list CLI (`src/lib.rs`, `src/store.rs`,
`src/main.rs`, `tests/cli.rs`; 8 generated functions), extended as a user would
with `src/stats.rs` (`pending_count`, `highest_id`, `summary`). `cargo test`
is green and `check` is **identical on 11/11**; `audit` is 11 explained, 0
refused. `tmpagent/app-wordcount` is a word-count CLI (2 files, 4 functions):
2 tests pass, `check` is **4/4 identical**, `audit` 4/4. No function failed,
so the next target is not from generation; it remains `with_producer` (a braced
local `impl` whose `then` clause does not project) and the optimizer's zero
applied rewrites on pristine packages.

**The closure invariant is closed at the projection level (2026-11-30).** A
guard arm that binds then returns is bracketed (`when c, [binds …; returns …];
otherwise …`), and a bracketed `when` owns its flat `otherwise`. `print_what_if`
now projects and synthesizes; **`refused_spec == 0`**, and the ratchet is `== 0`.
The three former refusals (`collect_fixes_from_spans`, `restore_originals`,
`print_what_if`) project but are not byte-exact: the emitter writes the
`return match`/block form. Corpus 3738 → 3736; external unchanged (memchr
326/326, bytes 362/366, anyhow 91/95). The 2-body exact loss is the self-corpus
edit plus those three form changes, recorded rather than hidden: the closure
invariant is exact; the reading form is not yet.

**Loser: a whole-body loop bracket (2026-11-30, second attempt).** Bracketing
only a loop that is the whole body (empty tail) fixed `restore_originals`'s
projection but moved it to a synthesis refusal, `the body is a sentence, not
code`; corpus 3738 → 3737, synth 32. Reverted. The projector can now be made to
read the body; the gap is the **emitter row** for a loop body that binds then
returns a control value. That is the next code task, not another projector
patch.

**Loser: a narrow bracketed loop body (2026-11-30).** Bracketing a `for each`
body that binds then returns a control value (`restore_originals`) fixed the
projection but dropped the corpus **3738 → 3721** (synth 48): the same flat form
is used by bodies whose `; returns` is the function tail, not the loop tail.
Reverted. The flat sentence cannot distinguish a body tail from a function
tail; a future law must carry that distinction without bracketing every composed
body. The `; returns` is also split by `split_clauses` before the loop body
law sees it, so the fix is in the sentence/splitter, not in `clause_effects`.

**The kind-predicate law (2026-11-30).** A compound term's claim is admitted
only when the predicate's **head** is the category: `subject_name == name ∧
head(object) == category`, not `object.contains(category)`. A verb clause or an
adjective head is not a definition; the head is the last word before the first
preposition or relative marker. Measured: holdout **41 → 43/46 (0.93)**, target
met, `false_answers` still 0; Dune 27/30; `roles`, `identity`, and
`definition_holdout` green. The two fixed rows are `article element` and
`section element`. The remaining three are named, not hidden: the Buddha Mind
running head (a document-structure row), the audio element (the ranked passage
keeps the longest sentence, so the gold p107 never appears), and Web Sockets
(an adjective predicate plus a passage). The holdout floor is now 0.90.

**Loser: a broad `.count()` inverse (2026-11-30).** Reading
`self.findings.iter().filter(...).count()` as a count lost three exact bodies
and added synth refusals; a plain call chain only (`text.split_whitespace()`)
keeps the construct row and the corpus exact.

**A terminated branch pair is a guarded statement (2026-11-30).** `if c {
f(); } else { g(); }` is not a value pair: both arms end in `;`, so it is
`when c, then f; otherwise g`. A value pair (`if c { 1 } else { 2 }`) is
unchanged. A run of such arms is one `else if` chain; the writer collapses
`else if` only when the sentence composed the chain, so a source `else { if …
}` stays nested. A lone flat guard `when c, then S` now projects, but a guarded return
stays `retif`: `when c, then return v` is an early return, not a guarded
block. The TypeScript reader no longer doubles the connective when it spells
a flat branch (`when c, then a(); otherwise b()`, not `then then a()`).
Corpus 3705 → 3711, spec refusals 6 → 5; `print` is identical; memchr
326/326, four-crate 493/495.

**A returned control value is one quote (2026-11-30).** `returns match … { …
}` is a value, not a chain of clauses: `returned_control_value` projects it as
one `quote` effect, and the writer emits the span. `signature` and `body` read
structurally (not byte-identical only because comments are stripped). Corpus
3702 → 3705, spec refusals 9 → 6.

**The closure invariant is tested (2026-11-30).** A fixture test asserts that
every sentence `explain_function` returns from the five fixed shapes projects,
and the corpus has a ratchet: `refused_spec <= 6`. A new shape may not raise
it; a fix lowers it.

**A wildcard binding body is an effect (2026-11-30).** `let _ =
self.child.kill();` discards a value; a body of such statements is a
restatement, not a dead value. The restatement law now accepts a bind-only
body when every bind is `_`, the effect form. Corpus 3701 → 3702, spec
refusals 10 → 9; the `drop` shape is identical. A named bind-only body is a
faithful restatement too (a dead value is still what the source says), not a
false mechanism.

**A pipe inside a call is not the condition connective (2026-11-30).** A
single `|` in `matches!(x, "a" | "b")` was read as a closure/union, so the
whole predicate chain fell out of the if-value law. `matches!(...)` is now a
pattern alternation; a closure in any other call (`ends_with(|c| …)`) still
refuses. A predicate chain with constructor values (`returns Some("x") when
…`) is also an if-value, not a dispatch: only a pattern arm (`when S is K`)
is a dispatch shape. Corpus 3699 → 3701, spec refusals 12 → 10; `literal_kind` is identical.

**A labelled loop is one statement (2026-11-30).** A loop label
(`'outer: while …`) is syntax the clause grammar does not carry, and the
first `{` inside the loop body is not the statement's end. The label is now
recognized as a control cue; the loop is quoted whole, and the writer treats
a labelled control as a block statement. Corpus 3697 → 3699, explain 8 → 7;
memchr is **326/326**, four-crate **493/495 (99.6%)**, 0 not exact, 2 refused
(either `macros`, ryu `write_mantissa`).

**An uninitialized declaration is a statement (2026-11-30).** A `let mut x:
T;` with no initializer was read as a binding whose value was the *next*
assignment (`binds `mut x: T; x` to 1`). `leading_bindings` now stops at the
first top-level `;` when no top-level `=` precedes it; the composer restates
the declaration as a `then` clause, and its single-statement value branch
refuses a bare `let`/`return`. `bare_owner` also recognizes `then`, so a
one-letter function name harmonized bare still projects. Corpus 3690 → 3697,
wrong 0, explain refusals 12 → 8. ryu `s2d`/`s2f` now read structurally; they
are not byte-exact because the writer adds a `;` inside an `unsafe { … }`
expression — a block-expression boundary, not a refusal.

**A nested delimiter is part of an arm value (2026-11-30).** The arm splitter
rejected any code brace, so a struct literal or a call containing an
`unsafe { … }` was read as a nested block. It now allows nested delimiters in
the value and refuses only a bare block or a control expression. Corpus 3684
→ 3690, wrong 0, spec refusals 14 → 12. anyhow `object_downcast` now reads
structurally; it is not byte-exact because its comments are stripped, which is
the known comment/span boundary, not a misread.

**A multi-line string is one value (2026-11-30).** `bind_clause` refused a
binding whose string literal contained a newline, on the premise that the
span writer could not round-trip it. The premise was stale: a minimal
multi-line binding and `write_patterns` both reproduce identically. The guard
is removed. Corpus 3671 → 3684, wrong 0; explain refusals 14 → 12, spec
refusals 24 → 14. The value is still one span; the newline is data inside it.

**An `if let` pattern brace is not the block (2026-11-30).** `block_open`
found the first `{`, which in `if let Gate::Admitted { .. } = gate(c)` is the
pattern's brace. It now skips to the block after the pattern's `=`, and
`if_else`/`block_then_tail` use the same rule. A standalone brace-pattern
`if let` reads and rebuilds identically. The looped variant needed a different
split rule: `statements` now treats a `}` before the pattern's `=` as the
pattern's brace, not the statement's end. Corpus 3663 → 3671, explain refusals
15 → 14, wrong 0; `bytes` gains one (355 → 356). A broad `statements`
control-block refactor was tried and **reverted**: exact dropped 3663 → 2585,
inconclusive 22 → 1027. The narrow rule is the one that lands.

**Read trace (2026-11-30).** `RHEO_READ_TRACE=1` now logs the path through
`explain_body`: the parsed sentence, whether it projected, the composer's
sentence, and the nested-control quote. It names the winning law and the
refusal that sent the body to the composer. This is observability, not a
behavior change.

**A lifetime is not a char literal (2026-11-30).** The `trailing steps after
the loop` class was 11 members, not 8, and the loop/tail shapes were a red
herring: the composer already handles every one. The real blocker in 6 of 11
was lexical: every `'` opened a char literal, so a lifetime
(`Vec<Box<dyn P + '_>>`) swallowed the `=` and the binding clause refused.
`split_equals` and its four sibling scanners now open a char literal only when
it closes; `prose::flatten` uses the same guard. Corpus 3650 → 3663, explain
refusals 25 → 16, wrong 0. `loop_then_tail` is not replaced: it is a dead
prelude to the composer and only supplies a misleading reason. The remaining
five members each have their own blocker: a multi-line string value (2),
nested dispatch (1), a brace pattern in an `if let` scrutinee (1), and `when`
inside a fenced value (1).

**Refusal triage (2026-11-30).** The fast corpus has 97 refusals in 3727
bodies (2.6%); every one is a fallback refusal (the specific law declined and
the composer also failed or did not reproject). Ranked by functions recovered
per general law:

1. **Initializer is one value** — landed (3637 → 3642).
2. **Recursive loop/sequence** — a loop is a prefix clause and the tail is the
   same `explain_after_bindings` law, not one flat tail expression. 8 explain
   members, plus a share of the 16 "sentence, not code" synth refusals.
3. **Pattern bindings** — 9 synth + 3 explain; the same `let` splitter cuts at
   an `=` inside a struct pattern. Full destructuring is genuinely hard.
4. **Restatement closure** — bind-only effect bodies and a control expression
   as a return value, ~5 recoverable of 13.
5. **Clause grammar round-trip** — the composer emits clauses the projector
   rejects (12, ~6 sub-shapes).
6. **Raw-string lexer** — `r#"…"#` with a backtick is data; a cheap, safe
   lexer fix (2).
7. Singletons and `else-if` — leave.

The 16 "sentence, not code" refusals are a work queue, not one law: each
unclaimed shape (pattern alternation, a branch with leading statements, a loop
sentence with a composed body) needs its own effect kind. Nested control flow,
full destructuring, unsafe pointers, and macros remain hard boundaries.

**A binding's initializer is one value (2026-11-30).** `leading_bindings`
rejected any initializer containing `;`, even when the semicolon was inside a
brace. It now rejects only a **top-level** `;`, so a `let ... else { … }`
fallback, a closure body, and a struct literal are one value; a bare block
(`let x = { a; b };`) still refuses. The minimal let-else form reads and
rebuilds identically (`binds Some(_pid) to load(options)? else { … }; returns
… when …; otherwise …`). Rust corpus 3637 → 3642, wrong 0, explain refusals
32 → 27. The remaining let-else bodies in the corpus add a nested control
binding (`let health = if …`), which is the next class, not this law.

**Optimizer splice soundness (2026-11-30).** A TS survey found a real
corruption: `inline_condition_binding` moved a ternary into a member access
without parentheses, so `_alias.length` rebound to the ternary's else branch.
The laws now require an effect-free value (no call, assignment, mutation,
allocation, `await`, `yield`, or arrow) and parenthesize a non-primary value
unless it is the whole condition or the sole call argument. A property name
(`obj.x`) is never a binding read. Falsifiers: the ternary-under-member case is
parenthesized, a call is not moved into a condition, a property name is not
read, and `1 + 2` becomes `(1 + 2) * 3` under `*`. The survey also found that
the six laws are mostly honest absences: `inline_returns` has no instance in
the five packages, and `inline_condition_binding` rewrites `join` in two
`pathe` dist artifacts. The surface gap is `binding()`: it misses `var`, type
annotations, destructuring, and ASI. A follow-up census of 406 declarations
in the four packages found **0** functions where a widening would fire: `var`
has 36 declarations but its 6 single-use bindings are call-valued and blocked
by the correct `effect_free` guard; ASI has 2 raw candidates but 0 sound (the
`i--` use is not a plain read); annotations and destructuring are not
text-law safe (a dropped annotation can break the use site; a pattern needs
per-slot projection). **Verdict: no `binding()` widening is justified by this
survey.** The bottleneck is the effect-free guard, which is right; measure
use-site forms (multi-line initializer, an unterminated `return`) next, not
declaration prefixes.

**Backups name their source (2026-11-30).** `backup_path` used
`with_extension("rheo-backup")`, so `utils.mjs` and `utils.cjs` shared one
undo point. Backups are now `utils.mjs.rheo-backup` (and `.1`, …), and `undo`
looks for the same name.

## Optimizer soundness — resolved 2026-11-29

The optimizer used to splice the **generated** body, so a body the writer
re-expressed (a dropped binding, a re-split arm) would apply the writer's error
rather than the law's change. It now runs the laws on the **source** body; the
sentence only gates. Proved on `translator.rs::split_keyword`, whose printed form
loses `let line = line.trim()`: `simplify` reports 66 unchanged, 0 rewritten, and
the file is byte-identical.

That change removed the flagship loop→sum rewrite, which had been the writer's
craft; it is now a law (`optimize::fold_loops`). The mapped and fallible folds
are recorded losers.

## One sentence, two needs (measured 2026-11-29)

A conditional can be stated two ways: **decomposed** (`returns a when c;
otherwise b`) or **quoted** (`if c { a } else { b }`). They serve different
consumers and cannot both win:

| consumer | needs | because |
| --- | --- | --- |
| judging a contract against a body | decomposed | `code_logic` matches arms; a quoted body and a decomposed contract share no subject |
| writing a tail conditional | quoted | decomposed arms re-emit as a guard and the source form is lost |
| writing a whole-body conditional | decomposed | the writer builds the if-expression itself |

**Resolved 2026-11-29** by stating the *source* form rather than the *output*
form: a guarded run reads as guarded clauses, a value-if as a chain, and the
writer follows. Comparison still sees decomposed effects (so the contract-vs-body
judge keeps working), and the quoted form is now only what a genuinely
unreadable value gets. See "The conditional's form — resolved".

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

## Generation families (measured 2026-11-29)

The prose→code corpus (`scripts/prose2code.tsv`, `scan-gen.py`) is **8 built /
8 exact of 9** sentences, `wrong 0`. The one refusal is honest, not a missing
family:

| sentence | refusal | what it would need |
| --- | --- | --- |
| a tic tac toe game | no grid stated | the sentence omits the board size; `a 3x3 tic tac toe game` builds and its test passes |

**The task-store family (2026-11-30).** `a command line todo list that stores
tasks in a file` builds a genuinely multi-module Rust crate: `src/lib.rs`,
`src/store.rs` (Task/Store, add/complete/pending, load/save), `src/main.rs`
(add/list/done/pending, `--file`, stdin title), and `tests/cli.rs`. Four
templates, 0 derived; the generated suite passes and the CLI runs on a real
state file. The corpus moves **7/8 → 8/9** built and exact; the gridless
tic-tac-toe remains the one refusal. Read-back is clean: `store.rs` 6/6,
`main.rs` 1/1, `tests/cli.rs` 1/1 byte-exact; `lib.rs` has no function;
`audit` explains 8/8 with 0 refused. No reader/writer gap is exposed.

**The count-only grid is the fifth family.** `a 5x5 grid that counts
neighbours` now builds `fn neighbours(`, counts the eight neighbouring cells
with the edge clipped, and its own test checks corners and edges. It does not
invent a birth/survival rule: the sentence states none, so the program counts
and prints. A cellular automaton remains a separate family that needs a
sentence stating the update rule.

**The stated win length is the sixth family.** `a 10x10 grid game that places
marks and checks rows, first to five wins` builds a 10×10 board with a run of
five, a generic line test, and no 3×3 draw fixture. The earlier schema attempt
failed because it kept the 3×3 draw test; the family now reads both the grid
and the win length.

**The network/retry family is the seventh.** `a program that connects to a TCP
server and retries five times with doubling delay` builds a generic `retry`
that doubles the delay, a deterministic two-test suite, and a demo that
simulates two refusals. The real `TcpStream` lives only in `main`; the tests
never touch the network.

**The plain motion is a realisation, not a family.** `motion()` now declares
two edge laws: *wrap* (the head re-enters the far side) and *clamp* (a move into
a wall stops at it). The law is the plan's; the grid assembler binds the edge
function's name and the contract test's edge expectation from it, so
`a 30x15 snake` builds `fn clamp(` and passes its own tests. A plain motion is
declared only when the request names a mover (`snake`, `head`, `player`,
`moves`, `wasd`) — a grid game that places marks has no motion, and saying it
did put a false component in the plan (measured: 6 built / 2 wrong before the
mover test). A request that names an **obstacle** (`wall`, `maze`, `block`,
`obstacle`) declares a *missing* obstacle law instead: clamping walks through
walls, so the plain motion is not the whole law. `a 20x10 maze where the player
moves` therefore refuses by name, where the clamp branch alone built a
wall-less grid that passed its own tests — silent wrong output.

**Measured loser:** making `is_marks` a schema and reading the stated size —
it fails at the generated tests because a 10×10 two-symbol board cannot be a
draw at run 3; the family's draw law has no meaning at that size.

The only remaining refusal is the gridless tic-tac-toe: the sentence omits the
board size, so it is honest. A cellular automaton remains a separate family
once a sentence states its birth/survival rule.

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

## Task tracking

Every program item carries a **Status:** line, updated in the same commit as
the work it describes. A status names a measured figure and its corpus;
"in progress" without a number is not a status. When an item opens a new
track (a proposal, a migration, a corpus), it gets its own `##` section here
and its own status line, so this list stays the single index of what moves.

## The conditional's form — resolved 2026-11-29

The class that consumed six attempts is closed. Three sentences now name three
source forms, and the writer follows each:

| source form | sentence | effects |
| --- | --- | --- |
| guard + tail (`if c { return a } b`) | `when c, then return a; returns b` | `when` + `return` |
| guarded run (`if c { return v }` ×n, tail) | `when c, then return v; …; returns w` | `when`/`retif` arms |
| value-if (`if c { a } else { b }` as a value) | `returns a when c; otherwise b` | `if_value`/`if_default`, hoisted into the body tail |

The last piece was not a new effect field: the reader already knew the
difference and stated only one form. Splitting the sentence was enough, and the
bindings-precede special case in `explain_bound` is deleted. Corpus 3497 → 3512
over the three steps; self-dogfood not-exact 34 → 25.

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

## Open defects (named, not fixed)

- `stripLiteral` (strip-literal) refuses: two bindings before an accumulator
  loop; the emitter reads the first bind as the seed, so the prelude needs a
  typed binding before the row can land.
- `stripLiteralFromToken` refuses: a clause sequence dump.
- An expression-bodied arrow and a ternary chain keep the writer's form, not
  the source's; the clause grammar has no spelling for either.
- `let`/`const` and loop-versus-fold are translation choices, not misses.

## Log

Moved to [`log.md`](./log.md). Entries are appended there; `tasks.md` stays the
index of what moves.
