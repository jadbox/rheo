# 0161 — Probability is a count; a roll is a sample

**Status:** accepted 2026-11-30.

## Question

How should `rheo ask` answer "what is the probability that …" and "roll dice"
without sampling, guessing, or hiding an approximation behind prose?

## Decision

One finite object underlies both: a **space** is one or more independent,
equal-likelihood trials; a trial is a coin or a die with a declared face count.
A **probability** is an exact count of the event over the space; a **roll** is a
sample from that same space, carrying the seed that produced it.

```text
space   = trials { kind: coin | die, sides }^n, possibly mixed
event   = atom | count(predicate, min..=max)
        | not(event) | and(event, event) | or(event, event)
atom    = face(predicate) | sum(predicate) | all-equal
answer  = favorable / total, by exhaustive enumeration
roll    = 1..N uniform samples from SplitMix64(seed), by rejection
```

- The count is `BigRational` from `rheo-math`; `2/6 = 1/3` names its own proof.
- Enumeration is capped at **1,000,000** outcomes. A larger space refuses; it is
  never sampled.
- `one`/`any`/`all` are count ranges (`1..=1`, `1..=n`, `n..=n`); `exactly k`
  and `at least/at most/more than/fewer than k` are the same law. `not`, `and`,
  and `or` compose whole events. A space may mix terms (`1d6 + 1d8`,
  `2d6 and a coin`); its outcome count is the product of its trials.
- A roll prints its seed, and `seed <n>` or `--seed N` reproduces it. The
  output labels the roll `sample, not an observation`. A repeat lives in the
  sentence (`roll 3d6 5 times`, `roll 2x 3d6`), not in a flag.
- A seed assertion is a **session soft fact**: `Seed 42.`, `the seed is 42`, or
  `roll 2d6 with seed 42` becomes the seed for later rolls in the same
  conversation. It is removed from the prompt, carried in the user-message
  history (service) or the `-p` question list (CLI), and appended to a later
  probability/roll prompt that states no seed. An explicit seed in the prompt or
  `--seed` overrides it. It is never persisted to disk.
- **One code projection.** A typed page is a list of `Text` and `Effect`
  parts; a Rust server carries one page and an optional route. The first
  effect is `UniformDice { dice, sides }`; the renderer emits a std-only server
  that rolls per request with the same SplitMix64 law and writes the seed into
  an HTML comment. The builder carries the datum; the renderer owns the
  spelling. Arbitrary probability expressions in generated code refuse.
- The surface grammar is closed: coin/die nouns, `NdM`, number words (including
  plurals), parity, comparison cues (`at least`, `at most`, `between`, …), lists
  (`a 1 or 2`), sum/total, doubles, counts, and Boolean composition. A bare space
  is a roll; `space: event` is a probability. An unmapped phrase falls through; a
  mapped phrase that cannot be counted refuses with lawful rewrites.
- `rheo-probability` is registered as a `PrePlugin` before `calc`, and the
  service's pragmatic path calls the same `answer`: a dice prompt is not
  arithmetic, and `roll 2d6` is not a shell action.

## Boundaries

- Uniform, independent trials only. A weighted die, conditional probability,
  replacement, and dependence are outside the fragment and refuse.
- A question that names no coin or die is not ours; `what is the probability of
  rain` falls through to the reader. `heads`/`tails` names a coin when the noun
  is elided.
- A bare face on several trials (`two dice show a 1 or 2`) is ambiguous and
  refuses; the question must name `sum`, a count (`at least one`, `exactly 2`,
  …), or `all`.
- A repeated probability (`… 5 times`) refuses: a single event probability is
  not a distribution over repetitions.
- A seed is a session identity, not an observation. It is not persisted across
  processes; a new session begins without one.
- Generated code is one page of text and `UniformDice` effects at one optional
  route. A conditional, multiple endpoints, or another effect is outside the
  fragment and refuses until its renderer arm exists.
- The parser is lexical, not semantic. It recognizes the declared cue set; it
  does not parse arbitrary word problems.

## Falsifiers

- A parsed space whose faces or trial count differ from the sentence.
- A probability that is not `favorable / total` over that space.
- A roll that cannot be reproduced from its printed seed.
- A count or Boolean event whose truth differs from the enumerated outcome.
- A phrase mapped by string similarity rather than a declared cue.

## Measured

`crates/rheo-probability/tests/gold.rs` and
`crates/rheo-cli/tests/probability.rs`: the two requested prompts, sum, doubles,
counts, Boolean composition, mixed spaces, canonical `space: event`, bare-space
rolls, repeats, refusal, and seed reproducibility. `2d6` sum 7 is `6/36 = 1/6`;
`at least one 6` on `2d6` is `11/36`; exactly two heads on three coins is `3/8`;
at least three sixes on `5d6` is `276/7776 = 23/648`.

Composition: `make a rust web server endpoint /roll that returns html saying
"hello [Roll 2d6]"` parses to `RustServer { route: Some("/roll"), page: [Text,
UniformDice] }` and renders a std-only server. `tmpagent/rollserver` (3/3 tests)
serves `/roll` with `hello 5` and a seed comment; `/` is `404`.
