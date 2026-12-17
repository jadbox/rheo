# Tasks — Rheo testing planner and gated codegen

> **Fresh list, 2026-12-16.** Prior media-review and vision-queue work is
> archived at
> [`docs/archive/tasks-2026-12-16-media-review-and-queue.md`](./docs/archive/tasks-2026-12-16-media-review-and-queue.md).
> Design: [`tmpagents/testing-planner.md`](./tmpagents/testing-planner.md).
>
> **Focus: codegen emits code, a deterministic test plan, and an observed
> expectation report; failures are counterexamples.** One runner lives in
> `rheo-host`; CLI/MCP/service only render it. The generated test projects live
> under `tmpagents/`; Rheo is the only writer of generated project code.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- [x] **T1 — TestPlan IR and matcher (`rheo-code`).**
  Define `TestPlan`, `TestCase`, `Step`, `Action`, `Assertion`, `OcrText`,
  `TestReport`, `CaseResult`, `Mismatch`; canonical plan/report IDs exclude
  volatile paths/timings; matching is total (matched/mismatch/refused).
  *Falsifier:* a refused assertion reports matched; plan ID changes with a temp
  path; silent skip status exists.

- [x] **T2 — Shared OCR helper and host observer (`scripts/ocr-image.sh`,
  `rheo-host::ocr`).**
  Extract the Tesseract per-image invocation and language/tool checks from
  `pdf-to-text.sh` into one helper used by both PDF rendering and HUD image OCR.
  Wrap with `rheo-host::ocr::read_image`, reusing `learn::normalize_text` and
  `ocr_noise_reason`; record engine/lang/psm/raw/normalized/noise.
  *Falsifier:* PDF OCR output changes; HUD image requires a second flag table;
  missing language skips instead of refusing.

- [x] **T3 — One runner and report writer (`rheo-host::test_runner`).**
  Execute actions (process, explicit shell, service start/stop), observers
  (text/file/sqlite/ocr/frame), cached capability probes, bounded hashed
  streams, process-group teardown, isolated temp dirs, JSON + text report.
  *Falsifier:* a timed-out child leaks; output tail is unbounded; a missing tool
  produces skipped instead of refused; runner duplicated in CLI.

- [x] **T4 — SQLite key-value CLI capability and test plan.**
  Parse declared `Feature`/`Inputs`/`Outputs`/`Acceptance`/`Storage` fields;
  deterministic SQLite KV backend (linked system `libsqlite3`), generated crate
  with write/read/delete/list; derive cases write-then-read,
  delete-then-read-refuses, sqlite-row-persisted; refuse missing declarations
  and unsupported acceptance by name. Kill seeded mutants.
  *Falsifier:* a mutant survives all cases; wrong CLI behavior matches; SQLite
  file state not checked independently; generated crate needs network fetch.

- [x] **T5 — Hook build/generate to preview, execute, report.**
  `rheo build ... into DIR` and `rheo generate` carry the plan preview, run it
  through the one runner, emit `.rheo/reports/<plan_id>.json`, include report in
  JSON output, fail non-zero on mismatch, restore on `generate --write` red.
  Retain static crate tests as fast layer.
  *Falsifier:* build prints fixed stdin demo for a plan-capable family; report
  file missing; failing plan still exits zero; second write path.

- [x] **T6 — HTTP driver and service lifecycle (`curl`).**
  StartService/StopService with readiness probe, `Http` action via curl argv,
  HTTP status/header/body/json assertions. Prove against a small fixture server.
  *Falsifier:* shell interpolation of headers/body; leaked server on timeout;
  curl missing silently skips.

- [x] **T7 — Display driver, frame and OCR observers.**
  Isolated Xvfb display + xdotool/wtype input + capture backend (ffmpeg/import),
  frame region assertions, HUD `OcrText` through shared Tesseract path. Prove
  with a tiny test window/frame fixture and HUD OCR mutant; refuse missing
  tools/display.
  *Falsifier:* inputs hit the user display; OCR path diverges from PDF helper;
  changed HUD text still matches.

- [x] **T8 — ChangePlan witness/receipt integration.**
  Runner returns existing `Witness` plus report; receipt stores
  `test_plan_digest`/`test_report_digest`; `receipt --verify --replay` compares
  stable projection; old receipts still parse.
  *Falsifier:* second verification type duplicates Witness; replay hashes
  timings; old receipt fails parse.

- [x] **T9 — Final dogfood: visually accurate Pacman with input-driven tests.**
  Rheo is the only writer under `tmpagents/pacman-final/`; generated game has
  recognizable Pacman maze, pellets, player, ghosts, score and keyboard input;
  test plan drives arrow/wasd inputs and checks rendered output/state/score;
  failing checks feed back to Rheo for at most 3 codegen iterations before a
  final report. Capture report and final verification output.
  *Falsifier:* generated project hand-edited; no input-driven test; loop exceeds
  3 iterations; final report lacks observed/matched details.

- [x] **T10 — Form composition and explicit presentation.**
  Replace planner if-chain and family assembly with composable high-level
  concepts (`requires` closure, named conflicts); assembly iterates plan
  components only; presentation (`graphics:` field/directive) supplies role
  shapes/glyphs, defaults neutral, strips directives before form selection,
  and refuses unsupported vector surfaces; terminal glyphs are supplied
  explicitly (`actor=C adversary=M collectible=. wall=#`). Remove the canned
  Pac-Man level and hardcoded Pac-Man scenes; vector plan observes SVG frame
  files.
  *Falsifier:* renaming the product changes components; a ghost shape appears
  without an explicit presentation; a presentation token selects a game form;
  a template still embeds the classic maze or Pac-Man colors.

- [x] **T11 — Spatial form vocabulary and explicit level (`rheo-reason::spatial`).**
  Define `SpatialFormSpec`/`Layout` with obligations, normalized rows, actor
  and adversary starts, portal row, symmetry, enclosure metadata. Generate
  `pillar_maze` and `portal_maze` (symmetric corridors, central gated enclosure,
  wrapping side portals, connected free cells); validate every invariant by
  name. Parse explicit `level:`/`Level:` rows (`@` actor, `E` adversary, `#`
  wall, `|` row separator) with dimension/border/start/connectivity validation.
  `ProgramPlan.spatial` carries the resolved layout and actor start.
  *Falsifier:* a canned level array remains in a template; an invalid layout
  or wrong grid shape matches; a portal maze lacks symmetry/gate/connectivity.

- [x] **T12 — Component-driven spatial emission and state-selected glyphs.**
  Emit layout constants (`LAYOUT`, `ACTOR_START`, `GHOST_STARTS`, `PORTAL_ROW`,
  `LAYOUT_SYMMETRIC`) from the spatial form; templates consume them instead of
  generating geometry. `maze_step` wraps at the portal row, `chase_step` reads
  spatial adversary starts, `maze_contract_tests` checks border/symmetry/wrap.
  Extend `Presentation` with explicit `role.state=glyph` variants and render
  actor heading glyphs (`actor.up=^ actor.right=> ...`); states with no kinetic
  form refuse by name.
  *Falsifier:* a template still owns the layout algorithm; actor glyph ignores
  direction; an unmodeled state variant is silently accepted.

- [x] **T13 — Spatial layer in form composition and test citations.**
  Select the spatial form from explicit `spatial:` or structural cues
  (`tunnel`/`portal`/`wrap`/`symmetric`/`ghost house`/`arcade`) alongside
  behavior concepts; reject spatial inputs on non-maze surfaces and conflicting
  `level:`/`spatial:` directives. Cite spatial obligations in the `maze` test
  plan (`<spatial-form:...>`), and keep the generated layout constants in the
  source evidence chain.
  *Falsifier:* `wrap tunnels` silently falls back to a closed pillar maze; a
  level directive on snake succeeds; spatial obligations are absent from the
  test plan.

- [x] **T14 — ASCII Pac-Man spatial dogfood.**
  Build with Rheo only into `tmpagents/pacman-ascii-portal` using
  `with wrap tunnels`, `actor=C`, direction glyphs, `adversary=M`,
  `collectible=.`, `wall=#`; capture the frame and test report. The frame must
  show a mirror-symmetric maze, central gated enclosure with adversaries
  inside, portal row, heading glyph, and matched input cases.
  *Falsifier:* project hand-edited; no symmetry/gate/portal in frame; test plan
  fails; actor glyph never changes.

- [x] **T15 — Kinetic forms: sparse pickups and role mode machines.**
  Add the general kinetic layer (`rheo-reason::kinetic`) with highest-level
  role state machines: `directional_role` (heading states), `sparse_pickup`
  (spatial landmark holds a rare pickup; timed state window), and
  `role_mode_machine` (`pursue`/`evade`/`return`, window expiry, mode-dependent
  contact). Presentation states are learned from these declarations; sparse
  pickup and modes use state-selected glyphs. Generated behavior:
  BFS shortest-path pursuit (portals included) so adversaries leave the
  enclosure; power pickup opens `mode_window`; `evade` contact marks the role
  `return` and scores instead of ending; `return` roles path home and resume
  `pursue`. Contract tests cover all transitions and a trapped-adversary
  falsifier; test plan cites kinetic obligations.
  *Falsifier:* a sparse pickup is only a glyph with no state transition; an
  evading role is still lethal; a mode variant is parsed but never rendered;
  an adversary stays inside its enclosure; BFS/paths omit portal edges.

- [x] **T16 — Composed spatial atoms and independent invariant checks.**
  Split spatial forms into small composable atoms (`closed_boundary`,
  `mirror_axis`, `wall_lattice`, `central_enclosure`, `portal_edge`,
  `start_anchors`, `connected_free`) with parameters (`Lattice`, `Enclosure`)
  and a staged composition solver. `pillar_maze`/`portal_maze` are named
  compositions; a new wall style or grid size is a composition/parameter
  change, not a new branch. Each atom has an independent `validate_atom`
  check and tests mutate one invariant at a time (symmetry, connectivity, gate,
  portal, boundary, anchors). Explicit `level:` remains the exact fallback.
  *Falsifier:* a new grid size or wall style needs a new hand-written branch;
  an invariant cannot be checked independently of its generator.

- [x] **T17 — Spatial form induction from example layouts.**
  Add `spatial::induce(examples)` that inspects multiple raw grid layouts and
  infers a `SpatialComposition`: boundary/portal consistency, shared
  reflection axes (`Axis::Vertical`/`Horizontal`), central enclosure size,
  periodic lattice parameters searched over a bounded simple parameter space,
  connectivity, and anchors. Every inferred atom is independently validated
  against every training example; mixed evidence (some with portals, some
  without; inconsistent enclosure) refuses by name. Induced compositions feed
  the same `solve` path for new grid sizes.
  *Falsifier:* mixed examples are accepted; an inferred atom fails a training
  example; induction overfits one example size or requires a new generator
  branch; axis symmetry is fixed to one orientation.

- [x] **T18 — Kinetic form induction (deterministic transition machines).**
  Add `induction::induce_transitions` and `kinetic::induce`: learn roles,
  states, deterministic transitions, and obligations from positive transition
  observations; validate all examples; refuse empty/conflicting evidence;
  `InducedKinetic::plan` exposes learned states to presentation validation via
  `Presentation::check_states_against`.
  *Falsifier:* same role/state/event with two next states is accepted; a
  learned state cannot be validated by presentation; empty evidence succeeds.

- [x] **T19 — Behavioral form induction (phase partial order).**
  Add `induction::induce_order` and `behavior::induce`: learn required/optional
  phase vocabulary and strict precedence pairs from example action traces;
  mixed order leaves a pair unordered; validate unseen traces; refuse empty or
  blank traces.
  *Falsifier:* one reversed example forces the wrong order; an unknown phase
  validates; a missing required phase validates; conflicting orders are guessed.

- [x] **T20 — Prose form induction (discourse move order).**
  Add `rheo-read::prose_form`: reuse the discourse reader's `Relation` values
  as generic move labels (definition/argument/contrast/example/question/claim),
  learn the shared partial order from example texts via the generic order
  inducer, and validate/refuse unseen texts by move order.
  *Falsifier:* prose induction uses its own duplicate order learner; reversed
  move order validates; a domain-specific document template is hardcoded;
  empty/no-move examples succeed.

- [x] **T21 — Negative evidence and guarded/conditional induction.**
  Extend the generic induction core: transition and order forms accept negative
  evidence (explicit exclusions; contradictions refuse; negatives must be
  rejected by the learned form), and guarded transitions learn deterministic
  clauses over adaptively selected context features (minimal consistent
  subset, no fixed width) with negative evidence forcing guards instead of
  unconditional overgeneralization; negative order evidence generalizes to
  forbidden adjacent pairs rather than exact sequence storage. Adapters expose
  `kinetic::induce_with_negatives` / `kinetic::induce_guarded`,
  `behavior::induce_with_negatives`, and `prose_form::induce_with_negatives`.
  *Falsifier:* a negative equal to a positive succeeds; an unseparated negative
  is accepted; guarded step guesses an unmatched context; no adapter exposes
  negative evidence.

- [x] **T22 — Global-library learned forms contribute to the Pac-Man build.**
  Load the shape model from the model directory, filter forms whose provenance
  is a `library:` source, and match them to plan demands (construction phases/
  slots, conditional/kinetic guarded form, operation tokens). Matched forms
  become `ProgramPlan.learned` contributions, generated-source provenance
  comments, test-plan citations, and CLI build output. Pac-Man dogfood must
  show book-sourced contributions and still match 3/3.
  *Falsifier:* a model-trained form never appears in generated source or test
  citations; non-library-provenance forms are injected; unrelated construction
  phases match; a build with an empty model changes source.

- [x] **T23 — Lift guard and negative-order bounds.**
  Remove the two-feature guard limit: exact minimal-subset search over all
  available context features (pruned, deterministic). Replace exact excluded
  sequence storage with generalized forbidden adjacent pairs learned from
  negative traces while preserving all positives and rejecting unseen
  sequences with the forbidden transition.
  *Falsifier:* a 3-feature guard refuses or falls back; unrelated features are
  added; a negative trace forces exact storage only; a forbidden adjacency
  rejects a positive example; unseen trace with the forbidden adjacency passes.

- [x] **T24 — Domain-model learned laws contribute to plans.**
  Load `domain-model.rheom` alongside `shape-model.rheom`; extract active
  domains' library-provenance rules/laws into `LearnedForm` scheme `law`,
  match their predicate words against plan component/effect vocabulary,
  merge identical laws across books, and add `LearnedContribution` scheme
  `law`. Validate in the Pac-Man build.
  *Falsifier:* domain laws never appear in generated source/test citations;
  non-library provenance enters; retracted domains contribute; identical laws
  across books are not merged; arbitrary domains match unrelated plans.

- [x] **T25 — Replay learned domain laws as generated contract checks.**
  Add `LearnedReplay` witnesses to matched law contributions; emit
  `#[cfg(test)] mod learned_law_replay` with the plan's component/effect facts,
  matched Horn rules, expected derived heads, and a generic forward-chaining
  evaluator. Generated crate tests fail if a law's derivation regresses;
  planning filters laws to those actually deriving from plan facts.
  *Falsifier:* a matched law is only a comment; base facts are counted as new
  derivations; a rule derives the wrong head; generated replay test is absent
  or does not run.

- [x] **T26 — Expand abstract learned-form coverage and precision.**
  Add generic contribution matching for shape `component`, `definition`
  (guard/action), `rule`, `equation`, `proof`, and more `operation` patterns;
  extract domain-model terms with abstract/effect kinds or multi-source
  support (skip conflicts and code-example identifiers). Merge duplicate
  forms/sources, keep library provenance only, and report all contributions in
  source/build output.
  *Falsifier:* unrelated product/domain vocabulary matches; conflicts or
  single-source code identifiers enter; contribution sources omit the book
  that supplied the form; duplicate rules are listed twice.

- [x] **T27 — Runtime law replay through TestPlan/TestRunner/TestReport.**
  Carry learned Horn rules, plan facts, and expected derivations on `TestPlan`
  (JSON/round-trip preserved); `TestRunner` derives runtime facts from actual
  case outcomes (`executed`, `passed`, `has_true_premises`,
  `has_runtime_witness`) and evaluates the same rules over plan + runtime
  facts. `TestReport.law_replay` records derived/expected/matched, affects
  status/digest/JSON/text; runtime-only laws (`sound` from logic rules) are
  marked `runtime` and excluded from the static crate replay.
  *Falsifier:* runtime facts are never used; law replay cannot fail report
  status; runtime-only law appears in static generated test; plan JSON loses
  learned rules/facts/expected on round-trip.

- [x] **T28 — Broader abstract form coverage without noise.**
  Extend operation demand tokens (`state`, `output`, `while`, `return`,
  `otherwise`) and distinct operation contribution labels, add definition
  `predicate` and `argument`/`theorem`/`lemma` proof-family forms, and keep
  term filtering precision-gated. Re-validate Pac-Man build contribution count
  and generated replay tests.
  *Falsifier:* contribution labels duplicate ambiguous operations; unrelated
  prose forms enter without a matching plan obligation; contribution count
  drops or replay fails.

## Phase 2 — Ideal Pac-Man demo

> **Priority order.** Each task makes one missing layer structurally necessary
> in the demo. A task is done only when its falsifier fails the build or demo.

- [x] **Phase 2 / T29 — Role-neutral templates and generated state.**
  Remove game vocabulary from generated code and core templates: state fields
  use `actor`, `dir`, `collectibles`, `sparse`, `adversaries`, `modes`,
  `mode_window`; emitted functions/constants are role-neutral
  (`move_actor`, `fill_collectibles`, `advance_adversaries`,
  `collect_at_actor`, `place_adversaries`, `resolve_contact`, `goal_met`,
  `walls`, `ADVERSARY_STARTS`, `SPARSE_CELLS`, `ENCLOSURE_*`). Pac-Man is a
  composition/config of these forms, not a family branch.
  *Falsifier:* generated source still contains `player`, `pellets`, `ghosts`,
  `scatter`, `chase`, or `maze` symbols; renaming labels changes forms.

- [x] **Phase 2 / T30 — Learned library forms must be causal.**
  Make learned forms select or constrain generated structure: induced spatial
  compositions drive layout generation, learned guarded transitions drive mode
  machines, construction forms choose/validate phase order, and learned laws
  reject invalid plans and generate runtime checks. Removing the learned model
  must change or refuse the plan in a measured way, not only remove comments.
  *Falsifier:* without the model the generated plan/source is identical; a
  learned form affects only citations; an incompatible learned form is ignored.
  *Done (2026-12-16):* construction forms veto incompatible phase orders and
  plan-fact laws refuse when their bodies cannot derive. Structural forms load
  from `structural-model.rheom`: spatial compositions induced via
  `spatial::induce` replace the cue layout through `apply_structure`, and
  guarded transitions induced via `kinetic::induce_guarded` replace the base
  mode table emitted as `MODE_TRANSITIONS`. Incompatible spatial/kinetic forms
  refuse by name. Empty model: base portal layout and unguarded transitions;
  model: induced layout (different wall rows) and guarded contact transition,
  with 12 vs 11 generated tests.

- [x] **Phase 2 / T31 — Complete gameplay kinetics as generic composed forms.**
  Add generic forms for lives/resource pools, enclosure release schedules,
  chase/evade timed wave schedules, respawn, win/lose exhaustion, and
  collectible/power-window rules. Pac-Man behavior is a composition of these
  forms with no behavior confined to a product template.
  *Falsifier:* any named play mechanic exists only in a monolithic template;
  adding a life/wave requires a new game branch; powers have no generic rule.
  *Done (2026-12-16):* `ComponentKind::{Resource,Schedule,Power,Goal}` and
  atomic templates `resource_pool`, `respawn`, `tick_clock`,
  `release_schedule`, `wave_clock`, `wave_mode_rule`, `timed_window`,
  `window_mode_rule`, `collect_common`, `collect_special`,
  `role_placement`, `role_paths`, `exhaustion_goal`, plus dispatch/detection
  forms `collect_at_actor`, `resolve_contact`, `advance_adversaries`, and
  outcome rules `mode_contact`, `harm_contact`. `lives= release= wave= wave_evade= window=`
  config changes constants only; the component/template set is identical.
  Contract tests cover release order, wave alternation, lives/respawn, window
  open/expiry, and exhaustion.

- [x] **Phase 2 / T32 — Multi-tick runtime gameplay scenarios and mutants.**
  Test plan drives timed scenarios across ticks: adversary leaves enclosure
  through gate, sparse pickup opens window and changes modes, evade contact
  consumes and returns, pursuing contact costs life/ends game, portal wrap,
  collectible exhaustion win, deterministic trace with modes/lives/window.
  Seeded mutants in each rule are killed by the plan and report observed vs
  expected.
  *Falsifier:* a mutant survives; only one-tick assertions run; trace omits
  modes/lives/window; failure still reports matched.
  *Done (2026-12-16):* generated `role_fixture` applies generic declarative
  `RHEO_FIXTURE` state setups; `role_loop` supports `RHEO_TICK_MS` and trace
  fields `released`/`outside`; `wave_mode_rule` supports `RHEO_WAVE_EVADE`.
  Test planner adds multi-tick cases for release/gate exit, sparse pickup
  window, evade contact/return, pursuing contact life/last life, portal wrap,
  and exhaustion win. `form_mutation::run_rule_mutants` plants six rule faults
  (`release_schedule`, `timed_window`, `mode_contact`, `harm_contact`,
  `portal_wrap`, `exhaustion_goal`) and requires the plan to kill each with
  observed mismatch. Dogfood `tmpagents/t32-portal`: 10/10 matched, report
  `.rheo/reports/e024db94636235e8.json`, 12 generated tests; rule-mutant test
  kills all six.

- [x] **Phase 2 / T33 — Explicit asset presentation manifest.**
  Remove ghost/mouth/board art geometry from engine templates. Presentation
  input is a manifest mapping role/state/frame to glyph or SVG/bitmap asset
  id/path; the engine renders only declared assets and refuses missing ids.
  *Falsifier:* a game shape is embedded in an engine template; swapping assets
  requires template edits; a missing asset silently falls back.
  *Done (2026-12-16):* `assets:` directive loads a JSON manifest mapping asset
  ids (`role` / `role.state`) to SVG fragments, SVG paths, bitmap paths (data
  URI), or terminal glyphs. `Presentation::check_states_against` refuses any
  undeclared role/state id; missing asset files and inline shape tokens refuse
  by name. `role_render_vector` contains no geometry, only `draw_asset` calls;
  `presentation::asset_source` embeds declared assets as Rust constants and
  panics on undeclared runtime ids. Fixture manifest under
  `crates/rheo-reason/tests/fixtures/vector/manifest.json`. Dogfood
  `tmpagents/t33-vector` (9/9 matched, report
  `.rheo/reports/7fe0ac24d5925299.json`) has `Presentation assets manifest` and
  `draw_asset`, no `draw_shape`/shape constants; template geometry test forbids
  polygons/paths/ghost/wedge/old mode glyphs in the engine template.

- [x] **Phase 2 / T34 — Prose ↔ code and form-driven heal.**
  A feature document supplies definitions/rules/acceptance through the same
  prose/behavior/spatial/kinetic forms to generate the spec and code; generated
  bodies project to form-based contract explanations; a form-level `Update`
  (sprite/mode/release/collision) heals an existing generated game with
  red-before/green-after witness and no hand edits.
  *Falsifier:* prose forms do not change code; explanation is only comments;
  heal has no red witness or edits manually; generated project hand-edited.
  *Done (2026-12-16):* `FeatureSpec` parses `Definition:`, `Rules:`, and
  `Assets:` fields; generator feeds definitions/rules into the same plan config
  and directives (`spatial: portal`, `lives=2`, `release=4`, `window=12`,
  `wave_evade=0`). Test proves prose rules change generated spatial form and
  constants versus baseline. `form_contract::explain_program` projects matched
  core/component/spatial/kinetic/learned obligations from plan data (same with
  source comments stripped). `form_heal::heal_form` supports `Sprite`, `Mode`,
  `Release`, `Collision` updates: regenerates source, requires red-before via
  contract marker + tests oracle, applies through `heal::apply_heal`, re-reads
  and projects contract; tests cover all four updates and unchanged refusal.

- [x] **Phase 2 / T35 — Reproducible measured demo harness.**
  One command runs the fixed prompt/doc + model digest + library provenance +
  codegen + generated/runtime tests + screenshots/video + advisory media
  review; report records forms composed, learned contributions, runtime-replayed
  laws, mutants killed, refusals, and digests. Clean checkout reproduces it.
  *Falsifier:* demo depends on mutable local state without digest; reports omit
  provenance; removing a layer cannot be seen in the receipt.
  *Done (2026-12-16):* `rheo demo-pacman` and `scripts/pacman-demo.sh` run a
  fixed vector Pac-Man prompt through model compilation/digest, codegen,
  runtime plan tests + generated crate tests, six rule mutants, SVG frames,
  PNG screenshot, MP4 video, deterministic advisory media note, and
  `demo-report.json`. Report records model id/file digests, spatial/kinetic
  forms, learned contributions/templates, library source count, runtime
  `law_replay`, mutants killed, media digests, and refusals. Tracked fixture
  model `crates/rheo-reason/tests/fixtures/demo-model/*.json` (shape law + structural
  spatial/kinetic/templates) reproduces on clean checkout; local `models/`
  adds full book-library provenance. Fixture run: model
  `model_4b9d58673a54f7e3 structural:structural_2924b414e64afc84`, digest
  `e5797d20a7bf9f19`, 10/10 tests, law replay matched, 6/6 mutants killed,
  3 frames + screenshot + video, 0 refusals. Full local-model run:
  `tmpagents/pacman-demo-test/demo-report.json` (37 learned contributions,
  model digest `55fbd03fdcabbc2b`, 10/10, 6/6, media produced).

## Measurements (2026-12-16)

- **T1/T3:** `rheo-code` lib 111 tests pass (including `test_planner::` 4
  form-obligation cases, `test_plan::` 4, and `sqlite_kv` command surface
  coverage); `rheo-reason::form` 3 pass; `rheo-host` `ocr::` 2 pass and
  `test_runner::` 5 pass (process match/mismatch, missing capability refusal,
  HTTP service+curl+JSON, Xvfb/display capture + shared OCR mutant, bounded
  loop).
- **T2:** `scripts/ocr-image.sh` shares Tesseract with `pdf-to-text.sh`;
  `pdf_progress` tests pass; HUD fixture reads `SCORE 42` through PSM 11.
- **T4/T5/T8:** SQLite feature prompt `generate --write --json` writes
  `tmpagents/sqlite-kv-test2`, reports 4/4 matched (list command
  surface-covered), receipt verify with `--replay` verifies; `generate_sqlite_cli_writes_a_test_report_and_replays_from_receipt`
  passes.
- **T6/T7:** `test_runner` HTTP plan matched; display OCR matched `SCORE 42`
  and failed the `SCORE 99` mutant; one plan IR/report schema.
- **T9:** Final project `tmpagents/pacman-final` written only by
  `rheo ask build ... into ...`: classic 28x31 maze, ANSI blue/yellow/red/cyan
  render, HUD; report 3 matched (maze form render/trace + one case per declared
  input family arrow/wasd), 0 failed, 0 refused; development pass 1 exposed
  piped-input race (score stayed 0), fixed in `maze_loop` template; pass 2
  matched, bounded under 3 passes. The plan is selected by core forms
  (`rheo_reason::form`: `maze` > `game_loop`) from component obligations and
  reads `ProgramPlan.start`, `input_families`, `score_step`; no template or
  Pac-Man-specific presentation assertion remains. Snake build gets form
  `game_loop` (1 matched). Static template tests (`rheo-reason template::` 5
  pass). Clippy clean for `rheo-reason`, `rheo-code`, `rheo-host`, `rheo-cli`.


### Form composition and presentation (2026-12-16)

- `rheo-reason` lib 773 pass (`form::` 6, `presentation::` 6,
  `program_plan::` 5, `template::` 5); `rheo-code` lib 115 pass; `rheo-cli`
  `build` 9 pass, `generate` 7 pass; `pacman_corpus` integration passes.
- Fresh vector dogfood `tmpagents/pacman-form-vector` built only by `rheo ask
  build ... graphics: vector-svg actor=wedge adversary=ghost into ...`:
  3/3 matched, report `.rheo/reports/5a1460b6ab4825a1.json`; generated source
  has `ACTOR_SHAPE = 8`, `ADVERSARY_SHAPE = 7`; neutral vector defaults to
  `ADVERSARY_SHAPE = 6`; terminal default uses `@`/`E`/`.`/`#` and contains no
  vector code or classic level. Scripted run ended `game over: score 140` at
  frame 20 (contact works). The prior hand-authored vector template claim is
  withdrawn in decision 0224.

- Character ASCII dogfood `tmpagents/pacman-ascii` built only by `rheo ask
  'build a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd
  graphics: terminal actor=C adversary=M collectible=. wall=# into ...'`:
  3/3 matched, report `.rheo/reports/f0bc6213f8a8430c.json`; rendered frame has
  `C` actor, `M` adversaries, `.` pellets, `#` walls, procedural maze (no
  classic level, no vector template).


### Spatial forms and state glyphs (2026-12-16)

- `rheo-reason::spatial` tests 5 pass (pillar closure/connectivity, portal
  symmetry/gate/portals, selection and refusal, declared-level validation,
  constant source); `directives::` 2, `presentation::` 9, `form::` 7; template
  checks 5. `rheo-code` lib 119 pass; `pacman_corpus` and CLI
  `build`/`generate` pass after spatial template wiring.
- ASCII portal dogfood `tmpagents/pacman-ascii-portal` built only by `rheo ask
  build ... with wrap tunnels graphics: terminal actor=C actor.up=^ actor.down=v actor.left=< actor.right=> adversary=M collectible=. wall=# into ...`:
  3/3 matched, report `.rheo/reports/3ce85b9c0ca25c66.json`; frame has
  mirror-symmetric blocks, central enclosure with gate and `M` adversaries
  inside, open portal row at y=19, procedural `LAYOUT` constant, and actor
  heading glyphs; no canned level and no vector template.


### Kinetic forms, ghost release and pathfinding (2026-12-16)

- Formal `rheo-reason::kinetic` layer added: forms declare role states and
  obligations; presentation `check_states` is driven by those declarations,
  not a surface-hardcoded match. `ProgramPlan.kinetic` carries the resolved
  forms and `test_planner` cites `<kinetic-form:directional_role+sparse_pickup+role_mode_machine>`.
- Templates: `chase_step` now computes BFS distances over the spatial layout
  including portal edges; `pursue` moves along shortest path, `evade` flees
  (max distance), `return` paths to the spatial home start; `ghosts_start`
  resets modes; `pellet_collect` handles spatial `SPECIAL_CELLS` and opens a
  timed `mode_window`; `adversary_contact` consumes `evade` roles when contact
  occurs and ignores `return` roles; `maze_render` selects glyphs by actor
  heading, adversary mode, and special collectible; trace `collectibles`
  counts common + special fields.
- Contract tests: spatial `SPECIAL_CELLS` free/disjoint; special collect scores
  and enters `MODE_EVADE`; `evade` contact consumes and scores; `return`
  contact is harmless; ghost-exit falsifier fails if an adversary stays inside
  `HOUSE_LEFT/TOP/RIGHT/BOTTOM`; portal wrap contract remains.
- New dogfood (T15) and measurements recorded after template/CLI verification.

- Kinetic dogfood `tmpagents/pacman-ascii-kinetic` built only by `rheo ask`
  with sparse pickup `collectible.special=o` and mode glyphs
  `adversary.pursue=M adversary.evade=W adversary.return=X`: 3/3 matched,
  report `.rheo/reports/1556c9172c6e9c4f.json`. Scripted run shows BFS
  pursuit leaving the enclosure through the gate; collecting `o` raises score
  by 20, opens the window, and renders all adversaries as `W` (`evade`);
  contract tests pass the trapped-adversary and mode-transition falsifiers.
  `pacman_corpus` body count updated 17→18 for the BFS helper.

- Spatial atom solver: `rheo-reason::spatial` 7 pass, including a new striped
  wall style solved through `SpatialComposition` with no new branch, and
  independent mutation checks for symmetry, connectivity, gate. Existing
  `pillar_maze`/`portal_maze` layouts keep their forms/constants; citations
  carry the atom list (`// Spatial atoms: ...`).

- Spatial induction: `rheo-reason::spatial` 9 pass. Inducing from portal
  20x20 + 28x31 examples recovers boundary/lattice/enclosure/portal/mirror/
  connectivity/anchors atoms and solves a new 24x24 layout; pillar induction
  omits portal/enclosure; mixed portal+pillar evidence refuses by name; a
  horizontal-mirror example learns the `Axis::Horizontal` atom; independent
  mutation checks cover symmetry, connectivity, and gate failure.

- Cross-domain induction core (`rheo-reason` lib 794 pass): `induction::` 2
  (deterministic transition and phase-order algorithms), `behavior::` 2,
  `kinetic::` 2 (including induced states accepted/refused by presentation),
  `spatial::` 9; `rheo-read::prose_form` 2. All reuse the same induction
  discipline: positive examples -> inferred form -> validate every example ->
  named refusal on mixed/empty/conflicting evidence -> reusable model.

- Negative/guarded induction: `rheo-reason` lib 799 pass (`induction::` 4,
  `kinetic::` 3, `behavior::` 3, `learned::` 1); `rheo-read::prose_form` 3;
  `rheo-code` lib 121; `pacman_corpus`; CLI build 9/generate 7.
- Library-form Pac-Man dogfood `tmpagents/pacman-library-validated` built
  only by `rheo ask build ... with wrap tunnels graphics: terminal ... into ...`
  with local `models/shape-model.rheom` (`model_7de639db164f7a3c`): 3/3 matched,
  report `.rheo/reports/148e23555a77119b.json`. `rheo` printed learned
  contributions: construction `generalized_loop` / `program_input`
  (`library:books/rust_book.pdf`), conditional guarded form
  (`library:books/1984_Book_CliffordAlgebraToGeometricCalc.pdf`,
  `BOOK-Improve_your_Writing_Skills.pdf`, `Bun_typescript_Learning.pdf`,
  `Frank Herbert.-.Children of Dune.pdf`), operations bind/when/stmt
  (`rust_book.pdf`, `tour-of-wgsl.md`). Generated `src/main.rs` header records
  model id and learned forms.

- Limit removal dogfood `tmpagents/pacman-library-laws` built only by Rheo
  with shape + domain models: 3/3 matched, report
  `.rheo/reports/141fc2586f8a9825.json`. Learned output includes domain laws:
  `provides_role` / `uses_effect` from `rust_book.pdf`, and merged
  `uses_component` from Bun (`Bun_typescript_Learning.pdf`), HTML5 Cookbook,
  bash book, Go book (plus engine/library shape forms). Generated source header
  records combined model id `shape:model_7de639db164f7a3c domain:domain_model_50d4d272ed63bf09`.
- Tests after limit removal: `rheo-reason` induction tests 4 (3-feature guard
  and generalized adjacency assertions included), `rheo-code` 121,
  `rheo-read` 285; clippy clean for changed crates.

- Replay/coverage dogfood `tmpagents/pacman-library-replay2` built only by
  Rheo with shape + domain models: 3/3 matched, report
  `.rheo/reports/b9d5e5ffb3ec7006.json`; **26 learned contributions** (vs 9
  before): 2 construction, 1 merged conditional, 6 operation patterns,
  component, 2 definitions, rule, equation, proof, 7 abstract terms, 3 derived
  laws (`provides_role`, `uses_component`, `uses_effect`). Generated crate has
  10 tests (9 contract + `learned_laws_replay`) and passes all 10; replay
  derives actual heads (e.g. `uses(program,state)`, `provides_role(program,write)`).

- Runtime replay dogfood `tmpagents/pacman-library-runtime` built only by Rheo
  with shape + domain models: 3/3 matched, report
  `.rheo/reports/b674921a1afa7b0c.json`; **34 learned contributions** (up from
  26): 10 operation patterns, 3 definitions, argument/theorem/lemma/proof,
  component, equation, rule, conditional, 2 construction, 7 terms, 3 laws.
  Generated crate 10 tests pass; test-runner report includes
  `law replay: matched` over plan + runtime facts `executed`, `passed`,
  `has_true_premises`, `has_runtime_witness`, and derived `provides_role` /
  `uses` / `uses_effect` heads. `formal_logic` sound/valid domain is blessed
  provenance (not library), so only the runtime replay unit test exercises a
  runtime-only `sound(program)` law; library-sourced rules stay in the dogfood.


### Phase 2 / T29 — Role-neutral generated state and templates (2026-12-16)

- Template files/registry renamed: `role_state`, `role_walls`, `role_step`,
  `spawn_collectibles`, `advance_adversaries`, `collect_at_actor`,
  `resolve_contact`, `role_render`, `role_render_vector`, `role_loop`,
  `role_contract_tests`.
- Generated state/fields: `actor`, `dir`, `collectibles`, `sparse`,
  `adversaries`, `modes`, `mode_window`. Generated functions/constants:
  `walls`, `move_actor`, `spawn_collectibles`, `advance_adversaries`,
  `collect_at_actor`, `place_adversaries`, `resolve_contact`, `goal_met`,
  `ADVERSARY_STARTS`, `SPARSE_CELLS`, `ENCLOSURE_*`.
- Layout API uses `adversary_starts`/`sparse_cells`; presentation roles stay
  `actor`/`adversary`/`collectible`/`wall`.
- Falsifier test: generated Pac-Man code contains no `fn maze`, `fn scatter`,
  `player`, `pellets`, or `ghosts` outside the prompt provenance header; build
  9/10 pass, generate 7 pass, template 5 pass, spatial 9 pass, form 7 pass.
- Fixture `pacman.md` feature acceptance symbols updated to the neutral
  generated identifiers; `feature_review` remains all-implemented after write.
- Dogfood `tmpagents/pacman-role-neutral` built only by Rheo: 3/3 matched,
  report `.rheo/reports/b8c5992acc622622.json`; generated code has neutral
  `walls`/`move_actor`/`spawn_collectibles`/`advance_adversaries`/
  `collect_at_actor`/`resolve_contact`/`goal_met` and constants
  `ADVERSARY_STARTS`/`SPARSE_CELLS`/`ENCLOSURE_*`, with no game-shaped code
  identifiers. Tests: build 9/10, generate 7, template 5, spatial 9, form 7,
  rheo-code lib 121, pacman_corpus 1; clippy clean.


### Phase 2 / T30 progress — learned constraints and causal replay (2026-12-16)

- `learned::match_plan` now returns `Result` and enforces two causal constraints:
  - if a learned model supplies construction forms and none matches the plan's
    phase order, the plan refuses (`learned form conflict: no construction form
    matches plan phases ...`);
  - a law whose body uses only plan-fact predicates is **required**; if its
    head cannot derive even with runtime potential facts, the plan refuses
    (`learned law conflict`).
- Synthetic tests cover both refusals and require all learned contribution
  families; without a model `ProgramPlan.learned` is empty and generated source
  has no replay module.
- Dogfood comparison:
  - with model: `tmpagents/pacman-causal-model` -> 3/3 matched, report
    `.rheo/reports/2e4bb66b22e8002e.json`, 10 generated tests (9 contract +
    learned_law_replay), neutral role symbols.
  - with `RHEO_MODEL_DIR` empty: `tmpagents/pacman-causal-empty` -> 3/3 matched,
    report `.rheo/reports/ace078c441eebab3.json`, 9 tests; generated source
    differs structurally (no replay test module; source/citations/plan learned
    fields absent).
- Still open for T30 completion: learned induced spatial composition must choose
  layout generation, and learned guarded transitions must select/configure the
  kinetic mode machine rather than only appearing as plan provenance/replay.


### Phase 2 / T30 + T31 — causal structural forms and composed gameplay (2026-12-16)

- `LearnedContext` now carries `spatial` and `kinetic` structural forms.
  `load_structural_model` reads `models/structural-model.rheom`, inducing each
  spatial example set with `spatial::induce` and each guarded transition set
  with `kinetic::induce_guarded`.
- `learned::apply_structure` replaces the cue-selected layout with a solved
  learned composition (updating start/constants) and replaces the kinetic
  table with guarded transitions (`MODE_TRANSITIONS`), checking presentation
  states. Incompatible spatial solves or unknown kinetic states refuse by name.
- Comparison dogfoods:
  - model/structural `tmpagents/pacman-t30-t31`: 3/3 matched, report
    `.rheo/reports/2f7d14bbca42ed2b.json`, 12 generated tests; `Spatial form:
    induced_spatial` with the induced lattice layout (different rows from
    default) and `Learned kinetic form: guarded_role_modes` with `contact`
    guarded by `window=open/closed`.
  - empty `RHEO_MODEL_DIR` `tmpagents/pacman-t30-empty`: 3/3 matched, report
    `.rheo/reports/ace078c441eebab3.json`, 11 generated tests; default
    `portal_maze` layout and unguarded base transitions.
- T31 decomposition: new component kinds `Resource`, `Schedule`, `Power`,
  `Goal`; atomic templates `tick_clock` + `release_schedule`,
  `wave_clock` + `wave_mode_rule`, `timed_window` + `window_mode_rule`,
  `resource_pool` + `respawn`, `collect_common` + `collect_special`,
  `role_placement` + `role_paths` + `advance_adversaries`, `exhaustion_goal`.
  `collect_at_actor` only dispatches common/special collection; `resolve_contact`
  only detects contact and dispatches `mode_contact` or `harm_contact`.
  `timed_window` owns countdown only and calls window open/close hooks;
  `window_mode_rule` owns mode dispatch only. `wave_clock` owns wave timing;
  `wave_mode_rule` owns evade/pursue toggling. `role_loop` composes the tick
  calls explicitly. Reviewed and kept atomic/cohesive: `resource_pool`,
  `respawn`, `exhaustion_goal`, `role_step`, `spawn_collectibles`, `role_walls`
  (board wall/walkability adapter), `role_render` (presentation), `role_loop`
  (tick orchestrator), and `kinetic::source` (mode machine).
- Config tokens `lives=`, `release=`, `wave=`, `wave_evade=`, `window=` change
  generated constants without changing components or template list (test
  `gameplay_mechanics_are_separate_composed_forms_configurable_without_a_branch`).
  Trace now includes `lives`, `window`, `modes`, and `wave`.
- Tests: `rheo-reason` 802, `rheo-code` 122 (lib), `rheo-host` test_runner 8,
  CLI build 9/10 + generate 7, `pacman_corpus`; clippy clean.


## Phase 3 — Unified form IR and learned form admission

> **Priority order.** Make book-trained forms and built-in concepts/templates
> share one representation, then admit learned compositions only through a
> measured gate. A task closes only when its falsifier fails the build or demo.

- [x] **Phase 3 / T36 — One `FormSpec` IR projected from every form layer.**
  Add `rheo-reason::form_spec::FormSpec` (id, scheme, typed slots, requires,
  conflicts, order, guards, effects, body, obligations, provenance, tier) and
  typed `FormDemand`. Project `ConceptForm`, `Template`, `CoreFormSpec`,
  `SpatialFormSpec`, `KineticFormSpec`, and `LearnedForm` (including learned
  spatial/kinetic forms) into the same IR. Rename the old concept-specific
  `form::FormSpec` to `CoreFormSpec` to remove the name collision.
  *Falsifier:* any layer needs a parallel metadata struct; a template or
  learned form loses its provenance/tier on projection.
  *Done (2026-12-16):* `crates/rheo-reason/src/form_spec.rs`; tests project all
  built-in concepts/templates/core/spatial/kinetic forms and learned
  shape/spatial/kinetic forms with provenance.

- [x] **Phase 3 / T37 — Typed slot/effect demand unification in learned matching.**
  Build `FormDemand` from the composed plan (component slots, canonical phase
  order, operation effects) and use it for construction, conditional, and
  operation matching instead of keyword lists as the primary path.
  *Falsifier:* a learned form matches only by raw token coincidence while
  ignoring typed plan slots/effects; an unknown slot is silently aliased.
  *Done (2026-12-16):* `learned.rs` builds `FormDemand`, projects each learned
  form with `FormSpec::from_learned`, and matches construction/conditional/
  operation forms through shared slots/effects; existing learned-form tests
  remain green.

- [x] **Phase 3 / T38 — One model compiler path for shape, domain, and structural forms.**
  Compile `shape-model.rheom`, `domain-model.rheom`, and
  `structural-model.rheom` through one form compiler into `FormSpec`s (schemes:
  construction/conditional/operation/term/law/spatial/kinetic), preserving
  model ids and source locators. The CLI should hand the planner one catalog,
  not three ad-hoc lists.
  *Falsifier:* a model layer bypasses the form IR; removing a form source does
  not remove its typed form/digest; provenance is reconstructed differently in
  CLI and reasoner.
  *Done (2026-12-16):* `rheo_host::form_model::{load_context,load_compiled}`
  compiles shape/domain/structural models through one path and builds
  `CompiledFormModel { context, catalog }` over `FormCatalog`; CLI
  `library::learned_context` now delegates to `load_compiled`. Tests cover a
  temp structural model with no shape/domain files and assert catalog lookup
  of both learned and built-in forms.

- [x] **Phase 3 / T39 — Candidate learned-form admission gate.**
  A candidate learned form/template from books must be instantiated into a plan,
  assembled, compiled, tested, law-replayed, and mutant-killed before admission
  to the model. Refuse with named causes by stage; record source digest,
  generated diff, test report, and refusals in the model/manifest receipt.
  *Mutation wording:* a mutant is a planted semantic fault in generated code;
  the gate kills it when tests fail on that fault. A surviving mutant means
  tests passed despite the defect and blocks admission.
  *Falsifier:* an unvalidated book form changes generated output; a failing
  candidate is admitted or only cited; the receipt omits a stage.
  *Done (2026-12-16):* `rheo_host::form_admission::{admit_candidate,
  CandidateForm, AdmissionReceipt, record_in_manifest}` stages plan →
  assemble → compile → test → law_replay → mutant → admitted. Comment-only or
  unmet candidates refuse by stage; admitted receipts carry candidate/generated
  digests, diff, test plan/report digests, law-replay flag, and mutant count.
  `ShapeManifest.form_admissions` verifies receipt witnesses; a guarded kinetic
  candidate passes all stages, a comment-only candidate refuses at assemble, an
  incompatible construction candidate refuses at plan, and forged admitted
  receipts fail manifest verification.

- [x] **Phase 3 / T40 — Learned atomic template composition and book-to-app/doc dogfood.**
  Let learned forms propose new templates by composing existing atoms
  (`timed_window + window_mode_rule`, schedules, resource pools, renderers,
  prose section forms) with no raw source injection. Demonstrate a fresh book
  digest teaching a reusable form that changes a generated game (Pac-Man
  family) and a generated document/CLI, with the model-removal comparison.
  *Falsifier:* book learning can only add comments/provenance; a learned
  template requires hand-editing `template.rs`; a product-specific rule enters
  the engine instead of the composition.
  *Done (2026-12-16):* `template::LearnedTemplate` composes declared atoms with
  port forwarding or validated constants; raw source is refused. Plan and
  line-CLI assembly resolve learned replacements (`timed_window`,
  `lines_main`), emitting learned provenance and atom source. Fresh digest
  `tmpagents/t40-book-digest.md` (`46926c77ada8324a`) produced two learned
  templates: `compact_power_window` (`timed_window + window_mode_rule`,
  `WINDOW_TICKS=12`) and `nonempty_line_filter` (`lines_main`, filtered blank
  lines). Dogfood with model vs empty model: Pac-Man 2/2 matched both,
  `WINDOW_TICKS` 12 vs 24 (12 vs 11 generated tests); line CLI compiles/tests
  both, count on `a\n\nb\n` is 2 vs 3. Admission gate admits the template
  candidate through all stages.
