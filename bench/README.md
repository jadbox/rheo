# Bench — Phase 1

The Phase 1 claim is narrow:

> **A candidate may propose; Rheo admits only when the change matches the
> stated goal and the attested source.**

This directory is the harness. It is not a benchmark until the 30–50 real tasks
and the LLM baseline are present; the current `tasks.json` is the pilot on the
authored contract corpus.

## Task schema

```json
{
  "id": "at-least-five",
  "file": "crates/rheo-read/tests/gold/contract-corpus/lib.rs",
  "function": "at_least_five",
  "expect": "holds",
  "note": "the doc and body agree"
}
```

`expect` is one of `holds`, `violated`, or `refused`. A task is a **contract**
claim, not a unit test:

- `holds`: the doc and body agree, so a finding is a false positive.
- `violated`: the doc and body disagree, so silence is a miss.
- `refused`: the checker cannot decide; that is a named gap, not a pass.

## Run

```bash
python3 bench/run.py --json
# or: scripts/bench-phase1.sh

python3 bench/candidate.py --json   # the LLM baseline
```

`run.py` calls `rheo ask "check <file>:<function>"` and parses the `contract:`
line. `candidate.py` asks a local `llama-server` the same question, then
records the candidate answer, the engine answer, and the wall time. The
candidate is a proposal: it has no receipt and may return no verdict.

`mutate.py` is the independent label: it copies a real source file, applies one
literal body change, and leaves the doc untouched. Two kinds:

- **mutant** changes the meaning; the doc now contradicts it, so `violated` is
  the detection.
- **equivalent** rewrites without changing the meaning (operands exchanged);
  `holds` is the preservation.

A refusal is a named coverage gap; a `holds` on a mutant is a false admit, a
`violated` on an equivalent is a false alarm, and either is the only failure.
Run `scripts/bench-mutations.sh`.

## Metrics

- **Detected:** a `violated` task yields `contract: violated`.
- **False positive:** a `holds` task yields `contract: violated`.
- **Miss:** a `violated` task yields `holds` or no contract line.
- **Refusal:** a task yields `contract: refused` or no line; name the reason.
- **Time:** p50/p95 over the task set.

## Status

Pilot: the authored contract corpus, 7 functions. This is a control, not the
30–50 real tasks. The next Phase 1 step is to replace the pilot with real
Rust doc/body tasks, pinned by revision and seed, and add the candidate
baseline.
