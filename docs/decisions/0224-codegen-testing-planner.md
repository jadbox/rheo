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

- SQLite KV CLI backend (`rheo-code::sqlite_kv`) selected by declared
  `Storage: sqlite`/`Commands:`/`Surface: cli` fields, linking system
  `libsqlite3` through a typed FFI wrapper. Derived three cases
  (`write-then-read`, `delete-then-read-refuses`, `sqlite-row-persisted`).
  Validation: `generate --write --json` wrote the crate, report showed 3/3
  matched, and `receipt --verify --replay` returned `verified`.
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
  `tmpagents/pacman-final/.rheo/reports/d8f2e15eb9d458c4.json`.

**Falsifier.** A missing tool skips instead of refusing; a mutation still
matches; report digest includes volatile timings/temp paths; a second runner or
OCR flag table appears; the loop exceeds three passes or rewrites generated
source outside Rheo; a generated project is hand-edited; replay disagrees with
the recorded stable projection.
