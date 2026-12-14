# 2026-12-14 — build and test latency

Measured on the workstation, Rust 1.100, 32 hardware threads.

## Baseline

| step | result |
|---|---|
| clean `cargo test --workspace --no-run` (test profile) | 77 s wall, 480 binaries, 674 units, 18.4 GB executables |
| warm no-op `cargo test --workspace --no-run` | 0.385 s |
| `what_if` (9 tests) serial, default suite timeout | 120 s timeout |
| `what_if` at 2 test threads | 79.8 s |
| `compact_render` (54 tests) at 2 / 8 threads | 71.3 s / 39.4 s |
| explicit `-fuse-ld=lld` clean test build | 90 s |
| default rustc (bundled LLD 23.1.5) | 77 s |
| dev binary, full debug | 289 MB, 20.3 s clean build |
| dev binary, line tables only | 128 MB, 19.3 s clean build |

The dominant cost is not the linker: the default toolchain already uses
rust-lld. It is the 480 test binaries and corpus suites that serialize.

## Applied

- `[profile.dev] debug = "line-tables-only"`: same `file:line` backtraces,
  56% smaller dev binary, less relink and disk.
- `scripts/local-cargo.sh`: drop the redundant `-fuse-ld=lld`; it made a
  different fingerprint from plain `cargo` and was slower.
- `scripts/test-parallel.sh`: a heavy suite is now `>= 8` tests, not `>= 20`.
  The 9-test `what_if` suite timed out serialized and runs in 80 s at two
  threads; `compact_render` stays heavy. `GATE_HEAVY_TESTS` tunes it.
- `scripts/gate-fast.sh`: it called `gate.sh fast`, which `gate.sh` no longer
  implements. It now calls `check.sh fast`, the current fast tier.
- `scripts/release-gate.sh`: uses the exhaustive parallel runner with explicit
  high `GATE_WALL_LIMIT`/`GATE_SUITE_TIMEOUT`; the workspace has no Rust
  doctests (only `text` fences), so the runner's 480 binaries are the same
  non-ignored set.

## Rejected

- Test `opt-level = 0`: 36 s clean build, but `rheo-read --test query` was
  5.89 s at O1 vs 17.39 s at O0. The tests are CPU-bound enough to lose.
- `debug = 0`: loses failure `file:line`; not quality-neutral.
- Skipping or ignoring suites, or lowering gate coverage: not a speed win.

## Deferred

- Fixture isolation. Some nested `cargo` calls inherit `CARGO_TARGET_DIR`,
  which is why the harness runs serially; the parallel runner unsets it. A
  central fixture env would remove that reliance, but it touches many tests and
  needs a stale-binary regression test first.

## Verification

- `python3 -m py_compile scripts/test-parallel.sh`;
  `bash -n scripts/gate-fast.sh scripts/local-cargo.sh scripts/release-gate.sh`.
- `GATE_HEAVY_TESTS=8 GATE_TEST_THREADS=2 python3 scripts/test-parallel.sh
  -p rheo-read --test what_if` → 1 heavy, 78.2 s, green.
- `cargo build -p rheo-cli` → 128 MB `target/debug/rheo`.
- A strict full parallel run remains the release gate; it needs the local
  lexicons and golds, so a missing-input failure is a refusal, not a skip.
