# 2026-12-02 — Design review: is the clause string the right intermediate?

## Question

Should the flat clause sentence stay in the answer path (`source → sentence
→ IR → body`), or become a projection of the IR (`source → IR`, with
`IR → sentence` and `IR → body` as two views)?

## Evidence (this session)

- **Twenty spelling fixes** landed in readers/projectors: docstring prefix,
  comment inside a header, comment inside an expression, `elif` lookahead, tuple
  value, `match` clause, `async` keyword, quote-vs-lifetime, annotated place,
  filter binder, arm site. Every one was a token the sentence lost or could not
  carry.
- **Five placement laws failed and were reverted** (losers 11–15, decisions
  0173/0174): line split, `Noted` merge, mid-block `returns`, bracket widening,
  arm marker. Each tried to recover *structure* from the text; each cost corpus
  bodies.
- **A canonical tier was added twice** (0172 for Python, then its projection to
  Rust) to hide spellings the sentence cannot distinguish (`elif`/`else if`, a
  redundant turbofish).
- **The IR already holds what the string drops**: `Stmt::When { then: Vec<Stmt> }`,
  `Block { stmts, tail }`, `Stmt::Loop { completion }`, `Stmt::Try` arms. The
  writer's shape rules (`bracket_guard_body`'s call sites) exist to guess
  structure the IR has and the sentence lost.
- **The inference probe** (`log.md`, 2026-12-02): two documents that contradict
  give `unknown: no attested event kind for contradict (coverage 2/2)`; one
  document's claim is cited with its span. Attribution works; composition does
  not, and the missing link is a *vocabulary* row, not the string.
- **The optimizer** is the only proof-before-action path; a subagent found it
  inlining into a string literal, and a `code_mask` guard now refuses it. That
  is the model: a law that refuses, not a test that legalises.

## Constraints

- `explain`'s sentence is the user-facing contract; it cannot be deleted.
- Corpus `4303 / 0 / 0 / 0`; clean gate `4165 / 0`; one grammar, thin adapters.
- No LLM in the answer path; every claim keeps its span.

## Voices

### Carmack

The string is a second representation with one consumer: `explain`. It is also
the *input* the IR is parsed from, so every parse loss becomes a writer patch.
That is the load-bearing cost, and it is measurable: count the log entries that
exist only to compensate for a token the string dropped. If it is most of them,
the smallest shipping move is not a rewrite — it is to add `IR → sentence` and
compare it with `source → sentence` over the corpus. Equal means the string can
leave the answer path and the per-shape writer rules (`bracket_guard_body`'s
sites) can be deleted. Not equal means the IR is missing tokens, and the diff
names them better than any guess.

### Hiley

The whole is the complex: spans, intervals, provenance together. The sentence
is a shadow manifold of that whole, and a shadow may not *replace* the relation
it displays. The current flow replaces the relation with a string and then
reconstructs it, so two projections are made where one suffices, and the loss is
structural: an arm's extent, a block's tail, a binder's name. The motto already
says it — one complex, two projections — and the code violates it: the sentence
is not a projection, it is a second source of truth. Invert the flow and the
class of failures disappears, not just the instances.

### Data

Two claims must be separated. (1) "The string costs structure" is checkable: the
log's placement losers are the evidence, and the regeneration test is the
falsifier. (2) "The engine cannot infer" is a *different* gap: the probe shows
attribution without composition, and the missing link is the vocabulary
(`contradict` is not an attested event kind). If the design review conflates
them it will fix the wrong layer. Also: a sentence regenerated from the IR is
only equivalent for the corpus; outside it, the string is still the contract the
user reads, so the projection must be *total* on the shapes the IR admits, and
must refuse by name on the rest.

## Dialectic

All three agree the sentence does two jobs. Carmack wants the smallest
measurement (regeneration), Hiley wants the inversion as the law, Data insists
the two gaps stay separate. The settling experiment is Carmack's, and its result
decides Hiley's claim: if the corpus regenerates exactly, the inversion is
lawful; if not, the missing tokens are the design work.

## Critique

What all three underrate: the *prose* path has no adapter. Code→IR is a parse
of a known grammar; prose→IR is a lexical translation with a closed vocabulary,
which is why the probe abstains. Inverting the flow fixes code reading and
writing; it does not give prose composition. The second design question is
therefore: does the translator emit *clauses* (spans + relations) that the same
IR can hold, or does it emit a sentence? Today it emits a sentence — the same
two-job defect at the translator boundary.

## Decision

**Measure the projection before any refactor.** Build `IR → sentence` for the
bodies the corpus already reads and compare it with `source → sentence` over
`4303` bodies and the 8 Python packages. Accept the inversion only if the
comparison is exact for every body; otherwise record the tokens the IR lacks
(the diff names them) and add those tokens to the IR, not to the string grammar.


## Result (measured, this turn)

`crates/rheo-rust/examples/ir_coverage.rs` renders every corpus body the IR holds
back to its sentence and compares:

```text
bodies 5546 · read 5546 · projected 5543 · block 5327   (96.1% of projected)
sentence projection: equal 3568 · differ 1654 · unrepresentable 105
```

The 1654 differences are **conventions, not structure**. The first-divergence
classes:

| class | count | example |
|---|---:|---|
| a bare `_` binder is written unfenced by the reader, fenced by the projection | ~227 | `binds _ to …` vs `binds `_` to …` |
| a value return is joined with `and returns` | 12+ | `…` and returns `x`` vs `…`; returns `x`` |
| a value containing a backtick takes a double fence in the reader | 9 | `` `` PATTERN `` `` vs `` `PATTERN` `` |
| a flat arm's mutation carries `then` in the reader | 7 | `when c, then sets …` vs `when c, sets …` — **the reader is right** |
| a multi-line quoted span is joined with `
` by the reader | 7 | `…("sort ")
|| line…` vs `… || line…` |

So the IR is **96.1% total** over the read corpus, and the sentence is a lawful
projection for 67% of what the IR holds on the first pass. The remaining third
is the reader's own spelling, not a token the IR lacks — which is the opposite of
the review's hypothesis and a better outcome: it means the inversion does not
need new IR relations, it needs one spelling module.


## Inventory of the conventions (agent report, this turn)

| convention | reader sites | projection | class |
|---|---|---|---|
| bare `_` / one-letter span | `code_prose.rs:90` (`harmonize`) + `prose.rs:98-104` | `sentence.rs` fence only | **closed**: the projection now calls `harmonize`, **equal 3568 → 3906 (+338)** |
| flat arm's `then` | ts:523-531, 695-700; rust:2398-2402, 2810-2816 | `sentence.rs:144` | **closed**: the projection omitted a marker the parser needs. `when c, sets x to v` names no mechanism (`then` selects the clause law), so the reader's 6 sites were right and the projection was wrong. **equal 4167 → 4329 (+162)**, corpus 4318 → 4321. The inventory's “one `guard(c, clause)` emitter” was falsified by measurement. |
| `and returns` vs `; returns` | `code_prose.rs:682-685`, 600-603 | `sentence.rs:258` | **not spelling**: the conjunction selects the parse law (`spec.rs:3661/3677`: `bind_return` vs the sequence), so unifying it is a decision |
| a value containing a backtick | `code_prose.rs:230` (`restore_raw` widened to a fixed double) | `sentence.rs` fence | **closed**: the widening now calls `fence(&content)`; `equal 4132 -> 4167` |
| a multi-line span | py:1184; ts:2612-2618, 2261-2268; rust:829 | `sequence.rs` flattens at 9 sites | **not spelling**: the IR has no line-break channel; a flatten can emit invalid source |

After the `harmonize` fix: **equal 3906 · differ 1317 · unrepresentable 105** (of 5328
blocks). After the `then` and fence fixes: **equal 4329 · differ 898 · unrepresentable 105**, and
the stronger law (`projection re-read: ok 5204 · lost 23`) names 23 Block shapes the sentence
cannot read back — the next inventory. The remaining top classes are exactly the four design items above, and
nothing else is above 6.

## Revised decision

Adopt the projection as the *direction*, but the first work item is not the flow:
extract the clause vocabulary's spelling (fence policy, a bare `_`, the `and`/`;`
conjunction, a flat arm's `then`) into one module used by both the reader and
`sentence::of_block`. With that shared, the comparison is the falsifier for every
future spelling change, and the writers' per-shape rules can be deleted one at a
time as the IR proves it carries them.

## Tasks

- [ ] `sentence_from_spec(spec)` — the projection, one function, no new law
- [ ] compare with `explain`'s sentence over the corpus; record the diff classes
- [ ] if exact: move the writers to consume the IR and make the sentence a view;
      delete the per-site shape rules (`bracket_guard_body`'s two sites first)
- [ ] if not exact: add the named tokens to the IR (arm extent, block tail,
      binder) and re-run the comparison
- [ ] keep the inference gap separate: a `contradict` relation over two claims
      with spans is a vocabulary row plus a query law, not this refactor

## Falsifier

The projection differs from the reader's sentence on a body the corpus already
calls exact — that body's sentence carries a token the IR cannot reproduce, and
the inversion would be a silent loss. Or: the projection is exact on the corpus
but a writer still needs a per-shape rule, which means the shape was never in
the sentence to begin with.

## Sources

`log.md` (losers 11–15, the probe, the spelling laws);
`docs/decisions/0172-canonical-spelling.md`, `0173-guard-run.md`,
`0174-arm-extent.md`, `0175-arm-extent-ir.md`;
`crates/rheo-reason/src/{spec,synth_body,block}.rs` (the IR);
`crates/rheo-rust/src/code_prose.rs` (the site rules);
`docs/brainstorming/2026-12-02-what-is-inference.md`.
