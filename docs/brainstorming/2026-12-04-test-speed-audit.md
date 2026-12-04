# Test-speed audit — 2026-12-04

Read-only audit of gate wall-time. No test or source was edited.

## 1. The runner

`scripts/test-parallel.sh` (161 lines):

1. **Build.** `cargo test --no-run --message-format=json <scope>`; parses
   `compiler-artifact` lines whose `profile.test` is true, keyed by executable.
2. **Classify.** Runs every binary with `--list` and counts lines ending
   `: test`. A binary with **>= 20 tests is heavy**, else light.
3. **Budget.** `GATE_THREADS` (default 13) slots. Heavy costs **2 slots** and
   runs with `--test-threads=2`; light costs **1 slot** and runs with
   `--test-threads=1`. Heavy first, sorted by test count; light fills the slack.
4. **Serial.** `GATE_SERIAL` (default `serve`) runs alone first.
5. **Limits.** `GATE_SUITE_TIMEOUT=120s` per suite, `GATE_WALL_LIMIT=170s` for
   the phase. A suite that cannot acquire a slot before the deadline is
   reported `SKIP` and the gate fails.
6. **Measure.** "work" is the **sum of each suite's wall clock** (so it is
   inflated by CPU contention); "wall" is the phase wall. Only the **top 8**
   suite times are printed. The number of slots, the thread count per suite, and
   the heavy/light split are therefore fixed by the runner, not by test content.

The latest log (`/tmp/opencode/wt-qual/gate-709.log`) is from the worktree
`/tmp/opencode/wt-qual`, **not** this tree: 286 binaries (24 heavy, 259 light),
746.3s work in 102.3s wall, build 6.2s.

## 2. Denominator and a correctness finding

I rebuilt the test binaries and re-ran suites sequentially (single process, no
gate contention) because the log only prints 8 lines:

| bucket | binaries | work (sequential) |
|---|---:|---:|
| heavy (>= 20 tests, 2 threads) | 26 | 158.7s |
| light, 5–19 tests (1 thread) | 37 | 150.0s |
| light, <= 4 tests (1 thread) | 226 | 145.9s |
| **total** | **289** | **454.6s** |

The gate's 746s is the same work inflated ~1.6x by 13 concurrent suites.

**The worktree gate is not running the Undivided Universe tests.** The five
`compact_render` tests resolve the book as `root()/../The_Undivided_universe.md`
= `/tmp/opencode/The_Undivided_universe.md`, which does not exist. Each test
does `if !path.is_file() { return; }` (e.g. `compact_render.rs:57`), so
~130s of serial work silently skipped in gate-709. The main tree has the book at
`/home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md`, so a
gate run here pays it and `compact_render` becomes the pole. `RHEO_REQUIRE_INPUTS=1`
only guards WordNet (`load_wordnet`), never the books. That is a gate-integrity
bug before it is a speed bug.

## 3. Ranked findings

"Saved" is sequential work unless stated. Gate wall impact is discussed in §4.

| # | Where | Measured | Waste | Fix | Saved |
|---|---|---|---:|---:|---:|
| 1 | `crates/rheo-read/tests/compact_render.rs:1432,45` | 24.6s + 25.2s | same book, same `CompactOptions::default()`, parsed twice for two assertions | one `OnceLock<CompactReport>` shared by the two default-option Undivided tests | **24.6s** |
| 2 | `compact_render.rs:612,705` | 25.6s + 25.9s | same book, both `condense:true, core:true`, parsed twice | one `OnceLock<CompactReport>` for the core variant | **25.6s** |
| 3 | `crates/rheo-reason/tests/test_contracts.rs:54` (engine `test_contract.rs:34`) | 41.3s | `check(&source, name)` rebuilds `code_only`, `module_consts`, `function_defs` **per asserted name**; 342 (file,name) checks scan 31.2 MB where one pass is 7.0 MB (4.5x) | add `check_many(source, &names)` (prepare the three tables once per file) and loop names | **~20s** (est) |
| 4 | `compact_render.rs:25` + 39 tests | ~0.3s × 39 | every test loads the 14 MB WordNet artifact itself; no sharing in-process | `static WORDNET: OnceLock<WordNet>`; `get_or_init(load_cached)` | **~10s** |
| 5 | `compact_render.rs:151,405` | 4.1s + 4.3s | both parse the same 40 gold docs with default options | one `OnceLock<Vec<(String, CompactReport)>>` | **4.1s** |
| 6 | `crates/plugin-lsp/tests/live.rs:76` (plus the two 3.7s tests) | 20.9s: 12.1 + 3.8 + 3.7 | three tests each cold-start `rust-analyzer` | one shared RA `Session` behind a `OnceLock` for the three Rust tests (TypeScript/Go stay separate) | **~4s** (est, riskier) |
| 7 | `crates/rheo-cli/tests/code_apply.rs:29,155` | 18.9s / 4 tests | each spawns `rheo ask`; a compaction preview costs ~3.7s, of which `cargo` + `rust-analyzer` cold start dominates (perf: RA PrimeCaches + cargo). The JSON test re-runs the preview the text test already ran | fold the JSON assertions into one preview invocation (JSON carries `preview`), or share a warm `CARGO_TARGET_DIR` across the four tests | **3.5s** (est) |
| 8 | `crates/rheo-read/tests/what_if.rs:34` + 9 tests | 78.4s binary | 9 independent `WordNet::load_ask(dir, None)`; the cache argument is `None`, so the warm artifact is ignored | `OnceLock<WordNet>` + `Some(shared_cache_dir())` | **~2.5s** |
| 9 | `crates/rheo-read/tests/prose_compact.rs:42`, `prose_half.rs:38` | 3.3s + 0.4s | same per-test WordNet loads (7 + 3) | same `OnceLock` | **~2s** |
| 10 | `crates/rheo-cli/tests/dune_dynamic.rs:31` | 9.6s | 31 `rheo ask` subprocesses, one per gold row; PDF extraction is already cached via `--cache-dir` | batch the questions through the library (or a `--questions-file`), not one process per row | **Unknown** (needs a CLI surface) |

Total measured/estimated work saved: **~97s**, of which ~72s is test-only and
low-risk (items 1,2,4,5,8,9 = 71.9s + item 3's ~20s partially offset).

## 4. What this does and does not do to gate wall-time

The worktree gate is **pole-bound, not work-bound**: 746s / 13 slots = 57s, yet
the wall is 102s because one suite, `what_if`, is 97s. `what_if` has 9 tests,
so the runner classifies it **light** and runs it with **one** thread; its three
real full-book tests serialize:

- `what_if.rs:388` rust book 3.5 MB — 23.5s
- `what_if.rs:567` Dune — 20.9s
- `what_if.rs:450` Bash book — 16.2s

These are the only gates for rules 51/59/60, so they are **not waste**. Their
only measured waste is the WordNet load (2.5s). Consequently, in the worktree,
cutting 40s of other suites' work does **not** lower the 102s wall below ~97s.
The same is true of splitting `what_if` into two binaries or giving it 2
threads, which would fix the wall but is exactly the runner/parallelism change
this audit excludes.

In the **main tree** the picture changes: the five Undivided `compact_render`
tests add ~130s serial (~65s at 2 threads) and make `compact_render` the pole
(~92s at 2 threads, 130s+ in gate currency). There items 1+2 (50s) and 4 (10s)
directly shorten the pole: `compact_render` ~92s -> ~45-55s.

Honest recommendation: land the fixture sharing (1,2,4,5,8,9) because it is
free and correct, land the `check_many` API (3), and fix the Undivided path so
the worktree gate either runs those tests or fails. Do **not** expect a large
worktree-wall win from test edits alone; the wall needs either a cheaper
compaction projection for the three book tests (engine work, `Unknown` gain) or
a runner scheduling change (out of scope).

## 5. Exact edits proposed

1. `crates/rheo-read/tests/compact_render.rs`
   - Replace `fn load_wordnet() -> Option<WordNet>` with
     `fn wordnet() -> Option<&'static WordNet>` backed by
     `static WORDNET: OnceLock<Option<WordNet>>`. (`WordNet` is plain
     `Vec`/`BTreeMap` data, so it is `Sync`.)
   - Add
     `static UNDIVIDED: OnceLock<Option<CompactReport>>` (default options) and
     `static UNDIVIDED_CORE: OnceLock<Option<CompactReport>>`; tests 45/1432 and
     612/705 take `&'`static` from `get_or_init`. Keep the two option variants
     distinct: the report is only equal for equal `CompactOptions`.
   - Add `static GOLD: OnceLock<Option<Vec<(String, CompactReport)>>>` for the
     40-doc parse shared by tests 151 and 405.
   - Same `OnceLock` pattern in `prose_compact.rs` and `prose_half.rs`.
2. `crates/rheo-reason/tests/test_contracts.rs` + `src/test_contract.rs`
   - Add `pub fn check_many(source: &str, names: &BTreeSet<String>) -> Vec<(String, TestVerdict)>`
     that computes `code_only`, `module_consts`, and `function_defs` once, then
     loops `function_slice`/evaluation per name. `check` becomes
     `check_many(source, &[name])[0]`. The test calls it once per file. Assertions
     are unchanged: `violates == 0`.
3. `crates/rheo-read/tests/what_if.rs`
   - One `static WORDNET: OnceLock<Option<WordNet>>`; load with
     `load_ask(&dir, Some(&shared_cache_dir()))` (today it passes `None`).
4. `crates/plugin-lsp/tests/live.rs`
   - A `OnceLock<Session>` for the Rust-analyzer suite; the three Rust tests
     share the session. Only if the session is safe across renames (currently
     each test opens its own root); otherwise skip this item.
5. Gate integrity (not speed): make the Undivided path resolve through
   `RHEO_UNDIVIDED_TEXT` or an absolute storage path, and turn a missing book
   into a failure when `RHEO_REQUIRE_INPUTS=1`, as `load_wordnet` already does.

## 6. Unknowns / not measured

- The exact split of `test_contracts`' 41.3s between scanning and evaluation.
  The 4.5x rescan ratio is measured; the ~20s saving is an estimate.
- Whether `plugin-lsp`'s `Session` can be reused across the rename/patch tests
  without cross-test state. Marked risky.
- `write_rs` (12.3s, 8 tests), `revert` (7.8s), `refactor` (7.5s),
  `round_trip` (4.5s), `prompt_bank` (4.1s), `compact` (4.0s) were timed but
  not dissected; each is a distinct real gate and none showed an obvious repeated
  corpus ingest. `Unknown` for further savings.
