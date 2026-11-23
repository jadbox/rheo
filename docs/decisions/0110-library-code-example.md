# 0110 — Library code examples seed a file plan

**Status:** Accepted (2026-11-23, measured).
**Context:** “How do I make a hello world rust file?” fell through to the
reader’s `unknown` even though `books/rust_book.pdf` contains an attested
`Filename: main.rs` block. The planner had no code-example path, and hard-coding
hello-world Rust would be a prompt-specific branch.

## Law

1. **Extract, do not invent.** `plugin-bash` scans the selected document pages
   for `Filename: <name>` code blocks. A block is eligible when at least two
   prompt content words occur on its page.
2. **Plan the attested material.** The plan writes the block to `<name>` with a
   heredoc and appends the commands the page itself shows (`$ rustc main.rs`,
   `./main`). The step carries a page basis and a file-content check.
3. **Approval is the gate.** The plan is printed in full, code and commands; no
   command runs without `--yes`. A wrong extraction is visible before execution.
4. **No prompt-specific branch.** The file name comes from the `Filename:`
   marker; the match comes from prompt content words; the commands come from the
   page. There is no `hello`/`rust`/`ls` special case.
5. **Fallbacks stay.** If no attested block scores, the planner refuses and the
   BashHelp/reader path is unchanged.

## Measurement

| check | result |
|---|---|
| `How do I make a hello world rust file?` | plans `main.rs` with the book’s `fn main` / `println!("Hello, world!")`, `rustc main.rs`, `./main`; basis `p13 — Filename: main.rs` |
| `cargo test --test cli` | 27 passed, including the synthetic-library code-example test |
| `cargo test -p plugin-bash` | 6 passed, including the code-example planner test |
| manual plan | no command executed without approval |

## Boundary

- Only `Filename:` blocks are extracted for now; fenced blocks are a later
  extension. Extraction is literal; the code is not reformatted.
- The plan is a proposal; the user must approve it.
- Question-asking/reader behavior is untouched.

**Falsifier:** a prompt-specific code template; a plan with no page basis; a code
block executed without approval; the synthetic-library test passes only because
of a hard-coded prompt.
