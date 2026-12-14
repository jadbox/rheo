# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed four-task ledger is archived at
> [`docs/archive/tasks-2026-12-14-four-task-ledger.md`](./docs/archive/tasks-2026-12-14-four-task-ledger.md).
> The design conversation is
> [`docs/brainstorming/2026-12-14-prose-to-codegen.md`](./docs/brainstorming/2026-12-14-prose-to-codegen.md).
>
> **Current focus: prose-to-codegen and heal.** Review a document or an
> explicit feature prompt against a project, then propose additive or
> corrective code that passes the existing write gate. Codegen must not delete
> code; deletion stays `optimize`'s certified path.
>
> **Legend.** `[ ]` open; a landed slice uses `[~]`. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when a
> cited requirement, a generated edit, and an oracle agree.

## Starting point (evidence, not a task)

- `rheo heal` is a write gate, not a generator: it needs a goal and a proposed
  change, then checks the suite and the red-before.
- `rheo-code::proposal::{Change, ChangeSet}` already models
  `Delete | Update | Generate`, file edits, before-hashes, preview/apply,
  safe roots and an oracle; `apply` refuses a `Generate` with no edit and an
  existing file with no before (`crates/rheo-code/src/proposal.rs`).
- `proposal::proposals` already reviews missing tests as `Generate` rows, but
  they are review items with `Oracle::Refused` and no file edits.
- `rheo-build`/`build_into` deterministically assembles a program from one
  typed sentence and runs its tests. A Pacman-like maze prompt produced a
  generated core with 6 passing tests; a Breakout prompt refused at the missing
  motion law.
- `tmpagent/pacman` and `tmpagent/breakout` are manually gate-built games, not
  doc-derived codegen.
- `report`/`clarify` review project drift and missing tests, but do not produce
  code.

## 1. Feature specification — `[x]`

A document feature is a bounded requirement, not a prose summary. The row is
`rheo_code::feature_spec::FeatureSpec`; document and prompt parsers emit
`defined | ambiguous | missing` with a `Citation` span, inputs, outputs and
acceptance.

- [x] `FeatureSpec { id, claim, span, inputs, outputs, acceptance, status }`; a
  complete `Feature:` block or a `;`-separated prompt is `defined`; a partial
  block keeps its stated fields and is `ambiguous`; empty input is `missing`.
- [x] Acceptance is non-empty for `defined`; an unstructured prompt is
  ambiguous, never silently defined.
- [x] Stable id from `(source, line, claim)`; two blocks are two rows.
  Tests `feature_spec` 7.
- **Falsifier.** A `defined` row has no span or acceptance, silently fills an
  unstated behavior, or an ambiguous request is reported as generated.

## 2. Document-to-project review — `[x]`

Review is read-only and at feature level: map `FeatureSpec` rows to existing
code, contracts and tests.

- [x] `rheo generate --review <doc> --root <project> [--json]` emits
  `implemented | missing | broken | ambiguous` per feature with a feature span,
  code/coverage/contract citations and counts.
- [x] `missing` means no matching body or code symbol; a non-function symbol is
  `ambiguous`, not implemented; `broken` means a doc/body contract finding or
  a body with no test reachability; `ambiguous` names the undecided mapping.
  `plugin_lsp::TestedReport::reachable` now includes private functions reached
  from a `#[test]`; the public-only `tested`/`untested` policy is unchanged.
- [x] Pacman fixture: 4 features, 2 implemented (`step`, `ghosts_step`), 1
  missing (`warp_tunnel`), 1 ambiguous (`score`, a field). Breakout: 1
  implemented (`step`), 2 missing. An empty crate returns `missing`; test
  `feature_review` 9 (including the generated Pacman corpus). An empty
  `Feature:` or no block is ambiguous/missing.
- **Falsifier.** A missing feature is called implemented because a name
  matches, a non-function symbol is called implemented, or a broken feature is
  omitted because another test is green.

## 3. Deterministic generator adapter — `[x]`

The generator proposes code from a `defined` row; it never invents the spec.

- [x] `rheo_code::generator::generate_feature` selects the existing
  `ProgramPlan`/`assemble` backend from the feature sentence; no game-name
  branch and no LLM.
- [x] Produces one `Kind::Generate` `Change` with the feature citation, a
  generated-file citation, `FileChange`s (`before: None`), before-hashes, and
  `Oracle::Command("cargo test --quiet")` (or `node --test`).
- [x] A defined feature with no backend, a missing grid/motion, or a
  non-defined feature is a named gap with no changes; updates and deletions
  are not emitted here.
- [x] Maze and paddle-ball-brick fixtures generate additive changes; a
  bouncing-ball pong request is the motion gap; tests `generator` 10.
- **Falsifier.** A generated row cites no requirement, has no oracle, uses an
  LLM decision, or emits `Kind::Delete`.

## 4. Additive write gate — `[x]`

Codegen and heal share the existing `ChangeSet`/`heal` path; no second writer.

- [x] `generator::apply_generation` applies ready rows through
  `ChangeSet::apply` with `Accept::All`, no frozen paths, the row oracle, and
  restore on red. `ChangeSet::apply` now creates a generated file's parent
  directories under the safe root.
- [x] Empty project: a maze generation creates `Cargo.toml` and `src/main.rs`,
  runs `cargo test`, and leaves a green scaffold.
- [x] Existing project: an additive `src/added.rs` plus `mod added;` keeps the
  existing function and runs the suite; a red test restores both files.
- [x] Stale preview and `../escape` path refuse before writing; before-hashes
  are `None` for generated files and pinned for updates.
- **Falsifier.** A write bypasses `ChangeSet`, overwrites an existing file,
  writes outside the root, or leaves a red tree.

## 5. Existing-project heal — `[x]`

Heal is corrective codegen, not optimization.

- [x] `rheo_code::heal` admits `Kind::Update` only; a `Delete` row is refused
  by `heal_kind`. `update_function` replaces one Rust function item (including
  visibility and doc block) from `code_source::function_item`; `update_file`
  replaces one whole file.
- [x] `apply_heal` requires red-before: the row's oracle must fail on the
  current tree (`assert` or `compile`), and the same oracle must pass through
  `ChangeSet::apply` after writing. `RedWitness::is_new_surface` labels a
  compile-only witness.
- [x] A red/heal guard refuses any file edit whose `after` drops a `#[test]`
  name (`removed_test`). Unrelated functions, docs and tests survive; a red
  post-write oracle restores the file.
- [x] Fixtures: assert-red function repaired; compile-red new function labelled
  new surface; green preview refused (`red_before`); test removal refused;
  Delete refused; before-hashes pinned. Tests `heal` 5.
- **Falsifier.** Heal deletes code, removes a test, or calls a green unrelated
  suite a witness for the broken feature.

## 6. Pacman document corpus — `[x]`

The first positive doc-to-code target.

- [x] `crates/rheo-code/tests/fixtures/pacman.md`: 8 explicit blocks covering
  the program (20x20 maze), walls, player move (`step`), pellets (`scatter`),
  ghosts (`chase`), collision (`contact`), score (`collect`) and win/loss
  (`won`).
- [x] `parse_document` keeps 8 defined rows; `generate_features` makes exactly
  row 0 ready and names the other 7 gaps. The ready row generates the maze
  family through `ProgramPlan`/`assemble`; `apply_generation` writes the crate
  and its oracle passes.
- [x] Maze templates now define `won` (empty pellets), end the loop on a win,
  and cover player movement, ghost contact and last-pellet win in the contract
  tests. Generated count: 17 non-test bodies, 9 tests; demo prints
  `demo: 3 frames`.
- [x] Review of the generated project: 8 features, 8 defined, 8 implemented,
  0 missing/broken/ambiguous. The census test-attribute bug that hid `maze`
  after a closed test module is fixed (`has_test_attribute`).
- **Falsifier.** The doc is treated as a single prompt and the feature rows are
  lost, or generated tests do not exercise the stated rules.

## 7. Breakout motion component — `[x]`

Breakout is the missing-component control, not a hidden Pacman branch.

- [x] Added declared templates `ball_state`, `ball_motion` (paddle move and
  edge reflection), `center_spawn`, `brick_collision` (paddle return, brick
  removal/scoring, loss and win), `paddle_render`, `paddle_loop` and
  `brick_contract_tests`; `assemble_paddle` is selected by
  `ComponentKind::Motion` = `ball_motion`, not by a game name.
- [x] `paddle_game` selects the plan components from `paddle` + `ball` +
  `brick` behavior. A frobnicator with the same behavior produces the same
  plan/shape; `a 20x20 breakout with score` still names no motion and refuses.
- [x] Generated core is gated by its own 8 tests (`breakout_core` fixture:
  8 tests, 11 non-test bodies, `demo: 3 frames`), written only through
  `generate_feature` → `apply_generation` → `ChangeSet::apply`; no manual
  edits. The pong bouncing-ball gap remains named (`reflect a velocity`).
- **Falsifier.** Breakout is claimed generated without a motion law, or the
  generator special-cases the game name.

## 8. `generate_code` surfaces — `[x]`

Add the CLI/MCP surface only after tasks 1–7 are green.

- [x] `rheo generate <document|prompt> [--root DIR] [--write] [--json]`
  (also `--document FILE` / `--prompt TEXT`; `--review` keeps the read-only
  review) previews cited `Change` rows; `--write` applies them through
  `generator::apply_changes` → `ChangeSet::apply` with the row oracle and
  restore. No document/prompt refuses; a missing document refuses; an existing
  target refuses rather than overwriting; no `Delete` is admitted.
- [x] `generate_code` MCP tool exposes the same operation with `document`,
  `prompt`, `root`, and `write` (preview default, JSON report). It reports
  status, feature rows with spans/citations, oracle and write receipt, and a
  clarify response for ambiguous input.
- [x] Measured on the Pacman corpus: preview 8 features / 1 Generate change
  (row 0, `cargo test --quiet`) with root untouched; `--write` → written, 8
  implemented, 9 tests, receipt with applied id/files/oracle; rerun →
  `no_changes`. Ambiguous prompt (`build me a game`) → clarify, no files.
  Tests: `generate` unit 6, CLI `generate` 5, MCP `generate_code` 1, MCP tool
  list 1.
- **Falsifier.** The tool writes without a cited requirement, bypasses the
  gate, or generates from an ambiguous prompt without a clarify response.

## 9. Docs and boundaries — `[x]`

- [x] `README.md` and `docs/whitepaper.md` define `generate`/`generate_code` as
  **additive/corrective**, with `heal` as the corrective `Update` gate, the
  `ChangeSet` gate as admission, and `optimize` as the separate certified
  deletion/fold path. README lists the six MCP tools and the CLI `generate`
  surface; the whitepaper adds the codegen contract and falsifiers.
- [x] Published game-codegen denominator and boundary: Pacman 8 features / 1
  program row → maze family (17 bodies, 9 tests, 8/8 review implemented);
  paddle-ball-brick behavior family (11 bodies, 8 tests, frobnicator parity);
  name-only "breakout", pong bouncing motion, arbitrary game prose and general
  high-level game synthesis refuse/are not claimed. `tmpagent` is not the
  oracle.
- **Falsifier.** Docs claim a general prose-to-game generator, or call codegen
  an optimizer.

## Post-codegen user testing — 2026-12-14

Uncommitted scratch scenarios live under git-ignored `tmpagent/user-testing-2026-12-14/`.
- [x] Codegen document/prompt scenarios: Pacman maze, paddle-ball-brick, and a
  pong refusal; prose `what is` queries and code `explain`/`check`/`report`/
  `simplify` scenarios exercised.
- [x] Polish: duplicate cut ledger retains a test-reachable owner even when an
  untested copy sorts first; reports/ledger agree on the removed copy. Test
  `report_verb` 6.
- [x] Polish: codegen reports only blocking refusals on success, clears
  generated gaps after write, and looks up missing concepts in the global
  library as cited advisory passages (strict term/gap overlap; never code).
  Tests `generate` unit 7, CLI `generate` 6.
- [x] Polish: prose "The door is open/closed" remains a state change, not a
  contradiction (no false finding); no code change needed.
- [x] Polish how-to ask: book-backed code-example lookup requires two
  matching artifact words (one for a single-word artifact), treats a generic
  "hello world output" request as the document's canonical example, and
  refuses an unrelated book listing instead of falling back to its opening
  example; prose lines after a code block no longer leak into the heredoc;
  parts/dependencies still resolve from the full document. Tests: plugin-bash
  44, CLI 80 (including how-to, contextual how-to and cargo-question).
- [x] Multi-book answers: implicit-library how-to questions retrieve cited
  passages across all matching books (`sources: N library document(s)`; JSON
  witness rows carry document/page/quote); code-example planning tries
  candidate books in order until one has a matching unit; codegen missing-
  concept lookup cites passages from multiple books (shared `library::passages_for`
  / `resolve_basis_candidates`). Explicit folder/reader/file scope keeps its
  named target. Tests: CLI how-to multi-book code + multi-book answer, generate
  multi-book concept lookup.

## Guardrails

- One `Spec`/`Effect`/`Span` representation; no second codegen ontology.
- No LLM in the answer or generation decision; a model may propose outside the
  authority, but the deterministic backend/gate decides.
- Rust is the active target; games are a test family, not a law.
- Existing code is preserved unless the feature explicitly updates that
  contract; codegen never deletes.
- Every generated write is a `ChangeSet` row with a citation, a before-hash,
  an oracle, and a restore path.
