# 0112 — One resolver for the `agent` planner

**Status:** Accepted (2026-11-23, measured).
**Context:** `plugin-bash` recognized a clause but `plugin_host` detected it
separately, and the two lists had already drifted (copy/delete/move planned by
the grammar but never detected). Flag selection also emitted noise (`ls
--sort=name -c -u`), a step could contain several commands, and `--root` broke
every prompt that fell through to the reader.

## Law

1. **One grammar, two consumers.** `plugin_bash::recognizes` and
   `compile_clause` share the strippers. Detection is syntax only: no help,
   no document, no execution. `run <cmd>` still requires a command on `PATH`.
2. **A plan step is one command.** `compile_clause` returns `Vec<Step>`; a
   code example yields write, compile, run as separate steps, so a compile
   failure stops before `./main`. The executor checks each step immediately.
3. **Operands and modifiers are different words.** In a `run` clause, flags,
   paths, quoted literals, existing files, and the object after `for` are
   operands. The rest are modifiers; only modifiers are resolved against the
   command's own `--help`/`man`.
4. **Modifiers are covered by documented options.** A stemmed set cover over
   option text and flag names, with documented `=VALUE` choices, a flag-name
   match ranking above a prose mention, and a subcommand's own help for the
   remainder (`git status short` -> `git status --short`). A word no option
   explains refuses; the cited help listing is the fallback.
5. **An exact subcommand is a command, not a flag.** `cargo build with
   verbose` is `cargo build --verbose`, not `cargo --verbose`.
6. **Basis is attested or absent.** Grammar steps carry no page basis. A step
   cites a document page only for an extracted code block, or the help source
   for a resolved flag/subcommand.
7. **Evidence is lazy.** A library document loads only when the code-example
   path could cite it.
8. **Global `--root` is lifted before routing.** A question with `--root`
   reaches the reader; `rheo ask` keeps its own args. A recognized action's
   in-prompt filename is an operand, not a basis document.

## Measurement

| check | result |
|---|---|
| `run cargo build` / `with verbose` | `cargo build` / `cargo build --verbose` |
| `run git status short` | `git status --short` |
| `run git commit with message "fix"` | `git commit --message "fix"` |
| `run grep recursively for TODO in src/` | `grep --recursive TODO src/` |
| `run ls with human readable sizes and sorted by size` | `ls --human-readable --sort=size` |
| `run ls to sort by date created` | `ls --time=creation --sort=time` |
| `list all files including hidden` | `ls --all` |
| `run python script.py` | `python script.py` |
| copy/move/rename/delete | `cp -r --`, `mv --`, `rm -rf --` |
| `cargo test --test cli` | 30 passed |
| `cargo test -p plugin-bash` | 9 passed |
| `cargo test -p rheo-reason --bin rheo-llm` | 27 passed |

Execution was verified in `tmpagent/exec`: create, append, copy, rename,
delete, and `list` all returned exit 0 with every check `ok`; the code-example
plan wrote `main.rs`, then stopped at the environment's missing rustup default
toolchain instead of running `./main`.

## Boundary

- The resolver reads only the command's own help; it has no synonym table, so
  `case insensitive` refuses when the help says `ignore case`.
- Confirmed values come only from documented choices; a free-value flag takes a
  literal operand.
- `rheo ask` still owns its option table; a non-action `rheo ask ... --root`
  remains an error until the CLI surfaces share one parser.

**Falsifier:** a prompt-specific flag table; a step with two commands; a flag
with no help line; a plan that reads a target file as its basis document.
