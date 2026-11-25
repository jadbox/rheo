# Code generation and code fixing: measured scenarios

This is the code-editor boundary, not a new logic. The engine may generate only
an attested artifact; it may fix only through a candidate that a reproduction
accepts. The cases below separate three outcomes:

- **fixed**: a candidate applied, the same reproduction passed, and the ledger
  was written;
- **refused**: no attested candidate, with a reason;
- **restored**: a candidate was tried, failed the reproduction, and the tree was
  restored byte-for-byte.

Environment: cargo/rustc 1.100.0, rust-analyzer 1.100.0, gopls 0.24.0,
pyright 1.1.414, tsc 6.0.3, typescript-language-server 6.1.0, Python 3.14.10.

Reproduce a single case with `rheo-llm ask --root DIR --repro CMD ...` for a
fix, or `rheo-llm -p PROMPT --root DIR` for a construction. The frozen case
list is [`cases.jsonl`](./cases.jsonl).

## What changed

- `--lsp none` still uses Rust compiler suggestions; the compiler is not a
  language server.
- A reproduction line such as `main.ts(1,14): error ...` becomes a synthetic
  diagnostic when the server publishes none. That diagnostic feeds the same
  code-action and completion path.
- Completion imports (`additionalTextEdits`) are a repair source. tsserver's
  `data.entryNames` is turned into the import edit the server leaves to the
  client.
- A definition-side visibility fix is a `refactor.rewrite` on a hint; it is
  tried only after the quick-fix list is empty, and only for hints.
- A compiler error naming an unresolved crate runs `cargo add` under a tree
  backup; the reproduction decides.
- Code-intent and project guards refuse a code request that no source or
  planner can attest, instead of answering from an unrelated book.

## Python

**Fix.** A deliberate `NameError` is the red state. Pyright reports the
diagnostic but offers no code action. The generic completion path asks at the
name, resolves the item, and uses its import edit:

```text
repro: python3 main.py (failed before)
source: LSP auto-import
action: from typing import Pattern
repro: python3 main.py (passes after)
undo: restored
```

The same probe on `pathlib.Path` fails: pyright 1.1.414 does not offer `Path` in
this workspace's auto-import list. The fixer abstains; it does not guess a
module from the symbol name. That is the intended boundary.

**Generation.** `Create a python script that prints the first ten fibonacci
numbers` is refused. There is no Python target in `rheo-build` and no attested
Python source in the library. The fix path is independent of this: it edits an
existing failing file.

## Rust fixes

Each row is a fresh Cargo project with `cargo check` as the reproduction.
`compiler` is `--lsp none`; `LSP` is `--lsp auto` with rust-analyzer.

| Case | Red state | compiler | LSP | Notes |
|---|---|---|---|---|
| missing import | `E0433` | fixed | fixed | compiler or "Import `std::collections::HashMap`" |
| type borrow | `E0308` `&str` vs `String` | fixed | fixed | compiler help span; LSP "Add reference here" |
| missing field | `E0063` | refused | fixed | "Fill struct fields" |
| missing semicolon | parse error | fixed | fixed | machine-applicable add `;` |
| borrow conflict | `E0502` | refused | refused | no safe one-step edit |
| wrong argument count | `E0061` | refused | refused | value is not in the error |
| missing trait import | `E0599` | refused | fixed | import action |
| moved value | `E0382` | fixed | fixed | compiler help or "consider cloning" |
| mutable binding | `E0384` | fixed | fixed | help span adds `mut` |
| mismatched literal | `E0308` | refused | refused | `"3"` is not `3` |
| wrong return type | `E0308` | refused | refused | function body needs a value |
| non-exhaustive match | `E0004` | fixed | fixed | compiler help or "Add missing match arm" |
| unresolved crate | `E0433` | fixed | fixed | `cargo add serde_json`, then green |
| private item, other file | `E0603` | refused | fixed | `refactor.rewrite` on the definition hint |

The last row is the multi-file improvement. The error is in `main.rs`; the only
repair is on the definition hint in `util.rs`. The fixer now falls back from
`quickfix` to `refactor.rewrite` **on a hint diagnostic**, applies every file
edit, and lets the reproduction decide. An arbitrary refactor on an error is
not tried: it could compile while changing meaning. Before this change the case
reported `unknown`.

## TypeScript and Go

**TypeScript.** `tsc` reports `Cannot find name 'readFileSync'`, but the
headless `typescript-language-server` session publishes no diagnostic. A
synthetic diagnostic is built from `main.ts(1,14): error ...`; the completion
item `readFileSync` resolves to `additionalTextEdits`, and the fix is:

```text
import { readFileSync } from "node:fs";
```

A local-module case (`greet` in `util.ts`) produces `import { greet } from
"./util";`. The same path works without `@types/node`.

**Go.** `gopls` code actions compose two missing imports (`fmt`, `os`) in one
plan. The reproduction `go build ./...` is green and undo restores the file.

## Construction boundary

The Bevy prompts are measured and refused:

```text
Import Bevy crate in a new rust project that creates a window that displays a blue square
change the bevy window blue square with someimg.jpg
```

There is no attested Bevy source and no project-scaffold target. A code-intent
guard returns `refused: no attested code plan ...`; a `project scaffolding is
not attested` guard prevents the older behavior of matching an unrelated
Rust-book listing. The dependency mechanism is ready once the compiler names
the crate in a failing project, but the window and asset steps have no source.

What does work is the attested construction path:

```text
make a rust function named list_html that returns a string that contains an html list with items cat, dog in src/lib.rs
```

writes a compiled-shape `list_html` function from the Rust book's listing.

## Costs

| Path | Measured |
|---|---|
| compiler-only fix, one edit | 0.12–0.20 s |
| pyright auto-import | 3.5 s |
| rust-analyzer cross-file visibility | 4.9 s |
| TypeScript local import | 5.4 s |
| gopls two-import plan | 4.4 s |
| `cargo add serde_json` then green | 1.2 s (compiler path), 5.4 s (LSP path) |

The LSP paths pay server startup. The compiler path is two orders of magnitude
cheaper when a machine-applicable suggestion exists.

## Next measured step

Add an attested Bevy source (a book or a vendored listing with a span) and the
project-scaffold target, then require the same red/green certificate for the
window and the image replacement. Until then, refusal is the correct result.

## Gate

`RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — **791 tests / 145 binaries,
0 failed**; `cargo clippy -p plugin-bash -p plugin-lsp -p rheo-reason
-p rheo-repair -p rheo-cli --all-targets` clean.
