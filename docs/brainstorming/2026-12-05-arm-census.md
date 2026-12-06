# Phase 0 arm census — 2026-12-05

Read-only skeleton census over `crates/*/src/**/*.rs` (77 large `match` blocks
with ≥6 arms and ≥25 lines). This is a conservative proxy for the true
`anti_unify` arm LGG: it finds candidates and false positives and emits
nothing. The tool is `scripts/arm_census.py`; run
`python3 scripts/arm_census.py crates`.

## The gate

Neon's Phase 0 stop-loss: proceed to an emitter only if **≥3 real modules
project ≥25% post-`rustfmt` net reduction with 0 false positives** on the
heterogeneous controls.

**Result: pass — 13 modules ≥25%, 0 false positives.**

| block | net / lines | % | arms | groups |
|---|---:|---:|---:|---:|
| `rheo-read/src/bin/rheo-read.rs:686` `parse_args` | 280 / 401 | 70% | 61 | 13 |
| `rheo-cli/src/ask.rs:2249` | 174 / 279 | 62% | 34 | 8 |
| `rheo-math/src/units.rs:140` | 67 / 125 | 54% | 57 | 9 |
| `rheo-cli/src/route.rs:119` | 32 / 127 | 25% | 16 | 10 |
| `rheo-read/src/query/numeric.rs:170` | 26 / 31 | 84% | 29 | 2 |
| `rheo-reason/src/realize.rs:112` | 24 / 71 | 34% | 17 | 7 |
| `rheo-reason/src/plan.rs:89` | 24 / 40 | 60% | 15 | 3 |
| `rheo-reason/src/refine.rs:123` | 18 / 38 | 47% | 6 | 2 |
| `rheo-rust/src/spec_rust.rs:802` | 18 / 32 | 56% | 10 | 2 |
| `rheo-py/src/lib.rs:2921` | 18 / 32 | 56% | 10 | 2 |
| `rheo-read/src/query/reply.rs:1114` | 18 / 26 | 69% | 8 | 1 |
| `rheo-math/src/exact.rs:126` | 16 / 41 | 39% | 8 | 3 |
| `rheo-read/src/cues.rs:137` | 12 / 45 | 27% | 8 | 4 |

Controls (must not cluster):

- `rheo-reason/src/code_eval.rs:1288` — **0 / 259 (0%)**, 24 arms, **22 groups** (heterogeneous; no fold).
- `rheo-reason/src/synth_body.rs` — the large dispatchers are 0–8% (402: 8%, 503: 3%, 2761: 0%, 3351: 4%).

## Honest denominator

- Total projected net over all 77 large matches: **941 lines (0.57% of
  ~164k prod LOC)**; the 13 ≥25% modules sum **727 lines (0.44%)**.
- The ≥25% is **per dispatcher/module** (a CLI/router/units dispatch ladder
  hiding a finite table), not the whole repository. The plan's Denominator
  honesty holds: canonical crates stay 0–10%; ≥25% applies to unfolded
  dispatch/router/codec/CLI subsystems.
- The census is a skeleton proxy. The next slice is the true
  `anti_unify::cluster_arms` (one parametric law + one finite relation table)
  and the `parse_args` fold behind a compiled differential with 100%
  mutant-kill. The gate licenses that slice; it is not itself the reduction.

## Falsifiers

- If the true LGG folds `code_eval.rs:1288` or `synth_body.rs` (the 0% /
  ≤8% controls), the skeleton over-counted and the slice stops.
- If the `parse_args` folded body is not net-negative after `rustfmt`, the
  per-module ≥25% is a skeleton artifact.
- If the folded body does not re-explain or fails its covering tests, the
  fold is refused.

## First landing — the `parse_args` witness (2026-12-05)

`numeric.rs:170` is a **measured skeleton artifact**: its arms are one-line
`"word" => N` literal mappings, so a table of the same literals is not
net-negative after `rustfmt`. The real witness is `parse_args`: 30 value-flag
arms repeat the same six-line fetch/error/advance template.

Folded: one `value(args, &mut index, flag, what)` helper + 30 one-line rows.

- `parse_args`: **488 -> 300 lines (-188, 38.5%)**.
- file net: **87 insertions / 230 deletions = -143** (the covering test adds
  ~40 lines).
- covering test: `cargo test -p rheo-read --bin rheo-read` **3 passed**
  (binding + skip, repeated push, missing-value error).
- **mutant kill:** the off-by-one mutant (`*index += 1`) fails 2/3; the
  restored `*index += 2` is green 3/3.
- binary smoke: `--compact --text doc-001.md` parses and runs.
- the 30 data rows (flag + error message) remain distinctions; only the
  duplicated *operation* is removed, so `ΔR_dist > 0` and the net LOC is
  negative — the real arm inversion, not a skeleton count.

The general `anti_unify::cluster_arms` (one parametric `CoreIR` law + one
finite `Complex` table, Datalog disjointness/purity) remains the next slice;
this is its first real witness.

## Second landing — `ask.rs` `parse_options` (2026-12-05)

`units.rs:140` (`lookup_physical`) is the same **skeleton artifact** as
`numeric.rs:170`: its arms are distinct `("mm", Dimension::Length, ratio(1,
1_000))` data tuples, so a table of the same tuples is not net-negative.
The second real witness is `ask.rs` `parse_options`: 18 string-value flags
repeat the six-line `rest.get(index + 1) … clone()` template.

Folded: one `next_value(rest, &mut index, flag, what)` helper + 18 one-line
rows.

- `parse_options`: **479 -> 417 lines (-62, 13%)**.
- file net: **88 insertions / 123 deletions = -35** (the helper + the test).
- existing `parse_options` tests (positional, repeated questions) plus a new
  `a_value_flag_keeps_its_argument` are green.
- **mutant kill:** the off-by-one mutant (`*index += 1`) fails the
  `rheo-cli` suite; the restored `*index += 2` is green.

Two independent dispatchers, two different crates (`rheo-read`, `rheo-cli`),
the same law.

## Automation — the arm inversion is a law (2026-12-05)

The two manual folds are the same law, and it is now built:

- **Engine** (`rheo-reason/src/arm_table.rs`): `ArmRow::term` lowers one arm
  to `value_flag(coll, index, flag, target, what)`; `enfold` refuses fewer than
  three arms, a shadowed flag, or a non-positive `delta_r_dist_bps` (rule 239),
  and proves one `CoreIR` template with `cluster_arms`. The table is the `Subst`
  rows, not a table of literals.
- **Adapter** (`rheo-rust/src/arm_table.rs`): recognizes the four Rust
  spellings (set/push x `String`/`PathBuf`), groups by `(kind, coll, index)`,
  and emits the helper plus one row per arm. It preserves the function's doc
  block, refuses an arm outside the four spellings, and leaves heterogeneous
  arms untouched.
- **Fixture** (`crates/rheo-rust/tests/arm_table.rs`): a four-arm set folds,
  the helper lands before the doc block, the `--root`/`--json` arms are
  untouched, and a two-arm cluster refuses (net-negative abstraction).

**Third dispatcher, by the emitter:** `rheo-cli/src/route.rs` `parse_common`
has six `clone()` value arms (`--repro`, `--session`, `--symptom`, `--lsp`,
`--trace`, `--sarif`); `cargo run -p rheo-rust --example arm_table -- ...`
produced the rewrite, not a hand edit.

- `parse_common`: **170 -> 128 lines (-42, 24.7%)**.
- `delta_r_dist`: **5000 bps** (6 arms, 2 parameters).
- fold: file **923 -> 893 (-30)**; the gate adds the two covering tests, so the
  staged file is +10 — the test is the oracle, not the reduction.
- the full `rheo-cli` suite, `rheo-reason` **598**, and the adapter fixture (3)
  are green; the off-by-one mutant fails
  `every_folded_value_flag_binds_its_argument`.

Boundary: the emitter is an example binary, not yet wired into
`optimize`/`simplify`, and it handles only the four value-flag spellings. A
fifth shape is a named refusal, never a guessed table.

## Live wiring, differential, fourth dispatcher (2026-12-05)

- `rheo-host::update::optimize_file_with` now runs `fold_arms` before the
  sentence pass. A preview shows two edits per fold (the helper above the doc
  block, then the arm rows); a write folds only a function the crate's tests
  name, and an uncovered function is `no_test` and left byte-identical.
- **Compiled differential:** `the_emitted_parser_is_a_compiled_differential`
  compiles the reference and the emitted parser with `rustc` and runs both over
  eight argument vectors (empty, each flag, repeated, missing value, unknown
  flag); every result is equal. Adapter tests: **5**.
- **Live write, fourth dispatcher:** `rheo-cli/src/agent.rs:parse_request`
  (3 clone arms on `common.rest`) was folded by
  `rheo ask 'simplify … and overwrite'`; the crate suite gated it.
  - `parse_request`: **138 -> 115 lines (-23, 16.7%)** post-`rustfmt`.
  - `ΔR_dist`: **0 bps** (3 arms, 2 parameters) — break-even, admitted.
  - the file net is **+30** because the two covering tests are the oracle; the
    arm fold alone is negative.
  - `rheo-host` **80**, `rheo-rust` adapter 5, `rheo-reason` **598**, full
    `rheo-cli` green; the off-by-one mutant fails
    `every_folded_value_flag_binds_its_argument`.
- The emitter's helper takes `&[String]` and the call passes `&coll`, so
  `args` (`&[String]`) and `common.rest` (`Vec<String>`) both coerce.

Whitepaper: the LGG bullet said `ΔR_dist ≤ 0` is refused, but the measured
rule (239) refuses only `< 0`; corrected to net-negative, and the arm-table law
is stated beside it. That whitepaper hunk is left unstaged because another
agent has a large uncommitted whitepaper change.



## Numeric, deferred, fifth dispatcher (2026-12-05)

The helper now takes the **message** as data (`flag` is the match key), so a
fold preserves the exact error text and the numeric template shares it.

- **Numeric** (`ask.rs:parse_options`, 4 arms: `--limit`, `--through-page`,
  `--as-of`, `--top`): one `number<A, T>` helper parses, refuses zero, and
  advances two. `parse_options` **417 -> 397 (-20)**; fold-only file **7495 ->
  7489 (-6)** post-rustfmt; `ΔR_dist` **2500**. Two site tests; the `*index +=
  1` mutant fails `every_folded_number_flag_binds_its_argument`.
- **Deferred** (`receipt.rs:receipt_command`, 3 arms: `--ledger` is
  `let value = ...; target = Some(value.clone())`, the other two are direct):
  the deferred local is a spelling of `Set`, not a second operation.
  `receipt_command` **172 -> 160 (-12)**; fold-only file **267 -> 262 (-5)**
  post-rustfmt; `ΔR_dist` **3333**. Two site tests; the cursor mutant fails
  `a_value_flag_skips_its_argument`.
- The **operation count** drops (4 -> 1, 3 -> 1) and the measured item also
  shrinks, so these are line wins with a distinction delta.
- **Post-rustfmt item gate (host):** `fold_arms` formats the helper+function
  item with `rustfmt` and measures the delta. It accepts `line < 0`, or
  `line == 0` with `ΔR_dist > 0`, and refuses `line > 0` by name; the edit
  name carries `line -6, Δ2500 bps` so a preview is explicit. A one-line-arm
  fixture grows and is refused (`a_line_growing_fold_is_refused`).
- Named refusals: a direct assignment (`options.bind = args.get(...)?.clone()`)
  and `PathBuf::from` without `Some` (`serve.rs`); the five-arm census count
  there is not one homogeneous group.
- `crates/rheo-rust/tests/arm_table.rs` **8** (text/number/deferred, two
  compiled differentials, multi-line chain, break-even/net-negative); `rheo-host`
  **80**, `rheo-reason` **600**, full `rheo-cli` green, clippy 0.
