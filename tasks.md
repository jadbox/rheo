# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The previous 894-line ledger is archived at
> [`docs/archive/tasks-2026-12-14.md`](./docs/archive/tasks-2026-12-14.md).
> The phase plan is [`docs/phases.md`](./docs/phases.md); the measurements are
> [`bench/results.md`](./bench/results.md).
>
> **The category.** Rheo is a **Language Derivation Engine (LDE)**: a partial
> function from a prompt to `(answer, support, status)` over one attested
> complex of prose and code. No language model is in the answer path.
>
> **Legend.** `[x]` landed with a test and a gate; `[~]` a slice landed; `[ ]`
> open. Every task names a falsifier.

## 1. Gate product — `[~]`

The witnessed change: a patch is admitted only when its test dies on the
reverted production; the check is read-only, the write is for handoff.

- [x] **Read-only check.** `rheo heal --diff <patch> --check` runs the suite,
  reverts the changed functions in place, and reports `witnessed | weak |
  compile` without writing. It does not require a clean tree.
- [x] **Mixed files.** Manifest, bench, example, and build-script files are
  `unchecked` with a digest; the check returns `partial`, the write refuses the
  mixed diff.
- [x] **Pinned replay.** Ten merged `uuid` commits (`bench/replay.json`,
  `scripts/bench-replay.sh`): 5 written, 5 refused with causes, 0 false admits,
  p50 ≈ 6 s.
- [x] **`rheo gate` verb.** Reads the working diff (or `--diff`), runs the
  check, exits 1 on weak/compile and 0 on witnessed/partial. Tests `gate` 3.
- [x] **CI wrapper.** `scripts/gate-ci.sh` runs `rheo gate` with a test
  command; exit 1 blocks. README shows the pre-commit/CI call.
- [ ] **Falsifier.** A pinned replay admits a patch whose test passes on the
  revert, or a manifest is marked verified.

## 2. Library default — `[~]`

The README and whitepaper claim “every readable text resource by default”; the
p95 and precision on a multi-book library are unmeasured.

- [x] Four local books (digest `b07cb1052c05484b`); 20 terms unique to one
  book; `bench/library.py`.
- [x] Measure all vs `--reader NAME`: all 18/20 correct, 2 wrong, p50 0.76 s /
  p95 2.58 s; scoped 18/20, 0 wrong (2 refusals), p50 1.4 s / p95 2.14 s.
- [x] `--reader NAME` was documented but absent; it is now the alias for the
  scope tag (help + route).
- [ ] Decision rule: if all p95 > 2 s or precision < scoped − 5 pp, default to
  the ranked entry and make `--all` explicit.
- **Falsifier.** A default that is slower than the budget or cites the wrong
  book without a scoped fallback.

## 3. Optimize verb — `[~]`

`ask "simplify …"` routes a prompt, but there is no first-class optimize
command and no project/dir/file/function surface. This is a key capability:
perfecting code and prose.

- [x] `rheo optimize <project|dir|file|fn> [--write]`: a first-class verb over
  the ask route; preview is the default; `--write` applies with the suite and
  a backup; `FILE:FN` is a prompt focus. Tests `optimize` 2.
- [ ] Certified rewrites and a per-rewrite receipt; the current report is
  `0 certified, 1 law-witnessed`.
- [ ] Prose: condensation is the invariance witness (re-read ledger diff zero)
  or a labelled lossy summary — never both in one number.
- [ ] A rewrite without a certificate or oracle refuses by name; a cut that
  changes the ledger refuses.
- **Falsifier.** An optimize write changes behavior without a red-before, or a
  prose condense is called sound with a non-zero ledger.

## 4. MCP need-task usage — `[~]`

The server is optional; zero calls on a plain crate is correct. The metric is
calls on tasks that need the unique capability, not total calls.

- [x] Three task-shaped tools (`ask`, `edit`, `inspect_media`), initialize
  instructions, when/when-not descriptions.
- [x] Usage log at `~/.cache/rheo/mcp-usage.jsonl` (tool, ms, error, root; no
  arguments), **current UTC day only** — a log from an earlier day is truncated
  before the first event.
- [x] **No-context need-task probe.** A fresh subagent used `ask` (library
  citation, HTML5 Cookbook p193), `edit` (weak-test change; `red-before:
  assert`), and `inspect_media` (red square) for the three tasks; no friction.
  The earlier plain-crate zero was demand, not discoverability.
- **Falsifier.** A need-task where the agent uses a native workaround and the
  tool would have been correct.

## Landed recently (evidence)

- **Proof audit.** 76/76 judged doc/body proofs withdrawn by a semantic doc
  edit; five false-proof classes found and fixed. Echoes are labels; the
  report separates 76 judged from 37 echo.
- **Reader.** 756/759 real functions byte-exact across uuid, once_cell,
  dashmap, semver, heck; 0 wrong, 3 named refusals.
- **False proofs fixed.** Float bound split, substring bound, negative presence,
  Option alternative order/connective, test-`use` block swallowing, non-function
  production changes.
- **MCP names.** `ask`, `edit`, `inspect_media`; no double prefix; old names
  accepted for one release.

## Accepted boundaries

- **Doc/body checker is a specialist.** 76 judged contracts here; 8 of 225
  documented functions on real crates (3.6%). It engages conditional docs and
  rustdoc sections, not general prose.
- **Go has no adapter.** The census counts Go bodies; `explain`/`check` refuse.
- **TypeScript is full; Python is Read/Check/Synthesize/Optimize** (no
  Rebuild, no doc-contract law).
- **Natural-prose derivation is 0%** on the natural book; the authored closed
  corpora are the control.
- **Write gate.** Compile-red on an existing function refuses; equivalent
  refactors (no discriminating test) refuse as weak; a mixed diff is
  check-only.

## Claim we can defend

An exact Rust reader/writer; a witnessed write gate with a read-only check and
a partial verdict for unchecked files; 76 audited doc/body contracts; a cited
discourse/library reader that abstains. 756/759 real functions exact; 0 false
admissions on the ten-commit replay.

## Claim we cannot defend

General open-world prose reasoning; a 25–50% feature-level code core; “superior
to an LLM” on breadth; MCP adoption as a default agent behavior.
