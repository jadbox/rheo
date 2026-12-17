# 0224 — Codegen testing planner, shared OCR, and bounded repair loop

**Context.** `rheo generate`/`rheo build` emitted code plus a single aggregate
oracle (`cargo test --quiet`) and, for `build`, a fixed stdin demo. It could not
report per-case observed vs expected behavior or drive input/HTTP/display
checks. The design is in `tmpagents/testing-planner.md`.

**Law.**

1. The pure `TestPlan`/matcher/report IR lives in `rheo-code::test_plan`
   (`test-plan/v1`, `test-report/v1`). One executor lives in
   `rheo-host::test_runner`; CLI/MCP/service remain presentation skins. Every
   assertion result is `matched`, `mismatch`, or `refused`; there is no silent
   skip.
2. Drivers and observers are separate: `process`/`shell`/`http`/`display`
   perform actions; `text`/`file`/`sqlite`/`frame`/`ocr` read evidence. Missing
   capabilities refuse before build/write; plans are isolated in fresh temp
   dirs with ephemeral ports and process-group teardown.
3. OCR is one shared path. `scripts/ocr-image.sh` owns the Tesseract probe,
   language check, and flags; `scripts/pdf-to-text.sh` calls it per rendered
   page and `rheo-host::ocr` calls it for HUD/frame captures. Matching reuses
   `learn::normalize_text`/`ocr_noise_reason`; raw text is retained for audit.
4. A codegen backend may attach a deterministic `TestPlan` to
   `GeneratedProgram`. `rheo generate --write` previews it, runs it through the
   same `ChangePlan` gate as a post-check, writes
   `.rheo/reports/<plan_id>.json`, and embeds `test_plan_digest`,
   `test_report_digest`, `test_plan`, and `test_report_path` in the plan
   receipt; `receipt --verify --replay` re-runs the plan and compares its stable
   digest. `rheo build` prints the report and uses the same runner.
5. The test-and-revise loop is bounded: `rheo_host::test_runner::run_test_loop`
   stops on a matched report and caps at three iterations. A failed pass may
   re-emit templates and rewrite only differing files through the same writer.
   `RHEO_TEST_ITERATIONS` can lower the bound (max 3).

**Landed.**

- **Core form concepts (`rheo_reason::form`) replace template/product scenario
  matching.** `game_loop` is the highest loop form (render once per turn + one
  turn per tick, slots for board/motion/spawn/collision/adversary/input/score);
  `maze` refines it with bounded-board, wall-blocked motion, collectible fill,
  collect+score, adversary, and fixed-score obligations. Forms match component
  kinds/obligations/realizations only — renaming a template, game, or product
  keeps the same form; mutating an obligation drops the form. `shape_schema`
  names the `form` scheme, and each `TestPlan` records its driving form.
- `ProgramPlan` carries `start` and every declared `input_families`;
  `test_planner` dispatches on the highest matched form (`maze` else
  `game_loop`), cites form obligations, and never names a template or Pac-Man.
  All grid loops emit the form trace protocol (`RHEO_FRAMES`/`RHEO_TRACE`):
  `game_loop` asserts frame home, `trace {`, score/over; `maze` adds
  `actor`/`collectibles`/`adversaries` and per-input-family move+collect cases.
  Non-maze families (snake, tetris) receive the `game_loop` plan; missing form
  obligations or unsupported key families are named gaps. Required
  capabilities are derived from actual operations/assertions
  (`capabilities_for_cases`). The final report hashes observations (not just
  outcomes) and prints a compact observed summary.
- SQLite KV CLI backend (`rheo-code::sqlite_kv`) uses one typed
  `KvCapability` parser shared by codegen and test planning (exact
  `Storage: sqlite`, declared command set, required `--db`). Plans cite each
  acceptance row, add a `list` case so every declared command has a case
  (`verify_command_surface` refuses an uncovered command), and derive
  capabilities from steps. Validation: `generate --write --json` wrote the
  crate, report showed **4/4 matched**, and `receipt --verify --replay`
  returned `verified`.
- HTTP test: `StartService` + `HttpReady` + curl argv actions + JSON/header
  assertions passed against a fixture server; display test: isolated Xvfb +
  ImageMagick display window + xdotool input + capture + shared OCR matched
  `SCORE 42` and failed on a `SCORE 99` mutant.
- Bounded loop unit test: a failing script revised on pass 2; a permanently red
  script stopped after pass 3 with only two revisions.
- Final Pacman dogfood (`tmpagents/pacman-final`, written only by `rheo ask
  build ... into ...`): 28x31 canonical Pac-Man maze with ANSI color walls,
  yellow `C` player, colored `M` ghosts, pellets/power pellets, HUD `SCORE
  0000`; three test cases (`render-pacman-hud`, right-arrow move + pellet score
  10, wasd-right move + pellet score 10). Development pass 1 exposed a real
  input-delivery race: piped keys could arrive after the first tick, so the two
  input cases observed start position `[14,29]`; the `maze_loop` template was
  fixed to pre-read stdin in `RHEO_FRAMES` scripted mode. Pass 2 via `rheo`:
  3/3 matched, `iterations: 1/3` for the final run (two development passes
  total, under the cap of three). Report:
  `tmpagents/pacman-final/.rheo/reports/ad9c7ec175713e72.json`. The final
  plan is form `maze` (parent `game_loop`), with the generic trace assertions
  (`score`/`over`/`actor`/`collectibles`/`adversaries`) and one input case per
  declared family; no color, glyph, or Pac-Man-specific assertion remains.
  A snake build gets form `game_loop` and one frame/trace case; both match.

**Falsifier.** A missing tool skips instead of refusing; a mutation still
matches; report digest includes volatile timings/temp paths; a second runner or
OCR flag table appears; the loop exceeds three passes or rewrites generated
source outside Rheo; a generated project is hand-edited; replay disagrees with
the recorded stable projection.


**Correction: vector renderer was a hand-authored template (2026-12-16).**
The earlier vector Pac-Man review put a complete ghost/Pac-Man SVG scene and
the canonical 28x31 level inside templates. That showed Rheo selecting an
authored renderer, not deriving graphics. It is withdrawn as an intelligence
claim.

**Form composition and explicit presentation (2026-12-16).**

- `rheo_reason::form::CONCEPTS` are composable high-level concepts
  (`grid_board`, motion/spawn/collision/adversary/input/score variants, and a
  surface). `select_concepts` reads behavior from the request; `compose_named`
  closes over `requires` and refuses `conflicts` by name (`conflicting form
  concepts: ...`). Renaming the product keeps the composed component plan
  identical.
- `assemble` has one component-driven driver; there is no `assemble_maze` /
  `assemble_paddle` family branch. Each component's realization supplies its
  template, derived law, or support templates. A missing or uncomposed
  component refuses by name.
- Presentation is explicit input, not inferred from the game: `Graphics:`
  feature field or inline `graphics:` directive
  (`vector-svg actor=wedge adversary=ghost`). Default is a neutral terminal
  skin (`@`, `E`, `.`, `#`); vector defaults are neutral primitives (circle,
  diamond, dot, block). The generic `draw_shape` vocabulary supports shapes
  only when the presentation selects them; `ghost` appears only from
  `adversary=ghost`. Terminal glyphs are also explicit
  (`graphics: terminal actor=C adversary=M collectible=. wall=#`); a vector
  shape needs `vector-svg`, a glyph needs `terminal`, and unknown tokens refuse
  by name. Presentation text is stripped before form selection, so a shape
  token cannot inject an adversary concept.
- The canned Pac-Man level is removed from `maze_walls`; mazes are generated
  from the board dimensions. Terminal and vector renderers read the
  presentation skins; power-pellet coordinates and Pac-Man colors are gone.
  Vector tests observe `.rheo/frames/frame-000.svg` (file capability) rather
  than an ANSI frame home.
- `maze_loop` retains timed key scripts (`RHEO_KEY_SCRIPT=frame:key,...`) and
  calls the declared `contact` rule each tick.

Evidence: `rheo-reason` lib 773 pass (`form::` 6, `presentation::` 6,
`program_plan::` 5, `template::` 5); `rheo-code` lib 115 pass; CLI
`build`/`generate` pass. Fresh dogfood `tmpagents/pacman-form-vector` was
written only by
`rheo ask 'build a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd graphics: vector-svg actor=wedge adversary=ghost into ...'`:
3/3 matched, report `.rheo/reports/5a1460b6ab4825a1.json`, generated source
records `ACTOR_SHAPE = 8` (wedge) and `ADVERSARY_SHAPE = 7` (explicit ghost);
a neutral `vector-svg` request records `ADVERSARY_SHAPE = 6` (diamond). The
scripted vector run ended at frame 20 with `game over: score 140`, proving
contact ends the game. Character ASCII dogfood
`tmpagents/pacman-ascii` built only by
`rheo ask 'build ... graphics: terminal actor=C adversary=M collectible=. wall=# into ...'`:
3/3 matched, report `.rheo/reports/f0bc6213f8a8430c.json`,
`C`/`M`/`.`/`#` rendered with no vector template.


**Spatial forms and state-selected glyphs (2026-12-16).**

- `rheo-reason::spatial` adds the spatial layer below behavior forms.
  `SpatialFormSpec` + `Layout` carry obligations, normalized rows, actor and
  adversary starts, portal row, symmetry, enclosure metadata. `pillar_maze`
  is the closed generic grid; `portal_maze` generates mirror-symmetric
  corridors, a central gated enclosure, wrapping side portals, and connected
  free cells. Every generated or declared layout is validated by name; invalid
  forms refuse (`spatial form ...: ...`). `ProgramPlan.spatial` carries the
  layout and supplies `ProgramPlan.start`.
- Explicit input is first-class: `Level:` feature field or inline
  `level:` directive (`######|#@...#|#.#.E#|######`, `@` actor, `E`
  adversary, `#` wall). `spatial:` selects `portal`/`pillar` explicitly;
  structural cues (`tunnel`, `portal`, `wrap`, `symmetric`, `ghost house`,
  `arcade`) select `portal_maze`. Spatial directives on non-maze surfaces and
  conflicting `level:` + `spatial:` directives refuse by name.
- Templates consume spatial constants instead of owning geometry:
  `LAYOUT`, `ACTOR_START`, `GHOST_STARTS`, `PORTAL_ROW`, `LAYOUT_SYMMETRIC`.
  `maze_step` wraps at `PORTAL_ROW`; `chase_step` starts adversaries from the
  layout; `maze_contract_tests` checks border/portal/symmetry/wrap. No canned
  level remains in templates.
- `Presentation` accepts explicit state-selected terminal glyphs
  (`actor.up=^ actor.down=v actor.left=< actor.right=>`) and refuses states
  with no kinetic form (`presentation state ... has no kinetic form`).
  Adversary modes/power collectibles are named as T15, not silently accepted.
- Test plans cite spatial obligations (`<spatial-form:portal_maze>`); the
  ASCII portal dogfood (`tmpagents/pacman-ascii-portal`, built only by Rheo)
  matched 3/3, report `.rheo/reports/3ce85b9c0ca25c66.json`, and rendered a
  mirror-symmetric maze with central gated house, `M` ghosts inside, open
  portal row at `y=19`, and heading glyphs (`>` after moving right).
- Evidence: `rheo-reason` spatial 5, presentation 9, form 7, directives 2,
  template 5; `rheo-code` lib 119; `pacman_corpus` and CLI build/generate pass.


**Kinetic forms, pathfinding, and trapped-adversary falsifier (2026-12-16).**

- `rheo-reason::kinetic` is the general kinetic layer. Forms declare role state
  machines and obligations without product vocabulary:
  `directional_role` (heading states), `sparse_pickup` (a spatial landmark
  holds a rare pickup; collecting opens a timed state window), and
  `role_mode_machine` (`pursue`/`evade`/`return`, window expiry, mode-dependent
  contact). `Presentation::check_states` consults these declarations; unknown
  states refuse by name. `ProgramPlan.kinetic` and test-plan citations carry
  the obligations.
- `spatial::Layout` carries `special_cells` (spatial landmarks) instead of
  game-specific power coordinates; `layout_source` exports `SPECIAL_CELLS` and
  house bounds. The runtime state is generic: `special`, `modes`,
  `mode_window`, with `WINDOW_TICKS`, `MODE_PURSUE`, `MODE_EVADE`,
  `MODE_RETURN`.
- `chase_step` is BFS over free cells including portal edges. `pursue` moves
  along shortest distance, `evade` maximizes distance, `return` paths to the
  spatial home start; ghosts start from `GHOST_STARTS` and leave the enclosure
  through the gate. `pellet_collect` consumes `special`, scores double, opens
  `mode_window` and switches pursuing roles to `evade`; `adversary_contact`
  marks an evading role `return` and scores instead of game over, ignores
  returning roles, and ends the game on pursuing contact. `maze_render` picks
  glyphs by role state (`actor.<heading>`, `adversary.pursue/evade/return`,
  `collectible.special`).
- Contract tests (9 functions) now include the trapped-adversary falsifier:
  an adversary must leave `HOUSE_LEFT..HOUSE_BOTTOM` within 128 ticks.
  Falsifiers: a mode variant parsed but unused; an evading role still lethal;
  an adversary stays inside the enclosure; portal edges omitted from BFS.
- Evidence: `rheo-reason` kinetic 1, spatial 5, presentation 9, form 7,
  template 5; `rheo-code` lib 119; `pacman_corpus` (updated body count 18 for
  the BFS helper), CLI build/generate pass. Kinetic ASCII dogfood
  `tmpagents/pacman-ascii-kinetic` matched 3/3 report
  `.rheo/reports/1556c9172c6e9c4f.json`: BFS pursuit exits the enclosure,
  special pickup `o` scores +20 and renders `W` evade glyphs for the timed
  window; contract tests cover pursue/evade/return transitions and the
  trapped-adversary falsifier. T16 records the next layer: replacing the
  hand-authored spatial generators with induced/solved spatial forms.


**Spatial atom composition (2026-12-16).** `rheo-reason::spatial` now decomposes
layout knowledge into small forms: `closed_boundary`, `mirror_axis`,
`wall_lattice(Lattice)`, `central_enclosure(Enclosure)`, `portal_edge`,
`start_anchors`, `connected_free`. `SpatialComposition` lists atoms; `solve`
applies them by stage (boundary -> lattice -> enclosure -> portal -> anchors)
then validates every atom independently through `validate_atom` (mutating one
invariant fails only that check). `pillar_maze`/`portal_maze` are named
compositions over the same solver, so a new wall style or board size is a
parameter/composition change, not a new generator branch. `Layout.atoms` keeps
the provenance; `layout_source` records `// Spatial atoms: ...`. Explicit
`level:` remains the exact fallback. Tests: spatial 7 pass including a new
`striped_court` lattice composition and per-atom mutation checks.


**Spatial induction from examples (2026-12-16).** `spatial::induce` reads
example grid layouts (any dimensions) and infers the same small atoms the
solver composes: closed boundary/portal consistency, shared reflection axes
(now `MirrorAxis(Axis::Vertical | Horizontal)`), central enclosure parameters,
a periodic `Lattice` found by bounded parameter search, connectivity, and
anchors. Every inferred atom is checked on every training example via the
independent `validate_atom` path; mixed evidence refuses by name (for example
portals in some examples only). The result is a `SpatialComposition` accepted
by `solve` for unseen grid sizes. Tests: spatial 9 pass, including 20x20 +
28x31 portal induction solving 24x24, pillar induction omitting portal/
enclosure atoms, mixed-evidence refusal, and horizontal-axis induction.


**Cross-domain induction discipline (2026-12-16).** `rheo-reason::induction`
holds two domain-neutral learners: deterministic transition machines
(`TransitionExample` -> `TransitionForm`) and phase partial orders
(`Vec<Vec<String>>` -> `OrderForm`). Both validate every training example and
refuse empty/conflicting evidence by name. Thin domain adapters reuse them:

- `kinetic::induce` learns role/state/event transitions; `InducedKinetic::plan`
  exposes learned states so `Presentation::check_states_against` validates
  state glyphs without hardcoded role lists.
- `behavior::induce` learns required/optional phases and strict precedence;
  conflicting order evidence leaves a pair unordered.
- `rheo-read::prose_form` maps `discourse::Relation` values to move labels and
  uses the same order inducer on example texts; unseen prose validates or
  refuses by move order.

Falsifiers: conflicting transition accepted; reversed order forced by one
example; prose induction duplicates the order learner; unknown/missing phases
validate. Tests: induction 2, behavior 2, kinetic 2, prose_form 2.


**Negative evidence, guarded forms, and library form contributions
(2026-12-16).**

- `induction` now admits negative evidence: `TransitionForm.excluded` and
  `OrderForm.excluded` record forbidden transitions/sequences; contradictions
  with positives refuse by name; negatives that still satisfy the learned form
  refuse instead of being ignored. `induce_transitions_with_negatives`,
  `induce_order_with_negatives`, and `validate_negatives` are domain-neutral.
- `GuardedTransitionForm` learns deterministic conditional transitions over up
  to two context features with clauses `when feature == value -> next`;
  unmatched contexts abstain (`None`), and negative examples force guards
  instead of unconditional overgeneralization. `kinetic::induce_guarded`
  exposes it; `kinetic::induce_with_negatives`, `behavior::induce_with_negatives`,
  `prose_form::induce_with_negatives` carry negative evidence into each layer.
- `rheo-reason::learned` bridges learned library forms to plans. The CLI loads
  `shape-model.rheom` from the model directory, keeps only forms with
  `library:` provenance, and matches construction/conditional/operation forms
  against plan demands (phase order, kinetic guards, operation tokens).
  Matched forms become explicit `LearnedContribution`s in `ProgramPlan`, source
  provenance comments, test-plan `<learned-form:...>` citations, and CLI build
  output. Empty/absent models leave plans unchanged.
- Validation: `tmpagents/pacman-library-validated` built only by Rheo with the
  global library model (`model_7de639db164f7a3c`), 3/3 matched report
  `.rheo/reports/148e23555a77119b.json`; learned contributions cite
  `rust_book.pdf` (construction generalized loop/program input, operations
  bind/when/stmt), `1984_Book_CliffordAlgebraToGeometricCalc.pdf`,
  `BOOK-Improve_your_Writing_Skills.pdf`, `Bun_typescript_Learning.pdf`,
  `Frank Herbert.-.Children of Dune.pdf` (guarded conditional), and
  `tour-of-wgsl.md` (operations). Tests: rheo-reason 799, rheo-code 121,
  rheo-read 285, pacman_corpus, CLI build/generate.


**Lifting induction and library bounds (2026-12-16).** Guarded induction now
searches the exact minimal consistent subset of available context features
(pruned branch-and-bound, deterministic), removing the two-feature cap; a
3-feature separation test pins it. Negative order evidence no longer stores
exact sequences: it derives minimal forbidden adjacent pairs that reject
negatives and unseen traces with that adjacency while preserving every
positive occurrence. The CLI learned context now loads both `shape-model.rheom`
and `domain-model.rheom`, filters both by `library:` provenance, extracts
active domain rules/laws as `law` forms (expression + predicate word tokens),
merges identical laws across books, and matches them to plan component/effect
vocabulary. Validation: `tmpagents/pacman-library-laws` built only by Rheo,
3/3 matched report `.rheo/reports/141fc2586f8a9825.json`; learned output shows
shape construction/conditional/operation contributions plus laws
`provides_role`, `uses_effect` (rust_book.pdf) and merged `uses_component`
(Bun, HTML5 Cookbook, bash, Go). Combined model id is recorded in generated
source. Falsifiers: 3-feature guard, forbidden-adjacency rejection, domain-law
provenance/merge, retracted-domain exclusion.


**Learned-law replay and broader book-form coverage (2026-12-16).** Matched
domain laws now carry `LearnedReplay { rule, derived }` and assembly emits a
generated `#[cfg(test)] mod learned_law_replay` with the plan fact ledger
(component/effect/effect-role/valid-form facts), rules, expected derived heads,
and a forward-chaining Horn evaluator; tests fail on derivation regression.
Law matching only admits rules that actually derive new heads from plan facts.
Form coverage expands across abstract shape schemes (`component`, `definition`
guard/action, `rule`, `equation`, `proof`, six operation patterns) and
domain-model terms filtered to abstract/effect kinds or multi-source support
(conflicts and example identifiers excluded). Duplicate forms/laws/terms merge
sources; only `library:` provenance is admitted. Dogfood
`tmpagents/pacman-library-replay2` built only by Rheo: 3/3 matched, report
`.rheo/reports/b9d5e5ffb3ec7006.json`, 26 learned contributions and 10 passing
generated tests including `learned_laws_replay`.


**Runtime law replay and broader book forms (2026-12-16).** `TestPlan` now
carries optional `learned_laws { rules, facts, expected }` (JSON round-trip
preserved; omitted when empty). `TestRunner` adds runtime facts from actual
case outcomes — `executed(program,case)`, `passed(program,case)`,
`has_true_premises(program)`, `has_runtime_witness(program)` — and evaluates
the same Horn rules over plan + runtime facts. `TestReport.law_replay` records
derived/expected/matched, participates in status/digest/JSON/text, and fails
the report if expected runtime derivations are missing. `LearnedReplay.runtime`
marks runtime-only laws (`sound` rules) so the generated crate's static
`learned_law_replay` only replays plan-fact derivations. Shape coverage expands
with operation tokens `state/output/while/return/otherwise`, distinct
`operations(...)` labels, definitions `action/guard/predicate`, `argument`,
`theorem`, `lemma`, and proof forms; term extraction stays precision-gated.
Dogfood `tmpagents/pacman-library-runtime` built only by Rheo: 3/3 matched,
report `.rheo/reports/b674921a1afa7b0c.json`, **34 learned contributions**
(up from 26), 10 generated crate tests pass, and test-runner law replay is
matched over runtime facts.


**Phase 2 / T29: role-neutral templates and state (2026-12-16).** The
maze-named template vocabulary was replaced by role-neutral templates
(`role_state`, `role_walls`, `role_step`, `spawn_collectibles`,
`advance_adversaries`, `collect_at_actor`, `resolve_contact`, `role_render`,
`role_render_vector`, `role_loop`, `role_contract_tests`). Generated state is
`actor/dir/collectibles/sparse/adversaries/modes/mode_window`; generated
functions/constants are `walls`, `move_actor`, `spawn_collectibles`,
`place_adversaries`, `advance_adversaries`, `resolve_contact`,
`collect_at_actor`, `goal_met`, `ADVERSARY_STARTS`, `SPARSE_CELLS` and
`ENCLOSURE_*`. `Layout` uses `adversary_starts`/`sparse_cells`. A build test
asserts generated code contains no `fn maze`, `fn scatter`, `player`, `pellets`
or `ghosts` outside provenance comments; the Pac-Man feature fixture cites the
neutral identifiers and still reviews all features implemented. Dogfood
`tmpagents/pacman-role-neutral` matched 3/3 (report
`.rheo/reports/b8c5992acc622622.json`) with neutral generated code symbols.


**Phase 2 / T30 progress: causal learned constraints (2026-12-16).** Learned
library forms now act as plan gates, not only provenance. `learned::match_plan`
returns a refusal when a model supplies construction forms and none matches the
plan phase order, and when a required plan-fact law cannot derive from plan +
potential runtime facts. Learned laws that match remain replayed in generated
`learned_law_replay` code and TestPlan/TestRunner runtime checks. Dogfood
comparison: with model `tmpagents/pacman-causal-model` (3/3 matched, report
`.rheo/reports/2e4bb66b22e8002e.json`, 10 generated tests) vs empty
`RHEO_MODEL_DIR` `tmpagents/pacman-causal-empty` (3/3 matched, report
`.rheo/reports/ace078c441eebab3.json`, 9 tests, no learned replay module or
learned plan fields). Remaining T30 work: induced spatial composition must
choose the layout and learned guarded transitions must configure the kinetic
mode machine.


**Phase 2 / T30 + T31: causal structural forms and composed gameplay
(2026-12-16).** `learned::apply_structure` now applies structural forms learned
from examples, not only citations: a spatial composition induced by
`spatial::induce` replaces the cue-selected layout, and a guarded transition
form induced by `kinetic::induce_guarded` replaces the base kinetic table.
The CLI loads both from `models/structural-model.rheom`; incompatible layouts
or transitions refuse by name. Generated source emits the generic mode table
(`MODE_TRANSITIONS`) and trace fields `lives`, `window`, `modes`, `wave`.
Gameplay kinetics is decomposed into composed forms/templates:
`resource_pool`, `respawn`, `release_schedule`, `wave_schedule`,
`power_window`, `exhaustion_goal`, with `collect_at_actor` and
`advance_adversaries` split by mechanic. Contact is detection only:
`resolve_contact` dispatches to `mode_contact` (evade/return transition and
score) or `harm_contact` (lives/respawn rule), so lives/respawn never live in
the contact template. Request config
(`lives=`, `release=`, `wave=`, `wave_evade=`, `window=`) changes constants
without a new branch. Dogfood: with model `tmpagents/pacman-t30-t31` 3/3
matched (12 tests, report `.rheo/reports/2f7d14bbca42ed2b.json`, induced wall
layout differs from default, guarded contact transition); empty model
`tmpagents/pacman-t30-empty` 3/3 matched (11 tests, report
`.rheo/reports/ace078c441eebab3.json`, default layout, unguarded transitions).


**Phase 2 / T31 atomic decomposition follow-up (2026-12-16).** Built-in
gameplay templates were reviewed for atomicity and split where one template
owned two mechanisms: `power_window` -> `timed_window` (countdown/open/expire
hooks) + `window_mode_rule` (mode event dispatch); `wave_schedule` ->
`wave_clock` (period/wave counter) + `wave_mode_rule` (evade/pursue phase
switch); `release_schedule` extracted `tick_clock`; `advance_adversaries`
extracted `role_placement` and `role_paths`; `collect_at_actor` became a
dispatcher over `collect_common` and `collect_special`. Contact had already
been split into `resolve_contact` dispatch + `mode_contact`/`harm_contact`.
Cohesive atoms retained: `resource_pool`, `respawn`, `exhaustion_goal`,
`role_step`, `spawn_collectibles`, `role_walls` (board wall/walkability
adapter), `role_render` (presentation), `role_loop` (orchestrator), and
generated `kinetic::source` mode machine. Generated Pac-Man now reports
`1 derived, 25 templated` and 36 body functions in the corpus check.


**Phase 3 / T36–T38 progress: shared form IR and typed learned matching
(2026-12-16).** `rheo-reason::form_spec` now defines one `FormSpec` IR plus
typed `FormDemand` and canonical slot aliases. Built-in `ConceptForm`,
`Template`, `CoreFormSpec` (renamed from `form::FormSpec`), spatial, and
kinetic specs all project into it; learned shape/domain and induced
spatial/kinetic forms project as `FormTier::Inferred` with model id/source
locators. `learned::match_plan` now builds a typed plan demand (component
slots, canonical phases, operation effects) and matches construction,
conditional, and operation forms through shared slots/effects rather than
token lists alone. `LearnedContext::all_form_specs` exposes every model layer
in one catalog view; the CLI still loads shape/domain/structural files
separately (T38 open). Tests: `form_spec::` 2, `learned::` 3, `form::` 7,
`rheo-code` 122, CLI build 9/10 + generate 7; clippy clean.


**Phase 3 / T38: one model compiler and form catalog (2026-12-16).**
`rheo-host::form_model` now owns the single path from
`shape-model.rheom`, `domain-model.rheom`, and `structural-model.rheom` into
one `LearnedContext` plus `CompiledFormModel { context, catalog }`; the CLI
`library::learned_context` delegates to `load_compiled`. `FormCatalog` in
`rheo-reason::form_spec` exposes built-in and learned forms in the shared IR
with lookup and typed demand filtering. Model id composition works with any
subset of shape/domain/structural layers, and a temp-directory test verifies
structural-only compilation and builtin+learned catalog lookup.


**Phase 3 / T39: candidate form admission gate (2026-12-16).**
`rheo-host::form_admission` admits an optional `CandidateForm` (learned
shape/domain form or induced spatial/kinetic form) only through ordered stages:
plan match, assemble + non-comment output diff, compile generated crate tests,
run plan tests, runtime law replay, and kill a seeded score/constant mutant.
Refusals carry a named stage/cause; admitted receipts record candidate and
generated digests, diff lines, test plan/report digests, law-replay match, and
mutant counts. `ShapeManifest.form_admissions` persists receipts
(`record_in_manifest`, `save_manifest`) and `verify` rejects forged admitted
receipts missing witnesses. Tests prove a guarded kinetic candidate admits, a
comment-only form refuses at assemble, an incompatible construction form
refuses at plan, and a seeded mutant targets numeric behavior rather than a
type literal.


**Phase 3 / T40: learned atomic template composition and book-to-app/CLI
dogfood (2026-12-16).** `template::LearnedTemplate` composes declared atoms
only: each atom names a template in `TEMPLATES` and maps its holes to outer
ports or validated constants; `validate_learned_template` refuses raw source
structure, unknown atoms, undeclared ports, and missing bindings. A learned
template may replace one emitted template (`replaces`). `learned::resolve_templates`
validates and attaches replacements used by the composed plan and records
`template` contributions; `assemble` and `assemble_lines_with_learned` resolve
replacements, emitting a learned-template comment and atom source. A fresh
digest fixture (`tmpagents/t40-book-digest.md`, `digest:...#
46926c77ada8324a`) taught `compact_power_window` (`timed_window +
window_mode_rule`, binding `window_ticks=12`) and `nonempty_line_filter`
(`lines_main` with `!line.trim().is_empty()`). Model-removal dogfood:
Pac-Man 2/2 matched with model (`WINDOW_TICKS=12`, 12 tests) and empty model
(`WINDOW_TICKS=24`, 11 tests), reports `.rheo/reports/d86d777a96dfe1ac.json`
vs `.rheo/reports/f77353ec3eda0be0.json`; line CLI tests pass both ways and
`a\n\nb\n` counts 2 (model) vs 3 (empty model). Admission gate accepts a
`LearnedTemplate` candidate through all stages.

**Mutation wording (2026-12-16).** A **mutant** is a deterministic variant of
generated code with one planted semantic fault—for example `score_for` changes
`10 * cleared` to `11 * cleared`. To **kill** a mutant means the gate's tests
fail on that fault, proving they observe the behavior; a **surviving** mutant
means the tests still pass and therefore do not witness it, so admission is
refused. Mutation is an anti-vacuity check, not a confidence score.


**Phase 2 / T32: multi-tick runtime scenarios and rule mutants (2026-12-16).**
The generated role game now accepts a generic declarative fixture env
(`RHEO_FIXTURE`: actor sparse/start/portal/collectible, adversary actor/start/
none, mode, window, lives, collectibles, released), a zero tick override
(`RHEO_TICK_MS`), a wave override (`RHEO_WAVE_EVADE`), and adversary freeze for
contact scenarios. Trace now includes `released` and enclosure `outside`.
`test_planner` adds timed cases for release-gate exit, sparse pickup window and
modes, evade contact return/score, pursuing contact life loss and last-life
over, portal wrap, and collectible exhaustion win. `rheo-host::form_mutation`
plants six deterministic rule faults in generated code and runs the plan
against each; every mutant must be killed with observed mismatch detail. The
sparse-window expectation reads a learned template's constant override when a
book template replaces `window_ticks`. Dogfood `tmpagents/t32-portal` with
model: 10/10 matched, report `.rheo/reports/e024db94636235e8.json`, 12
generated tests; `form_mutation::` kills all six rule mutants.


**Phase 2 / T33: explicit asset presentation manifest (2026-12-16).**
`Presentation::parse` now accepts `assets:` (or `assets=` inside `graphics:`)
JSON manifest: `assets` maps ids `role`/`role.state` to inline SVG fragments,
SVG file paths, bitmap paths (embedded as data URIs), and `glyphs` supplies
terminal glyphs; `background` supplies the SVG canvas fill. `VectorShape`,
shape codes, and all ghost/mouth/board geometry are removed from
`presentation.rs` and `role_render_vector`; the template only calls
`draw_asset(role, state, ...)`. `presentation::asset_source` embeds declared
assets as Rust raw constants and panics on undeclared ids; planning refuses
missing manifest, missing files, missing role/state ids, and inline shape
tokens instead of falling back. Fixture manifest at
`crates/rheo-reason/tests/fixtures/vector/manifest.json`. Dogfood
`tmpagents/t33-vector` with `graphics: vector-svg assets: ...` matched 9/9
(report `.rheo/reports/7fe0ac24d5925299.json`); generated source contains
`Presentation assets manifest`/`presentation_asset`/`draw_asset` and no
`draw_shape` or shape constants. Swapping art changes only the manifest.


**Phase 2 / T34: prose forms, form contracts, and form-driven heal
(2026-12-16).** `FeatureSpec` now parses `Definition:`, `Rules:`, and
`Assets:` alongside claim/inputs/outputs/acceptance; `generator` appends
definitions/rules as newline-separated planning constraints so they reach the
same presentation/spatial/config/kinetic forms. A feature document with
`Definition: spatial: portal` and `Rules: lives=2, release=4, window=12,
wave_evade=0` generates a portal layout with corresponding constants, while
the plain document keeps pillar layout/defaults. `rheo-code::form_contract`
projects generated bodies to form-based contract lines (matched core form
slots, component obligations, spatial/kinetic forms, learned contributions);
the projection is identical when source comments are stripped and changes when
a learned template contributes. `rheo-code::form_heal` implements form-level
`FormUpdate::{Sprite, Mode, Release, Collision}`: it extracts the generated
request, applies the update directive, regenerates via the same planner/
assembler, builds an update through `heal::update_file` with an oracle that
requires both `cargo test` and the new form marker (so the old tree is
red-before, new tree green-after), applies through `heal::apply_heal`, re-reads
the file, and returns the form contract projection. Tests cover all four update
kinds (including vector sprite asset replacement) and unchanged-update refusal.


**Phase 2 / T35: reproducible demo harness (2026-12-16).**
Added `rheo demo-pacman --out DIR [--model-dir DIR] [--json]` and
`scripts/pacman-demo.sh`. The command runs one fixed vector Pac-Man prompt
(asset manifest fixture) through: model compilation + file/model digests;
plan with spatial/kinetic/learned forms; codegen; runtime plan cases +
generated crate tests; six rule mutants; generated SVG frames → PNG
screenshot → MP4 video; deterministic advisory media note; and writes
`demo-report.json` with model/library provenance, plan forms, learned
contributions/templates, runtime law replay, mutants killed, media digests,
and refusals. A tracked fixture model
(`crates/rheo-reason/tests/fixtures/demo-model/*.json`, shape law + structural
spatial/kinetic/two learned templates) reproduces clean-checkout behavior;
local `models/` includes full global-library provenance. Fixture run:
model `model_4b9d58673a54f7e3 structural:structural_2924b414e64afc84`, digest
`e5797d20a7bf9f19`, 10/10 tests, law replay matched, 6/6 mutants, 3 frames +
screenshot + video, 0 refusals. Full local-model run:
`tmpagents/pacman-demo-test/demo-report.json` (37 learned contributions,
model digest `55fbd03fdcabbc2b`, 10/10 tests, law replay matched, 6/6 mutants,
media produced). `form_model` shape compilation now also carries
`pattern.expression`/`formula` into learned law expressions so shape laws
replay.


**Demand-driven surfaces (2026-12-17).** Prose selects only the high-level
forms it names: `chase_surface` composes walled motion, pickups, goal,
pursuit, placement, contact, render, loop, fixture and contract templates;
`collect_surface` composes the collect-only subset. Optional role mechanics
(`resource_pool`, `release_schedule`, `wave_schedule`, `power_window`) require
their cues or config directives and select the full `maze_surface`. A
`collect` core form sits between `maze` and `game_loop` for test planning.
Spatial constants are exported only when emitted template text names them;
kinetic mode-machine source is emitted only when the surface declares
`role_mode_machine`; learned guarded transitions apply only to that machine.
Default Pac-Man prose now emits 14 templates with no unrequested lives,
schedules, windows or dead layout constants, while explicit advanced prose
still selects the 26-template role surface.


**General application plans and causal learned forms (2026-12-17).**
`ProgramPlan` now carries a `PlanSurface` (`Grid`, `Board`, `Cli`, `Http`,
`Storage`) and generic capability components (`Parse`, `Validate`, `Transform`,
`Persist`, `Route`, `Respond`, `Entry`, `Place`, `Win`, `Turn`, `Retry`,
`Path`, `Projectile`, `Placement`). Board, CLI, HTTP and SQLite backends build
a plan and emit through the same learned pipeline; materialized templates are
replaced by `LearnedContext` templates (HTTP/board/CLI/SQLite tests prove code
and plan changes). Construction demand maps each component surface to a
capability partial order (`ingest → route → validate → resolve → persist →
respond`) and accepts legacy phase synonyms. Each `LearnedContribution` carries
an optional `LearnedWitness { scope, before, after }`; layout/kinetic/template
changes and replayed law tests get plan/template/test digests, while citation-
only forms stay `commentary`. Typed `Requirements` extraction adds
`move_surface` for walled movement without pickups/adversaries, declares
path-follower/projectile/resource-placement concepts with named missing-law
refusals, and refuses unsupported domain nouns (`tower defense`, platformer,
shooter, multiplayer, roguelike) by name.
