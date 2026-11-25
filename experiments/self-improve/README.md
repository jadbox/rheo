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

and records the result in `self-repair.jsonl`. Main is untouched.

Measured:

| Case | Fixed | Seconds | Action |
|---|---|---:|---|
The bank now has ten import cases (`HashMap`, `BTreeMap`, `VecDeque`,
`HashSet`, `BTreeSet`, `LinkedList`, `BinaryHeap`, `Arc`, `Mutex`, `Path`) and
one refused missing-function case. All ten imports are fixed in 0.18–0.71 s on a
warm target; the missing function returns
`unknown: no attested repair for this failure` in 0.15 s.

A structural missing-`pub` mutant is recorded in
`self-repair-structural.jsonl`. The first worktree run refused because the
harness `PATH` omitted rust-analyzer. With the host `PATH`, the hint is found;
the provider escalates rust-analyzer's `pub(crate)` candidate to `pub` when the
red/green oracle demands it. Result: **fixed in 15.76 s**. Manifest-first LSP
detection also prevents helper Python scripts from stealing a Cargo workspace.
This is a self-repair **measurement**, not a claim that Rheo can redesign
itself. Structural edits still need a human.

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
```

returns the retained import repairs and the structural visibility repair, with
timings and actions. A
refusal with a reason is a case too; it is not a rule. A repeated derivation
may become a lemma only with a held-out gate.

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
Final: **9 answered, 1 unknown, 10/10 clean, 5/10 fully supported**. Strong
definitions ignore reported/modal markers inside the definition, which fixes
the `refused` row. No false answer remains.

## Next measurements

1. A structural mutant in another crate (wrong type or missing `pub`).
2. The full `README.md`/whitepaper/task ledger as the self-knowledge corpus.
3. Review cost per accepted self-repair and a human approval gate.
