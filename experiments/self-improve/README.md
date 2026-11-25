# Self-improvement lab

Rheo is a work tool, not a self-modifying oracle. The loop is:

```text
observe -> diagnose -> propose -> verify -> retain -> retrieve
```

Every accepted change needs a reproduction, an oracle, a certificate, and a
measured before/after. Main is never edited by an automated run.

## Observation

`scripts/self-audit.py` writes `experiments/self-improve/audit.jsonl`:

- TODO/FIXME, `todo!`/`unimplemented!`, `dbg!`, `#[allow(dead_code)]`, with
  file and line;
- the twenty largest Rust files;
- optional clippy warnings (`--clippy`).

Baseline on this tree: **22 observations** — 20 large-file rows and two
`#[allow(dead_code)]` rows. The first pass found three false positives (a grep
example and a generated probe string); the scanner now requires `TODO:` /
`FIXME:` and ignores `todo!` inside a quoted line. That is how a work ledger
should improve: a false observation is a case, not noise to hide.

Largest files:

```text
7571 crates/rheo-cli/src/bin/rheo-llm/ask.rs
4136 crates/plugin-bash/src/lib.rs
3503 crates/rheo-read/src/query/mod.rs
2706 crates/rheo-cli/tests/cli.rs
2545 crates/rheo-serve/src/lib.rs
```

The size list is context, not a score. A large file is a candidate for a
structural cut, not an automatic failure.

## Self-repair

`scripts/self-repair.py` creates a detached sibling worktree, appends one
missing-type probe to `crates/plugin-calc/src/calculation.rs`, runs:

```bash
rheo-llm ask --root WORKTREE --repro "cargo check -p plugin-calc" \
  --lsp none --allow-unsandboxed "Fix the failing code"
```

`python3 scripts/self-repair.py --gate` also runs
`cargo test -p plugin-calc` after each repair (10/10 passed).
`--keep` leaves the worktree in place for human review; the script never
commits or pushes.

`scripts/self-accept.py` is the one-patch approval gate. Without `--approve` it
refuses. With approval it applies the reviewed patch in a detached worktree and
runs the named gate; the probe ran `cargo test -p plugin-calc` (5/5) in 0.95 s.
It never commits. The probe records a diffstat and duration:
1 file, 2 lines, 5 tests, 1.37 s.

A patch that adds no test is refused unless `--no-test-reason` explains why;
rows record `has_test` and the reason. The probes: a comment-only patch is
refused (exit 1), the same patch with a reason is accepted with
`has_test: false`, and a patch adding `crates/plugin-calc/tests/accept_probe.rs`
is accepted with `has_test: true`, its test running and passing.

and records the result in `self-repair.jsonl`. Main is untouched.

Measured:

| Case | Fixed | Seconds | Action |
|---|---|---:|---|
The bank now has ten import cases (`HashMap`, `BTreeMap`, `VecDeque`,
`HashSet`, `BTreeSet`, `LinkedList`, `BinaryHeap`, `Arc`, `Mutex`, `Path`) and
one refused missing-function case. All ten imports are fixed in 0.18–0.71 s on a
warm target; the missing function returns
`unknown: no attested repair for this failure` in 0.15 s.

Four structural mutants are recorded in `self-repair-structural.jsonl`, across
three crates, each in a detached worktree with the oracle and a per-case gate:

| case | kind | fixed | minimal | time |
| --- | --- | --- | --- | --- |
| `plugin-calc-private-parse` | missing `pub` (E0603) | yes | yes | 15.74 s |
| `plugin-calc-borrowed-question` | owned `String` for `&str` (E0308) | yes | yes | 7.78 s |
| `rheo-read-extra-argument` | extra argument (E0061) | yes | yes | 9.21 s |
| `rheo-serve-extra-argument` | extra argument (E0061) | yes | yes | 13.85 s |

The third is an extra argument in `rheo-read`: rustc's "remove the extra
argument" deletes three characters on attempt 1, the final diff is empty, and
`cargo test -p rheo-read` passes. The worktree gate links the local `corpora/`
and `training/` entries; without them the held-out prompt test falls below its
0.60 floor, so a bare worktree gate reports a false failure.

At first the second fix was `&question.to_string()`: green and gated, but not
the original. rustc's own suggestion ("try removing the method call") is now
merged with the LSP actions and both are ordered by inserted text, so the
deletion wins and the final diff is empty. The widened `pub` variant is a
fallback, so it queues behind `pub(crate)`; the cross-crate case still widens
because the narrower candidate fails the reproduction. Each row records
`verified`, `minimal`, and `gate` separately. The first mutant's earlier refusal was a harness `PATH` that
omitted rust-analyzer; manifest-first LSP detection also keeps helper Python
scripts from stealing a Cargo workspace. This is a self-repair **measurement**,
not a claim that Rheo can redesign itself. Structural edits still need a human.

## Case bank and self-learning

`self-repair.jsonl` is the first case bank. A case keeps:

```text
problem, context, diagnostic/action, oracle (cargo check -p ...),
outcome, duration, diff, source spans
```

Retrieval uses structural keys: diagnostic code, file kind, language, and
oracle. It must not use string similarity or embeddings.

```bash
python3 scripts/self-retrieve.py --diagnostic E0425
python3 scripts/self-retrieve.py --diagnostic E0603
python3 scripts/self-retrieve.py --rule scope_quantifier
python3 scripts/self-retrieve.py --schema scoped-property
```

The bank is 42 cases under three structural keys: 20 definition rows
(`definition_selection/property/term-definition`), 7 scope-fold rows
(`scope_quantifier/coverage/scoped-property`), and 15 repair rows. Definition
and scope rows are regenerated by `scripts/self-language.py` from measured
runs, never authored. The answer-gap case
`empty_and_unindexed_scopes_are_unknown` is retrievable by schema.
Per-case timings go to `language-timings.json`, not the case rows, so a rerun
does not dirty the bank with jitter. `python3 scripts/self-language.py --check`
holds the bank to
`language-baseline.json` and fails on a drop (contract 10/10 clean and
supported; full docs 10 clean / 10 supported; scope 7/7). A
refusal with a reason is a case too; it is not a rule. A repeated derivation
may become a lemma only with a held-out gate.

## Retrieval in the engine

`scripts/self-cases-rhl.py` projects the bank to `cases.rhl` and asks the
reasoner one ground query per case:

```bash
python3 scripts/self-cases-rhl.py --check
rheo-llm experiments/self-improve/cases.rhl \
  -p "retrievable(plugin_calc_private_parse, e0603)" --proof
```

Result: **6 scans, 88 matches, 2.7–12 ms, 0 disagreements**. The same atoms as
117 ground queries cost **1,008.8 ms** in one process. A hit is `inferred`
with a proof over `@src`-tagged observations; the scan reports each binding.

A single cross-key view also exists: `retained(case, key, value)` covers case,
diagnostic, language, rule, relation, schema, and the derived flags. One scan
returns **337 matches in 5.0–7.8 ms**, against **88 matches in 4.3–4.8 ms** for
the six targeted scans. It is correct but not cheaper: it returns every
attribute. Use targeted scans for retrieval, the view for a full case dump. Legal rules enforce the guardrails:
`actionable` needs a passed gate, `attested` needs an answered, clean, fully
supported row, and `unattested` names any repair without a gate.

The first run proved `unattested` for the structural fix: it had no gate. The
structural script now runs `cargo test -p plugin-calc` for both structural
cases and records `gate: true`. Deleting one `gate_passed` fact makes the check
exit 1, so the program is falsifiable.

## Candidate trace

`rheo-llm ask --trace FILE` appends one JSON row per candidate the oracle saw:
`attempt`, `source`, `title`, `fallback`, `inserted`, `edits`, `files`, and
`chosen`. The ranking is therefore checkable as data:

```text
plugin-calc-private-parse
  1 refused fallback=0 inserted=5  LSP code action | Remove all unused imports
  3 refused fallback=0 inserted=11 LSP code action | Change visibility to pub(crate)
  5 CHOSEN  fallback=1 inserted=4  LSP public visibility | Change visibility to pub
plugin-calc-borrowed-question
  1 CHOSEN  fallback=0 inserted=0  LSP code action | try removing the method call
```

The trace is folded back into the bank as review cost: `cost(case, key, value)`
holds attempts, refusals before the winner, inserted text, and the winner, and
a rule projects it into `retained`. Retrieval can order by it:

```bash
python3 scripts/self-retrieve.py --diagnostic E0425 --by-cost
python3 scripts/self-retrieve.py --compare
# 6 keys, 1 reorder under review cost
```

The E0425 group keeps the same eleven cases but now leads with `Arc` (20
inserted) instead of `HashMap`; rows without a trace keep their bank order.
Both structural scripts and the import script pass `--trace` and keep the rows
under `candidates` in their JSONL. Human review minutes are not measured here;
they need a person.

## Guardrails

- Worktree or branch; no automated main edits.
- Human approval before commit.
- A regression test lands with every accepted fix.
- The gate, checker, and rule-pack semantics are not self-edited without
  external review.
- Every accepted change has a before/after measurement.

## Self-knowledge measurement

`scripts/self-knowledge.py` asks ten questions over a closed contract excerpt.
First run: 10 answered, **one unsupported** (`Unknown means no ...` read as a
negated claim). `Support::check_mention`/`check` now ignores negation inside a
definitional cue (`means`, `refers to`, `defined as`), with a regression test.
Second run: **10/10 answered, 10/10 supported**, 0.02–0.06 s.

The full README/whitepaper/task ledger was then projected to prose and indexed.
First result: 10 answered, 2 fully supported. Unsupported passages were
filtered; an empty passage set became `Unknown`. Definition selection then
prefers a sentence that starts with the term and carries a definitional cue.
A definition answer now cites the supported definition and drops its mention
rows; unsupported definition candidates are dropped when a supported one
exists. Final: **10/10 answered, clean, and fully supported** (from 5/10). The
blind definition holdout still passes. Scoring also changed: a
missing or garbled run used to count as 10/10; it is now `missing` and exits 1
(`--reader /bin/false` gives 0/10). A non-default `--reader` is a dry run and
writes nothing, so a falsifier cannot overwrite the retained rows.

The last `Unknown` was a corpus gap, not a reader fault. The full docs
mentioned `observation` three times and never defined it, so the reader
returned `no supported passage for observation` and abstained. The contract
already had `An observation is a source fact with a span.` That sentence now
stands in the whitepaper's provenance section, and the rerun cites it.

## Simplification

`scripts/self-simplify.py` asks whether a rule earns its place. Four states,
never merged:

| state | meaning | action |
| --- | --- | --- |
| `duplicate` | another rule in the file has the same canonical key | engine compaction already merges it |
| `redundant` | it fires; deleting it leaves every derived atom derived | removable, model checked |
| `unwitnessed` | it fired nowhere, so the same result proves nothing | refused |
| `load-bearing` | deleting it changes the model | keep |

The comparison is `pointwise_hash` plus atom counts. `proof_hash` is never used:
it digests the program, so it moves whenever a rule is removed, even when the
model is identical.

```text
$ python3 scripts/self-simplify.py tests/gold/*.rhl experiments/self-improve/cases.rhl
4 duplicate, 3 redundant on input, 26 unwitnessed, 63 load-bearing across 33 programs
12 invalid fixtures skipped
```

The three input-redundant rules are `p(?x) :- p(?x)` in `sort-valid.rhl`, the
general `interactive_element(?e)` rule in `html5-paraphrase.rhl` whose single
instance a ground twin also derives, and `rust-ownership.rhl` line 86, where a
two-literal rule is covered by a three-literal one *on this fixture only*.

That last one is the limit, and it is not a bug: closure equality on one
program is not equivalence. `--write` therefore re-runs the engine on the
reduced file and refuses when the model differs. The bank comes out unchanged —
`unattested` is unwitnessed, not redundant, so it is not deleted.

## Review cost

`scripts/self-review-cost.py` clocks a person, not a machine:

```bash
python3 scripts/self-review-cost.py list
python3 scripts/self-review-cost.py start plugin-calc-missing-arc-import
python3 scripts/self-review-cost.py stop  plugin-calc-missing-arc-import
python3 scripts/self-review-cost.py report
```

Wall-clock minutes between `start` and `stop`, written to
`experiments/self-improve/review-cost.jsonl`. No minutes are recorded, so no
review-cost claim is made.

## Next measurements

1. Human review minutes per accepted patch, through the instrument above.
2. A fix run records its candidate order, so a regression in edit-size ranking
   shows up as data rather than a test diff.
3. A repair case where the patch applies and the gate fails, so `unattested`
   gains a witness and the bank can express the dangerous state.
4. Anti-unification over a translator-generated ledger. On the 33 hand-written
   fixtures it yields nothing: 78 of 88 parents over-derive, and the 3 that fit
   their fixture fail elsewhere. `docs/brainstorming/2026-11-25-fold-finding.md`
   explains why: the operator only weakens, and weakening cannot compress a
   monotone fragment.
5. The numeric-consistency case in `tasks.md` §8: a phase sum past a deadline
   must answer `infeasible` and name the conflicting sentences. The solver half
   works; sentence extraction, `+` in a right-hand side, and printing the
   conflict set do not.
