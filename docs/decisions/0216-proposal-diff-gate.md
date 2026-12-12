# 0216 — Win 1: a patch is one proposal; a single-file write is the common case

Status: plan. The transaction is built; the diff adapter and the
counterfactual workspace receipt are the new law. Cross-document precision is
`hypothesis` until the corpus below is measured.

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

## Slice 0 — the read-only diff receipt (3–5 days)

```text
rheo receipt --diff PATCH [--goal CLAIM] [--root DIR] [--scope PATH]... [--json]
```

- Accept **one file or many**: a one-file patch is the common case and takes
  the same path, not a separate command. A patch read from stdin (`--diff -`)
  is the same input.
- Parse `--- a/path`, `+++ b/path`, `@@ -l,c +l,c @@`; apply each hunk to the
  base in memory; a context mismatch refuses (`stale`).
- Require a clean git tree (or an explicit `--base REV`); create a detached
  worktree at the base; `git apply` the patch there; a failure refuses
  (`does not apply`). The user's tree is never written.
- In the worktree, check only the changed crates/files:
  - `contracts::report` — a doc/body finding is two citations;
  - `arch::findings` / `test_findings` — a forbidden dependency, a missing
    public test;
  - `policy.frozen` — a frozen path refuses;
  - `prose_contradictions` on changed docs — a **proved** contradiction only;
  - `--scope` — an out-of-scope hunk is `narrow`; `--strict` refuses it.
- Rows: `finding` (two citations), `narrow`, `unknown` (an unchecked
  contract), `refused` (named). Exit `0` clean, `2` finding, `1`
  unknown/refused, `3` input.
- Tests: the fixture corpus below; no write, no suite. **Five of the seven
  fixtures are one-file patches**, so the common case is the one exercised
  most; the two multi-file patches prove the same law at N > 1.

## Slice 1 — the write (3–4 days, only after Slice 0 is measured)

```text
rheo heal --diff PATCH --goal CLAIM [--write] [--json]
```

- Reuse the Slice 0 receipt; on clean, apply the same `Change` in the
  worktree and run the declared suite for the **changed crate's covering
  scopes** (rule 347).
- **Revert oracle:** restore the base in the worktree and run the same suite.
  Still green -> `UnknownWeakOracle`; no write.
- Only on green: copy the patched files back to the real tree with a
  `.rheo/proposal/<id>/` backup and a digest receipt. A frozen path refuses;
  one mutation (`rheo_write`).
- The claim is "the suite witnesses the diff", never "mutants die".

## The corpus and the gate

Seven authored fixtures + three real cases. Five fixtures are one file; two
are multi-file, so the common case is the one exercised most:

| Case | Files | Expected |
|---|---|---|
| code + doc + covering test together | 3 | `clean` |
| doc threshold changed, body not | 1 | `finding` (doc vs body) |
| `Cargo.toml` dep vs guide no-link | 2 | `finding` (manifest vs guide) |
| frozen test edited | 1 | `refused` |
| unrelated file hunk | 1 (out of scope) | `narrow` |
| no-op change, suite green on revert | 1 | `UnknownWeakOracle` (Slice 1) |
| whitepaper sentence changed | 1 | `Unknown` / no finding |

Real: `8220fee6` (a lawful multi-file subset), `9f6ae6fd` (a one-file fix
with a test), and a seeded doc-only threshold on the fracture fixture (a
one-file, two-citation finding). Metrics: **0 false admissions**, **100%
two-citation findings**, **100% receipt verification**, and the measured p95
on changed crates.

Falsifiers: a doc-only threshold is admitted; a finding cites one side; a
frozen path is written; an out-of-scope hunk is applied; a weak oracle is
admitted; a natural-prose sentence is called a contradiction.

## Recommendation

Start **Slice 0**. The transaction is the easy part and is already built; the
read-only diff receipt is the capability, and its corpus is what makes Slice 1
safe. Win 2 and Win 3 wait for this receipt.
