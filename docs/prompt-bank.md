# Hard prompt bank

A living set of prompts that stress the two projections of the one law — code
construction and literature retrieval — and the answer-surface rules. The bank
is data (`docs/prompt-bank.tsv`) and a runner (`scripts/prompt-bank.sh`).

```bash
rheo-llm serve start
scripts/prompt-bank.sh
# 45 cases: 0 failed, 0 known gaps
```

Every row is a commitment; a mismatch fails the run. The ten rows that began as
`probe` now pass; a regression is a `FAIL`.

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
| N01 | Can I finish the report (6h), bike (3h), dinner (4h) within 20h? | feasible; slack 7h |
| N02 | Can I do the report (12h) and bike (9h) within 20h? | infeasible; short by 1h; one more hour is enough |
| N03 | Which tasks should I do with 10h and $20? | optimal value 7; report + call |
| N04 | Can I do three tasks within 20h and $100? | feasible; 13h/20h and $50/$100 |
| N05 | Split 10h fairly between Alice, Bob, and Carol | optimum minimum 3.333h each |
| N06 | Same, with at least 4h each | infeasible; short by 2h |
| N07 | Allocate 10h by value, floor 2h each | report 8h, bike 2h, value 28 |
| N08 | Same with a $50 budget | report 6h, bike 2h, value 22, USD 50/50 |
| N09 | Fair split with Alice ≥5h, Bob ≥2h | minimum 2.5h; Alice 5h |
| N10 | Floors 6+4+2 in 10h | infeasible; short by 2h |
| N11 | What if one more hour (allocation) | objective 28 → 31, delta 3 |
| N12 | What if one more hour (fairness) | minimum 3.333 → 3.667 |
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

None (2026-11-24). The three former gaps — a shell script in a prose caption, a
label-less HTML form, and a literal output with no literal slot — are crossed by
the general laws in `docs/brainstorming/2026-11-24-remaining-prompt-gaps.md`:
prose/function region labels, tag-delimited markup regions with a request-named
suffix, and source-learned output-call slots.

## Held-out transfer set

`docs/prompt-bank-heldout.tsv` is 12 prompts not used to design a signal. Run it
with:

```bash
scripts/prompt-bank.sh docs/prompt-bank-heldout.tsv
```

The first run is **7 pass / 5 gap**. This is the learning queue, not a hidden
score:

| ID | Prompt | Result | Signal to learn |
|---|---|---|---|
| H01 | Rust spawns a thread | plans a ThreadPool, not `thread::spawn` | the behavior verb `spawns` must outrank the generic object `thread` |
| H02 | Rust `enum Shape` | refuses: part cannot be bound | select the enum listing, not the first kind candidate |
| H03 | Rust `trait Summary` | refuses: part cannot be bound | the server's `interface` kind vs the book's word `trait` |
| H05 | TypeScript reads a file | hello world | the file example's label/region is not reached |
| H06 | HTML page with a table | an article page, no `<table>` | select the region whose code attests the requested object |

H04 (Go HTTP server), H07 (shell greeting), and the five literature prompts
(H08–H12) transfer. The held-out set is the admission gate: a new signal must
keep the 45-case bank green **and** move one of these rows without a
book-specific patch.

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
