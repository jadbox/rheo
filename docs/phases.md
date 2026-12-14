# Phases

**Status:** Phase 1 `[~]` started 2026-12-13. A phase ends only when its gate
is measured; these labels replace the earlier "week" plan.

The mechanism is live end to end on real code: on a seeded `dashmap` bug,
`gemma-4-12B` proposed the correct body and the write gate admitted it with an
assert-red receipt; a wrong candidate and a weak test were both refused. The
reader re-emits 756/759 real functions byte-exactly. The doc checker engages
3.6% of documented functions on real crates — a named inadequacy, not a hidden
one. The remaining Phase 1 work is scale: 30–50 pinned real tasks and the
public run. `bench/results.md` holds the measurements.

## Phase 1 — external proof

**Goal:** one reproducible benchmark for the defensible claim: an LLM may
propose; Rheo heals and admits only a witnessed change.

Deliverables:

- 30–50 real Rust doc/body tasks, pinned by revision and seed.
- Baselines: candidate alone, `check` alone, candidate + Rheo.
- Metrics: admitted, refused, false admit, false refusal, red-before kills,
  p50/p95 wall time.
- `scripts/bench.sh` with the machine, corpus digest, and a named falsifier.

**Gate:** a public run reports its denominator and one of: a measured advantage,
or a named reason the fragment is not adequate.

**Falsifier:** a task with a known contradiction is admitted, or a correct
change is refused, without a two-citation reason.

## Phase 2 — close the holes the benchmark names

**Goal:** the largest failure class is the next law.

- Fix `rheo-rust` `code_prose_transfer` (WGSL `return;` is described as "return
  nothing", which the source does not attest).
- Measure the all-library reader default: p95 and precision on a 3–5 book
  library; `--reader NAME` remains the scoped opt-in.
- Take the benchmark's largest miss class and land one law or one named refusal.
- Keep the adapter matrix: Rust and TypeScript all verbs; Python
  Read/Check/Synthesize/Optimize; Go on hold (census-only).

**Gate:** the miss class shrinks with a new receipt, and the suite and clean
checkout gate stay green.

## Phase 3 — public technical preview

**Goal:** a visitor can run the claim in one command and read its boundary.

- One-command demo on a clean checkout.
- A short results page: the benchmark, denominator, baselines, and refusals.
- The honest pitch: a provenance-native gate for code/doc contracts and a
  cited library reader. Not "general reasoner"; not the six acts as met.
- Release gate: `scripts/release-gate.sh`, clean checkout, no local paths or
  derived corpora in the public tree.

**Gate:** a clean checkout runs the demo and the benchmark on the documented
machine, and every published number names its corpus and denominator.

## Not in these phases

- Go adapter parity; TypeScript/Python contract-law expansion without a user.
- Natural-prose derivation beyond the closed-spec corpora; the natural book is
  0% and remains a named boundary.
- A 25–50% code core without a product target and a live oracle.
