# 0216 — Win 1: a patch is one proposal; a single-file write is the common case

Status: Slice 0 landed (the read-only diff receipt and the MCP preview), the
**whole-file content gate** landed (the common case), the **diff write**
landed (`heal --diff … --write`, one or more files, with the receipt, the
suite, the red-before, and the copy), and **Slice 1c** landed (the doc is the
subject, `self-attested` is its own tier, one MCP write tool). The real-commit
corpus is open. Cross-document precision is `hypothesis`; the tests prove the
plumbing, not the natural-prose rate.

## What Neon proposed

A user or agent submits a multi-file unified diff plus a goal; Rheo evaluates
the patch counterfactually in one `BranchView` over the workspace complex,
refuses cross-document/doc↔code/arch/frozen-path violations with two
citations, narrows out-of-scope hunks, abduces missing premises, and commits
atomically only on a live mutant-kill suite with an offline receipt. Start
here because the primitives exist.

**The framing is too narrow.** Most model writes are **one file**; a model that
writes one file should not have to synthesize a unified diff to be admitted.
The patch is an **additional** input for agents that already produce diffs, not
the price of admission.

## What already exists (do not rebuild it)

- `rheo_code::proposal::{Change, ChangeSet, FileChange, Oracle}` and
  `ChangeSet::apply`: one change with **many files**, hash-pinned against the
  plan, a frozen-path refusal, the oracle after the write, and a restore of
  every touched file on red.
- `rheo-cli::spec`: the accept grammar (`accept 3`, `and save`, `--yes`), the
  declared shell oracle (`run_oracle`), and `frozen_paths` (policy + CLI).
- `rheo-cli::receipt::prose_heal` (single-file prose gate), `goal_check`
  (single function), `rheo_read::contracts` (doc/body two-span findings),
  `rheo_cli::arch` (no-link, CPU set, missing test, orphan), and
  `ComplexProgram` (signed claims, contract pairs, arch rules).

So the **transaction is not the gap**. A multi-file `Change` already writes,
runs one oracle, and restores on failure. The gap is:

1. a **unified diff as input** (the model builds changes from findings today);
2. a **counterfactual workspace check** of the patched tree;
3. the **revert oracle** (the repo's weak-test falsifier, not mutation
   testing);
4. a declared **scope** and a read-only `Narrow` row.

## The critical assessment

1. **The transaction is 80% built.** Rebuilding it would be a second applier.
   The first slice is read-only; the write reuses `ChangeSet::apply`.
2. **25/25 on an authored suite proves the harness, not the precision.** Add
   real commits and a natural-prose case whose honest answer is `Unknown`.
3. **"Live mutant-kill" is not built.** The repo's rule 22 already names the
   right, cheaper oracle: the patched suite is green **and** the reverted
   suite is still green means the test does not witness the diff
   (`UnknownWeakOracle`). Do not claim mutation testing.
4. **Cross-document precision is the loser.** Natural prose does not state its
   closure (0% derived); a naive `claim_pack` join will invent contradictions.
   Only a **proved** contradiction (two spans) refuses; a candidate is a
   warning; a diff on ordinary prose may be `Unknown`, and that is a correct
   receipt.
5. **Narrowing without a declared scope is a guess.** The caller declares
   `--scope PATH` (repeatable); an out-of-scope hunk is a `Narrow` row, not an
   inferred refusal. The goal is prose; it does not name a file set.
6. **Whole-tree checks are slow.** `report ./` is ~4m cold. The diff receipt
   checks the **changed crates and files**, not the tree; the corpus reports
   the p95 it measures, with no promise.
7. **Crash-safety.** `apply` restores in-process; a crash can leave the tree
   patched. The read-only receipt runs in a detached git worktree, so the
   user's tree is untouched; the write applies in the worktree, runs the
   suite there, and copies back only on green with a backup.

## Single file first, and the MCP surface

The existing write modes are the common case and stay first-class:

| Mode | Input | The gate |
|---|---|---|
| structured | `file` + `content` | parse, shape, re-read |
| prose | `file` + `claim` [+ `replace`] | claim pack, two-citation contradiction |
| code | `file` + `function` + `goal` | goal/body, suite, restore on red |
| patch | `diff` [+ `goal`, `scope`] | the same receipt over one or more files |

One mutation, `rheo_write`, four modes. `diff` is **optional**; `file` is
required only when there is no `diff`. Exactly one mode is accepted; a
combination is refused by name (the schema stays flat; the handler is the
validator, because schema validation was rejected).

The description must say the quiet part:

> Apply one change. For a single file (the common case), pass `file` with
> `content` (JSON/YAML), `claim` (prose), or `function` + `goal` (code).
> A unified patch is the optional `diff` field and may touch one or more
> files; a single-file diff is the same gate. Exactly one mode.

A model that writes one file should use `file` + body, not a diff. The diff is
for agents whose native output is a patch; it must not become the only way in.
`rheo_heal` mirrors the four modes read-only (preview, no write). The existing
single-file modes already enforce exactly one; an ambiguous call is `-32602`
(`mcp` 8). The patch mode adds `diff` to the same check.

## The law

A diff is **one** `Change`:

- `files: Vec<FileChange>` — each patched path's `before`/`after`;
- `before_hashes` — the base blobs the diff was read against;
- `oracle` — the declared test command, or `Refused("no declared test")`;
- the receipt is the same two-span finding the rest of Rheo uses.

A hunk whose context does not match the base is `stale`, never force-applied.
A path outside the declared scope is `narrow`. A frozen path is `frozen`.

## Slice 0 — the read-only diff receipt (landed)

```text
rheo receipt --diff PATCH [--root DIR] [--base REV] [--scope PATH]... [--strict] [--json]
```

- Accept **one file or many**: a one-file patch is the common case and takes
  the same path, not a separate command. A patch read from stdin (`--diff -`)
  is the same input. `rheo_heal` exposes the same preview as a `diff`
  argument; `rheo_write` keeps its single-file modes and does not take a patch
  yet.
- Parse `--- a/path`, `+++ b/path`, `@@ -l,c +l,c @@` for the receipt's
  paths, hunks, and line counts. **`git apply` is the applier and the context
  oracle**: a stale hunk refuses (`does not apply`), never force-applied.
- Require a clean git tree (or an explicit `--base REV`); create a detached
  worktree at the base; apply the patch there; remove the worktree on every
  exit. The user's tree is never written.
- In the worktree, check only the changed crates/files:
  - `contracts::report` — a doc/body finding is two citations;
  - `arch::findings` / `test_findings` — a forbidden dependency, a missing
    public test;
  - `policy.frozen` — a frozen path refuses;
  - `prose_contradictions` on changed docs — a **proved** contradiction only;
  - `--scope` — an out-of-scope hunk is `narrow`; `--strict` refuses it.
- Rows: `finding` (two citations), `narrow`, `unknown` (an unchecked
  contract or cross-document prose), `refused` (named). Exit `0` clean, `2`
  finding, `1` unknown/refused, `3` input.
- The **goal** is Slice 1: without a function target it has nothing to check
  against the diff. The patch audit is the prerequisite.
- Tests (`crates/rheo-cli/tests/diff_receipt.rs`, 7): one-file clean,
  doc/body two-citation finding, frozen refusal, out-of-scope `narrow` and
  `--strict`, prose contradiction with two cites, stale patch, dirty tree.
  The weak-oracle and the real-commit cases are Slice 1 / next.

## Slice 1a — the whole-file content gate (landed)

```text
rheo heal FILE --content NEW [--goal CLAIM] [--write] [--json]
```

This is the mode a model naturally produces: the new file, not a diff. The
extension selects the law:

- `.rs` — the changed production functions are the goal targets; a goal that
  contradicts the doc refuses with two citations; a goal the reader cannot
  match to the body is `unknown`, and the suite is the witness. The suite runs
  in a **sibling worktree** (so `../dzog3d` still resolves), and the
  **red-before** keeps the test module, reverts the production, and requires
  the suite to fail. A test that passes on the reverted production is
  `UnknownWeakOracle`; a test-only content is **coverage** (the suite green,
  no red-before, and the receipt says so).
- `.md`/`.txt` — the claim pack; a new contradiction refuses with two cites.
- `.json`/`.yaml` — the existing structured gate.

The user's tree is copied only after green (and red-before for a production
change), with a `.rheo/proposal/<digest>/` backup and a `content/v1` receipt.
`rheo_write` and `rheo_heal` take `content` + `goal`; `rheo_write` remains the
one mutation. The worktree symlinks the gitignored inputs the suite reads
(`training/lexicons`, `corpora/text`, ...); a refusal is the change, not a
missing lexicon.

**Dogfood.** The gate admitted a test-only coverage change to
`crates/rheo-read/src/query/reply.rs`: the suite was green in the sibling
worktree, the production was unchanged (no red-before), and the new test names
`contradicted`/`contradictions` — the two functions the `8220fee6` diff
receipt found without a covering test. The real tree was written only after
the green suite, with a backup and a receipt. Tests: `content_gate` 5 +
`content_gate` unit 3; the MCP preview 10; `cli` 79.

## Slice 1b — the diff write (landed)

```text
rheo heal --diff PATCH|– [--goal CLAIM] [--root DIR] [--base REV]
          [--scope PATH]... [--strict] [--write] [--json]
```

- The read-only receipt is the gate: a contract, arch, prose, frozen, or scope
  finding stops the write with its citations.
- On clean, the apply is in a sibling worktree; **each changed crate's suite**
  runs (the one-crate refusal is gone).
- **Red-before:** the test files keep the after; a same-file test is split at
  the first `#[cfg(test)]` (the before production + the after test); a
  production file with no test reverts to the before. The suite must fail.
  A test module that is not at the end is a named refusal.
  - `assert` for an existing function; a `compile` red is a **new surface**;
  - an existing function on a compile-red refuses;
  - a test-only diff is **coverage** (the suite green, no red), not a
    production repair.
- `.rs` and `.md`/`.txt`; JSON/YAML/TOML refuse by name (`heal --content` owns
  the structured gate). The copy is hash-pinned, with a
  `.rheo/proposal/<digest>/` backup, a printed `restore:` command, and a
  `diff/v1` receipt.
- Tests: `diff_write` 8 (one-file, multi-file + a new `tests/` file, weak,
  goal/doc contradicted, prose, frozen, compile-red existing, no-goal two-doc),
  `mcp` 10. Dogfood: a Pac-Man `tests/smoke.rs` added by the diff write
  (coverage).
- The claim is "the suite witnesses the diff", never "mutants die".

## Slice 1c — the doc is the subject; self-attested is its own tier

A goal parameter on every write is a mode by another name. The gate now takes
the changed code as its subject:

- **Every changed function that has a doc claim is checked.** `--goal` narrows
  to the function it names; when the goal names none of the changed functions
  the call is still a clarify. With no goal, each changed doc is the claim and
  a function with no doc is `unchecked`. The old "name one as the goal
  subject" refusal is gone, and a content write no longer requires `--goal`.
- **A doc that arrives with the body is `self-attested`.** `documented` now
  means the doc predates the body: the doc text is compared against the base
  blob and only an unchanged doc keeps the tier. A new file is always
  `self-attested`. The check itself is the same; the tier is what changed.
- **One MCP tool.** `rheo_write { path?, content, goal? }`: `content` is a
  patch if it starts with `diff --git`/`--- `, otherwise a whole file;
  prose/code/JSON/YAML by extension. `rheo_heal` is removed; the CLI keeps the
  read-only preview. Four fields, no mode matrix.
- **`--from -`** reads the proposal from stdin, so the draft exists only inside
  the gate; **`report`** prints `tests N public · M untested (lexical)` as the
  plan line.

## The corpus and the gate

**Landed (Slice 0, 7 tests):** one-file clean; doc/body threshold finding
(two citations); frozen refusal; out-of-scope `narrow` and `--strict`; prose
contradiction (`doc.md:1:0` vs `doc.md:3:1`); stale patch; dirty tree. The
one-file case is five of the seven, so the common case is the one exercised
most.

**Real commits (measured on this repo):**

- `9f6ae6fd` (one-file panic fix + test, base `635dc097`): **clean**, exit 0.
  The first run reported **five pre-existing missing tests** for public
  functions elsewhere in `spec.rs`; the finding is now the patch's only when
  it lands on an added line or in a function that contains one. A changed-file
  filter was too broad; the line filter is the law.
- `8220fee6` (22 files, 62 hunks, +916 −194, base `2c22ec19`): **finding**,
  exit 2 — `contradicted` and `contradictions` are new public functions in
  `reply.rs` with no test that names them (the CLI test exercises the behavior
  end to end). Cross-document prose is `unknown`; no false prose
  contradiction on `tasks.md`/`README.md`.

**Next (the measured corpus):**

| Case | Files | Expected |
|---|---|---|
| code + doc + covering test together | 3 | `clean` |
| `Cargo.toml` dep vs guide no-link | 2 | `finding` (manifest vs guide) |
| no-op change, suite green on revert | 1 | `UnknownWeakOracle` (Slice 1) |
| whitepaper sentence changed | 1 | `Unknown` / no finding |

Real: `8220fee6` (a lawful multi-file subset), `9f6ae6fd` (a one-file fix
with a test), and a seeded doc-only threshold on the fracture fixture. The
metrics are not claimed until those run: **0 false admissions**, **100%
two-citation findings**, **100% receipt verification**, and the measured p95
on changed crates.

Falsifiers: a doc-only threshold is admitted; a finding cites one side; a
frozen path is written; an out-of-scope hunk is applied; a weak oracle is
admitted; a natural-prose sentence is called a contradiction.

## Recommendation

A whole-file `.py` is **syntax-gated** by `python3 -c 'ast.parse'` with a
backup and receipt (`red: none (syntax)`); the diff write still refuses `.py`
and no Python suite is defined. The gate is syntax, not behaviour, and the
receipt says so. The diff gate's suite is **scoped**: a changed integration
test runs `--test stem`, a `src` file runs `--lib`/`--bins`; an unrelated
timing test in the crate is not the red-before oracle. Next is
the **real-commit corpus** (the three cases above), a prose goal outside the
function's doc (still `unread`), multi-crate coverage, and cross-document prose
(`unknown`). The write is the product; the real corpus is what makes it
trustworthy. Win 2 and Win 3 wait.
