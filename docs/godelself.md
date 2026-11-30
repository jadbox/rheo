# Self-improvement: the Gödel probe

rheo may rewrite code only when it can check the rewrite. This is the
Gödel-machine discipline reduced to proofs the repository can actually run: a
candidate is accepted only when its **shadow** (the sentence it projects to)
and its **tests** survive.

```
propose  ->  prove  ->  accept or revert + record the loser
```

Never rewrite the source tree in place. Work on a copy.

## The five proofs

A rewrite is accepted only when all five hold:

1. **Spec equality.** The mechanism before and after is the same: filter,
   map, reduce, compute, quote, dispatch, first-match. Bindings and frames may
   disappear; the claim may not. This is `certify_mechanism` in
   `crates/rheo-reason/src/spec.rs`.
2. **Covering test.** The crate has a test that names the function. Coverage is
   the dominant filter, not the recognizer.
3. **Compiler.** `rustc` or `tsc` accepts the result.
4. **Corpus does not fall.** `./scripts/check.sh corpus` keeps `exact` at or
   above the previous count.
5. **`wrong == 0`.** A changed meaning is never acceptable, even if tests pass.

If any proof fails, revert and record the loser in `tasks.md`, not `log.md`
alone.

## Proposal: the optimizer

The optimizer rewrites the **source text** with a line splice, so comments and
layout survive; it never re-emits the printed body.

```bash
mkdir -p /tmp/opencode/self-rewrite
cp -r ~/.cargo/registry/src/index.crates.io-*/base64-0.22.1 \
      /tmp/opencode/self-rewrite/base64
cd /home/jdunlap/github/jadbox/implicate_order/rheo-llm
./target/debug/rheo ask "simplify /tmp/opencode/self-rewrite/base64/src"
```

The six laws are `inline_returns`, `inline_condition_binding`,
`inline_call_argument`, `inline_sole_field`, `drop_dead_stores`, and
`fold_loops`. The report prints `rewritten`, `unchanged`, `no test`, and
`refused` per file.

Inspect the rewrite against the original:

```bash
diff -ru --exclude target \
  ~/.cargo/registry/src/index.crates.io-*/base64-0.22.1/src \
  /tmp/opencode/self-rewrite/base64/src
```

Each rewritten file also has a `.rheo-backup` sibling.

## Proof: run the crate, then the corpus

```bash
cd /tmp/opencode/self-rewrite/base64 && cargo test
cd /home/jdunlap/github/jadbox/implicate_order/rheo-llm
./scripts/check.sh corpus
```

A rewrite is a **form** change, not a meaning change. For a function that the
corpus does not cover, read it back explicitly:

```bash
./target/debug/rheo ask "check write in /tmp/opencode/self-rewrite/base64/src/write/encoder.rs"
```

`identical` is the strongest result; a structural read is the honest floor.

## Proposal: the request door

The same certificate governs generation. A request is written only after the
emitted body reads back to the requested mechanism.

```bash
./target/debug/rheo -p \
  'add a function named total that adds up the values' \
  --root tmpagent/rheo-request-demo
```

Rules the door enforces:

- a declared signature types a value body; an expression collection without
  one refuses;
- the source must compile (`rustc` for `.rs`, `tsc` for `.ts`);
- an existing file is never overwritten;
- a natural phrase goes through the translator; an unmapped mechanism refuses
  by name.

A TypeScript request is detected by "TypeScript function" and written as
`src/<name>.ts`.

## What the probe measured

| surface | result |
| --- | --- |
| generated Rust demo | 10 functions, tests pass, 10/10 byte-exact |
| generated TS demo | 5 functions, `bun test` 5/5, 5/5 byte-exact |
| `memchr` 2.7.6 copy | 0 rewritten; call sites are `no test` in isolation |
| `base64` 0.22.1 copy | 2 rewritten; suite 217/217 |
| Rust corpus | 3732 exact, `wrong 0` |

The base64 wins are `random_engine` (inline `random_config(rng)`) and `write`
(inline `input_complete_chunks_len` into `cmp::min`). The second exposed a real
law bug: `effect_free` refused every call, so the binding could never inline.
The law now allows a call value when the next call’s callee is a path and every
other argument is pure; a call in another argument still keeps the binding.

## Boundaries

- A rewrite without a covering test is reported `no test`, not applied.
- The self-corpus is self-referential: editing `rheo-reason` changes the count.
  Compare against a committed baseline, not across source edits.
- A derived row (the average guard) may synthesize but has no reader inverse
  yet, so the certificate refuses it by name.
- An action request (`starts the count when …`) refuses: the derived boolean is
  not the action.
- A first-match is now one neutral clause (`returns the first value in values
  when value < 0, or None when there is none`); Rust spells `.find`, TypeScript
  spells `.find`. The index row is the same seam (`.position` / `.findIndex`,
  with a stated `-1` empty value). A new language supplies the two spellings,
  not a new clause.
- A filter's closure form is part of the claim: `|&x| x > 0` is the predicate
  clause, `|x| *x > 0` the threshold. If the sentence loses the binding, the
  rebuild changes the form; the reader now keeps it.

## The rule

**Propose broadly; accept only what the shadow and the suite prove.** A deleted
or rejected rewrite is evidence, not a failure. Keep it.
