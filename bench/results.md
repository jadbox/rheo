# Bench results

## Phase 1 pilot — 2026-12-13

Command: `scripts/bench.sh` (binary `target/debug/rheo`, authored contract
corpus, 7 functions). This is the control, not the 30–50 real tasks.

```text
bench: 5/7 tasks
  ok   echoed                 expected=holds    got=holds    0.01s
  ok   at-least-five          expected=holds    got=holds    0.01s
FAIL   wrong-threshold        expected=violated got=none     0.01s
  ok   conjunction            expected=holds    got=holds    0.01s
FAIL   conjunction-wrong      expected=violated got=none     0.01s
  ok   panics-when-negative   expected=holds    got=holds    0.01s
  ok   value-claim            expected=violated got=violated 0.01s
p50=0.009s p95=0.012s
```

### Misses

- **`wrong_threshold`**: doc says `count(x) >= 7`, body says `>= 5`; `check`
  reports `exact` with no contract line. The CLI checker did not surface the
  contradiction.
- **`conjunction_wrong`**: doc says the tail is empty; the body returns `None`
  on empty. The corpus labels it a mismatch; `check` has no contract line.
  This one needs a semantic decision before it is called a checker miss.

`value_claim` is detected (`contract: violated`), so the two-sided receipt path
works for a signature/value mismatch.

### Phase 2 first targets

1. Make the Rust worded-condition checker reachable from `check` for
   `wrong_threshold` (or name the refusal and why).
2. Decide `conjunction_wrong`: if the doc/body agree, update the corpus; if not,
   add the missing guard/condition law.
3. Replace the pilot with 30 real Rust doc/body tasks pinned by revision and
   seed, and add the candidate (LLM) baseline.
