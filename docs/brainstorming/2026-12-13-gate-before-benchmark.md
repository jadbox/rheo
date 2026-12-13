# 2026-12-13 — Green gate or wider benchmark?

## Question

Should Phase 1 widen the benchmark to 30–50 real doc/body tasks now, or restore
the gate to green first?

## Evidence

- `scripts/bench-phase1.sh`: **6/7** authored tasks, p50 **0.008 s**. The one
  miss is `conjunction_wrong` (a changed-atom conjunction), a named refusal.
- `bench/candidate.py`: local `gemma-4-12B` scores **6/7**, p50 **4.5 s**, one
  truncated reasoning loop, **no receipts**. The errors differ from the engine's.
- The write gate's oracle was compiling the **real tree** from inside the
  worktree: every new-surface write refused as `UnknownWeakOracle`. Found by the
  MCP suite and fixed in `fd535834`. The two MCP write tests were red before.
- A full `--no-fail-fast` gate on clean `main` is **red in 7 suites**:
  `image`, `route`, `structured_write`, `surface`, `tool_command`,
  `write_py_construct`, and `rheo-rust` `code_prose_transfer`. All fail without
  this week's changes.
- Known real gaps among them: `structured_write` accepts `notes.txt` where the
  test expects a refusal; `write_py_construct` refuses a file root where the
  test expects a preview; `code_prose_transfer` invents a part (the known P1).
  Known stale-looking rows: `image` message text, `surface` `doctor` now
  dispatchable, `route` entry exit code.
- The 30–50 real tasks do not exist. The pilot's labels are authored, not
  independently attested.

## Constraints

- A gate reports its denominator; a green suite with skipped inputs is not
  green.
- One law, one ledger; no LLM in the answer path.
- No new surface without a consumer or a falsifier.
- The loser is recorded.

## Voices

### Carmack

The gate is the product; the benchmark is a measurement of the product. A
benchmark over an oracle that compiles the wrong tree measures a lie, not a
regression. Smallest measurable version: **one** real task end to end —
proposal, check, heal, red-before, admission, receipt — not 50. Scale is a
throughput question; correctness is settled by one slice. Fix the three real
gaps, run one real task, then decide. Falsifier: if one real slice admits with a
receipt, the case for 50 is about coverage, not soundness.

### Hiley

The gate is the whole; the benchmark is a projection. Fifty tasks project a
broken whole and present the shadow as evidence. The seven reds are not
housekeeping: each is a place where a projection disagrees with the whole.
Resolve the disagreement, and keep the loser — the gold row that was wrong is
part of the record. Falsifier: if all seven reduce to one cause, the whole was
sound and the projection was stale; if they need seven decisions, the gate has
seven laws wearing one name.

### Data

Six of seven on seven authored functions is not a denominator. The gate is red
on a clean checkout, so "the gate is green" is false today. I abstain from the
benchmark claim until the suite reports a checker denominator a reader can
reproduce. The candidate's 6/7 is not comparable: it has no citation and no
red-before. Falsifier: `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` from a
clean checkout, green.

## Dialectic

They agree on order: the gate before the benchmark. They disagree on what the
reds are — real laws or stale gold. Only a per-test diff settles it: does the
code contradict a stated law, or does the row contradict a later law?

## Critique

All three assume the pilot's labels are ground truth. They are not: the
`wrong_threshold` label was my intuition, and the corpus called it a refusal
until the law made them agree. The benchmark has no oracle for its own labels.
That is the unexamined assumption, and it outranks the ordering question.

## Decision

**Restore the gate first, narrowly.** Triage the seven reds one by one; fix the
real gaps and re-point the stale rows with the law recorded. Then run **one**
real vertical slice with a receipt. Only then widen to 30–50.

Expanding now is deferred, not rejected.

## Tasks

- [ ] Triage the 7 reds: for each, name the code diff or the gold change.
- [ ] Fix `rheo-rust` `code_prose_transfer` (the explanation invents a part).
- [ ] Decide `structured_write` `notes.txt`: refuse by name or accept as text.
- [ ] Decide `write_py_construct`: preview from a file root or require a dir.
- [ ] One real doc/body slice: candidate → `check` → `heal` → red-before →
      admit → receipt.
- [ ] Then 30–50 tasks, pinned by revision and seed, with a label oracle.

## Falsifier

A red suite that is a real regression is the argument against expanding first.
If the triage finds one shared cause for all seven, the whole was sound: run the
slice and start the 30–50 immediately.

## Losers

- "Expand to 30–50 now" — deferred until one real slice admits with a receipt.
- "The reds are stale tests" — rejected until each row is diffed against its
  law.
- The authored pilot's labels — demoted from ground truth to a control.

## Sources

`bench/results.md`; `scripts/bench-phase1.sh`; `bench/candidate.py`; commit
`fd535834`; `crates/rheo-cli/tests/{mcp,image,route,structured_write,surface,tool_command,write_py_construct}.rs`;
`crates/rheo-rust/tests/code_prose_transfer.rs`; `docs/brainstorming.md`.
