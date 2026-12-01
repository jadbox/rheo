# rheo-llm

**Exact, cited answers over a document — with no model in the answer path.**

> One complex, one ledger. A fact is a distinction; a rule is its flux; a
> query is an observer idempotent; a proof is the shadow it casts.

`rheo` reads a PDF or text, builds a document-local ledger of entities,
events, roles, claims, and spans, and answers with **cited rows** or `Unknown`.
Every admitted fact carries a source span, every inference is labelled, and a
wrong answer can be traced to the sentence that produced it.

```text
$ ./rheo ask children-of-dune.pdf "who was possessed?"
question: who was possessed?
plan: possession events (document: children-of-dune.pdf; scope: through p191 (scope s63))

possession events (source-attested; role: patient):
  - Alia — p79 — scope s24 (order 24) — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen" [agent=Baron Harkonnen, patient=Alia]

caveats:
  - `possession events` coverage is the admitted subset; absence is not evidence of absence.
```

No generated paragraph, no learned weights, no guess. The answer is a set of rows
you can defend.

## North star

The long-term aim is Data-like reasoning over **prose and code**: write code
from a prose specification, and analyze prose with code-like reasoning. Prose
and code share one effect/contract IR, and the judgment runs both ways
(prose → spec → code and code → spec → prose). Synthesis is deterministic from
the IR; no model is in the answer path.

This is a **north star, not a current claim**. Measured today: exact cited
answers over documents, a structural contract gate, a code evaluator exact on a
subset of local test asserts, and a small spec loop (8 + 10 authored mechanism
pairs, 6 synthesized contracts). The external prose result is 77/200 REFUTES
with 0 false positives. General reasoning is not there.

For contributors: the strict "no abstraction without a consumer" rule is
relaxed for this goal — an abstraction needs a consumer **or** a falsifier and
a bounded claim. Record the falsifier, the refusal boundary, and the bound.
The engine's answer path still admits only source-attested facts.

## Why it exists

Use it when an answer has to be defended. The interesting part is not that it
answers — it is what it refuses to claim.

| System | What it gives | Where `rheo` differs |
| --- | --- | --- |
| LLM | fluent text from learned weights | no token prediction in the answer path; rows plus a proof; unknown abstains |
| NLP pipeline | segmentation, NER, parses | NLP may propose; a deterministic gate admits only source-attested facts |
| Lean | interactive proofs with dependent types | not a general prover; proofs are provenance DAGs over discourse facts |
| Prolog | unification, backtracking, cut, terms | function-free Datalog shape; a finite materialized closure; no search |
| RAG / vectors | retrieval, then generation | no embeddings or BM25 in the default path (R4.1: lab only) |

The engine is `rheo-reason`; `rheo` is the interface and translator. The
translator is measured separately and maps surface text to `.rhl` only through an
explicit lexicon.

## Highlights

- **Every clause has a span.** A clause without one is refused.
- **Tiers are explicit.** `Observed`, `Inferred`, `Predicted`, `Hypothesized`,
  `Hypothetical`. Observation never upgrades; inference is labelled.
- **State change is an interval**, not a contradiction. `--as-of` decides the
  state.
- **A certificate is checked, not trusted.** `.rheom` carries the closure and its
  hashes; `check` verifies every step, support, tier, interval, and root without
  re-running it.
- **Every answer row has a proof.** A profile answer checks every printed
  page/quote against the source, then checks support: roles named, cue not
  negated/reported/conditional. An `unsupported` row refuses the answer; an
  `unknown` row is shown with its reason and makes a count `Unknown`. `ask --cert` writes a `reader 1` certificate;
  `check-reader --text` verifies the page, quote, and role entity. `--rebuild`
  re-derives the facts, so a resealed role swap fails.
- **Unknown abstains.** No attested fact is `unknown` — never a zero, never a
  guess, always with a hint at what the ledger does hold.
- **A text answer declares its provenance.** Constructed prose may be checked by
  the writing book; an observed quote is never rewritten. `serve --plain`
  disables the check; JSON never runs it.
- **Hard prompts are data.** A 45-case bank tests code construction, form
  retrieval, the answer surface, and the constraint notebook:
  `scripts/prompt-bank.sh`.
- **A constraint notebook.** “Can I do A, B, C within X?” returns a plan, its
  slack, or the exact conflicting set; infeasible is explained, not guessed.

## Quick start

```bash
git clone https://github.com/jadbox/rheo-llm && cd rheo-llm
scripts/fetch-training.sh --dry-run   # list what will be downloaded
scripts/fetch-training.sh             # WordNet, OEWN, VerbNet; git-ignored
./rheo ask book.pdf "who was possessed?"
```

No flags. If no profile matches the document, `ask` falls back to discovery and
finds the lexicons from `RHEO_LEXICONS`, the working directory, or the checkout
above the binary.

### Assets for a new install

`scripts/fetch-training.sh` is the setup script for the git-ignored lexical
resources. It requires `curl`, `tar`, `unzip`, and optionally `git`. It is
idempotent; `TRAINING_DIR=/path` overrides the default `training/`.

| Resource | Used by | Source |
|---|---|---|
| WordNet 3.1 | translator/reader | Princeton `wn3.1.dict.tar.gz` |
| Open English WordNet source | translator coverage | GitHub clone |
| Open English WordNet 2025 JSON | riddle senses and glosses | `en-word.net` |
| VerbNet 3.3 | action roles and frames | VerbNet 3.3 archive |

Manual or optional downloads (registration or size):

```text
FrameNet 1.7   register at framenet.icsi.berkeley.edu -> training/lexicons/framenet
SemLink 2.0    place under training/lexicons/semlink
Kiwix ZIM      scripts/fetch-zim.sh; keep under /mnt/storage, not the repo
```

Tests skip when these resources are absent. The strict gate turns absence into
a failure:

```bash
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
```

Record versions, licenses, sizes, and dates in `training/manifest.toml` (local,
git-ignored).

### Install a global `rheo`

`scripts/install.sh` puts the CLI and the reader under one prefix. `rheo` is the
only command you type.

```bash
scripts/install.sh                  # release copy in ~/.local/bin
scripts/install.sh --prefix /usr/local
scripts/install.sh --dev            # symlink to target/release
scripts/install.sh --dev=debug      # symlink to target/debug
```

| Option | Effect |
|---|---|
| *(none)* | `cargo build --release`, copy the binaries into `DIR/bin` |
| `--prefix DIR` | install root; binaries land in `DIR/bin` (default `~/.local`) |
| `--dev` | build release, symlink to `target/release` |
| `--dev=debug` | build debug, symlink to `target/debug` |
| `--dev=release` | same as `--dev` |
| `-h`, `--help` | usage |
| `RHEO_PREFIX` | environment default for `--prefix` |

`rheo-read` is covered by both modes. An unknown argument or `--dev` profile
exits 2.

A copy is a snapshot: re-run `scripts/install.sh` after a change. A dev link
tracks the build output, so `cargo build` (or `cargo build --release`) is the
install; do not `cargo clean` without reinstalling. Switching modes replaces the
other.

The script reports the paths the lexicons and PDF helper need:

```bash
export RHEO_LEXICONS=$PWD/training/lexicons
export RHEO_PDF_SCRIPT=$PWD/scripts/pdf-to-text.sh
```

Uninstall with `rm DIR/bin/{rheo,rheo-read}`.

## What an answer looks like

### A count, and a threshold

```text
$ ./rheo ask book.pdf "how many summarize events"
count: 4
  - e_summarize_b1409fa857bf5dd0 — p19 — "Mipham summarizes the view and meditation of Kriyayoga …"

$ ./rheo ask book.pdf "did more than 2 summarize events happen"
attested: 4
compare: 4 > 2
verdict: yes
```

A count is a presentation of a proven number; the rows stay as the proof.
Absence is never zero: no attested event means `unknown`, not `0/2`.

### A refusal that helps

```text
$ ./rheo ask book.pdf "how many dragons flew"
unknown: no attested fly event
hint: attested kinds: summarize, mother, view, body, character; I answer who, did, first, what is, how many, most
```

`unknown` means the question is well formed and the ledger cannot settle it.
`refused` means the question is outside the fragment — negation, division by
zero, an ambiguous name — and says why.

### A question with structure

The question parser is deterministic and refuses rather than guess:

```text
$ ./rheo ask children-of-dune.pdf "Who did Stilgar tell to kill Agarves?"
unknown: no attested tell event for stilgar

$ ./rheo ask children-of-dune.pdf "Stilgar killed Agarves. Who did he serve?"
refused: no attested event kind for `serve`
```

- A multi-sentence prompt answers its **last interrogative**; the earlier
  sentence is context, not a second question.
- A verb under `to` or inside a relative clause is not the matrix predicate.
  `tell to kill` selects `tell`.
- A mention inside a relative clause is not the matrix subject or object; if
  none is outside, the question refuses.
- A possessive names the possessor, not the head noun: `Jessica's mother`
  refuses because `mother` is not an entity.
- Coordinated entities in one slot are checked separately and cited separately.
  A joint or reciprocal claim refuses; the role table is single-valued.
- A subject pronoun needs an antecedent in its own sentence.

The 30-prompt Dune clause gold is **30/30 exact, 0 false answers**. A
non-answer that prints rows is a false answer, not a near miss.

On the who/intersection path, the reader answers only when the **plausible
readings agree**. If two readings select different facts, it returns `unknown`
with the competing readings; a single parse no longer commits silently. The
Dune 30 and held-out 46 golds are unchanged; 3 ambiguous prompts now abstain and
4 controls still answer (`0087`). Counts and first compare event sets; yes/no
and comparison refuse a top-kind tie (`0092`).

### What the document holds

```text
$ ./rheo ask book.pdf --overview
document: pages=13 sentences=309
entities: 20 admitted, 341 candidates
events: 27 (23 admitted, 4 candidates)
claims: 8
kinds: summarize (4), mother (2), view (2), body (1), character (1), …
shapes: who, did, first, what is, how many, most/least, <a> and <b>, more than N, divided by/times/plus/minus
```

### What if

```text
$ ./rheo ask book.txt "If Mipham had not summarized the Dzogpa Chenpo meditation, who would summarize it?"
what-if: Mipham had not summarized the Dzogpa Chenpo meditation
retracted: e_summarize_86cb538da3709617
before: answer (p46)
after: unknown: no attested summarize event for dzogpa_chenpo
changed: true
branch: 760890b2cc3471ee
```

The explicit form is `--what-if <event-or-claim-id>=false`. `if`, `suppose`,
`had`, `what if`, and `without` prompts derive the retraction; the hypothesis
may lead or trail the question (`Could Jessica see Alia if Duncan had not seen
Alia?`), and a positive condition (`Could Jessica see Alia if Paul died?`) is
refused as unretractable. The branch is the ledger minus that row, and the
certificate hashes the assumption and both answers (`0095`, `0111`).

A manner question keeps its event row and adds up to two preceding
same-paragraph sentences that share a participant or a causal connective,
labelled `context (preceding, not an assertion)` (`0114`):

```text
- Namri — p151 — "The Fremen ... fell."
  context (preceding, not an assertion):
    - p151 — "In the same movement, Halleck ... his own knife aimed directly for the face."
  origin (subject in context, not an assertion):
    - Gurney Halleck — p151 — "In the same movement, Halleck ..."
```

### Calculation and LP

```text
$ ./rheo ask book.txt "What is 12% of 80?"
computed: 12% * 80
exact: 9.6
proof: 12% * 80 = 9.6
note: computed, not observed

$ ./rheo -p 'Maximize 3x + 2y subject to x + y <= 4, x <= 2, y <= 3'
status: optimal
objective (objective): 10
  x = 2
  y = 2
certificate: ...

$ ./rheo ask sources/carpentry-for-boys.txt "I have 10 feet of lumber. How many facing boards can I cut?"
solved (maximize): facing boards = 3
  facing_board = 3
  conversion: 10 feet = 120 inches
  - facing boards = 37 inches — p72 — "Then, as we must add 1^ inches for each tenon, two of the boards will be 37 inches long and two of them 31 inches long."
  certificate: ...
note: solved, not observed
```

Calculation is exact `BigRational`; `12% of 80` is `9.6`, not a float. The
`math-lp` plugin solves prompt-level LP (algebraic, workshop, diet, farm, cloud,
staffing, cutting, and document-grounded prompts), checks every bound within
`1e-6`, returns integer values exactly, and certifies the model and solution;
vague qualifiers and unit mismatches refuse. A measurement question answers
with a page-attested value. `0100` adds exact-rational units and Soyster robust
intervals. The file-based `solve`/`make`/`study` commands that lived in the old
`rheo-agent` CLI were removed with it (`0109`).

## What it will not do

- **Retrieval.** “Where does it say X” has no default path; BM25/BFS lost the
  R4.1 measurement and remain lab controls.
- **Summaries.** No generated prose. A claim is a row with a span.
- **Guess.** An unmapped term refuses; an unsupported shape refuses with a hint.
- **Merge a short name.** `Gurney` is a near miss for `Gurney Halleck`; the
  reader refuses with a suggestion rather than merging. Identity is provenance,
  not a prefix.
- **Resolve a pronoun across sentences.** `Who did he serve?` refuses; the
  antecedent is a separate model decision.
- **Represent joint agency.** A coordinated subject is checked separately, not
  upgraded to one joint event.
- **Claim general prose coverage.** Three golds are measured, not a proof (see
  [Testing](#testing)); the open work is a fourth unseen document, then an
  opt-in UD parser only if a syntax residual appears
  ([`0086`](./docs/decisions/0086-heldout-generalization.md)).

Those are boundaries, not gaps to be filled by a fluent model.

### Planned: an opt-in two-tier proposer

The deterministic path is the default. A full install
(`scripts/install.sh --with-parser`) can add a pinned UD sidecar; the command
default is **`auto`** — use the parser when it is installed, hash-matched, and
gated; otherwise fall back to the deterministic proposer. `--no-model` forces
the deterministic path. The model proposes structure; the exact gate admits
only source-attested facts, and the reader certificate records the parser hash.
The base install stays model-free. UDPipe 1 is the first candidate (C++/Rust,
CoNLL-U, 70+ languages, no ONNX); its English UD 2.5 model is ~15 MB and
**CC BY-NC-SA 4.0**, downloaded on install, never committed. Multilingual is
planned, not implemented. See
[`2026-11-22-two-tier-proposer.md`](./docs/brainstorming/2026-11-22-two-tier-proposer.md).

## The fragment

Function-free Datalog with mandatory spans:

```prolog
sort agent.
sort artifact.
sort document.

pred possess(agent, artifact).
pred unsigned(document).
pred sign(agent, document).

valid unsigned(treaty) @src("ch1:p14") .. @src("ch4:p21").
fact @src("ch2:p03") possess(bob, seal).
fact @src("ch4:p19") !possess(alice, seal).
alias @src("ch2:p01") bob robert.

rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).

query sign(bob, treaty).
```

Rules are range-restricted, variables are `?name`, and every fact and rule
carries `@src("...")`. Strong negation is allowed in facts; body negation is
stratified and needs a declared `closed` predicate. Nested terms, equality,
aggregates, and negative heads are refused. Aliases merge ground terms only.

The shape is Datalog, not Prolog: bottom-up closure, a proof DAG, no search.
`Prolog` is an oracle, `egg` is a lab experiment, and `rheo-algebra` is the one
geometric algebra.
See [`docs/decisions/0001-logic-and-tooling.md`](./docs/decisions/0001-logic-and-tooling.md).

## CLI

```text
rheo ask <document> "<question>"   cited answer over a document
rheo -p "<question>" [<document>]  the same ask path, question first
rheo <file.rhl> -p "<query>"       query with a proof; `?var` binds

rheo add <file|folder> [--name <alias>]  save a file or link a folder
rheo ls [--index] / rm <name>      list / reindex / remove library entries
rheo ledger [add <name>|reindex]   build or refresh the BM25 ledger cache
rheo serve <start|stop|status|run> local service
rheo undo [--session ID]           restore the latest plan in the session
rheo help / --version
```

The ask surface covers the former query subcommands (`numbers`, `audit`,
`branch`, `fold`, `simplify`, `join`, `plan`, `check*`, `pdf`): ask a question
and read the cited answer, or `--json` for the machine projection. Action and
code prompts stay on the same path:
```text
rheo -p "describe add" --root <crate>        rust-analyzer signature and docs
rheo -p "rename add to sum in src/lib.rs"    workspace edit (approval required)
rheo -p "show the function that prints 'hello'"  function file, lines, docs, source
rheo -p "add a function square to src/lib.rs"    insert, replace, or remove a function
rheo -p "make a web server" --test "cargo test"  behavior test; failure = counterexample
rheo ask --root DIR "Fix the failing request" [--repro "<cmd>"] [--lsp auto|rust|go|python|typescript|none] [--sarif FILE|-]
rheo -p "find an API to write a file"           discover an API and its import
rheo -p "make save_report write the report to \"out.txt\" in src/lib.rs"
```

Code edits run `cargo check` afterward; machine-applicable compiler
suggestions become a previewed repair plan (at most two rounds). A compiler
error that names an unresolved crate adds it with `cargo add`; a cross-file
visibility fix is tried when no quick fix exists. `--no-verify` skips the gate.
Construction still needs an attested source: a prose request with no source
refuses rather than answering from an unrelated book. The code-editor boundary
is explicit: construction needs an attested source, repair needs a failing
reproduction, and no framework or asset template is built in.

`ask` accepts `-p` repeatedly, `--json`, `--overview`, `--suggest`, `--limit N`,
`--chapter N`, `--pages A-B`, `--explain`, `--why`, `--timeout N`, `--min-free-mb N`, `--refresh`, `--cert`,
`--test proof`, `--test support`, `--test FILE.json`, `--answer-cert FILE`,
and `--discover`. A failed profile candidate is retried for the same answer slot;
retries are carried in JSON.
`./rheo` runs the CLI from this checkout. A lowercase question word absent from the source is
corrected only when exactly one same-initial one-edit source word exists; the
repair is printed to stderr as `autocorrect: old -> new`. A soft fact such as
`Germ is short for Germany` applies to later questions in the same CLI
invocation or to the last user message in an OpenAI request whose history
carries it; it is session-scoped, never persisted, and never `Observed`. A
novel assertion such as `Germany is a fun place` answers a matching yes/no as
`user_asserted` only when the source does not already state or contradict it.

Text answers open with a concise block before the ledger projection:

```text
answer: Namri — p151
  death: "The Fremen emitted one outraged squeal, jerked backward, and fell."
  origin: Gurney Halleck — p151 — "In the same movement, Halleck ... knife aimed directly for the face."
```

For several rows it summarises `answer: 6 explicit deaths` and up to six
`Name (pN)` entries (`0116`). `--json` keeps the structured rows.

Every profile answer proves its printed rows against the page, then checks
support: the sentence must name each role, and the cue must not be negated,
reported, conditional, or future. A missing page, unsupported row, or unresolved
count is a counterexample; the answer exits 1. A list may show an `unknown` row
with its reason. Assert the gate, or pin an answer for a regression gate:

```bash
./rheo ask book.pdf "who died?" --test proof
./rheo ask book.pdf "who died?" --test support
./rheo ask book.pdf "who died?" --test expected.json
./rheo ask book.pdf "who died?" --answer-cert answer.json
./rheo check-answer answer.json --source book.pdf --profile corpora/profiles/dune
```

```bash
# Discover verified, cited questions a document can answer (suggested, not observed)
./rheo ask book.pdf --suggest --limit 5

# Procedural how-to with an opt-in instantiated template from cited passages
./rheo -p 'How do I create a file with "hello cat" in bash?' book.pdf --suggest

# Machine-readable suggestions
./rheo ask book.pdf --suggest --json

# Action prompts are the default `agent` plugin: it prints a numbered plan,
# asks for approval, then executes it in a sandbox (bwrap) and verifies effects.
./rheo -p 'create a folder called test and create a file named hello.txt with the text "world"'
./rheo -p 'run ls sorted by name'   # flags come from the agent plugin's --help/man lookup

# Global library (~/.config/rheo-llm/library): add once, ask without naming a file.
# A file is copied (a PDF is converted to text once); a folder is symlinked and
# indexed recursively. The library directory stays pure content; the BM25 ledger
# (~/.config/rheo-llm/ledger.json) is a deletable cache.
./rheo add bash.pdf
./rheo add ~/notes --name notes     # folder link; PDFs convert to a text cache
                                    # (a PDF with a sibling .txt is left alone)
./rheo ls --index                   # list entries; refit avgdl and re-embed all
./rheo -p 'What is ownership in Rust?' --top 5   # ranked candidates on stderr
./rheo -p 'What is in the new chapter?'   # new files are synced and searched
./rheo rm notes                     # unlinks; ~/notes is untouched

# Static build-time plugins (configured in ./plugins.rs)
./rheo plugins   # calc, math-lp, lsp, build, agent
# Capabilities: pre, normalize, fallback, help, action (plugin-api contexts)

# Local OpenAI-compatible chat + MCP tools/resources
# --reader <entry|file> answers a normal prompt with the document reader.
./rheo serve start --bind 127.0.0.1:8787 --root . --reader books
./rheo serve status
./rheo serve stop

# Typed construction: one sentence -> composed artifact
./rheo -p "make an html list with items cat, dog, fish"
./rheo -p "make an html list with items cat, dog, fish in list.html" --yes
./rheo -p "make a rust function named list_html that returns a string that contains an html list with items cat, dog in src/lib.rs"
./rheo -p "produce a markdown file from pages 14-26 of book.pdf in notes.md"
./rheo -p "develop an html list from the section titles of book.pdf in outline.html"
./rheo --document book.pdf -p "turn the section titles into an html list in outline.html" --yes

# Multi-document scope (the source and the question carry the quantifier)
# `books` is a library entry; use `rheo ls` to see your entries.
./rheo ask books "who was possessed?"
./rheo ask "*.txt" "what is a shell?"
./rheo ask books "does any of the books mention gold?"

# Debugging: a branch projection and its certificate
./rheo ask doc.txt --retract "event_role(e1, patient, agarves)" --query-atom "event_role(e1, patient, agarves)" --cert branch.rheom
./rheo-read --check-scope scope.json --scope books/
```

The service exposes OpenAI chat/tool calling and MCP `tools/list`,
`tools/call`, `resources/list`, and `resources/read` on loopback. With
`--reader <entry|file>` a normal prompt goes to the same document reader as
`rheo ask` and returns cited text; without it the adapter is exact-only. An
attached PDF with a text layer is tried first as a layout region
(`pdf-to-text.sh --layout` + `rheo-read --region`): a question naming a section
returns that section's quoted lines and page, then the prose reader. Tools are
`rheo_query`, `rheo_check`, `rheo_read_resource`, `rheo_list_resources`,
`rheo_help`, `rheo_build`, and `rheo_plan`; help returns attested flags, build
returns a constructed artifact without host writes, and plan returns commands
only. Workspace and global-library resources are exposed (`--no-library`
disables the library, which is on by default); uploaded text/Markdown/PDF files
become resources, an uploaded `.rhl` can supply the program, and a plain
question can use a declared Perplexity tool. No local model, no action
execution, no edit application.

`--suggest` never invents facts: every suggested query is verified against the
ledger (`basis: src:p…`), and any template instantiation labels unattested user
literals under `substitutions` (`suggested, not observed`). It is available on
`ask` (there is no separate `suggest` command).

A `.pdf` argument to the default command routes to `ask`: the text is extracted
once into `~/.cache/rheo-llm` (keyed by canonical path and size, not mtime) and
reused; a miss prints `extracting:` on stderr. `--refresh` re-extracts. The
document may also be named in the prompt itself — `./book.pdf who was luke?` or
`who was luke? Use the file: ./book.pdf` — and the clause is removed before the
question is answered.

A question can be scoped to the document's own structure:

```bash
./rheo ask book.pdf "how many canvas events" --chapter 5
./rheo ask book.pdf "who was possessed" --pages 70-90
```

The scope can also be in the question itself:

```bash
./rheo ask book.pdf "how many canvas events in chapter 5"
./rheo ask book.pdf "on page 130, who was possessed"
./rheo ask book.pdf "do the kill events in chapter 1 remain the same in chapter 3"
```

Page, chapter, part, and section (`5.2`) are parsed from the question and
intersected; the flags are the machine override, and a flag that disagrees with
the question refuses. Chapters and sections come from standalone headings; a
document without them refuses the scope rather than guessing a range. Event
kinds are declared, not borrowed from a verb inventory: a question about an
undeclared kind refuses and names the attested ones. A document can extend the
set with `RHEO_KINDS=summarize,entail,…`. A comparison is a set difference of
the attested claims, not a judgement that two phrases mean the same thing.

`--json` puts evidence in fields, not prose: `status`, `reason`, and `rows` of
`{page, quote, id, proof}`. `rows` is empty unless the status is `answer`, so an
agent cannot read a refusal as an answer. `answer` remains as the human
transcript. Exit codes: `0` proven, `1` unknown or refused, `2` contradiction,
`3` error. The engine CLI and `ask` are documented in
[`docs/decisions/0058-cli.md`](./docs/decisions/0058-cli.md) and
[`docs/decisions/0067-daily-path.md`](./docs/decisions/0067-daily-path.md).

`pdf` delegates to [`scripts/pdf-to-text.sh`](./scripts/pdf-to-text.sh). A text
layer uses poppler; a scan is OCR'd at 300 dpi with per-page progress, and a
whitespace-only run fails rather than writing an empty document.

`rheo-read` is the offline candidate reader: WordNet/VerbNet cues, pattern
parses, and review into a profile. It proposes; the exact gate admits. See
[`0060`](./docs/decisions/0060-wordnet-verbnet-reader.md),
[`0063`](./docs/decisions/0063-dynamic-reader.md), and
[`0064`](./docs/decisions/0064-dynamic-book-ask.md).

## Design

One complex, two projections, one order, one ledger:

- **One complex:** terms, facts, rule applications, and a proof DAG.
- **Two projections in principle:** `Q = 0` symbolic incidence is the engine; the
  `Q = g` geometric bridge was measured and deleted (R5).
- **One order:** the discourse span, with validity intervals.
- **One ledger:** tier, support set, and a checkable `.rheom` certificate.

Start with [`docs/whitepaper.md`](./docs/whitepaper.md), then
[`docs/philosophy.md`](./docs/philosophy.md) for the ontology and
[`docs/demo.md`](./docs/demo.md) for the counterfactual compliance demo.

## Layout

```text
crates/rheo-reason/  engine: syntax, canonical keys, complex, proof, closure,
                     intervals, branches, .rheom, translator
crates/rheo-reason/src/bin/  engine benches: rheo-bench, rheo-branch, rheo-retrieval
crates/rheo-read/    offline reader: cues, patterns, review, discover + query
crates/rheo-math/    exact rational arithmetic and optional MILP
crates/rheo-library/ global library + BM25 ledger
crates/rheo-cli/     the composition root: rheo, ask, agent, serve, plugins, verification
crates/rheo-host/    shared query, document, resource, and certificate policy
crates/rheo-build/   typed Goal -> Artifact construction solver
crates/rheo-serve/   local HTTP/OpenAI/MCP service + rheo-serve binary
crates/plugin-api/   plugin capabilities, open plan steps, contexts, verifier types
crates/plugin-bash/  agent bash grammar, executor, attested command catalog
crates/plugin-lsp/   rust-analyzer symbols, hover docs, workspace rename/format
crates/plugin-calc/  basic math plugin
crates/plugin-lp/    LP plugin
crates/rheo-probability/  exact probability spaces and seeded rolls
rheo, rheo-llm       checkout wrappers for the CLI
examples/            small .rhl programs
crates/rheo-reason/tests/  engine integration tests and gold/held-out fixtures
docs/                whitepaper, testing, philosophy, demo, decisions
scripts/             OCR, corpus preparation, the daily trial, benchmarks
training/            downloaded lexicons (git-ignored; see its README)
corpora/lexicon/     committed translator lexicon
corpora/profiles/    document profiles: entities, events, roles, scopes
corpora/text/        local source text (git-ignored)
```

The workspace keeps the engine (`crates/rheo-reason`), the CLI composition root
(`rheo-cli`), the reader (`rheo-read`), the plugin crates, `rheo-math`, and
`rheo-library`. The root is a virtual workspace, so `cargo build` and
`cargo test` cover all of them (`members = ["crates/*"]`).

## Relationship to dzog3d

The shared algebra is a path dependency:

```toml
rheo-algebra = { path = "../dzog3d/crates/rheo-algebra", default-features = false }
```

No `rheo-dzog`, renderer, `wgpu`, or `bevy`. The graphics workspace is read-only
from here; see [`AGENTS.md`](./AGENTS.md).

## Testing

```bash
cargo test                                     # quick loop
RHEO_REQUIRE_INPUTS=1 cargo test --workspace   # the gate: a missing corpus fails
scripts/daily-trial.sh                         # first-command trial over local books
python3 scripts/agent-trial.py tests/gold/agent-trial.tsv  # citation and false-confirmation trial
```

The code-editor boundary is measured in
[`experiments/codegen/README.md`](./experiments/codegen/README.md): which fixes
are exact, which are refused, and what a Bevy-style construction still lacks.
The first optimization oracle is
[`experiments/optimization/README.md`](./experiments/optimization/README.md):
exact equivalence, then allocations and wall time.

Every gate is measured. The suite is **807 tests across 146 test binaries**, all
green under the strict gate. The reader golds are a 48-row role gold (patient
0.98, exact 0.96), a 30-prompt Dune clause gold (30/30 exact, 0 false answers),
a 46-prompt held-out gold on Atiyoga and HTML5 (**46/46, 1.00**; 31/46 before
the hyphen normalization and P1.4 —
[`0088`](./docs/decisions/0088-definition-selector-attempt.md),
[`0090`](./docs/decisions/0090-no-replacement-definition.md),
[`0094`](./docs/decisions/0094-field-report.md)), and a consensus gold where 3
ambiguous prompts abstain and 4 controls answer
([`0087`](./docs/decisions/0087-consensus-question-form.md)); a count or a first
page compares event sets, and a yes/no or comparison refuses a kind tie
([`0092`](./docs/decisions/0092-event-set-consensus.md)). A 20-prompt blind
Rust definition gold is **20/20 (1.00)**, 0 false after the sentence-boundary,
predicate, and field rules ([`0093`](./docs/decisions/0093-definition-sentence-boundary.md),
[`0094`](./docs/decisions/0094-field-report.md); 16/20 after the additive claim,
7/20 before it, `0089`). Every gold test skips when its corpus is absent, so a
gate run uses the strict form. The corpus, the tiers, and each gold are in
[`docs/testing.md`](./docs/testing.md); the recorded numbers are in
[`tasks.md`](./tasks.md).

## The prompt bank and the oracle

The hard cases are data, not prose in a test file:

```bash
rheo serve start
scripts/prompt-bank.sh
# 45 cases: 0 failed, 0 known gaps
```

- [`docs/prompt-bank.tsv`](./docs/prompt-bank.tsv) — each prompt with its
  expectation and status. Every row is a commitment; the ten rows that began as
  probes now pass, and a regression fails the live run.
- [`docs/prompt-bank.md`](./docs/prompt-bank.md) — the laws under test, the
  fixes, and the measured gaps.
- `scripts/prompt-bank.sh` — the runner. It talks to the live service, so it
  tests the same path a user does.

### Three things grow, separately

| Layer | Grows by | Example |
|---|---|---|
| Sources | adding a book to the library | a new story collection |
| Signals | adding one predicate to the oracle | “a filename label is a short caption, not a sentence” |
| Cases | adding a prompt and its expected class | `make a program in Rust that reads a file` |

The book is the data. The signal is the reusable lens. The case is the test that
says whether the lens read the book correctly.

**A signal, concretely.** `make a shell script that loops over files` once
produced a shell script made of prose. The bash book contains the sentence
“Further assume that a file exists called `.hist537` in user alice's home
directory…”. The old oracle saw `called`, took `.hist537`, and treated the
paragraph as code. The signal added: *a `called`/`named` caption must be near
the start of a short line, and a file suffix is short; a sentence in the middle
of a paragraph is prose.* One predicate. No page-specific patch. On the rerun,
the shell prompt refuses honestly, and the Bun caption “Create a new TypeScript
file named `index.ts`” parses correctly — the same signal helps two books.

**The bank grows by evidence.** Add a prompt with the result you are willing to
defend. If it fails, the failure names the missing distinction. Add that
distinction once; re-run; every source benefits. A failure that needs a new book
adds a source, not a signal. The two are never confused.

### One source, one checkable plan

A document is parsed once into `Source`: its pages and a stable FNV hash. The
code finder and the form oracle read the same pages; a plan report carries a
`certificate` with the source hash, the page/quote each step cites, and a
**derivation** (`retrieve`, `fold-base`, `bind`, `substitute`, `cast`,
`import`) with each step's postcondition and oracle. `check`
verifies the hash and every quote, so a plan names the exact source state it
used. This is provenance, not proof of optimality; the `.rheom` discipline is
the stronger form.

`docs/prompt-bank-heldout.tsv` is 12 unseen prompts. The first run is 7 pass /
5 gap; the gaps are the learning queue, and a new signal must keep the main
45-case bank green and move a held-out row without a book-specific patch.

### A constraint notebook

Ask a feasibility question in ordinary language:

```text
Can I finish the report (6 hours), fix the bike (3 hours), and host dinner
(4 hours) within 20 hours?

status: feasible
plan:
  report = 6 hours
  bike = 3 hours
  dinner = 4 hours
capacity: 20 hours; used: 13 hours; slack: 7 hours
```

The notebook compiles to the same exact LP as the optimizer. It adds no solver:
it explains the result. Feasible → plan, used, slack, tight limit. Infeasible →
a minimal conflicting set and the shortfall (`these tasks need 21 hours, the
limit is 20`). Optimal → the plan and the tested one-unit relaxation of each
constraint. A preference prompt — "which tasks should I do with 10 hours and $20?" — returns
the selected tasks, the objective, and the tested one-unit relaxation. A
continuous-effort prompt — "allocate 10 hours between report and bike; report
gives 3 value per hour, bike 2, at least 2 hours each" — returns the hourly
allocation (report 8, bike 2, value 28). Unrecognized sentences fall through
untouched.

### Why the form oracle is offline

Form retrieval (`tell me a Rumi poem`) is a pure function of one source: parse
the cue, check the source's own name attests the form, read its table of
contents, select the instance the subject names. No daemon, no state between
requests; median **927 ms** for the 1.2 MB Rumi book. A live process is reserved
for rust-analyzer, the one oracle that must follow an external, changing
workspace ([`0136`](./docs/decisions/0136-form-oracle-offline.md)). If the form
oracle grows, build a content-addressed sidecar at `add`/`ledger` time — still
offline, still derived from the source, never a frozen copy.

### The answer surface

A text answer declares its provenance. A *constructed* answer (a plan's prose, a
refusal, an improvement) may be checked against the writing book's attested
rules; an *observed* answer (a retrieved story, a reader passage, a tool result)
is evidence and passes byte for byte. `serve --plain` disables the check.
`--json` and a `respond in json` directive never reflect; a plan returns its
structured steps, and any other text answer is wrapped as `{"answer": "..."}`.

## Local development

```bash
cargo build                                   # the whole workspace
cargo test                                    # quick loop; live LSP tests skip
RHEO_REQUIRE_INPUTS=1 cargo test --workspace  # the gate: a missing corpus fails
RHEO_LIVE_TESTS=1 cargo test -p plugin-lsp    # run the live LSP suites (rust-analyzer/gopls/tsserver)
```

The local service (`rheo serve`) holds its binary from launch, so it must be
**restarted after a rebuild**. Two ways:

```bash
cargo serve          # rebuild the CLI, then stop + start the service
bacon serve          # watch, rebuild, and restart only after a successful build
```

`cargo serve` is a cargo alias in [`.cargo/config.toml`](./.cargo/config.toml)
that runs `serve restart --reader books`. `serve restart` stops the recorded
service and starts it with the same flags. If the PID file is stale, it resolves
the listener from the bind address, so an old build cannot keep the port.

For a hands-off loop, [bacon](https://dystroy.org/bacon/) watches the workspace
and re-runs the build on save. [`bacon.toml`](./bacon.toml) defines a `serve`
job that builds and restarts only when the build succeeds:

```bash
paru -S bacon        # or: cargo install --locked bacon
bacon                # watch; rebuild and restart on success
bacon --headless     # one build + restart, no TUI (CI / smoke)
```

The service defaults to `127.0.0.1:8787` with the global library enabled; add
`--reader books` to answer prose prompts through the document reader. See
`rheo serve --help`. The root `rheo` wrapper runs the CLI
from the checkout (`RHEO_LLM_RELEASE=1` for a release build).

## License

MIT OR Apache-2.0.
