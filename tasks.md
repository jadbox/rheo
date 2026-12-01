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

## Where the fragment stands (measured 2026-11-30)

| surface | figure | note |
| --- | --- | --- |
| Authored TS (authored corpus) | 63/63 exact · 63 token-equal · 0 refused | `scripts/scan-ts.py` |
| Published TS (local packages) | 233/233 exact · 233 token-equal · 0 not exact · 0 refused | `scripts/scan-published-ts.sh`; 32 files hash-locked, 14 packages. The old 421/455 corpus is retired |
| Rust corpus | **4002 fast · wrong 0 · refused_spec 0 · refused_explain 0 · lossy 0** (full in the gate) | `RHEO_REQUIRE_INPUTS=1` |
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

**A background subagent closed the map class (2026-11-30).** `spec_rust`
read only `Vec<T>` and the first `)` of the signature, so `premise_keys`
(BTreeSet), `names`/`default_kinds` (no named parameter), and `outcome_label`
(method receiver) refused. Now the element comes from `Vec`, `BTreeSet`,
`HashSet`, or `VecDeque` (the container is the signature's, `.collect()`
infers it); the parameter list balances `<>`/`[]`/`()`, skips a `self`
receiver, and allows none; and the closure pattern is read back from the
sentence's quoted span, so `|&premise|` destructures as the source did.
Corpus 3993 → **4002**, `refused_synth` 25 → 21. The pattern recovery is a
workaround for `map_clause`'s `ident` dropping the `&`; threading the pattern
through the effect would touch the TypeScript emitter too, so it is recorded
rather than rushed.

**Dogfood, latest (2026-11-30).**

Rust `tmpagent/invoice-cli` (4 functions, 4 tests): `audit` 4/4 explained,
`check` 4/4 identical; `optimize` rewrites `subtotal` (a guarded projected
fold → `filter.map.sum`) and `first_large` (a search with a parameter threshold
→ `.iter().find(…)`); the crate is green after the rewrite and both read back
identical.

TypeScript `tmpagent/inbox` (4 hand-written shapes + 3 generated from prose):
`tsc` 0, **7/7 identical**, 0 refused. Two gaps it found are fixed:

- **a type import already imports the name.** A file with
  `import type { Entry } from "./model"` and a generated `import { Entry }`
  failed as a duplicate identifier; `without_duplicate_imports` now dedupes by
  (module, name), with or without `type`, and keeps a mixed import's missing
  names only.
- **a type is imported as a type.** A name used only in the signature now
  emits `import type { X } from "…"`, so a project with
  `verbatimModuleSyntax` compiles (it previously failed with TS1484). A name
  the body uses stays a value import. Verified with
  `tsc --verbatimModuleSyntax` on a generated `cheap(expenses: Expense[])`.
- **a comparison phrase is its operator.** `x is at least n` now normalizes to
  `x >= n` in a request clause (`code_phrase::comparatives`, a declared phrase
  table: at least/at most/more than/fewer than/greater than or equal/less than
  or equal/equal to), so the natural phrasing generates the same filter as the
  operator form.

Rust `tmpagent/router` (a `match` whose arm is a nested `match`): explained as
the restated match the nested-arm law produces, `check` identical, crate test
green.

Still outside the request grammar: `returns the entries whose score is at
least min` (a lookup-shaped sentence, not the declared `keeps each … when …`
clause).

## Current state and the next item (2026-11-30)

Corpus **4002 exact · refused_explain 0 · refused_spec 0 · lossy 0 · differs 0
· inconclusive 0 · wrong 0 · refused_synth 21**. Every body the reader accepts
round-trips; the read direction's last hole (a nested `match` value in an arm)
closed, and four **map** bodies closed with it (a set return, a balanced
parameter list, and the quoted `&` closure pattern). The next work is the
remaining 21 `refused_synth` (dispatch keys, odd quoted bindings — no dominant
law) and the external composer counterexamples below. The measured attempts and their
figures are in [`log.md`](./log.md); so are the past statuses, decisions, and
dated dogfood records this file used to carry.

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
2. **Pragmatic register rows — measured (2026-11-30).**
   `crates/rheo-read/tests/prompts_register.rs` holds twelve paraphrased
   lookups over the Dzogchen text: `Can you tell me what X is?`,
   `I'd like to know what X is.`, `According to the text, what is X?` for four
   definitions. First run **9/12**: the three `According to the text, …` rows
   refused. One structural law closed them — a **source adjunct** is a frame
   (`according to` + a determiner + a document noun + a comma), the text the
   reader already holds, not a claim. Now **12/12**, with the falsifier pinned
   (`According to plan, we ship today.` is not a source frame).
3. **Philosophical judgment — the identity half is measured (2026-11-30).**
   `X is A` / `X is not A` for a non-state noun is already the positive/negative
   pair law: the gold now pins `The widget is brass.` / `The widget is not
   brass.` → `no` (citing both sides) and `brass` / `steel` → `yes`;
   **11/11 verdicts, false_answers 0**. The falsifier stands and is recorded as
   a named limitation: a pair whose two uses of one word differ in sense
   (`the crane is tall` / `the crane is not tall`) would be claimed as a
   contradiction, because the law is over the surface predicate. Detecting it
   needs word-sense disambiguation, which the fragment does not have; the
   sentence cites both spans, so the assumption is visible, not hidden.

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

**Polarity — closed.** `does this document contradict itself?` answers `yes`
when the findings exist and `no` when clean, while `is it logical?` keeps its
own polarity (`no` / `yes`). The findings are the same; the label is the
question's. `a_polarity_judgment_is_yes_or_no` pins it.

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
   **Prerequisite:** [`tasks-erg.md`](./tasks-erg.md) — at minimum A1–A4
   (request/envelope), F1–F3 (document slots), C1–C3 (source session, backup,
   diff), and R1–R3 (source edits). Plantools reuses the shared
   `Request`/`Intent` and envelope, the `rheo-code::transform` IR, the
   fragment/document resolver, and the source apply path; it does not use the
   effect catalog. Its Phase 0 is that shared seam.
   **Status:** **not started; gated on [`tasks-erg.md`](./tasks-erg.md).** The
   document is a follow-on design: re-read it when this item is worked, then
   (a) review it against the measured state and `tasks-erg.md`, (b) add a
   `tasks.md` category that tracks it, (c) implement the plan with the usual
   gate. Do not let it displace items 1–2.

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

## Construct path: two real defects found by the notes dogfood (2026-11-30)

Building `tmpagent/notes` (a Rust CLI: a `Note` type, three functions generated
into `src/filter.rs`) found two defects the corpus could not see.

**Fixed — the target is the last ` to <file>`.** `lsp_request` split the prompt
at the last ` to ` and then re-requested only the `head`, so a mechanism
ending in a call (`maps each note in notes to note.title.clone()`) had its
value read as a *file target* and stripped. `titles` refused; now it generates
`notes.iter().map(|note| note.title.clone()).collect()` and the crate compiles.
Regression: `crates/rheo-rust/tests/lsp_request.rs`.

**Fixed — the verifier checks the target's crate.** The plan's `cargo check`
ran in the request root (`.`), not where the file lives, so a construct with a
wrong body into a separate crate printed `verify: cargo check: ok` and wrote
invalid code. `verify_root` now picks the crate that owns the target (the
nearest `Cargo.toml`); the same request now prints `cargo check: 1 error` and
exits 1 instead of writing a broken body. Regression:
`verify_root_tests::a_target_in_another_crate_is_checked_there`.

**Open — a refused verification leaves the edit.** The mutation applies, the
check fails, and the file keeps the bad body (no backup, no revert). The next
fix: apply-then-verify must restore on failure, as `optimize` already does.

**Open — an owned element needs a stated copy form.** `keeps each note in
notes` into `Vec<Note>` (from `&[Note]`) is ambiguous: the iterator yields
`&Note`, so the body needs `.cloned()`, but the sentence states no copy.
Emitting `.cloned()` fabricated a form the reader cannot re-read (the
construct's re-projection refused), so it was reverted. The design is the
third copy form: `keeps each cloned \`x\` in \`xs\` when \`c\`` (beside
`copied`), read back by `slice_transform`; then the emitter may choose it only
when the sentence states it.

## Open defects (named, not fixed)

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
