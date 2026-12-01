# 0133 — Language-neutral LSP profiles

**Status:** Accepted (2026-11-24).
**Context:** The LSP plugin (`plugin-lsp`) bound one language: `RUST` (rust-analyzer),
`looks_like_path` accepted only `.rs`, the readiness signal was rust-analyzer's
`cachePriming`, and the basis labels said `rust-analyzer` even for gopls. The
clause grammar (`rename`/`move`/`format`/`list`/`where`/`find`) was already pure
LSP protocol; only the binding and a few seams were Rust-shaped.

## Law

1. **A profile is infrastructure, not language logic.** It names the server
   binary (with an env override), its `--stdio`/extra args, the LSP `languageId`,
   the file extension, and the readiness signal. Go (`gopls`) and TypeScript
   (`typescript-language-server`) are two more rows, not new code paths.
2. **The profile is detected from the workspace's own files** (`go.mod`/`.go` →
   Go, `bun.lockb`/`.ts` → TypeScript, else Rust). No `if language == "go"`
   branch; a bounded walk reads the extensions the files already carry.
3. **A file is a path, not `.rs`.** `looks_like_path` accepts any short
   `.extension`, so `main.go` and `index.ts` name files like `lib.rs` does.
4. **Readiness is a profile signal.** rust-analyzer finishes at `cachePriming`;
   gopls/tls have no such token, so they settle on a short grace period (the
   first real request blocks until ready).
5. **A lazy server needs the file opened.** `didOpen` precedes
   `documentSymbol`/`rename`/`format`/`hover` (idempotent); `warm_up` opens the
   workspace's source files so tsserver loads its project before
   `workspace/symbol`.
6. **Construction idioms stay Rust-scoped.** `add a function` (the `fn` template),
   `import`, `write a file from a function`, and API discovery are Rust's
   `use`/`Result` idioms; for another language they refuse and point at the
   language-neutral paths. `rename`/`move`/`format`/`list`/`where`/`find`/
   `replace`/`remove` work for every profile; `is_function_source` reads
   `fn`/`func`/`function`.

## Measurement

- `plugin-lsp/tests/live.rs`: `live_gopls_symbols_and_rename`,
  `live_typescript_symbols_and_rename` (skip-gated on the server; strict under
  `RHEO_REQUIRE_INPUTS`). gopls lists and renames `func add`; tls lists
  `export function greet` and renames it.
- CLI over a Go and a TypeScript project: `list the functions in main.go` →
  `func main()`; `where is helper` → `lib.ts:5`; `rename the function greet to
  hello` plans a cross-file edit. Profile detection picks Go from `go.mod`,
  TypeScript from `.ts`.
- `plugin-lsp` 33 tests, `rheo-cli` 41 tests, clippy clean.

## Boundaries

- `add a function` (the template) and the `use`/`Result` idioms remain
  Rust-modeled; generalizing them to another language needs that language's
  construction shape, learned from its book, not a `match` on a name.
- `typescript-language-server` requires a TypeScript install with `tsserver`
  (TS 6.x; TS 7's native `tsgo` has no `tsserver.js`), and a `tsconfig`/project
  for `workspace/symbol`.
- `warm_up` opens at most 50 files; a workspace larger than that still resolves
  per-file symbols, and `workspace/symbol` depends on the server's own project
  loading.

**Falsifiers:** a `.go` or `.ts` file is refused as a path; a non-Rust
`rename`/`format`/`list` reports `rust-analyzer`; a profile is chosen by a
language name branch instead of the workspace's files; `add a function` emits
Rust in a Go file; tsserver's `No Project` is hidden rather than surfaced.
