# Testing planner for Rheo codegen

Status: first slice implemented, 2026-12-16 (see docs/decisions/0224-codegen-testing-planner.md).

## Goal

Codegen should emit three linked artifacts, not only source:

1. **Program plan** — components, capabilities, templates/laws used.
2. **Code plan** — files and diffs, as today.
3. **Test plan** — deterministic scenarios derived from the declared acceptance
   conditions, executed against the built program in isolation.

After a build/apply, Rheo runs the test plan and emits a **TestReport** showing,
per case, what it expected, what it observed, and whether they matched. A failed
observation is a counterexample; the write gate restores generated code as it
does today.

Non-negotiable boundaries:

- The planner and matcher are deterministic. No LLM-authored assertion can pass
  or fail a build.
- Expectations come from cited `FeatureSpec.acceptance` rows or declared
  scenario syntax, never from reading the generated code to guess its intent.
- Observations are runtime facts (`Observed`). `matched` is a mechanical
  comparison. Neither enters engine knowledge as truth.
- The test plan does not create a second write ledger or a second oracle path.
  It plugs into the existing `ChangePlan` / `Witness` gate.
- Unsupported acceptance text is a named `test_plan_gap`, not an invented test.

## Current gaps

- `GeneratedProgram` carries source files, provenance, and static test files.
  `generator.rs` reduces the oracle to one shell string (`cargo test --quiet`).
- `rheo build` runs `cargo test --quiet`, then a fixed demo (`printf 'a\n\nb\n'`)
  and scrapes test-count lines. It cannot say which logical expectation was
  checked or what the CLI printed per step.
- `ChangePlan` `Witness` records the aggregate command's outcome, exit code, and
  stdout/stderr tails. It has no per-case expectation or observation structure.
- `FeatureSpec.acceptance` is stored prose. No step maps acceptance rows to
  executable assertions.
- Deterministic backends are grid/game/text-stream families. There is no local
  SQLite read/write CLI family.
- OCR already exists inside the PDF pipeline (`scripts/pdf-to-text.sh` renders
  pages with `pdftoppm` and runs Tesseract 5; `rheo-host/src/learn.rs` owns
  deterministic OCR/text normalization). There is no shared image-OCR entry
  point for HUD frames yet, so a test runner must not reimplement Tesseract.

## Pipeline

```text
document / prompt
  -> FeatureSpec (claim, inputs, outputs, acceptance, declared capabilities)
  -> ProgramPlan (capabilities/components; refusals by name)
  -> CodegenPlan (GeneratedProgram files + provenance)
  -> TestPlan (cases, steps, expectations; every case cites acceptance)
  -> preview [or stage]
  -> ChangePlan write gate -> build target once -> execute TestPlan
  -> TestReport (observed vs expected, mismatches, evidence)
  -> receipt stores plan digest + report digest; restore on failed outcome
```

The planner is the missing middle layer: it turns declared behavior into
executable observations before the writer runs.

## Test plan IR

Put the pure data model and matcher in `rheo-code` (for example
`rheo-code/src/test_plan.rs`). Put the one process/tool executor in
`rheo-host` (for example `rheo-host/src/test_runner.rs`): the host already
depends on `rheo-code`, owns the PDF/OCR pipeline, and produces `Witness`
receipts. CLI, MCP, and service stay presentation skins over that one runner.

```rust
struct TestPlan {
    id: String,                 // canonical hash
    feature_id: String,
    acceptance_citations: Vec<Citation>,
    required_capabilities: Vec<CapabilityId>, // probed once before any write/run
    target: Target,              // binary/root/service entrypoint
    isolation: Isolation,        // fresh temp dir/case + isolated port/display
    cases: Vec<TestCase>,
    timeout_ms: u64,
}

struct TestCase {
    id: String,
    name: String,
    acceptance_index: usize,     // must cite a FeatureSpec.acceptance row
    steps: Vec<Step>,
}

struct Step {
    action: Action,
    expect: Vec<Assertion>,
}

// Actions are driver operations, not tool-specific commands.
enum Action {
    Process {
        argv: Vec<String>,
        stdin: Option<String>,
        env: BTreeMap<String, String>,
        cwd: Option<String>,
        timeout_ms: Option<u64>,
    },
    Shell {
        script: String,          // explicit Shell action; fixtures/compound checks only
        env: BTreeMap<String, String>,
        cwd: Option<String>,
    },
    Http {
        method: String,
        url: String,             // variables like {base_url} resolved from typed captures
        headers: BTreeMap<String, String>,
        body: Option<serde_json::Value>,
        timeout_ms: Option<u64>,
    },
    Input {
        events: Vec<InputEvent>, // KeyDown/Up/Press, MouseMove/Click/Wheel
        target: Option<WindowRef>,
    },
    Wait {
        frames: Option<u32>,
        ms: Option<u64>,
        until: Option<Probe>,    // HttpReady, TcpOpen, LogContains, WindowAppears
    },
    StartService { id: String, command: Vec<String>, env: BTreeMap<String, String>, ready: Option<Probe> },
    StopService { id: String },
}

enum Assertion {
    ExitCode(i32),
    ExitNonZero,
    StdoutContains(String),
    StdoutEquals(String),
    StdoutJsonPointer { pointer: String, equals: serde_json::Value },
    StderrContains(String),
    FileExists(String),
    FileNonEmpty(String),
    SqliteQuery { db: String, sql: String, rows: Vec<Vec<String>> },
    HttpStatus(u16),
    HttpHeaderContains { name: String, value: String },
    HttpJsonPointer { pointer: String, equals: serde_json::Value },
    HttpBodyContains(String),
    FrameRegion {
        capture: String,
        region: Rect,
        check: FrameCheck,       // exact digest, mean color range, changed pixels <=/>= threshold
    },
    OcrText {
        capture: String,         // captured frame/screenshot, same OCR path as PDFs
        region: Option<Rect>,
        lang: Option<String>,    // default from shared OCR config
        psm: Option<u8>,         // e.g. sparse HUD text vs full page
        check: OcrCheck,         // normalized contains/equals
    },
    StateProbe { probe: Probe, json_pointer: String, equals: serde_json::Value },
}
```

Each `Action`/`Assertion` is backed by a declared **driver** or **observer**
(see below); the planner emits typed operations, not shell/curl/xdotool command
strings. Advisory visual review is outside the plan and cannot appear as a
pass/fail assertion.

Rules:

- `Action::Process` uses `argv` directly, never a shell string. Values captured
  from previous structured observations may fill declared slots (for example an
  HTTP id into the next URL); untrusted output never becomes shell text.
- `Shell`/bash is an explicit driver action for fixture setup and compound
  checks that lack a typed primitive. It runs in the case directory with
  allowlisted env, timeout, and captured stdout/stderr/exit; it is never the
  default way to invoke the app or splice expectations.
- Every case gets a fresh isolated directory. Paths like `$CASE`/`$DB` resolve
  to that directory, so write/read tests prove persistence across **new
  processes** instead of same-process memory.
- The binary is built once before cases run (`cargo build --quiet` for Rust).
  A case step executes the built binary directly; `cargo run` per step would
  pollute timing and output.
- Observations capture raw exit/status, stdout/stderr or response body (bounded,
  e.g. 64 KB with explicit truncation marker), headers/frame paths, duration,
  and timeout/spawn errors. Every artifact carries a digest.
- `SqliteQuery` observes the database independently through the `sqlite3` CLI
  (`sqlite3 --json DB SQL`), not through the program under test. If `sqlite3`
  is absent, the assertion refuses by name; it is not silently skipped.
- `OcrText` reuses the existing PDF OCR toolchain on an image/captured frame;
  there is no second OCR implementation in the test runner.
- Matching is total and deterministic: each assertion produces `Matched` or a
  `Mismatch { expected, observed }`; an assertion that cannot run is `Refused`.
  There is no silent `skipped` status.
- Capabilities/tools are probed once before build/write. A missing tool
  refuses the plan (`capability_unavailable: tesseract`) instead of downgrading.

## Drivers, observers, and shared tools

Simplicity comes from two small extension points, not one adapter per tool:

- **Driver** performs an interaction: `process` (argv CLI, explicit shell
  fixtures, service start/stop), `http` (curl transport), `display` (isolated
  display session with keyboard/mouse input and frame capture).
- **Observer** reads evidence from an action or captured artifact: `text`
  (stdout/stderr/HTTP body + JSON-pointer extraction), `file` (fs
  existence/content/digest), `sqlite` (`sqlite3 --json`), `frame` (pixel region,
  hash, changed-pixel bounds), and `ocr` (the existing Tesseract path).

JSON-pointer matching is a built-in matcher over `text`, not an adapter.
`StateProbe` must lower to a declared text/file/http observation (for example a
debug JSON endpoint read by `http`, or a log file read by `file`); there is no
generic socket adapter in the first slice. VLM/media review is not a plan
adapter and never participates in `matched`/`failed`.

| Kind | Name | Backing tool | Operations |
|---|---|---|---|
| driver | `process` | Rust `Command`; explicit `bash -c` only for `Shell` | argv/stdin/env/cwd/timeout, service lifecycle, explicit fixture shell |
| driver | `http` | `curl` invoked with argv, no shell | method/URL/headers/body -> status/headers/body; readiness probe |
| driver | `display` | `xdotool`/`ydotool`/`wtype` or declared headless input; `ffmpeg`/`grim` capture | one isolated display/window session; key/mouse events; frame capture |
| observer | `text` | Rust + JSON parser | exit/status, stdout/stderr/body, headers, JSON pointer |
| observer | `file` | Rust fs | exists/non-empty/content/digest, snapshots |
| observer | `sqlite` | `sqlite3 --json` | independent row query |
| observer | `frame` | captured frame decode | region digest, mean-color range, changed-pixel threshold |
| observer | `ocr` | existing Tesseract OCR shared with PDFs | text read from a captured image/region, normalized comparison |

Driver/observer contract:

- Capability probes run **once per plan**, are cached, and record tool
  names/versions in the report. Missing tool/language refuses before
  build/write; no capability is silently skipped.
- Every case runs in an isolated boundary: fresh temp dir, ephemeral port for
  services, isolated display/window for GUI tests. Services and display
  sessions own their child process group and teardown on pass, failure, or
  timeout (SIGTERM then SIGKILL).
- Streams are hashed while read and only bounded tails are stored (e.g. 64 KB
  with an explicit truncation marker). Artifacts carry digests; failed-case
  frames/reports may be retained, successful-case large artifacts are dropped
  by default.
- No expectation or untrusted output becomes shell text. Typed captures (for
  example a response JSON field) fill declared slots; `Shell` is an explicit
  fixture/compound-check action, never the default app invocation.
- The unique runner lives in `rheo-host`; the CLI, MCP, and service call it and
  render the report. There is no second execution model for MCP/service.
- Plan IDs/digests cover canonical operations, expectations, and cited
  acceptance rows; volatile fields (timestamps, absolute temp paths, ports,
  durations) are excluded from the canonical digest and kept in the run record.
  Report replay compares the stable outcome projection, not timings.

### Web app with curl

For an HTTP route feature, the planner emits `StartService` (target process) +
`HttpReady` probe, `Http` requests, and text/file/SQLite assertions. Example:

```text
case post-then-get-item
  StartService kv-http --port {port}
  Wait until HttpReady GET {base_url}/health
  Http POST {base_url}/items {"id":"a","value":"hello"}  expect status 201
  Http GET  {base_url}/items/a                         expect status 200, json $.value == "hello"
  StopService kv-http
```

`curl` is the transport driver, not the oracle shape: the same plan can use a
native HTTP client later without changing expectations. Port allocation is
recorded in the run record; service logs are captured on failure.

### Shared OCR observer for PDFs and HUDs

Rheo already has OCR: `scripts/pdf-to-text.sh` renders pages with `pdftoppm`
and runs Tesseract 5 (`-l lang --psm N -c preserve_interword_spaces=1`), and
`rheo-host/src/learn.rs` has `normalize_text` / `ocr_noise_reason`. Reuse that
path; do not add a second OCR engine or adapter:

1. Factor the per-image Tesseract invocation and language/flag checks out of
   `scripts/pdf-to-text.sh` into one shared helper (`scripts/ocr-image.sh` or a
   sourced function beside it). The PDF renderer calls it for each page; the
   HUD observer calls the same helper for a captured frame/region.
2. Expose one `rheo-host::ocr` seam that invokes that helper with argv (no
   shell), timeout, and captured stderr/exit. Missing `tesseract`/language is
   one capability refusal, shared by PDF and test runners.
3. Record `{engine, lang, psm, raw_text, normalized_text, noise_lines}` in the
   observation. PDF pages keep the existing default PSM/pFlag behavior; sparse
   HUD overlays can declare `psm` per assertion (and crop `region` first) while
   staying on the same toolchain/config.
4. Compare with the existing `normalize_text`: collapse whitespace/newlines for
   image OCR and compare normalized contains/equals. Do **not** use fuzzy/edit
   distance or VLM cleanup to hide a mismatch; keep raw OCR in the report so a
   false read is auditable. `ocr_noise_reason` marks suspicious lines in the
   observation; expected text must still match normalized OCR.
5. Cache OCR once per `(capture_digest, region, lang, psm)` so several HUD
   assertions on the same frame do not re-run Tesseract.

HUD assertions target stable short text in a declared region (score, health,
menu label). If the HUD is too dynamic/aliased for stable OCR, use a pixel
region check or declared state observation instead of loosening matching.

Implementation stays small: a shared shell helper (one Tesseract invocation),
a `rheo-host` OCR wrapper (one probe + capture), and one `OcrText` assertion
using the existing normalization helpers.

### Game / desktop app with keyboard and mouse

Games need the `display` driver plus deterministic observation:

1. **Display driver** owns one isolated display/window (dedicated Xvfb/Weston
   output), maps key/mouse events through the preferred backend (`xdotool` on
   X11, `ydotool`/`wtype` on Wayland, or declared headless/scripted input), and
   captures frames. Prefer deterministic headless/scripted input when the
   artifact declares it; OS synthetic input is the fallback.
2. **Capture/observers** read the resulting frame: `frame` for pixel region
   digest/color/delta, `ocr` for HUD text through the shared PDF OCR path.
3. **State observation** is preferred for logical assertions when the app
   exposes a declared debug JSON/log/HTTP endpoint; lower it to `text`/`file`/
   `http` observations, not a new adapter.

Example:

```text
case arrow-moves-player-right
  StartService game --display {display} --map flat --seed 1
  Wait frames 2
  Capture frame "before"
  Input KeyDown Right; Wait frames 3; Input KeyUp Right; Wait frames 1
  Capture frame "after"
  Assert FrameRegion before/after region "player" changed-pixels > 0
  Assert OcrText capture "after" region "hud" contains "SCORE 1"
  Assert OcrText capture "after" region "hud" contains "HEALTH 3"
  StopService game
```

Time-dependent cases use bounded `Wait until Probe` / frame waits, not
unbounded sleeps; a timeout is `timeout`, not a mismatch. If a game exposes only
pixels and neither pixel nor shared-OCR checks can state the logical expectation
deterministically, the planner reports
`test_plan_gap: no deterministic observation for acceptance ...` rather than
claiming verification from a VLM description.

### Planner capability selection

The declared feature/capability includes its surfaces:
`Surface: cli`, `Surface: http`, `Surface: game` (or explicit interaction
fields). The planner maps it to required capabilities, not product names:

- CLI + local store -> `process`, `file`, `sqlite`, optional `shell`.
- HTTP service -> `process` (start/stop), `http`, `text`/file/`sqlite`.
- Game/GUI -> `process`, `display`, `frame`, `ocr` when text is asserted,
  optional declared log/HTTP state observation.

Missing surface declaration is ambiguous (clarify); missing capability support
or tool is a named gap/refusal. All surfaces share one plan IR, one runner,
one report schema; each case records which driver/observer and tool versions
produced the observation.

## Report contract (`test-report/v1`)

Both JSON and a compact text projection. The JSON is the artifact; text is the
human view.

```json
{
  "schema": "test-report/v1",
  "plan_id": "...",
  "plan_digest": "...",
  "feature_id": "...",
  "target": { "binary": "target/debug/kv", "build": "passed" },
  "cases": [
    {
      "id": "write-then-read",
      "acceptance_citation": { "file": "features/kv.md", "line": 7 },
      "status": "matched",
      "steps": [
        {
          "argv": ["kv", "write", "greeting", "hello"],
          "exit_code": 0,
          "stdout": "ok\n",
          "stderr": ""
        },
        {
          "argv": ["kv", "read", "greeting"],
          "exit_code": 0,
          "stdout": "hello\n",
          "stderr": "",
          "mismatches": []
        }
      ]
    }
  ],
  "tools": [{ "name": "sqlite3", "version": "3.55.0" }],
  "summary": { "matched": 3, "failed": 0, "refused": 0 }
}
```

Text projection:

```text
test plan: 3 cases from 3 acceptance rows
target: ./kv/target/debug/kv (build passed)
case write-then-read: MATCHED
  expected: write exits 0; read exits 0 with stdout "hello\n"
  observed: write exit 0; read exit 0 stdout "hello\n"
case delete-then-read-refuses: MATCHED
  expected: delete exits 0; read exits non-zero with "not found" on stderr
  observed: delete exit 0; read exit 4 stderr "not found: greeting\n"
case sqlite-row-persisted: MATCHED
  expected: rows [["greeting","hello"]]
  observed: rows [["greeting","hello"]]
summary: 3/3 matched; 0 failed; report: .rheo/reports/<plan_id>.json
```

On failure, print the first expected/observed mismatch per case verbatim and
exit non-zero. Build failure, timeout, missing target, or refused assertion are
distinct statuses, not `matched: false` ambiguities. OCR observations carry
`{engine, lang, psm, raw_text, normalized_text, noise_lines}` so a mismatch can
be audited without re-running the tool; raw OCR is never rewritten by a model.

## Vertical slice: SQLite key-value CLI

### 1. Declared capability, not guessing from the word "sqlite"

Add one bounded CLI family selected from declared feature fields. Example
feature input:

```text
Feature: local sqlite key-value cli
Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list
Outputs: values on stdout; KV rows stored in the local sqlite file
Acceptance: write then read returns the written value in a new process
Acceptance: delete then read refuses with a non-zero exit
Acceptance: the written row is present when the sqlite file is queried directly
Storage: sqlite; table kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)
```

Extend `FeatureSpec` (or its sibling capability parser) with optional declared
fields such as `Storage:`/`Commands:` rather than matching arbitrary prose.
Missing declarations refuse by name (`missing storage`, `missing commands`,
`unsupported command`, `no test planner for acceptance ...`).

The existing `generate_feature` path only dispatches through grid
`plan_program`. Introduce a small `CodegenBackend`/capability dispatcher in
`rheo-code::generator` so grid families and CLI/storage families are selected
by parsed capability fields, not by game or product names. Wire the same
backend into `build_into` (`rheo build ... into DIR`) and `generate`.

### 2. Generated CLI

Generate a Rust binary (`src/main.rs`, `src/db.rs`, `Cargo.toml`) with commands:

- `kv --db PATH write KEY VALUE`
- `kv --db PATH read KEY`
- `kv --db PATH delete KEY`
- `kv --db PATH list`

`read` prints the stored value or exits non-zero with `not found: KEY` on
stderr. `write` upserts. `delete` removes. A small `src/db.rs` wraps SQLite.

Dependency choice for the first slice: link the system `libsqlite3` through a
small typed FFI module (`#[link(name = "sqlite3")]`) so generated crates stay
offline and dependency-free like the existing templates. `rusqlite` is the
fallback option only if FFI maintenance proves worse than a cached crate
dependency; do not add network fetching to codegen. Check `libsqlite3` and
`sqlite3` prerequisites up front and refuse by name if absent.

Keep static unit tests in the generated crate as the fast layer. The TestPlan
is the behavior layer and runs after build.

### 3. Derived cases (one per acceptance row)

| Case | Steps | Expectations |
|---|---|---|
| `write-then-read` | write greeting hello; read greeting | exit 0; stdout `hello\n` |
| `delete-then-read-refuses` | write k v; delete k; read k | delete exit 0; read non-zero; stderr contains `not found` |
| `sqlite-row-persisted` | write greeting hello; direct `sqlite3` query | row `[greeting, hello]` observed |
| `fresh-db-is-empty` (if declared) | read missing key | non-zero; stderr contains `not found`; no unintended stdout |

Each case carries the line citation of the acceptance row it covers. An
acceptance row with no planner template becomes `test_plan_gap`; the plan is
incomplete and the write gate refuses rather than pretending coverage.

### 4. Failure feedback and mutation proof

- If the binary fails to build: report `build_failed`, no cases run; `generate
  --write` restores the tree via `ChangePlan`; fresh `build` fails with output.
- If a case mismatches: report expected vs observed, exit non-zero, restore
  generated files on the `generate --write` path. First slice does not auto-fix;
  the mismatch is a counterexample that names the missing law/template.
- Validation must kill seeded mutants of the generated template:
  - write reports success without inserting a row;
  - read returns a hard-coded or wrong value;
  - delete is a no-op;
  - state is kept in process memory only (lost when the next process starts);
  - wrong exit code for missing key.
  Every mutant must fail at least one planned case. A case that passes all
  mutants is not admitted as covering evidence.

## Integration points

1. `GeneratedProgram` gains `test_plan: Option<TestPlan>` (or `test_plans`).
   Existing families default to `None`; old behavior stays intact.
2. One `rheo-host` `TestRunner` owns tool probes, drivers/observers, process
   teardown, OCR reuse, and report writing. `rheo-cli`, MCP, and service only
   call it and render `TestReport`; do not place execution logic in the CLI.
3. `Generation` / `GenerationReport` carries the plan preview (`cases`, names,
   assertions, citations) and, after write, the `TestReport` plus JSON path.
   `GenerationReport::to_json` and text render include it; MCP/`generate --json`
   expose the same structure.
4. `rheo build ... into DIR` stops using the fixed stdin demo for plan-capable
   families. It builds once, runs the plan, prints the report, and emits
   `.rheo/reports/<plan_id>.json`. Add `--json`/`--report` if the command
   surface allows it; failure remains non-zero.
5. `ChangeSet` / `ChangePlan`: keep `Change.oracle` as the covering command, or
   add a plan-backed oracle variant. The write gate requires both generated
   crate tests and the TestPlan; `TestRunner` returns the existing `Witness`
   (`passed` iff all cases matched) plus the report, rather than a second
   verification type. Store `test_plan_digest` and `test_report_digest` in the
   receipt; keep old receipts readable. `receipt --verify --replay` reruns the
   plan and compares the stable report projection.
6. Existing CLI families can be retrofitted one at a time. Start with the
   existing `task_list` family as a no-new-dependency control: add a plan with
   add/list/done steps against a temp file and prove the runner works before
   adding SQLite.
7. Reuse the OCR seam (`rheo-host::ocr` + shared Tesseract helper) in both the
   PDF document path and the test observer; do not add a second OCR binary,
   flags table, language check, or normalization function.

## Phases

**Phase 1 — planner/runner/report core.** Add `TestPlan`/matcher in `rheo-code`,
one runner + report writer in `rheo-host`, the `process`/`text`/`file`/`sqlite`
drivers/observers (plus explicit `Shell` fixture action) with one cached
capability probe and process-group teardown, fixture tests for
pass/fail/refuse/timeout/missing-tool, and a retrofitted `task_list` plan. No new
generator family yet. Falsifier: a plan that passes while a seeded behavior
mutant is present; a failed/refused assertion still reports matched; a second
write/runner path appears; a missing tool silently skips.

**Phase 2 — SQLite vertical slice.** Add declared CLI/storage capability
parsing, backend dispatcher, SQLite KV template, independent `sqlite3` query
assertion, and derived cases. Measure: `rheo build "<feature>" into <dir>`
produces a working CLI and report with 3–4 matched cases; the five seeded
mutants above are all killed.

**Phase 3 — HTTP and display fixtures plus shared OCR.** Add the `http` (curl)
driver with `StartService`/readiness/teardown and JSON assertions, proved
against a small HTTP service. Extract the shared image-OCR helper out of
`scripts/pdf-to-text.sh`, wrap it in `rheo-host::ocr`, and prove PDF OCR still
passes plus a HUD image OCR fixture (with noise/missing-language refusal).
Then add the `display` driver (isolated display/window, keyboard/mouse events,
frame capture) with `frame` and `ocr` observers. Prove with seeded mutants and
missing-tool/isolated-display refusals; one plan IR and report schema for all
surfaces.

**Phase 4 — receipt and replay integration.** Connect report to `ChangePlan`
witness/receipts, `generate --write`, MCP structured output, and
`receipt --verify --replay`. Verify `generate` preview shows the plan before
writing; a failing plan restores generated files; old receipts still verify.

**Phase 5 — bounded generalization.** Add capability descriptors/templates for
more CLI/HTTP/GUI shapes only when each has a declared plan template and
mutant-killed witness. Keep unknown acceptance a named gap.

## Decisions to settle before Phase 1

- Explicit `Storage:`/`Commands:`/`Surface:` feature fields vs a `Test:` DSL
  block. Start with declared capability fields + acceptance rows; explicit
  scenario syntax is optional if prose acceptance stays ambiguous.
- System `libsqlite3` FFI vs `rusqlite` for the generated SQLite CLI. Recommend
  system FFI for offline generated crates; use `sqlite3` CLI for independent
  observation.
- Shell policy: allow `bash -c` only for explicit fixture/compound checks, no
  untrusted interpolation, no default use for app invocation.
- HTTP transport: use `curl` for the first `http` driver; keep the `Http` plan
  operation transport-neutral.
- GUI backend policy: prefer declared headless/scripted input; require isolated
  display/window for `xdotool`/`ydotool`; refuse if no isolated display exists.
  Decide which deterministic pixel checks are admitted; visual VLM review stays
  outside the plan.
- Shared OCR entry: extract `scripts/ocr-image.sh` handled by
  `pdf-to-text.sh` and `rheo-host::ocr`, or call Tesseract from one Rust helper
  used by the PDF loop. Pick one seam; default HUD PSM (`11` sparse text vs page
  default) is recorded per assertion.
- Report location/retention: `.rheo/reports/<plan_id>.json` plus digest in
  receipt; decide whether failed frame captures are retained by default.
- Fresh `build` failure cleanup: stage and only move on green, or leave failed
  files for inspection. Keep `generate --write` restore-on-red unchanged.
- Whether `TestPlan` executes for preview mode (no; preview shows the plan only)
  and whether `rheo build --plan-only` is the preview entry point.

## Dogfood acceptance

The first successful receipt should be a generated local SQLite CLI with a
test report that lists each acceptance row, each command/observation, the direct
SQLite row check, and `matched` status. The HUD fixture must prove the same OCR
path used by PDFs reads an image region, reports raw + normalized text and
noise, and fails on a changed HUD value mutant. Every report must be
replayable, fail on a seeded mutant, and never claim general
prose-to-program correctness beyond the declared capability.
