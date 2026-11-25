# Optimization lab: benchmark oracle first

This is the first experiment for the code side of the derivation law:

> Code optimization is proof search over rewrites. A rewrite is admissible only
> when equivalence holds and a named metric improves.

The first two cases are deliberately small. They validate the oracle, not a
general optimizer.

- `vec-capacity`: `Vec::new` plus push allocates 20 times for 2M items;
  `with_capacity` allocates once.
- `entry-api`: `contains_key` then `insert` hashes twice per miss;
  `entry().or_insert` hashes once. Measured 3.8M → 2.8M hash calls for 1M items.
- `clone-removal`: a clone for a read-only sum becomes a borrow. Clone count
  1 → 0; p50 drops to about a quarter on the same payload.
- `format-fast-path`: `format!` per item allocates 200,019 times;
  `write!` into one buffer allocates once and halves p50.

Wall time is printed and tracked, but it is soft because a single machine's p50
is noisy.

## Run

```bash
cd experiments/optimization
cargo test                 # exact output equivalence, both cases
cargo run --release --bin rheo-optimization-lab -- --enforce  # vec-capacity
cargo run --release --bin entry-api -- --enforce             # entry-api
cargo run --release --bin clone-removal -- --enforce          # clone-removal
cargo run --release --bin format-fast-path -- --enforce       # format-fast-path
```

The report is one JSON line:

```text
{"case":"vec-capacity","items":2000000,...,"ratio":0.7,"equivalent":true}
```

`ratio = candidate_p50 / baseline_p50`. `--enforce` exits 1 when the candidate
does not reduce allocations. Wall time is reported as a soft ratio; a p95
regression is recorded for review but cannot be hidden by a better mean. The
test is separate: a fast wrong program is rejected before the benchmark.

## Case table

The ten cases are in [`cases.jsonl`](./cases.jsonl). `vec-capacity`,
`entry-api`, `clone-removal`, and `format-fast-path` are implemented. The rest are planned and must each supply:

- a rewrite with pre/post conditions and a source span;
- an equivalence oracle (`cargo test`, property test, MIRI for unsafe);
- a named metric and a measurement protocol;
- a certificate with baseline hash, candidate diff, samples, environment, and
  the rejected candidates.

## What this does not claim

A p50 win on one machine is not a proof of universal improvement. The lab
records the environment and variance; it never turns a static cost score into
an accepted optimization. A p95 regression is a failure even when the mean
improves.
