# 2026-12-01 — Is the Gödel loop honest today?

Method: [`docs/brainstorming.md`](../brainstorming.md). Voices are reconstructions.

## Question

What is the smallest self-review loop `rheo` can run on this repository today, and what can it prove about a rewrite before adopting it?

## Evidence (this tree, `69b2d903` + uncommitted sources)

- `simplify` totals, proposed/unchanged/no test/refused/failed: reason 8/1063/5/65/0, host 4/199/2/11/0, cli 7/438/6/20/0, effect 0/11/0/0/0; **total 19/1711/13/96/0**.
- `check` over the same crates: **1826 functions, 1826 exact (1826 byte-exact), 0 refused**. The read is byte-stable and a rewrite must not spend it.
- Corpus: **exact=4290, refused_synth=0, differs=0, wrong=0**. `tasks.md` † says 4288, the measurement record last says 4289: the digit moves with the shared tree (rule 14).
- Admission (`update.rs:1684`): a law fired; `erased_binding` returns `None` (`optimize.rs:21`, `:1824`); no comment dropped; a covering test names the function (`:881`, `:1831`); writer path only, `explain(print)==explain(source)` (`:1796`). The write is a batch: one backup, one `cargo test`, revert on failure. "Not taller" exists only for TS (`:2694`); Rust has no height or byte gate.
- **6 of 19 proposals have a covering test**; 13 cannot be written at all. `covering_test` scans `#[cfg(test)]` and `tests/` for `name(`: a mention, not a test of the changed path. The report names no law and no delta; only `RHEO_OPT_DEBUG` prints the law's count.

## 1. The claim

Provable today: the rewrite is a law's span diff; no named computation binding is erased **as far as a substring scan sees**; no comment is dropped; a test names the function; the crate's suite is green after the batch; the writer path is a closed round trip. That is **admissibility, not improvement**.
Bytes removed is computable from `OptimizeEdit.before/after`, but not gated and neither necessary nor sufficient (a re-indent churn can shrink bytes). A step fewer is the law's own count, not stored per proposal. Not provable: speed, readability, semantics beyond a test name, or that the change is better at all.

## 2. The loop

1. **Propose** — preview on one crate; writes nothing.
2. **Prove** — law fired; obligation sound; comment kept; covering test; a closed round trip (writer) or a post-apply crate `check` (law).
3. **Measure** — crate tests, `check` 1826/1826 exact, corpus `wrong=0` with `exact` not lower, clippy 0, gate exit 0.
4. **Adopt or record a loser** — splice and test; on failure restore and log the law and the reason.

Missing for unattended: a **sound obligation** (below); **law attribution and a delta** in the report; a **behavioral oracle** per function; **per-candidate rollback** (the batch is all-or-nothing); a **positive measure** in Rust; a clean-checkout runner, because this tree's corpus digit is not `HEAD`'s.

## Voices

### Carmack
Ship the human-gated one-crate pass now. Every load-bearing check is negative (obligation, comment, coverage) plus the batch test; with no objective, "better" is a story. Fix the obligation, add the byte delta, run it by hand. Cost: one commit. Falsifier: `bind_return`.

### Hiley
The whole is the sentence and its two projections, not the optimizer's score. A rewrite is lawful when it is the same sentence on fewer steps; the round trip is the invariant, the obligation the guard. A scalar utility replaces the relation with a magnitude — the Cartesian move this project forbids. Falsifier: a score kept while the sentence changes.

### Data
Coverage evidence is a name, not a test of the changed path. `erased_binding` returns `None` where its own law says `Some(lower)`: a plausible completion, not a proof. The engine may say "admissible" and "tests green"; it must say `Unknown` about "better".

## Dialectic

Agree: human-gated; fix the obligation first; `check` and the corpus are read gates, not semantic proofs. Disagree on green tests: Carmack accepts them for a refactor; Data notes the test only names the body; Hiley holds safety to be sentence identity. Missing evidence: a mutation kill — a wrong law the covering test catches — and a positive measure agreed before the rewrite.

## Critique

All three assume adoption is the goal. The measured set says 13/19 proposals cannot be written, and the applicable class contains a forbidden erase. The unexamined assumption is that a law firing is an improvement; it is a change. `check` exactness is form, the test is behaviour, and neither is a utility.

## Decision

**Defer the unattended loop; accept a human-gated, one-crate loop.** The loop is **not honest yet**: its adoption gate is unsound and it has no positive measure. Loser: autonomous adoption until the obligation is token-sound, the report names the law and the delta, and a covering test exercises the diff.

## 3. Falsifier

Fixture: **`crates/rheo-reason/src/spec.rs::bind_return`** proposes erasing `let lower = text.to_lowercase();` into the next call. The body also holds `let owner_lower = owner.to_lowercase();`, and `erased_binding`'s `kept` test uses `contains("lower = ")`, so the longer name masks the erase.

```rust
erased_binding(
  "let lower = text.to_lowercase();\nlet at = lower.find(\" binds \")?;\nlet owner_lower = owner.to_lowercase();",
  "let at = text.to_lowercase().find(\" binds \")?;\nlet owner_lower = owner.to_lowercase();",
  &["let "])
// -> None; drop the owner_lower line -> Some("lower")
```

Verified against the real function (`/tmp/opencode/godel-check`). Applied with `and overwrite`, the crate tests pass (they exercise `bind_return` on strings), so the loop adopts a rewrite its own law forbids: the smallest non-improvement. The same scan also keeps a name that occurs in a string literal.

## 4. Bounded first step

One crate, one law: make the obligation token-sound (word boundary, as `mutates` already does), add the test, re-measure `rheo-reason`.

```bash
cargo test -p rheo-reason erased_binding                  # red before, green after
./target/debug/rheo ask "simplify crates/rheo-reason/src" # 8→7 proposed, 65→66 refused
./target/debug/rheo ask "check crates/rheo-reason/src"    # 1136/1136 byte-exact, 0 refused
RHEO_PROBE_WORKERS=8 cargo test -p rheo-rust --test round_trip -- --nocapture # exact≥4290, wrong 0
cargo clippy --workspace --all-targets                    # 0
RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh    # exit 0
```

Acceptance: unchanged 1063, no test 5, failed 0; check 1136/1136; corpus exact 4290 (tree) / 0; clippy 0; gate 0. Stage only `optimize.rs` and its test (rule 14). *This shell needs `bash -c 'exec -a cargo /usr/bin/cargo …'`; the rustup proxy reads `argv[0]`.*

## 5. Whitepaper

§9 Reader, immediately after "A rewrite proves it does not erase a step": one paragraph, **"A self-rewrite is admitted by proof, not by score"** — the admissible set is the laws' span diffs that keep every named computation, keep every comment, are named by a covering test, and re-read exact; the test is evidence about behaviour, the re-read about form; no scalar is a proof of better, and a rewrite with no measured win is a named refusal. The substring counterexample belongs in §13 Falsifiers. No progress numbers.

## Sources

- `crates/rheo-reason/src/optimize.rs:21`, `:173`; `crates/rheo-host/src/update.rs:881`, `:1684`, `:2694`.
- `crates/rheo-reason/src/spec.rs:3600`, `:3635`.
- Decisions [0162](../decisions/0162-compact-prose-simplify-code.md), [0167](../decisions/0167-artifact-foundation.md); `tasks.md` item 4; 2026-12-01 optimizer census.
- Figures and commands run in this session, on the shared tree, not a clean checkout.

## Outcome (same day)

The bounded first step landed as `aa898b54`: `mentions` matches an identifier
token outside a quoted span, so the falsifier now refuses -- `bind_return`
reports `the rewrite erases the binding `lower`` -- and the string-literal
case is refused too. The prediction (8 -> 7 proposed, 65 -> 66 refused) was
measured on a tree that then changed; the measured state is **10 proposed /
63 refused / 0 failed** on `rheo-reason`. The rest of the note stands: the
loop is human-gated until it has a positive measure and a behavioural oracle.

