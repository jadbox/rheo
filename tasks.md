# Tasks — code generation and fixing

Prior ledger: [`docs/tasks-archive/2026-11-26-tasks.md`](./docs/tasks-archive/2026-11-26-tasks.md)

## 1. Baseline: Python LSP

- [x] Test a Python code-generation prompt. Result: refused. `rheo-build` has
      no Python target and no attested Python source is in the library; the
      refusal is explicit, not a guess.
- [x] Test a deliberate Python error through LSP. `pyright 1.1.414` reports
      the undefined name; a matching completion supplies the import edit and
      the reproduction goes green. `Pattern` imports as `from typing import
      Pattern`.
- [x] Record the server and its limit: pyright offers no code actions for the
      undefined-name diagnostic, and its auto-import list omits `pathlib.Path`.
      A name it does offer is fixed; `Path` is refused, not guessed.

## 2. Baseline: Rust project generation

- [x] Test project scaffolding from prose. Result: refused with
      `project scaffolding is not attested`; the earlier path emitted an
      unrelated book listing and is now closed.
- [x] Dependency insertion: a compiler error naming an unresolved crate
      (`E0432`/`E0433`/`E0463`) runs `cargo add <crate>` under a tree backup,
      then the same reproduction. Measured with `serde_json`.
- [ ] Generate a Bevy window with a blue square. No attested Bevy source is in
      the library; the request is refused. The dependency path is available
      once code names the crate.
- [ ] Build/check a Bevy project. The dependency and build cost are outside
      this budget; not measured.

## 3. Follow-up edit: image replacement

- [ ] Change a blue square to `someimg.jpg`. No attested edit source or code
      plan; the prompt is refused rather than routed to a document question.

## 4. Robustness gaps

- [x] Dependency insertion from compiler evidence. Prose dependency requests
      are still refused unless a compiler names the crate.
- [ ] Asset creation/selection.
- [x] LSP startup and multi-file edits: Python auto-import, TypeScript local
      import, Go two-import composition, Rust cross-file visibility.
- [ ] Build timeout, network, and disk budget. `cargo add` is refused when it
      cannot run; long reproductions still have no explicit timeout.
- [x] Unknown/ambiguous prompts abstain. Code-intent and project guards stop a
      code request from falling through to a book answer.

## 5. One front door: typed request, one router, typed outcomes

- [x] First slice: the scope fold and the single-document reader build the same
      filtered index (`build_filtered` with WordNet); scope caches bump to
      reader v25. A scope answer can no longer come from a weaker index.
- [x] First slice: a term question over a scope leads with the subject and its
      first cited passage (`mouse — passage: ...`). Yes/no questions keep
      `yes:`/`no:`; who/entity questions keep `yes:` witnesses.
- [x] Typed `Request`/`Intent` classifier and a golden prompt route table;
      `ask` repair intent and `agent` action/construct routing use it.
- [x] Shared repair flag parser (`route::parse_common`) feeds `ask` repair
      and `fix`; the repair prompt no longer re-scans flags by hand.
- [x] The common parser feeds `agent`/`-p` as well; agent-specific flags are
      parsed from `rest`.
- [x] The ask question flags read from `rest`; the profile option surface is
      unchanged.
- [x] `Outcome` (`Answered | Unknown | Refused`) with a stable reason code,
      JSON fields, and the reader/scope exit contract: answer 0, unknown 1.
- [x] Profile `ask` emits `outcome`/`reason_code` in JSON and uses
      `refused: support failed` for a failed support gate.
- [x] Repair JSON carries `outcome`/`reason_code` for answered and unknown.
- [x] Timeout refuses with `refused: reproduction exceeded Ns`; unknown and
      answered JSON carry outcome/reason_code.
- [x] Repair text now opens with `outcome: answered`; unknown is `unknown:`
      and timeout is `refused:`, matching the reader's 0/1 contract.
- [x] Flag-aware golden table for repair: root, repro, lsp, prompt, and the
      unknown-ask-flag deferral.
- [x] Golden entry-point table: unsupported code, shell action, attested
      construction, and `ask` repair, with flags and outcomes. No code/action
      intent falls through to document retrieval.

## 6. One repair candidate loop

- [x] One `Candidate` action (`Edits` or `Command`) and one `try_candidate`
      gate for apply, reproduction, ledger, and restore.
- [x] One candidate loop: `SOURCE_ORDER` asks each source for candidates;
      LSP, compiler, completion, SARIF, dependency, and attested repair feed
      the same loop. The planner is a terminal source in the same order.
- [x] Top-level precedence table (`SOURCE_ORDER`); adding or removing a
      top-level source is one row plus one match arm.
- [x] Compiler and completion candidates are collected inside the LSP source;
      the planner runs at its table position.
- [x] Existing Rust/Python/TypeScript/Go matrix unchanged under the loop.

## 7. Answer-surface polish

- [x] Scope answers lead with the subject, the answer kind (`definition`,
      `passage`, `mention`), and the cited rows. A display cap shows five rows
      and counts the rest; JSON and the certificate keep every witness.
- [x] Scope witnesses rank by kind before document order (`definition` before
      `passage`, `mention`, `measurement`, `witness`).
- [x] Definition label guard: only a `Definition` verdict emits `definition`;
      OCR and dictionary fragments stay `passage` or `mention`, rank below
      definitions, and keep the exact quote.
- [x] Clean property case: a clean definition (`A mouse is a small rodent...`)
      answers `mouse — definition` and exits 0; the noisy library case exits 1
      with `mouse — passages`.
- [x] First clean property gold: ten definitions answer `term — definition`
      with outcome answered; a noisy passage answers `term — passages` with
      outcome unknown and exit 1.
- [ ] Full clean-subset property gold: 30 questions and false-definition /
      false-answer rates.
- [x] Reader and scope emit `outcome` and `reason_code` in JSON; scope exits 1
      for `unknown`. The profile and repair surfaces still need the same
      mapping.
- [x] One answer contract across reader, scope, profile `ask`, and repair:
      `answered` 0, `unknown`/`refused` 1; JSON carries outcome/reason_code.
- [x] `ask --why` for discovery/scope: prints outcome, kind, first witness,
      ranking order, and coverage on stderr without changing the answer or
      certificate.
- [x] `ask --why` for profile answers: prints outcome, support, scope, and
      row counts on stderr.
- [x] Library code requests use `refused: no attested source ...`; profile
      support failure uses `refused: support failed`; reader/scope use
      `unknown:`/`refused:`.
- [x] Repair parse/refusal messages use the `refused:` prefix; unknown and
      answered keep their outcome fields.
- [x] Code-editor boundary in the README: construction needs an attested
      source; repair needs a reproduction; no framework or asset templates.
- [x] Wall-clock reproduction budget: `--timeout SECS` wraps the reproduction
      and dependency command; a green timeout restores the tree; the refusal
      names the limit. Tests cover red timeout and green-timeout restore.
- [x] The bubblewrap sandbox denies network by default; a live test attempts a
      socket and asserts failure.
- [x] Disk floor: `--min-free-mb N` refuses a repair before it starts when the
      volume has less free space than the named floor.
- [ ] Dependency growth budget: measure the build footprint and refuse before
      it exceeds a named limit (the floor prevents exhaustion, not growth).

## 8. One derivation law: language and optimization

**Language is proof search over spans. Code optimization is proof search over
rewrites. Both use one derivation: goal, attested steps, hard oracles, soft
cost, certificate.**

### Language

- [x] Property questions (`qualities of`, `properties of`, ...) require a
      `definition` kind. Passages and mentions are evidence: they render as
      `passages`/`mentions`, set `outcome = unknown`, and exit 1.
- [ ] Frame-first translator: every clause instantiates a frame (predicate,
      roles, tense, polarity, modality); an unmapped slot refuses.
- [ ] Ambiguity is a set of derivations, not an early choice. Answer only when
      one survives support; otherwise ask a constrained clarification.
- [ ] Discourse as intervals: anaphora, negation, reported speech,
      conditionals, and scope share the ledger; no separate coreference pass.
- [ ] Failure becomes a case with a span and a held-out paraphrase gate; no
      unproved lexicon entry.
- [ ] Structure-based retrieval by frame/role/schema; no BM25 or vector
      fallback in the default answer path.

### Code optimization

- [ ] Optimization catalog: each transformation has pre/post conditions and a
      source span (`with_capacity`, `entry`, clone removal, allocation
      hoisting, iterator fusion, borrowing, formatting fast path).
- [ ] Hard equivalence first: tests, property tests, MIRI for unsafe; a faster
      wrong program is rejected.
- [ ] Benchmark oracle: accept only a measured win on a named metric (p50/p95,
      CPU, allocations, instructions, binary size, compile time) with
      environment and variance. A static cost model only ranks.
- [ ] Profile-to-span loop: `perf`/flamegraph hot functions map to source
      spans; propose local rewrites; keep Pareto improvements; restore on
      failure.
- [ ] LP for numbers, not syntax: capacities, workers, chunk sizes, retries,
      features under budgets; compiler and benchmark verify.
- [ ] Pareto frontier across time, memory, size, and compile time; no scalar
      score hides a p95 regression.
- [ ] Certificate: baseline hash, candidate diff, equivalence, benchmark
      statistics, environment, cost model, rejected candidates.

### First experiments

- [x] First clean property case: definition is answered, noisy passages are
      unknown.
- [x] First language shape gold: ten clean definitions plus a noisy control.
- [ ] Full language shape gold: a clean three-book subset, 30
      definition/property questions, answered/unknown/false-definition/span
      validity.
- [x] Two optimization cases: `Vec::new` + push vs `with_capacity` (allocations
      20 → 1) and `contains_key` + insert vs `entry` (hash work 3.8M → 2.8M).
      Exact equality, deterministic hard metric, p50/p95 wall time as soft
      evidence. `experiments/optimization`.
- [ ] Rust optimization suite: the remaining six cases with tests and
      Criterion; report Pareto and false optimizations.
- [x] Shared derivation schema: `Ledger`/`RulePack` verifies a language step
      and an optimization benchmark step under one checker; repair already
      uses the same schema. A slower candidate fails the oracle. The reader
      certificate remains a separate projection.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 798 tests / 146
      binaries, 0 failed.
- [x] `cargo clippy -p plugin-bash -p plugin-lsp -p rheo-reason -p rheo-repair
      -p rheo-cli --all-targets` — clean.
- [x] Measured scenarios and boundaries:
      [`experiments/codegen/README.md`](./experiments/codegen/README.md).
