# Hard prompt bank

A living set of prompts that stress the two projections of the one law — code
construction and literature retrieval — and the answer-surface rules. The bank
is data (`docs/prompt-bank.tsv`) and a runner (`scripts/prompt-bank.sh`).

```bash
rheo-llm serve start
scripts/prompt-bank.sh
# 33 cases: 0 failed, 3 known gaps
```

`pass` rows are commitments; a mismatch fails the run. `probe` rows are the
harder cases the bank exists to expose; they report `GAP` or `FIXED` and never
fail the run. A `FIXED` probe is a prompt that used to fail and now passes.

## What the bank tests

| Area | Law |
|---|---|
| Code, whole | The deliverable is the last `make a …` clause; a nested `creates/defines …` is a part. |
| Code, part | A name on the deliverable binds it (`make a function called bob()`); a name on a nested definition is appended. |
| Code, content | A quoted span is the output; an unquoted determiner phrase (`prints each line`) describes behavior. |
| Code, source | A code request cites a library book by name; no book means refusal, not the nearest prose. |
| Code, behavior | A generic deliverable (`a program`) is refined by its `that …` clause, with rare words outranking common ones. |
| Literature, source | A source is a candidate only when its own name attests the form (`poems-…`, `… Stories and Fables`). |
| Literature, instance | Subject words select an indexed instance by title then body; no match abstains. |
| Answer surface | Constructed prose may be checked against the writing book; observed quotes never are. `--plain` disables; JSON never reflects. |
| Directive | `respond in json` is stripped from routing and makes the content JSON. |

## Pass cases

| ID | Prompt | Result |
|---|---|---|
| C01 | make a web server in Rust | plans `src/main.rs` |
| C02 | make a web server … in an html page | plans server + `hello.html` |
| C03 | make a function called bob() … | writes `fn bob()` with the content |
| C04 | make a web server … creates handle_hello() | writes `fn handle_hello()` |
| C05 | make a program in Bun that serves JSON | plans a Bun server |
| C06 | make a Python script | refuses: no source document |
| C07 | make a web server | refuses: no source document |
| L01–L06 | Rumi poem / story, subject and title selection | quotes the matching story |
| L07 | tell me a joke | refuses: no source attests `joke` |
| L08 | provide a Longchen story | refuses: the book attests no story |
| L09 | tell me a poem, respond in json | JSON `{"answer": …}` |
| L10 | make a web server …, respond in json | structured JSON plan (`steps`) |
| L11 | improve this sentence … | the book's coordination rule + quote |
| L12 | write a poem in the style of Rumi | refuses: retrieval, not imitation |
| L13 | tell me a verse | refuses: the Rumi book attests stories, not verse |
| L14 | tell me a story from Children of Dune | refuses: no story index |
| L15 | Tell me a poem that includes cat | the parrot story, selected by body content |
| L16 | Tell me a poem that includes quantum | refuses: no attested instance mentions it |

## Fixed during this bank

| Case | Before | After |
|---|---|---|
| `make an HTML page …` routing | `unsupported action` | routes as a code request; the book's listing parser still refuses |
| `prints each line` / `prints it` | substituted `each line` / `it` as output | left as behavior; no corrupt literal |
| `make a function called bob()` | returned `another_function` | binds `fn bob()` |
| `imports rand …` | emitted only `Cargo.toml` | selects the `use rand` program and hoists the manifest |
| `uses a HashMap …` | hello world | the HashMap listing |
| Go `echo1` across a page break | cut at the imports | the complete listing (`func main`) |
| `reads a file` (Go) | `bzipper` | `dup2`, which opens the file (`os.Open`); plural inflection lets `file` match `files` |
| `make a function called bob()` | occasionally refused after a selection change | a name on the deliverable beats the behavior clause |
| `defines a struct called Point …` | refused at the 20 s cold bind | one warm language-server session per process; the part binds |
| `Tell me a poem that includes cat` | form `cat`, no subject | a constraint cue (`that includes`) names the topic; the parrot story is selected by its body |
| `reads a file …` | hello world | the `fs::read_to_string` listing |
| `parses command line arguments` | hello world | the `env::args` listing |
| `a function that adds two numbers` | `another_function` | the `add` listing |
| `tell me a poem` | `no story form attested` | the first attested story |
| `Provide a Longchen story` | the Longchen table of contents | refuses: the book attests no story |
| `tell me the story of the parrot and the grocer` | first story | the named story |
| `tell me a Rumi story about love` | first story | The Love Letter |

The behavior selection is the largest change. A generic deliverable has no
artifact words (`code_tokens` drops `program`), so the `that …` clause selects:
artifact words weigh three times a behavior word, and a rare behavior word
(`hashmap`) outweighs a common one (`count`) by inverse document frequency.
A runnable listing wins a tie over a manifest.

## Open gaps

| Case | Evidence | Cause / next |
|---|---|---|
| C08 `make a shell script that loops over files` | refuses: no code example | The bash book's script listings are introduced in prose or tree output; the new code gate refuses false positives rather than emitting prose. Next: parse `$`/`#!` blocks by prompt and indentation. |
| C09 `make an HTML page with a form …` | refuses: no code example | The HTML cookbook's snippets often lack a `Filename:`/path label, and `is_markup` wants most lines tagged; a `<form>` snippet is not "mostly tags". Next: a markup shape oracle (tag density + section), not a format list. |
| P04 `defines a struct called Point …` | refuses: part `Point` could not be bound | The LSP readiness bound (20 s) expires on the cold first bind; the plan refuses instead of silently dropping the part. `bind_symbol` itself passes a live struct test (3.5 s). Next: cache the analyzer workspace/session. |
| P07 `make a command line tool in Go that prints 'hi'` | the complete `echo1` listing, but no `fmt.Println("hi")` | The book's echo prints its argument variable, not a literal; substituting `hi` would change the program's logic, not a print slot. The page-break continuation is fixed. |

## Form oracle, still open

The Rumi file is named `poems-…` and contains *105 Stories and Fables*. The
bank accepts a retrieved story for `poem` (the source's own name attests
`poem`), but the requested *form* and the attested *instance* differ. The
Longchen book is named `poems-…` but is a treasury of philosophical systems; a
named-source request now also requires the source name to attest the form, so
`Provide a Longchen story` refuses instead of returning its table of contents.
OCR corruption in that book (`W,1)'`, `B,1sic`) is a source property, not a
retrieval error; the bank does not quote it.

## Reproduce

```bash
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
cargo clippy -p rheo-host -p rheo-serve -p plugin-bash -p plugin-lsp --all-targets
scripts/prompt-bank.sh
```
