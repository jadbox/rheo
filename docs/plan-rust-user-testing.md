# Rust CLI user-testing — findings and learning proposal

Status: R1–R3 landed (2026-12-16, revised after review). Scratch app:
`tmpagent/user-testing-2026-12-16/app` (git-ignored), written through Rheo's
named-file action.

## Landed (2026-12-16)

- **R1:** quote-aware/absolute-root `absolutize_documents`; literal-file actions
  win before spec/build/code-write routers (`spec.rs`, `code_prompts.rs`);
  `maybe_build` uses `--root`; multiline heredoc preserves trailing newlines;
  `action_payload.rs` covers payload colliders, preview/write, aliases, relative
  roots, fresh CWD.
- **R2:** `rheo-host::program` lifts labeled page/fenced code listings into
  line-mapped synthetic code inputs and lists declared Rust API/effect cues;
  `model.rs` feeds listings through `extract_code` and learns listing-backed
  `operation`/`construction` shapes with LGG verification/counterexample gates;
  `domain_induct.rs` learns typed `has_effect`/`provides_role`/`effect_role`
  facts and anchored laws from prose+code spans; `normalize_document` preserves
  code lines/braces/labels. Local library measure: `model verify` ok; 245 shapes
  (110 operation, 13 construction, 51 generalized), 13 active domains; Rust
  domain 269 concepts / 269 relations / 9 facts / 3 laws with 9 API effects.
- **R3:** `crates/rheo-cli/tests/rust_cli_dogfood.rs` writes a fixture book and
  the Rust app only through Rheo's preview/write gate, trains/verifies the
  learned form models, and checks hello, metadata vs `stat`, `--help`,
  missing-file exit, `cargo test`, and `ask audit`. Boundary: shape-driven app
  generation is not wired; the action route remains the app writer.

## Tested

- Created `hello_world` Rust crate (`Cargo.toml`, `src/main.rs`) via
  `rheo ask --root <abs> --yes --json "create a file named ..."`.
- Iterations: hello-world binary → `metadata [file]` (default `Cargo.toml`,
  size + last-modified time) → `--help`/`-h`/`help` and unknown-command errors.
- Verified with `cargo build`, `cargo test`, `cargo run`, `stat`, and
  `rheo ask "audit <app>"` (3 functions, 3 explained, 0 refused).

## Findings

### F1. Literal file writes collide with earlier prompt routes (blocking)

`rheo ask "create a file named src/main.rs with the text '...'"` is fragile
because raw code payloads are rescanned before the action planner runs.

- **Relative `--root` double-prefixes code paths.** `ask_command` calls
  `absolutize_documents` (`crates/rheo-cli/src/ask.rs:1286`) before route
  dispatch; it splits arguments on spaces and rewrites path-like tokens
  (`ask.rs:6183-6231`). With a relative `--root`, writing `src/main.rs`
  became `cat > tmpagent/.../app/src/main.rs` inside a root already at
  `.../app`; verification failed with `not_applied`. Absolute `--root` worked.
- **Code words trigger the spec resolver.** `maybe_spec`
  (`crates/rheo-cli/src/spec.rs:47`) runs before the action planner and
  `resolve_spec` (`crates/rheo-effect/src/request.rs:519,640`) scans the raw
  prompt. `match ` in Rust code was read as a spec cue and refused with
  `spec_not_found` for `.../app/time.duration_since(UNIX_EPOCH)`; `for x in`
  was refused with `no document named x`. The successful app avoided `match`
  and `for`, and avoided `for ` in help text.
- **`create` with `cli` in its body becomes a program build.** `maybe_build`
  (`crates/rheo-cli/src/code_prompts.rs:3194-3249`) scans the whole `create`
  prompt, including the file payload, for `is_cli_request` (`cli` substring).
  Writing a manifest whose payload contained `hello-cli` refused with
  `` `.` already holds a crate `` because the check used CWD `.` rather than
  `--root`; from a fresh CWD it refused with `a lines cli needs a predicate`.
- **`write a file named ...` is stolen by the function writer.** The `write `
  branch in `crates/rheo-cli/src/code_prompts.rs:3614` demands
  `write <path>:<fn>`, so the natural prose alias fails.

### F2. Program-form generation is hardcoded per genre, not learned

- `create/build a hello world Rust CLI` falls into `assemble_lines`
  (`code_prompts.rs:3276`) and refuses with
  `a lines cli needs a predicate: non-empty or empty`.
- `rheo generate --prompt` with a `Feature:` row for a hello-world CLI reports
  `ambiguous` and refuses with `a plan needs a grid: <width>x<height>` and
  `no code identifier in the feature`.
- `add a command named metadata ...` refuses `not a function request`;
  `add a function named show_metadata ...` refuses `no declared mechanism cue`.
- `rheo tool` has no write verb; JSON write points at `replace` or the code
  adapter. The working writer was the named-file action.
- **Rejected fix:** a typed `CliPlan` would add one more hardcoded genre beside
  the existing game/line-count/template families. Games, CLIs, web servers,
  and other program forms need to come from attested corpus shapes and domain
  knowledge, with symbolic laws/templates as lower-level components, not new
  Rust branches per genre.

## Evidence: the Rust book has the forms, the models do not learn them

The local library contains `rust_book.pdf.v3.txt` (20,275 lines, hash
`abc47ec576b0c5fc`). It contains complete beginner program-form examples:

- **Guessing game** (ch. 2, line 551 onward): project setup (`cargo new`),
  input loop, string parse, comparison branch, prompt/result printing.
- **`minigrep` CLI** (ch. 12, line 9443 onward): `cargo new`, `env::args`
  collection (line 9490 onward), file read and line search, `env::var`-driven
  option (case-insensitive search), stdout results and stderr errors.
- **Single-threaded/final web server** (ch. 20, line 17909 onward):
  `TcpListener` bind/accept, request read, HTML response, thread pool.

Current local models do not turn them into program knowledge:

- `models/shape-model.manifest.json` records 42 shapes from `rust_book.pdf`.
  In `models/shape-model.rheom`, the 72 Rust-book provenance entries are only
  prose schemes: `claim` 25, `argument` 16, `contrast` 10, `example` 7,
  `definition` 7, `query` 4, `conditional` 2, `component` 1. There are zero
  `operation` or `construction` shapes from the book; `rheo model construction
  --json` returns `"constructions": []`.
- `extract_text` (`crates/rheo-host/src/model.rs:1481`) sends document mirrors
  (`.txt`/`.pdf`) to `extract_doc` (prose discourse only). Book code-listing
  regions never reach `extract_code` (`model.rs:2202`), which is used for code
  files. `shape_schema.rs` is a static 22-scheme table and
  `construction_from_*` only models a game-loop skeleton.
- The learned `rust` domain has 245 concepts and 242 relations, but every
  relation is `has_component`, with one law
  `uses(?x, ?y) :- has_component(?x, ?y)` and 0 facts. Concepts include
  heading names such as `accepting_command_line_arguments` and
  `building_a_single_threaded_web_server`, not effects or executable
  contracts (domain induction adds heading components in
  `crates/rheo-host/src/domain_induct.rs`).
- The Rust book does not define `std::fs::metadata`/last-modified time
  semantics (only unrelated uses of the word “metadata”). The `metadata`
  effect needs attested Rust API/library material or a declared guide; the
  book can supply the CLI/argument/file-I/O program form.

## Integration proposal

### R1. Make literal file actions route-safe (P0, small)

Detect `plugin_bash::writes_named_file` before
`absolutize_documents`/`maybe_spec`/`maybe_file_prompt`/`maybe_build`, or make
scanning quote-aware; canonicalize `--root` once; make `maybe_build` use the
effective root; only claim `write <path>:<fn>` when the target has `path:fn`.
Tests write a payload containing `cli`, `for x in`, `match`, `update `,
`using `, quotes, and newlines with relative/absolute roots and assert exact
bytes and plan root.

**Falsifier.** Any payload token changes the target path or selects a
non-action route.

### R2. Learn program forms from corpus code listings and prose (P1)

Replace the typed `CliPlan` idea with one learning pipeline over the library:

1. **Lift book listings into code artifacts.** Detect labeled code regions
   (`Filename: src/main.rs`, listing captions, fenced blocks, transcripts) in
   document mirrors and emit `TrainInput` code artifacts with source hash,
   language, file label, page/line span. Feed them through the same code
   adapter/`CoreIR` path as repository files. Reconstruct multi-listing
   projects (guessing game chapters, `minigrep` main/config/search split, web
   server listener/handler/pool) with every shape tracing to exact spans.
2. **Learn program and composition shapes.** Extract operation bodies and
   program skeletons from those listings: args collection → config → file
   read/search → stdout/stderr; loop → input → parse → compare → print;
   listener → accept → request handling → response. Generalize role slots and
   constraints with the existing LGG/evidence ledger rather than adding a
   fixed genre enum or typed plan. Keep static schema rows only as bootstrap
   seeds; slots/roles observed in witnesses must be representable and gated.
   Admit a shape only after held-out/counterexample and form-efficacy checks.
3. **Learn Rust domain knowledge from prose+code pairs.** Bind prose spans
   that explain a listing/API to the extracted body/effect/call shape
   (`env::args`, `env::var`, `fs::read_to_string`, `println!`/`eprintln!`,
   comparison branches, `TcpListener`/handler/thread pool). Emit typed domain
   operations/laws/facts with spans and support, and reject heading-only
   concepts or generic `has_component` edges that lack behavior or code
   witnesses.
4. **Generate from learned forms.** Resolve a prompt against learned program
   shapes + domain findings (and any normative guide/feature spans), bind
   slots, compose through the existing symbolic emitters, and verify with
   compile/tests plus CLI behavior. An unmodeled form or effect refuses by
   naming the missing shape/law; no `CliPlan` and no genre branch. New genres
   enter by corpus/guide learning, not code.
5. **Measure and falsify.** Hold out Rust book chapters/listings (for example
   learn from guessing game + web server, test `minigrep`, then reverse) and
   require transfer on renamed binaries/commands/files. Report shape
   precision/recall, domain behavior-law support, and generated program
   oracle pass rate. The scratch CLI validates an attributed CLI form; its
   `metadata` effect is supplied only if an attested API source/guide covers
   it.

**Falsifier.** A new program genre requires a new hardcoded type/enum/branch;
`model construction` remains empty after training on books with code listings;
Rust domain laws remain only heading `has_component` edges; a learned shape or
law lacks a code/prose span; or a renamed generated CLI fails its oracle.

### R3. Hermetic dogfood fixture (P2)

Keep one test that runs the literal-write route and the learned-form flow in a
temp project, checks hello/metadata/help behavior, and fails on silent skips.
The scratch app stays ignored and regenerable.

**Falsifier.** Test passes through a direct filesystem write or skips missing
inputs.
