# 0113 — `plugin-lsp`: code intelligence through rust-analyzer

**Update (2026-11-23):** the plugin interface is capability-based and shared
contexts live in `plugin-api` (`0118`); the LSP behavior below is unchanged.

**Status:** Accepted (2026-11-23, measured).
**Context:** The agent could read a document and run shell steps, but it had no
structured view of the code it was asked to change. A rename had to be a text
replacement or a new file; there was no definition, signature, doc comment, or
workspace edit. LSP already provides exactly that information, so the planner
should consume it rather than parse Rust by hand.

## Law

1. **A separate crate, not a bash feature.** `crates/plugin-lsp` owns the LSP
   session, the code-symbol model, the clause planner, and the edit applier.
   It has no dependency on `plugin-bash`.
2. **One session per prompt.** `Session::open` starts rust-analyzer over stdio,
   completes `initialize`/`initialized`, waits for the `cachePriming` progress
   token to settle, and shuts down with `shutdown`/`exit`. Transient
   `-32801 content modified` answers are retried; they are cancellations, not
   refusals. A failed handshake kills the child, an oversized frame refuses,
   and the last server stderr lines are attached to hard failures. A zero
   `RHEO_LSP_READY_MS` skips the index wait.
3. **The planner sees signatures and docs.** `Symbol` carries kind, container,
   file, line span, `detail`, `signature`, and `docs`. `document/*` supplies the
   detail; `textDocument/hover` supplies the full signature and doc comment.
   `Session::enrich` fills them. A list report shows
   `pub fn add(left: i32, right: i32) -> i32 — Add two numbers.`; `describe`
   shows the signature and docs for each match. A rename basis is the chosen
   signature, not a guessed line.
4. **Edits are workspace edits, not text guesses.**
   `textDocument/rename` returns a `WorkspaceEdit` (changes or documentChanges);
   `documentChanges` is authoritative when both appear. `textDocument/formatting`
   returns text edits. Positions are UTF-16 columns converted to byte offsets,
   and both coordinates are required. Identical edits are removed; overlapping
   ones refuse. Edits apply from the end, only inside the workspace root, and
   all updated files are computed and staged before any rename, so a bad range
   or a missing file leaves the workspace untouched; a rename failure can still
   leave earlier files committed. Resource operations
   refuse.
5. **The host composes plan kinds in prompt order.** A plan step is
   `Shell`, `Edit`, `Located`, or `Report`. The `lsp` plugin splits the prompt
   with the bash clause splitter; LSP clauses become edits/reports, the rest go
   to one stateful bash `Planner`. (`0119` moves composition to the host: the
   LSP plugin now plans one clause at a time and never calls `plugin-bash`.) One session serves the whole prompt, so
   `rename add to sum in src/lib.rs and then run cargo check` edits, then
   compiles.
6. **Reports are observations; edits need approval.** A plan of only reports
   prints and exits 0 without a prompt. An edit plan is printed as `- old` /
   `+ new` with the server range and applies only with `--yes`.
7. **The sandbox exposes the toolchain.** `RUSTUP_HOME`/`CARGO_HOME` are
   propagated from the host so `cargo check` works while `HOME` is the
   workspace.
8. **Literal location is structural.** `show me the function that prints
   'hello world'` walks the workspace's `.rs` files (skipping `target`, hidden
   directories, and `vendor`), finds the literal, then asks the server for each
   candidate file's declaration ranges and keeps the smallest function whose
   range contains the match. The result is a `Located` step whose
   `FunctionMatch` records the file, name, kind, container, zero-based
   start/end lines, docs, the declaration source (doc comments through the
   closing brace, capped at 200 lines), and the matching lines. The report
   shows one-based lines; JSON includes `line_base: 1`, the body, the docs, and
   `body_truncated`. This is the anchor a later clause can edit by range; the
   search itself is a literal `contains`, not a regex or a second parser.
9. **Function mutations are range edits with guards.** `add a function <name>
   to <file>` inserts a stub after the last top-level function (refusing a
   duplicate); a quoted `fn` source is inserted verbatim. `replace the
   function <name> in <file> with "<source>"` replaces the declaration from the
   signature (keeping old docs) unless the source carries its own docs or
   attributes (then the whole range, docs included); the new name must match.
   `remove/delete the function <name> from <file>` deletes the full declaration
   and one adjacent blank line. `method` selects kind 6. All edits are anchored
   by `documentSymbol` ranges.
10. **Multiple edits share one snapshot.** Consecutive edit steps are merged
    per file and applied once, so ranges from separate clauses stay consistent.
    A shell step before a code edit refuses (`place all code edits before shell
    steps`), because the later range would be stale. An LSP planning error is
    hard: the bash `--help` fallback applies only to the shell planner.
11. **API discovery is completion-based.** A probe function is appended to a
    real file in an unsaved buffer, opened immediately after `initialized`.
    `textDocument/completion` resolves the typed prefix; `completionItem/resolve`
    supplies documentation and the server's own `use` edit. Candidates are
    ranked by name, docs matching the request's context words, safety, and an
    import path. Nothing is hard-coded to `std::fs` or any crate:
    `std::fs::write` is found because rust-analyzer offers it.
12. **A discovered write call is composed, not guessed.** `make <function>
    write <value> to <path> in <file>` discovers a `write` function, requires a
    `Result` return and an existing parameter/local for the value, and inserts
    `<fn>(path, value)?;` after the function's opening brace with the server's
    import. The argument order comes from the docs example; one-line functions
    and methods refuse. The caller's `cargo check` is the final gate.
13. **The clause fragment is small and deterministic.** `list [all] functions in
   <file>`, `describe <name>`, `where is <name> defined`, `rename <old> to
   <new> [in <file>]`, `format <file>`. Parsers preserve the case of identifiers
   and paths, accept `the file` and `as`, and split detection on `,`/`;`/
   `then`/`and`. Unknown code requests refuse; they do not become shell guesses.

## Measurement

| check | result |
|---|---|
| `list functions in src/lib.rs` | `pub fn add(left: i32, right: i32) -> i32 — src/lib.rs:4 — Add two numbers.`; subtract, multiply, method, test |
| `describe add` | two `add` symbols with signatures; free `pub fn add(left: i32, right: i32) -> i32` and method `pub fn add(&mut self, value: i32)`; docs on the free one |
| `rename add to sum in src/lib.rs` | 3 edits in `lib.rs` (definition, method call, test) and 2 in `main.rs` (use, call); basis is the signature |
| mixed `rename ... and then run cargo check` | 5 edits applied, `cargo check` exit 0, `edited src/lib.rs: 3 edits`, `edited src/main.rs: 2 edits` |
| `format src/lib.rs` | one-liner expanded to rustfmt form; 10 edits, idempotent on a formatted file |
| `show me the function that console prints 'hello world'` | `src/lib.rs:18-21 — greet (function)`, match line 20, docs, full source span; JSON `kind: located` with `start_line`, `end_line`, `docs`, `body` |
| `which function prints "hello world"` / `find the function with hello` | same function; the unquoted search also matches the doc comment |
| `add a function square to src/lib.rs` | inserts `fn square() { todo!() }` after the last top-level function; a duplicate name refuses |
| `add the function "pub fn cube(...)" to src/lib.rs` | inserts the quoted source verbatim |
| `replace the function subtract ... with "..."` | replaces the signature through the closing brace; old docs kept when the source has none, replaced when it does; a mismatched name refuses |
| `remove the method add from src/lib.rs` | deletes the method and one adjacent blank line |
| create + replace + remove + `cargo check` in one prompt | one session, ranges from the same snapshot, 3 edits merged, `cargo check` exit 0 |
| `run cargo check and then add a function ...` | refuses: `place all code edits before shell steps` |
| `find an API to write a file` | `std::fs::write — fn(P, C) -> Result<(), Error>`, `use std::fs::write;`, docs "Writes a slice as the entire contents of a file." |
| `import the function that writes a file in src/lib.rs` | `use std::fs::write;` inserted from the server's edit; `cargo check` exit 0; a re-run reports already imported; `import write` alone refuses as ambiguous |
| `make save_report write the report to "report.txt" in src/lib.rs` | discovers `std::fs::write`, imports it, inserts `write("report.txt", report)?;` after `{`; `cargo check` exit 0 |
| `crates/plugin-lsp` tests | 25 unit + 5 live rust-analyzer tests (rename, format, locate, mutate, API discovery) |
| `cargo test --test cli` | 35 passed, including discovery, import, and the write call |

The live tests write `tmpagent/lsp-live-<pid>-*`, rename across `lib.rs` and
`main.rs`, apply the edits, run `cargo check`, format an unformatted file,
locate a function by a literal (case-sensitive and ignoring case),
create/replace/remove functions with a duplicate refusal, discover
`std::fs::write` through completions, and compose a write call; they remove
the project. The live and CLI tests skip when rust-analyzer is
absent, unless `RHEO_REQUIRE_INPUTS=1` makes the skip a failure.

## Boundary

- rust-analyzer is the only server, selected by `RHEO_RUST_ANALYZER`; the
  plugin does not embed a language parser.
- Implemented requests: `documentSymbol`, `workspace/symbol`, `hover`,
  `rename`, `formatting`, `completion`/`completionItem/resolve`, and
  `codeAction` (the verifier's quick-fix fallback). Server-initiated
  `workspace/applyEdit` and publish diagnostics are not consumed; an apply
  request is declined.
- Location searches are literal and case-sensitive by default (`ignoring case`
  opts in). They skip `target`, hidden directories, and `vendor`; cap at 20k
  files, 4 MiB per file, 20 matches per file, and 20 functions, with notes.
- Mutations are top-level functions or methods selected by name; creating a
  method inside an impl, reordering items, and reference-aware removal are not
  implemented. A removal can break callers; `cargo check` follows the edit.
- A quoted source cannot contain the quote character used to wrap it; use the
  other quote type. Escapes are not interpreted.
- API discovery finds names the server can complete. A verb the server does not
  know (`save` rather than `write`) returns no candidates; bridging arbitrary
  verbs needs the lexicon or a model proposer, not a hidden synonym table.
- The write-call template expects a two-argument free function and a docs
  example with the path first; methods, one-line bodies, and other signatures
  refuse. `cargo check` follows the edit.
- Edits are whole-file rewrites from accepted ranges; no partial buffer
  synchronization and no multi-cursor state.
- `describe`/`list` reports are computed before execution, so a report earlier
  in a mixed plan does not observe a later edit.

**Falsifiers:** a hand-written Rust parser; a prompt-specific signature table;
a rename that ignores the server's workspace edit; an edit applied without
approval or outside the root; a code request that silently becomes a shell
guess; a `cargo` step that fails because the sandbox hid the toolchain.
