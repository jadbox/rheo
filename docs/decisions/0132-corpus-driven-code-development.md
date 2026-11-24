# 0132 — The book is the code lexicon

**Status:** Accepted (2026-11-24).
**Context:** The code-development path (`plugin-bash`'s code-example finder) knew
Rust: it recognized only `Filename:` listings, an allow-list of commands
(`rustc`/`cargo`/`python`/`node`), and a print list (`println!`/`console.log`).
`make a hello world program in Go?` failed with `unsupported action step`, and
the domain token `Go` (two letters) was dropped before book resolution. The
user's law: rheo names no language; the book is the lexicon.

## Law

1. **A code listing is an observed fact.** rheo recognizes a listing label by
   its generic shape — `Filename: X`, a bare path token (`gopl.io/ch1/helloworld`),
   a `// X.ext` comment, `Example X:`, or `file named X` — never by a language
   or extension list. The code body and the run commands come from the document.
2. **A run command is attested, not assumed.** A `$ `/`./` or bare line is a
   command when its first word is a real executable on `PATH` and it names the
   listing's file by full name, or runs its built binary by `./stem`. No
   `rustc`/`cargo`/`go`/`bun` allow-list; a prose sentence that starts with an
   executable word (`named main …`) is rejected because it is long or carries a
   function word.
3. **The file is what the command runs.** `gopl.io/ch1/helloworld` is a package
   path; the file to write is the run command's `helloworld.go`. The label is
   only the fallback.
4. **A capitalized token is a domain noun.** `Go`, `Bun`, `Rust` are kept even
   when two letters long, so the right book resolves; a lowercase token must be
   a content word (length ≥ 3).
5. **A failed code request is a refusal.** No document → `no source document is
   in scope`; no matching listing → `no code example matches`. Never
   `unsupported action step`, never a command `--help` listing.
6. **One content word suffices** once the book is resolved by its domain token;
   the max score still picks the strongest listing. Code is scored, not prose.

## Measurement

- `rheo-cli/tests/cli.rs`: `agent_plans_a_go_code_example`,
  `agent_plans_a_bun_code_example`, `a_code_request_without_a_document_refuses_helpfully`.
- Live books (`The Go Programming Language`, `Bun Learning Guide`):
  `How do I make a hello world output program in Go?` → writes `helloworld.go`
  from `gopl.io/ch1/helloworld`, runs `go run helloworld.go` / `go build` /
  `./helloworld`; `… in Bun?` → writes `index.js`, runs `bun index.js`. A stray
  page number and a sibling `index.ts` command do not leak in.
- `plugin-bash` 11 tests, `rheo-cli` 41 tests, clippy clean.

## Boundaries

- Print substitution ("that says X") is shape-based: a call taking a quoted
  literal. It replaces the first literal, so a format string (`println!("{}", x)`)
  is not distinguished — unchanged from before.
- The LSP clause grammar (`rename`/`move`/`format`) is already language-neutral;
  its profile binding is infrastructure, not language logic. The Rust-idiom
  `import`/`write call`/API-discovery paths remain Rust-scoped.
- A book whose code does not literally contain the request's words (the Go
  hello-world prints `世界`, extracted as `BF`) matches on its other words or
  refuses; rheo does not guess.

**Falsifiers:** a hard-coded command or extension list returns; a listing is
matched only by prose, not code; a bare domain token (`Go`) is dropped; a code
request without a document returns `unsupported action step`; a sibling file
leaks into another listing's commands.
