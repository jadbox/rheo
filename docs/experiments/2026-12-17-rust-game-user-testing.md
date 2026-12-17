# Rust game user testing — 2026-12-17

Generated with `rheo ask "build … into …"` using the local learned model and
global library. Every `pass` below means the generated crate built, its tests
passed, and every test-plan case matched.

| Prompt | Result | Plan evidence | Learned forms |
| --- | --- | --- | --- |
| 20x15 hero collects coins, avoids three monsters, arrows + wasd | pass | 7 tests, 6/6 cases, `chase_surface`, `adversaries:3` | 35 entries; spatial layout causal |
| 12x12 collect gems, wasd + score | pass | 4 tests, 4/4 cases, `collect_surface` | 29 entries; spatial layout causal |
| 30x15 wrap snake, food, growth, score, wasd | pass | 7 tests, 1/1 case, `game_loop` surface | 28 entries; comments/replay only |
| 10x20 tetris, line clears, score, arrows | pass | 6 tests, 1/1 case | 28 entries; comments/replay only |
| 30x20 breakout, paddle/ball/bricks/score | pass | 9 tests, 1/1 case | 28 entries; comments/replay only |
| 20x20 maze with power pellets, ghosts, lives, release waves, tunnels | pass | 12 tests, 9/9 cases, full role surface | 37 entries; spatial, kinetic and template causal |
| 12x12 tower defense label with enemies, path, coins, waves | refuse | unsupported domain noun `tower defense` after G4 typed requirements | — |
| 7x6 connect four, gravity, win | pass | 1 test, no test plan | 0 entries; bypasses `ProgramPlan` |
| CLI ten most common stdin words | pass | 1 integration test, no test plan | 0 entries; bypasses `ProgramPlan` |
| 12x12 maze: move with arrows and avoid walls only | refuse | `motion` missing: no obstacle law | — |
| CLI that sums integers from stdin | refuse | confusing `a plan needs a grid` | — |
| 10x10 tower prompt | refuse | learned spatial composition needs 12x12 | — |

## Fixes discovered by this battery

- `spatial::apply_lattice` off-by-one dropped the last lattice row on heights
  such as 10, then validation rejected its own layout. Fixed and regression
  tested.
- G4 typed requirements now build `move_surface` for plain walled movement and
  name missing path-following, projectile and placement laws instead of
  mapping those prompts onto the nearest game surface.
- Collectible nouns (`coin`, `gem`) now select `pickup_score` consistently, not
  only when the prose also says “collect”.
- Surfaces now require `fixed_score`; templates that call `score_for` can no
  longer compile a scoreless plan into a cryptic Rust error.
- The all-crate test/proposal scan now uses the shared skipped-directory list;
  proposed cross-crate duplicate hoists are named refusals rather than
  executable `Update` rows.

## Assessment: where learned forms are still narrow

1. **Learned forms only reach one program path.** `ProgramPlan`/`assemble`
   consumes `LearnedContext`; the board-game, word-count, line-count and other
   CLI/TUI assemblers bypass it. A model edit cannot change their code.
2. **Most learned contributions are provenance, not construction.** For a
   basic chase game 35 entries appear, but only the induced spatial layout
   changes emitted code; for snake/tetris/breakout the non-comment code is
   identical with or without the model (only a generated law-replay test is
   added). `equation`, `proof`, `theorem`, `lemma`, `term`, and most
   `operation` forms are cited without affecting the plan.
3. **Demand is a fixed game vocabulary.** `demand_for` hard-codes phases
   `input → logic → render`, slots `state/input/rules/render/running`, and
   operation tokens such as `bind`, `loop`, `when`. Construction forms from
   non-game books cannot express stages like parse → validate → persist →
   respond unless they map onto those tokens.
4. **Spatial and kinetic structure is grid/game-specific.** Spatial forms model
   maze lattices and enclosures; kinetic forms model game roles and timed mode
   windows. Workflows, HTTP lifecycles, dataflow graphs, and state machines in
   business apps have no equivalent structural layer.
5. **Concept selection is still a keyword cue table.** `select_concepts` scans
   English substrings (`ghost`, `pellet`, `wave`, ...). It handles the tested
   families, but can both overfit (`tower defense` becomes a maze chase game
   because it mentions enemies/coins/waves) and miss simple compositions
   (`move with arrow keys and avoid walls` has no collectible/adversary and
   refuses for a missing obstacle law).
6. **No ranked fallback across learned structural forms.** The learned portal
   composition requires a 12x12 board; a 10x10 request refuses even though a
   simpler base composition solves it. Learned forms are all-or-nothing
   constraints instead of candidates ranked by applicability.
7. **Test plans stop outside the authored game surfaces.** `maze`, `collect`
   and `chase` plans derive multi-case acceptance checks; snake/tetris/paddle
   get one generic frame case, board/CLI generators get no `TestPlan` at all.

## Recommended next slices

1. **One application plan IR.** Project board, CLI, HTTP and storage features
   through `ProgramPlan` so learned construction/template/law forms reach all
   backends.
2. **Generic stage and capability ontology.** Replace the fixed
   `input/logic/render` demand with capability labels (`ingest`, `validate`,
   `transform`, `persist`, `respond`, `render`) and match construction forms by
   dependency partial order, not a three-word list.
3. **Causal learned-form receipts.** Record for every contribution whether it
   changed plan components, template selection, layout/kinetic structure,
   generated code, or tests; rank/filter advisory forms separately from causal
   ones.
4. **Generalize structural forms.** Lift spatial/kinetic into graph topology
   and arbitrary state-machine forms reusable by games, workflows and UI
   flows.
5. **Obligation-driven concept selection.** Extract requirements into typed
   obligations (actor movement, blocking obstacle, collectible, hostile
   contact, schedule) and close over forms; add missing concepts (walled
   movement without pickup/adversary, path-following agents, projectiles,
   resource placement) and refuse unsupported domain nouns explicitly.
6. **Surface test-plan parity.** Derive acceptance cases from each surface's
   form obligations; at minimum input, invariant, progress, win/lose and
   persistence cases for every generated family.
