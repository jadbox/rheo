# Rust CLI user-testing — findings and integration proposal

Status: proposal (2026-12-16). No engine code changed.
Scratch app: `tmpagent/user-testing-2026-12-16/app` (git-ignored), written
only through Rheo's named-file action.

## Tested

- Created `hello_world` Rust crate (`Cargo.toml`, `src/main.rs`) via
  `rheo ask --root <abs> --yes --json "create a file named ..."`.
- Iterations: hello-world binary → `metadata [file]` (default `Cargo.toml`,
  size + last-modified time) → `--help`/`-h`/`help` and unknown-command
  errors.
- Verified with `cargo build`, `cargo test`, `cargo run`, `stat`, and
  `rheo ask "audit <app>"` (3 functions, 3 explained, 0 refused).
- Avoided hand edits: all source and manifest writes were Rheo actions.

## Findings

### F1. Literal file writes collide with earlier prompt routes (blocking)

`rheo ask "create a file named src/main.rs with the text '...'"` is fragile
because raw code payloads are rescanned before the action planner runs.

- **Relative `--root` double-prefixes code paths.** `ask_command` calls
  `absolutize_documents` (`crates/rheo-cli/src/ask.rs:1286`) before route
  dispatch; it splits arguments on spaces and rewrites path-like tokens
  (`ask.rs:6183-6231`). With a relative `--root`, writing `src/main.rs`
  became `cat > tmpagent/.../app/src/main.rs` inside a root already at
  `.../app`; verification failed with `not_applied`. Using an absolute
  `--root` succeeded.
- **Code words trigger the spec resolver.** `maybe_spec`
  (`crates/rheo-cli/src/spec.rs:47`) runs before the action planner and
  `resolve_spec` (`crates/rheo-effect/src/request.rs:519,640`) scans the raw
  prompt. `match ` in Rust code was read as the spec cue and refused with
  `spec_not_found` for `.../app/time.duration_since(UNIX_EPOCH)`; `for x in`
  in code was refused with `no document named x`. The successful app avoided
  `match` and `for`, and avoided `for ` in help text (`Run with --help for
  usage` also triggered it).
- **`create` with `cli` in its body becomes a program build.** `maybe_build`
  (`crates/rheo-cli/src/code_prompts.rs:3194-3249`) scans the whole `create`
  prompt, including the file payload, for `is_cli_request` (`cli` substring).
  Writing a manifest whose payload contained `hello-cli` refused with
  `` `.` already holds a crate `` because the check used CWD `.` rather than
  `--root`; from a fresh CWD it refused with `a lines cli needs a predicate`.
- **`write a file named ...` is stolen by the function writer.** The `write `
  branch in `crates/rheo-cli/src/code_prompts.rs:3614` runs before the action
  planner and demands `write <path>:<fn>`, so the natural prose alias fails
  with `a write needs write <path>:<fn>`.

### F2. No general CLI program family in build/generate (capability gap)

- `rheo ask "create a hello world Rust CLI"` refused with `. already holds a
  crate` (CWD check) or, when run from a fresh CWD / via `build ... into`,
  with `a lines cli needs a predicate: non-empty or empty`. Any `cli` cue
  falls through to `assemble_lines` (`code_prompts.rs:3276`), which models
  only line-filter/count programs.
- `rheo generate --prompt` with a `Feature:` row for a hello-world Rust CLI
  reported `ambiguous` and refused with `a plan needs a grid: <width>x<height>`
  and `no code identifier in the feature`; `rheo generate` covers the
  game/template families, not CLI commands, options, help, or file metadata.
- `add a command named metadata ...` refused `not a function request`;
  `add a function named show_metadata ...` refused `no declared mechanism
  cue`. None of the construct/feature paths can express a command table,
  `--help`, or a metadata effect.
- `rheo tool` exposes no write verb; the JSON write call refuses with
  `requires_agent` and points at `replace` or the code adapter. The working
  writer was the named-file action, which is exactly the route with F1's
  collisions.

### What worked

- Once the payload avoided route colliders and `--root` was absolute, the
  action planner wrote exact bytes through a sandboxed, backed-up, verified
  plan and returned a clean `--json` receipt.
- The resulting crate builds, runs, and passes `cargo test`; missing files and
  unknown commands exit 1; `--help`, `-h`, and `help` exit 0; metadata size
  and epoch timestamp match `stat`.
- Rheo reads the written crate with `ask "audit <app>"`.

## Integration proposal

Ordered slices; each names a falsifier and a home in the existing gates. No
second writer and no LLM in the answer path.

### R1. Make literal file actions route-safe (P0, small)

One clause classifier decides action ownership before document/spec/build
rewriting. Concretely:

1. Detect `plugin_bash::writes_named_file` (`plugin-bash/src/lib.rs:401`)
   before `absolutize_documents`/`maybe_spec`/`maybe_file_prompt`/`maybe_build`,
   or make document normalization and `resolve_spec` quote-aware so tokens
   inside a literal file payload are never rewritten or scanned as spec cues.
2. Canonicalize `--root` once at entry (absolute path) before any path rewrite;
   make `maybe_build`'s current-directory check use the effective root, never
   the process CWD. `write <path>:<fn>` in `maybe_file_prompt` must only claim
   prompts whose target matches `path:fn`, so `write a file named ...` reaches
   the action planner.
3. Keep one sandboxed plan/backup/verify gate; add payload tests in
   `crates/rheo-cli/tests/cli.rs` (or `tests/action_payload.rs`):
   write `src/main.rs` whose body contains `cli`, `for x in`, `match`,
   `update `, `using `, quotes, and newlines, with both relative and absolute
   `--root`, from a crate CWD and a fresh CWD. Assert exact bytes and the
   recorded plan root. Also assert `write a file named` and `build ...` do not
   steal named-file clauses.

**Falsifier.** Any payload token changes the written path, selects the
spec/build route, or fails verification; a named-file action writes outside
the requested root.

### R2. Add a guide-backed CLI construction family (P1)

Use the existing `FeatureSpec` → `ChangeSet` pipeline
(`crates/rheo-code/src/feature_spec.rs`, `generator.rs`, `assemble.rs`,
`crates/rheo-cli/src/generate.rs`) for a typed CLI plan rather than adding a
string branch for `metadata` or `hello world`:

- `CliPlan { binary, commands: [{ name, args, effect }], options }` derived
  from an explicit guide/spec block (or repeated `Feature:` rows) with cited
  spans. Initial effect vocabulary: print literal, read file metadata (size +
  last-modified time), exit success/failure, dispatch/unknown command, and
  help. Unsupported effects refuse by name.
- Render `Cargo.toml`, `src/main.rs`, and tests from one command table: the
  table drives dispatch, usage, and `--help` generation, so help cannot drift
  from accepted commands. Preview by default; `--write` through the existing
  `ChangeSet` gate with `cargo test` and CLI smoke checks as oracle.
- Narrow `is_cli_request`/`assemble_lines`: line-stream programs require line
  count cues; a generic CLI request with no typed plan returns a named
  `missing_family: cli` refusal with the explicit `generate` next step instead
  of `a lines cli needs a predicate`.
- Test with this scratch app's shape (renamed binary, `metadata [file]`
  default, `--help`, missing file, extra arg) and a second renamed command
  with a different binary/arg name. Assert no hardcoded command/binary names.

**Falsifier.** Renaming the binary/command breaks generation; help and dispatch
disagree; an unmodeled effect is guessed; or generated files bypass the gate.

### R3. Dogfood fixture for the write path (P2)

Keep one hermetic CLI-engine test that creates a temp project via a literal
asset fixture marked as scratch, generates a crate through the proven route
(or a hand fixture used as input), and runs the same checks (hello output,
metadata against `stat`, `--help`, missing file exit, audit). Keep the scratch
app ignored and regenerate it rather than tracking generated code.

**Falsifier.** A test passes by using a direct filesystem write instead of the
CLI route, or the route's failure is hidden by skipping on missing inputs.
