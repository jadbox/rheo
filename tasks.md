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
- [ ] One `Request` enum (`Question | Repair | Construct | Action`) and one
      parser shared by `rheo ask`, `rheo -p`, and repair.
- [ ] One `Outcome` (`Answered | Unknown | Refused`) with a reason code and a
      documented exit code.
- [ ] Golden route table (`prompt × flags → route/outcome`) through every
      entry point; no code/action intent falls through to document retrieval.

## 6. One repair candidate loop

- [x] First slice: every single-step source constructs the same `Candidate`
      (`source`, `title`, `edits`); `try_candidate` owns apply, reproduction,
      ledger, and restore.
- [ ] `RepairSource` iterator: LSP, compiler, completion, SARIF, dependency,
      planner, and attested repair emit candidates in a declared order.
- [ ] One table for precedence; adding or removing a source is one row.
- [ ] Existing 14-case Rust matrix and Python/TypeScript/Go cases unchanged.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 784 tests / 145
      binaries, 0 failed.
- [x] `cargo clippy -p plugin-bash -p plugin-lsp -p rheo-reason -p rheo-repair
      -p rheo-cli --all-targets` — clean.
- [x] Measured scenarios and boundaries:
      [`experiments/codegen/README.md`](./experiments/codegen/README.md).
