# 0225 — Reader title/context ranking and bounded invocations

**Status:** Accepted (2026-12-17).

## Law

1. **Title ranking is provenance order, not evidence.** In a multi-document
   scope, a source whose title contains the question's whole content term
   (with plural and version-digit aliases such as `poems`/`poem` and
   `HTML5`/`html`) ranks its already-attested witnesses first. A partial title
   overlap does not rank (`system` in a philosophy title does not win
   `operating system`). Coverage and witness quotes do not change.
2. **A trailing context qualifier is a scope qualifier.** A definition term
   ending in a bare `in`/`on`/`under`/`using`/`with` phrase (`closure in Rust`)
   tries the full phrase first, then the core term as a labelled fallback.
   When any scope member's title names that context, other members remain in
   coverage as `no_witness` with reason `outside the requested context`.
   A determiner-led phrase (`bird in the hand`) stays part of the term. A
   single document must attest the context tokens (whole-word, preserving
   apostrophes so `Rust's` attests `rust`).
3. **Every reader invocation has a wall-clock budget.** `rheo serve` runs
   `rheo-read`/profile/compact/pack children through `run_bounded`, default
   `30s` (`RHEO_READER_TIMEOUT_SECS` overrides). On expiry the child is killed
   and reaped, a named refusal returns, and `reader_lock` is released for the
   next turn. Pipes drain on threads so a chatty child cannot deadlock.
4. **Exact scans stay exact but skip impossible work.** Definition candidates
   prefilter pages by required term tokens before sentence segmentation;
   clause-frame projection dedups by a set and filters sentences by the
   parsed subject/object before parsing; the yes/no chain bundle builds only
   for yes/no questions; folded sentence pages parallelize with page order
   preserved; scope ledgers reuse the cached ask WordNet.

## Measurements

- Local 29-document whole-library scope, warm reader: `what is Rust?` fell
  from ~10.9s to ~3.4–4.5s; `what is a closure in Rust?` ~1.0s; `what is the
  capital of France?` fell from ~12.9s to ~2s. Service p50 ~2.4s, p95 ~5.3s
  on a 12-question general library set (excluding the first cold model-snapshot
  verification).
- Coverage on that set: 10/12 expected source/refusal matches (including the
  honest unknown for France's capital); remaining weak cases are the `prime
  number` homonym passage and the broad `operating system` mention passage.

## Falsifiers

- `rheo-read --test scope`: title ranking, context scoping/coverage, plural
  title aliases.
- `cargo test -p rheo-read --lib title_terms` and `context`: context fallback
  and possessive definition shape `Rust's closures are anonymous functions`.
- `rheo-serve` integration test `a_hung_reader_is_killed_at_its_budget_and_the_next_turn_recovers`:
  a fake reader that sleeps 30s is killed at 1s and the next turn answers.
- `rheo-serve --lib`: snapshot cache and service routes remain green.
