# Tasks — live plan (2026-11-24, session 2)

**Archived ledger:** [`docs/archive/tasks-2026-11-24-query-scope.md`](./docs/archive/tasks-2026-11-24-query-scope.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0125-typed-construction.md`](./docs/decisions/0125-typed-construction.md),
[`docs/decisions/0126-construction-source-scope.md`](./docs/decisions/0126-construction-source-scope.md),
[`docs/decisions/0127-query-scope.md`](./docs/decisions/0127-query-scope.md),
[`docs/decisions/0128-scope-certificate.md`](./docs/decisions/0128-scope-certificate.md).

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state.** The prior plan is archived. Construction is frozen at `0126`;
query scope, the branch bridge, the Bohm gold (21/21 exact), and the scope
certificate are complete. **136 workspace suites**, strict gate, clippy clean.
A–D are complete. This session's live work is the corpus-driven code path
(`0132`–`0135`), in section **E**; its next stratum — multi-listing assembly
and package imports — and the prose counterpart — improving a sentence from a
writing book — are in section **F**, one law projected onto code and prose.

## A. Document logical consistency

**Question:** can a user ask “What logical inconsistencies are in this?”, “Is
this document logical?”, or “Is this doc illogical?” and get a cited answer?

**Law:**

1. A logical answer is about the **attested claims**, not the prose. No model,
   no summary, no “sounds logical”.
2. An inconsistency is an **explicit positive/negative pair** with the same
   normalized subject, verb, and object: `X is Y` vs `X is not Y`, or
   `X <verb> Y` vs `X did not <verb> Y`.
3. State change is not contradiction. A later `X died` does not contradict an
   earlier `X is alive`; intervals and pages are separate.
4. No formalizable claims means `Unknown`, not “logical”. The answer names the
   checked claim count.
5. The answer cites both pages and quotes. A `no` lists every pair; a `yes`
   names the checked count and the caveat that silence is not a proof of
   global consistency.

- [x] Test the three phrasings against the current reader: all three were
      `Unknown` (authorship refusal or “no attested doc event”).
- [x] Add a document-consistency shape and a typed `Consistency` verdict.
- [x] Detect copula negation (`X is not Y`) and relation negation
      (`X did not <verb> Y`) against their positive counterparts.
- [x] Cite both sides; return `Unknown` when there are no claims.
- [x] Gold: a contradictory document (1 pair), a consistent document (2
      checked), a no-claims document (`Unknown`); CLI tests for all three
      phrasings.
- [x] Document the boundary: “no explicit contradiction” is not a theorem
      (`0129`).

**Gate:** the contradictory document returns `no` with both spans; the
consistent document returns `yes` with a checked count; the no-claims document
returns `Unknown`; no false `no`; every row has a page and quote.

**Falsifier:** a state change is reported as a contradiction; a single attested
claim is called inconsistent; a no-claims document is called logical; an
inconsistency has no cited pair.

## A2. General state consistency (temporal + status + contrast)

The first slice handles explicit positive/negative pairs. A document can also be
inconsistent in its states and events: `Mary died in 1995` then `Mary married in
1999`, or `Bob never had a job` then `Bob worked at the coal mine`. These are one
law, not a hard-coded death branch.

**Law:**

1. A claim is a **state attribution**: a subject is (or is not) in a state, where
   a state is an adjective lemma. `X is A` and `X <verb>` both reduce to it.
2. A predicate projects to its **result state** through the state lexicon
   (`state.rs`): participle-as-adjective (`married`), suppletive (`die → dead`,
   `work → employed`), phrasal (`have a job → employed`). The engine never
   branches on an event kind.
3. The **pre-state** is the result's WordNet antonym (`married → single`,
   `dead → alive`). Every event ends its pre-state and requires it; every
   assertion presupposes one existence state, `alive`.
4. **Contradiction is one law:** a subject required to be in a state a prior
   event ended (no restart), or asserted in a state and its negation. Times are
   explicit years (1900–2099); a yearless claim is not ordered. Conflicts are
   `inferred`, never `Observed`, and cite both claims, both years, and the state.
5. Narrative contrast is **not** inconsistency: same subject, different state,
   contrast marker. It never turns `logical` into `no`.

- [x] State lexicon in `state.rs` (phrasal/suppletive/participle); no per-event
      branch.
- [x] WordNet antonymy (`!`) loads into `WordNet::antonym_of`; pre-state and
      existence derive from it.
- [x] State algebra in `query/consistency.rs`: polarity pairs, requirement
      conflicts, restart, terminal `dead`, contrast notes.
- [x] `TemporalConflict` in the `Consistency` verdict; display separates pairs,
      temporal conflicts, and contrasts; `inferred: declared state profile`.
- [x] Gold: death/marriage; double marriage; no-rule pair; Betty contrast; Bob
      status; CLI.
- [x] Document the state model, inference label, and boundaries (0129).

**Gate:** death/marriage, double-marriage, and Bob status return `no` with the
state basis and both claims; a no-rule pair is not a hard `no`; the Betty contrast
is a note, not an inconsistency; no yearless claim is ordered.

**Measured:** `rheo-read/tests/consistency.rs` 9 tests and
`rheo-cli/tests/consistency.rs` 3 tests pass; 136 suites, strict gate, clippy
clean. Death→marriage (`ends alive … requires alive`), marriage→marriage (`ends
single … requires single`), and Bob (`employed` pair) return `no: 1
inconsistency`, both quotes cited. The no-rule pair and Betty contrast return
`yes`; Betty adds one narrative-contrast note.

**Falsifier:** a hard-coded death branch; a page-order guess; a contrast counted
as `no`; a temporal conflict without the rule basis; a no-rule pair called
illogical.

## B. Coding-development robustness

**Question:** does the coding path survive a real, end-to-end task: a Rust HTML
web server with endpoints under `tmpagent/rust`?

**Law:** the agent plans, the LSP edits, the build verifies. The book in the
global library is the source; the code is constructed, not observed.

- [x] Use the Rust book in the global library: `rust_book.pdf.txt` p595 “Web
      Server … listen for TCP connections … parse HTTP requests … create a
      proper HTTP response”; p597 “The standard library offers a `std::net`
      module … listen at the local address 127.0.0.1:7878 for incoming TCP
      streams.”
- [x] Create `tmpagent/rust` as a dependency-free Rust HTTP server (`std::net`),
      with `/`, `/health`, `/list`, and `/echo?message=` endpoints returning
      HTML/JSON.
- [x] `cargo check` clean; `test.sh` starts it on loopback `:18080` and `curl`s
      every endpoint, asserting status, body, and content type; prints
      `web server: ok`.
- [x] Exercise the agent/build/LSP path: the build plugin once overwrote
      `src/main.rs` with a single constructed function, destroying the entry
      point. Fix: a `Rust::Function` is a fragment, so writing it over an
      existing non-empty file now refuses. The LSP `create` parser also accepts
      `named`/`called` names.
- [x] Regression test for the overwrite: `a_rust_function_refuses_to_overwrite_an_existing_file`
      asserts the refusal and that `main.rs` is unchanged.
- [x] Document limits: loopback only, no dependencies, no TLS, no thread pool.

**Gate:** `cargo check` is clean; every endpoint returns the expected status and
body (`web server: ok`); a second run is idempotent; the agent/LSP path leaves the
project compiling.

**Measured:** `test.sh` → `web server: ok`; `cargo test -p rheo-cli --test build`
5 tests pass including the overwrite guard; the full workspace stays green.

**Falsifier:** the server works only by hand; an endpoint returns the wrong
content type; the agent edit leaves the project broken; a test depends on a
network package.

## C. Web prose reader

**Question:** can a LibreChat user send a normal question (`who was possessed?`)
and get a cited answer, without knowing the exact `{program, query}` contract?

**Law:** the CLI's reader is the one prose path; the service is an adapter, not
a second logic. `rheo-serve --reader NAME` resolves a library entry or text
file, spawns `rheo-read` (the same binary `rheo ask` uses), and returns its
cited text. Exact JSON, a system program plus a ground atom, explicit prefixes,
and declared tools still win first. No reader means the exact-only contract is
unchanged.

- [x] `--reader NAME` option, forwarded through `start`/`run`; lazy resolution
      so the library may be added later.
- [x] Attached documents take precedence; a single text file uses `--text`, a
      library entry uses `--scope-text ... --any`.
- [x] `rheo-read` resolution (`RHEO_READ_BIN`, sibling binary) and
      WordNet/VerbNet resolution (`RHEO_LEXICONS`, ancestors).
- [x] One reader at a time (file-backed index cache); missing reader/lexicons
      is a visible refusal.
- [x] LibreChat welcome no longer asks for JSON; `up.sh` builds `rheo-read` and
      starts with `--reader books`.

**Gate:** a normal prompt through the fake-reader test returns the reader's
text; an exact JSON request still returns `proven`; the live `books` query
returns cited witnesses; without `--reader` the uploaded-document resource
report is unchanged; no model in the path.

**Measured:** `rheo-serve` fake-reader integration test passes; live
`./rheo ask books "who was possessed?"` and the service's `--reader books`
path return cited witnesses (coverage 11/11); LibreChat sends the same prompt
and renders the cited answer. Full strict workspace gate:
`RHEO_REQUIRE_INPUTS=1 cargo test --workspace` → exit 0; `cargo clippy
-p rheo-serve` clean.

**Falsifier:** a normal prompt is answered without `--reader`; the reader
invents a fact or drops a citation; the exact path is intercepted; a missing
reader/WordNet answers silently; a second parser or model appears.

## D. Layout-aware document regions (proposed)

**Question:** can a user ask by region name — “what are the skills?”, “what is
in the education section?” — and get that region's verbatim content with a
span, without a per-document schema?

**Law:** a region is evidence, not a guess.

1. A region is a heading with layout evidence (font size/weight, x/y, level)
   or an explicit Markdown heading. An ALL-CAPS line alone is not a heading;
   `structure.rs` already refuses that fiction.
2. One region tree for every document type: resumes, manuals, books, tables.
   No per-document branch, no keyword window over body text.
3. PDF ingestion keeps layout. `pdftohtml -xml` gives font/position; a
   two-column page clusters by x before it is read in order. Reading-order text
   alone cannot separate a skills column from an experience column.
4. A region query returns the region's lines and a page/line span, labelled
   `Observed`. If no region matches, `Unknown`. It never becomes a fact and
   never summarizes. A yes/no question the prose reader cannot witness falls
   back to a term occurrence: the last content word, quoted with its region and
   page; the term occurs, the person “knows” is not inferred.
5. The service is a thin adapter. `rheo-read` resolves regions; `rheo-serve`
   carries the answer. No section heuristic in the web layer. Every distinct
   conversation attachment stays in scope; identical copies dedupe to one.

- [x] Reject the keyword/heading window in `rheo-serve`; the resume question
      correctly returns `unknown: no definition` today.
- [x] `pdf-to-text.sh --layout`: page/line markers with x/y/font from the
      existing PDF pipeline; `rheo-host` caches a separate `-layout.txt`.
- [x] `rheo-read --region`: body height from the lower quartile, heading by
      1.2× height and column-width share, low-ink gutter, region by title token,
      quoted page view.
- [x] `rheo-read --term`: last content word, whole-word occurrence, region and
      page; the Azure false `no` becomes `term: azure — SKILLS`.
- [x] `rheo-serve`: attached PDFs try the region view first, then the prose
      reader, then the term occurrence; no resume branch, no body keyword
      search. Every distinct conversation attachment stays in scope; a
      follow-up without a file still sees it, and copies dedupe by content.
- [x] Gold: layout tests (column isolation, wide line in a column, spanning
      title across the gutter, title exclusion, abstention, term occurrence,
      absent term), host layout cache test, live resume region and Azure term.

**Gate:** a named region returns verbatim lines with a span; a two-column resume
separates skills from experience; a spanning title crossing the gutter does not
merge the columns; a term query returns its quoted occurrence, not a false
`no`; a document with no layout evidence abstains; no ALL-CAPS prose becomes a
heading; no keyword search over body text.

**Measured:** the resume layout yields `region: SKILLS` with the language,
framework, database, platform, and leadership skills and no experience lines;
`Does Jonathan know Azure?` yields `term: azure — SKILLS p1 [Observed]`, not
`no`, including on a follow-up turn that carries no new file; `rheo-serve`
returns the same views for the attached PDF. `rheo-read` layout tests and the
`rheo-host` layout cache test pass. Strict workspace gate
`RHEO_REQUIRE_INPUTS=1 cargo test --workspace` → exit 0.

**Falsifier:** an ALL-CAPS sentence becomes a section; columns merge; the
service guesses a section; a region answer states a fact not in the quoted
lines; a term query answers `no` when the term occurs; historical uploads
inflate the scope; a resume-specific branch appears.

## E. Corpus-driven code development (in progress)

**Question:** does `make a hello world output program in Rust that make a web
server that creates a function called bob() that returns 'hello cats!' in an
html page` plan the right files from the book, with no language or format name
in rheo?

**Law:** the book is the code lexicon; a construction is a composition resolved
by grammar, never by a kind list.

1. The deliverable is the last `make`/`create`/`write`/`build a …` clause; a
   `creates`/`defines`/`declares a …` relative names a part, not the whole. A
   function, a lambda, or a macro is a part by its clause, not its noun
   (`0135`).
2. A format clause (`in an <phrase>`; the article separates a format from a
   domain `in Rust`) resolves a markup listing by the angle-bracket shape of its
   code; the program is the listing that cites the template's file. Content
   substitutes into text nodes (markup) or print literals (code) — one law, two
   surfaces.
3. Any `make a …` is a code request; a generic artifact falls back to the
   book's first listing; a literal body, a folder, or a named file is its own
   clause.

- [x] `choose_artifact`: grammatical whole/part selection; reverted an
      specificity (IDF) scheme that let `function` outrank `web server` because
      code writes `fn`, not `function`.
- [x] `code_request` accepts any `make a …` (was `file`/`program` only), so
      `make a web server in Rust` routes to the code path, not the query path.
- [x] `needs_evidence` asks the same detectors as the clauses, so `creates a
      function called bob()` still cites a book (the original failure).
- [x] Composition writes the server and the template; the nested part does not
      outrank the deliverable. 22 `plugin-bash` tests; 136 suites, strict gate.
- [ ] **Next:** assemble a fragment from its incremental base — the book's
      `20.5` is a patch (`// --snip-`, no `main`) over `20.2` — using LSP
      `document_symbols` (function names/line ranges) and `mutate`, not brace
      counting. Then bind part functions, and hoist package imports as a
      preliminary `Cargo.toml` / `bun add` / `go get` step.
- [x] `plugin_lsp::merge_patch` folds a patch listing over its base by
      top-level function name, using rust-analyzer's `document_symbols` for
      structure (no syntax hard-coded). Live test: the Rust book's `20.2` base +
      `20.5` patch reconstruct a complete server — `main` restored, the patched
      `handle_connection` wins, the elided `// --snip-` stripped. Runs under
      `RHEO_REQUIRE_INPUTS=1`.
- [x] **Wired.** `find_code_examples` detects a fragment (`--snip-`), records
      its earlier same-file same-section listings, and `plan_code_example` folds
      them via the injected oracle; the host/CLI inject `merge_patch`. The
      compound prompt now plans a runnable server with `fn main`.
- [x] **Parts bound.** `creates a function called bob()` resolves the book's
      function listing, `plugin_lsp::bind_function` renames it (rust-analyzer
      finds the function that shares a content word with the request), and it is
      appended with the content composed in. `fn bob()` appears in the plan.
- [x] **Package imports hoisted.** `imported_packages` reads the code's imports
      (`use rand::Rng`, `import "fmt"`, `require("chalk")`, `from x import y`);
      the book's attested dependency declaration (a listing naming the package
      with a version — `rand = "0.8.5"`) is emitted as a step before the program.
      Deterministic test `an_imported_package_precedes_the_program` asserts the
      manifest precedes the source.

**Falsifier:** a format or artifact-kind noun in the finder; a nested part
outranks the deliverable; `make a web server` (no `program`) misroutes; a
fragment is replayed without its base.

## F. General usage — one law for code and prose (proposed)

**Question:** can `improve this sentence: "I was tired so I napped and then ate
and then went for walk"` be answered from a writing book the way `make a web
server` is answered from a programming book — assembled from what the source
attests, never written by a model?

**The unification.** Code and prose are two projections of one law. A request
names an **operation** (`make`/`improve`), a **target**, and **content**; rheo
resolves a source document, finds the source's attested transformations, and
applies them with a **structure oracle** — the LSP for code (function
boundaries), a grammar/parse for prose (clause boundaries) — then cites the
source. "One law, many projections."

1. Code: source = listings; structure = LSP symbols; assembly = merge listings.
2. Prose: source = writing rules; structure = clause segmentation; assembly =
   apply rules to the sentence.
3. Both refuse when the source does not attest the transformation; both label
   the answer `Observed` (quoted) or `constructed` (from an attested rule), never
   `invented`.

**Design to settle before building (think critically):**

- The writing book must attest *rules*, not examples alone — "coordinate
  `and then` chains are run-on; punctuate or subordinate", "a missing article"
  (`for walk` → `for a walk`). rheo extracts the rule shape (pattern →
  replacement) the way it extracts a listing, then applies it to the sentence.
- Prose's structure oracle is the open question: a clause segmenter + the
  existing WordNet/VerbNet lexicons may find the `and then` chain; that is the
  LSP's analogue and must be measured, not assumed.
- The improvement is `constructed` and cites the rule, so a checkable proof
  stays possible — the same certificate discipline as code.
- Start with one book, one rule family (coordination/run-on), then widen; the
  falsifier is a model rewriting the sentence, or a rule not present in the book.

- [x] First slice: `improve this sentence` resolves the writing book and applies
      the coordination rule — a `and then` chain collapses to a punctuated series,
      citing the book's "do not string together clauses". `rheo-host::improve`
      (4 tests) + a `rheo-serve` route; the live service returns the improved
      sentence with the rule quote. An unattested flaw (`for walk`) is left
      untouched.
- [x] Answer reflection: a constructed text answer is checked against the same
      attested rule before it leaves rheo; an observed answer (a retrieved form,
      a reader passage, a tool result) is evidence and passes byte for byte.
      `rheo-host::reflect` (4 tests), `Intent::Observed`, and `serve --plain`;
      JSON and a `respond in json` directive skip the step. A rule that fires
      carries its quote (`writing: …`), so the wording is checkable.
- [ ] **Determiner rule, resolved cross-book.** `for walk` → `for a walk` is not
      in the writing book (it defers parts of speech). It *is* attested in
      `english.pdf` — "A, an article set before nouns of the singular". The prose
      structure oracle is **WordNet** (already loaded): it decides whether a token
      is a singular countable noun, so `for walk` takes `a` but `for advice` and
      `for running` do not. Rule from the book, structure from the lexicon — the
      LSP's prose analogue.
- [ ] Widen: extract the rule shape from the book rather than hand-coding the
      pattern; add the structure oracle (clause segmentation) so rules apply by
      structure, not substring.

**Falsifier:** a model writes the improvement; the answer cites no rule; a rule
is applied that the book does not attest; code and prose fork into two laws.

## G. Provide a form from a source (proposed)

**Question:** `provide a Rumi poem` should return a poem from the book, the way
`make a web server` returns a program — but it currently fails as a *query*:
`no attested event kind for provide`. The word `provide` is a request verb, not a
content verb.

**Law:** retrieval and construction are two projections of the same source.
`provide / give me / write a <form>` names a *form* (poem, story, fable, quote);
rheo resolves the source, finds an attested instance of the form, and returns it
`Observed` (quoted, cited). A form the source does not attest is `Unknown`, never
invented. This is retrieval — the book already holds the poems/stories — and is
the honest floor before any generation.

- The Rumi library book is *105 stories and fables*, so a "poem" may not be the
  form it attests; rheo says so and offers a story/fable instead, or `Unknown`.
- The form oracle is the open question: how rheo recognizes a *poem* vs a *story*
  in the source — title case, line length, verse breaks — the prose analogue of
  `is_markup` / the LSP. Start with one form, one book, measured.

- [x] First slice: `tell me a Rumi poem` routes to `rheo_host::form` (before the
      reader), resolves the book by its name, reads its table of contents as the
      authoritative story index, and returns a story (`title + body`) — retrieved,
      quoted, not generated. `toc_titles` + `story` in `rheo-host::form` (4 tests);
      the live service returns "The Parrot and the Grocer". The PDF drop-cap
      (`T\nhere was…`) is left as extracted.
- [x] Form requests are grammatical, not a noun list: the cue and the head noun
      are parsed; the source's own name attests the form (`poems-…`,
      `… Stories and Fables …`). A named source that does not attest the form
      refuses (`Provide a Longchen story`), instead of returning its table of
      contents. Subject words select the instance by title then body
      (`tell me the story of the parrot and the grocer`); no match abstains.
- [x] A generation request in a form's clothing (`write a poem in the style of
      Rumi`) refuses: retrieval, not imitation. A `respond in json` directive is
      stripped before routing and makes the content JSON.

**Falsifier:** a model writes the poem; the answer has no citation; a form is
returned that the book does not attest; `provide` is treated as an event kind.

## H. Hard prompt bank (done, living)

**Question:** which prompts break the foundation once the easy ones pass, and
what do they measure?

**Law:** the bank is data, not an essay. `docs/prompt-bank.tsv` holds the
prompts and expectations; `scripts/prompt-bank.sh` runs them against the live
service. `pass` rows are commitments; `probe` rows report `GAP`/`FIXED` and do
not fail the run. The design notes are in `docs/prompt-bank.md`.

- [x] 45 cases over code construction (whole, part, content, source, behavior),
      literature retrieval (source, subject, form absence), the answer surface
      (reflection, `--plain`, JSON directive), and the constraint notebook
      (feasible slack, infeasible shortfall, preference, fairness).
- [x] Result: **0 failed, 0 known gaps**. The fixed set includes the
      quoted-literal guard, the named deliverable, the `an` article, the false
      prose listing guard, behavior selection (HashMap, file reading,
      command-line arguments, `add`), the Longchen form refusal, page-break
      continuation, plural inflection, prose/function region labels, the loop
      construct with the compound object, tag-delimited markup regions, and
      source-learned output-call slots.
- [x] The pass rows are a test, not only a script: `crates/rheo-host/tests/
      prompt_bank.rs` drives `Host::plan` and `form::select`, gated by
      `RHEO_REQUIRE_INPUTS`. The live script still covers the service surface.
- [x] A shell script named in a prose caption (`consider this script,
      tracedir`) and a shell function definition (`recls ( )`) are listings; a
      loop construct bonus plus the compound object (`tryfile` / `file`) selects
      the `for` script. `make a shell script that loops over files` plans
      `listpath`.
- [x] A label-less markup block is a tag-delimited region; page breaks and
      figures are skipped, and the file suffix is the format word the request
      names (`HTML page` -> `.html`). `make an HTML page with a form …` plans
      the appointment page.
- [x] A literal output uses the source's own output-call slot: the print names
      are learned from the book's standalone literal calls, so `fmt.Println(s)`
      becomes `fmt.Println("hi")`; no print table is hard-coded.
- [x] Go `reads a file` now selects `dup2` (`os.Open`): page-break
      continuation completes the listing, and `file` matches the source's
      `files` by inflection.
- [x] `defines a struct called Point …` binds: one warm language-server
      session per process, with a rewrite sent as `didChange`. The full live
      LSP suite (10 tests) is green.
- [x] `Tell me a poem that includes cat` parses a constraint cue; the cat in
      the parrot story's body selects it. `that includes quantum` abstains.
- [ ] **Gap:** `make a command line tool in Go that prints 'hi'` plans the now
      complete `echo1`, whose print slot is the argument variable `s`; a literal
      `hi` cannot replace it without changing the program's logic.

- [x] **C08/C09/P07 crossed.** The signal-by-signal record is in
      [`docs/brainstorming/2026-11-24-remaining-prompt-gaps.md`](./docs/brainstorming/2026-11-24-remaining-prompt-gaps.md).
      The bank is 0 failed, 0 known gaps.

**Falsifier:** a `pass` row is allowed to fail quietly; a probe is counted as a
pass; a prompt is added without an expectation.

## I. One source, one certificate (done, first slice)

**Question:** can every projection read one document model, and can a plan name
the exact source it used?

- [x] `plugin-api::Source` parses page-marked text once and carries a stable FNV
      hash. `rheo-host` builds it from the resolved basis document and passes its
      pages to the code finder. The form oracle reads the same text.
- [x] `PlanReport` carries a `PlanCertificate`: source name, source hash, and
      each step's page/quote. `check` recomputes the hash and verifies every
      quote on its page. A tampered quote or hash fails. The service's
      structured plan includes the certificate.
- [x] A **derivation**: `retrieve`, `fold-base`, `bind`, `substitute`, `cast`,
      `import` steps with source page/quote, postcondition, and the oracle
      (`lsp` for fold/bind). The certificate checks every derivation quote; a
      tampered step fails. Tests cover a composed server+template plan and a
      bound `bob` part.
- [x] Held-out transfer set: `docs/prompt-bank-heldout.tsv`, 12 unseen prompts,
      **7 pass / 5 gap**. The gaps are the learning queue (thread verb, enum and
      trait part kinds, TypeScript file region, HTML table region). A new signal
      must keep the 35-case main bank green and move a held-out row without a
      book-specific patch.
- [ ] **Next:** move the form TOC/title grammar onto `Source`; strengthen the
      plan certificate to bind the command to the cited code (not only the
      quote); add a held-out admission test to the host gate.

**Falsifier:** a projection re-reads raw text; a certificate passes after a
quote is changed; a signal is admitted on the main bank alone.

## J. Constraint notebook (done, first slice)

**Question:** can a general user ask “can I do these things within this limit?”
and get a plan, the slack, or the exact conflict — from the same LP that already
answers optimization prompts?

**Law:** a feasibility question is an LP with labeled requirements. The
notebook adds no solver: it compiles to `Spec`, then explains the result:

- feasible: the plan, the used capacity, the slack, and the tight limit;
- infeasible: a deletion-filter IIS (the minimal conflicting requirements) and
  the shortfall;
- optimal: the plan, objective, and the **tested** one-unit relaxation of each
  constraint (a re-solve, not a floating-point dual);
- unrecognized sentences fall through; no ordinary question is captured.

- [x] `rheo-math::notebook` over `Spec`: status, plan, slack/tight, relaxation,
      IIS, and a certificate. `LpError` now classifies `Infeasible` and
      `Unbounded` instead of hiding them in a solver string.
- [x] `plugin-lp::notebook`: the feasibility grammar
      `Can I <task> (<qty>) … within <qty>?`; exact unit conversion to the
      resource unit; shortfall; text renderer.
- [x] Surfaces: the CLI `math-lp` pre-resolver and the service chat (before the
      reader). Bank N01/N02: feasible 13/20 (slack 7), infeasible 21/20
      (short by 1, and "one more hour would be enough").
- [x] Multiple labeled resources: tasks carry amounts per resource
      (`6 hours, 10 dollars`); limits are `20 hours and 100 dollars`; the
      report lists each resource's used/capacity/slack and each shortfall.
- [x] Preference notebook: `Which ... should I do with ...: task (hours,
      dollars, value N)` compiles to a 0/1 selection with a linear value; it
      returns the selected tasks, the objective, and the tested one-unit
      resource relaxation. Bank N03: objective 7, report + call.
- [x] Group fairness (max-min): a shared resource is split to maximize the
      smallest allocation, with optional floors. Bank N05: 10 hours across
      three people gives 3.333 each. N06: floors of 4 each make it infeasible
      and report the 2-hour shortfall.
- [x] Continuous effort: `Allocate 10 hours between report and bike to
      maximize value; ... at least 2 hours each` compiles to continuous hourly
      activities with a linear value and optional cost per hour. Bank N07:
      report 8, bike 2, value 28. N08 adds a $50 budget: report 6, bike 2,
      value 22, USD 50/50.
- [x] Per-person fairness floors: `with Alice at least 5 hours and Bob at
      least 2 hours` is a set of labeled `>=` constraints; the max-min solution
      respects each. Bank N09: minimum 2.5, Alice 5. N10: floors 6+4+2 are
      short by 2.
- [x] Dedicated `what if +1`: the base notebook is parsed twice, once as
      written and once with the first quantity incremented; the difference is
      the tested value of one more unit. Bank N11: objective 28 → 31, delta 3.
      N12: fairness minimum 3.333 → 3.667.
- [ ] **Next:** none for the notebook plan; the LP robustness plan is in
      [`docs/brainstorming/2026-11-24-lp-robustness.md`](./docs/brainstorming/2026-11-24-lp-robustness.md).

**Falsifier:** a plan without a status; an infeasible answer without a named
conflict; a “dual” that is not a tested re-solve; capturing a normal document
question.

- [ ] **General-purpose code-generation reasoning (brainstorm).** Treat
      generation as constructive abduction + proof search + CEGIS over
      attested transformations; LSP/LP/tests are oracles, not the engine. See
      [`docs/brainstorming/2026-11-24-general-codegen-reasoning.md`](./docs/brainstorming/2026-11-24-general-codegen-reasoning.md).
- [ ] **LP + LSP code generation (brainstorm).** LSP is the hard structural
      oracle; LP/ILP is the soft choice oracle over *verified* candidates
      (composition under budgets, repair sets, test/review budgets, fragment
      scheduling). See
      [`docs/brainstorming/2026-11-24-lp-lsp-codegen.md`](./docs/brainstorming/2026-11-24-lp-lsp-codegen.md).

## K. Behavior verification (first slice)

**Question:** can a generated plan be rejected by a behavior test, not only by
`cargo check`?

- [x] `rheo-llm -p "<action>" --test "<command>"` runs the command in the same
      sandbox after the plan and LSP check. Pass: `verify: behavior: ok`. Fail:
      `verify: behavior: failed`, a `counterexample` block, `plan rejected`,
      exit 1. JSON carries the command, exit, output, and counterexample.
- [x] CLI test: write `hello.txt` and `grep -q world` passes; `grep -q nope`
      fails with the counterexample and a rejected plan.
- [ ] **Next:** feed the counterexample back into candidate selection — try the
      next attested listing instead of only rejecting the whole plan.

**Falsifier:** a failed behavior test still exits 0; a pass has no command
result; a failure has no counterexample; the test runs outside the sandbox.

## L. Query proof gate

**Question:** can a prose answer be rejected for an unattested row, not only a
generated program?

- [x] Every profile answer checks each printed page/quote against the source
      before rendering: entities, events, later activity, and context lines. A
      missing page or quote is a counterexample; the answer is refused, exit 1.
      JSON carries `proof: {status, checked, failures}`.
- [x] `--test proof` asserts the check visibly (`proof: ok (N quotes)`).
- [x] `--test FILE.json` compares the answer against a golden JSON subset; a
      missing key, a scalar mismatch, or an extra/missing row fails with a path
      (`rows[0].page: expected 4, got 1`) and exit 1.
- [x] Tests: quote-on-page (exact, whitespace-normalized, wrong page, empty), a
      golden pass, a golden mismatch, and the proof row count.
- [ ] **Next:** extend the proof to discovery answers and to `--test rebuild`
      (re-derive the reader certificate from source, not only verify it).

**Falsifier:** an unattested row leaves the reader; a failed proof still exits
0; a golden mismatch passes; the expected gate compares a rendered string
instead of structured fields.

## M. Support obligation and checked negatives

**Question:** does the quote say the row, not only exist on the page?

- [x] Profile-declared `negation`, `reported`, `modal`, `pronoun`, and `clause` markers. A profile
      without markers checks role binding only; the CLI owns no language list.
- [x] Every profile row carries `support`: `supported`, `unknown`, or
      `unsupported`. Roles must be named in the cue clause (clause boundaries
      are profile data; a cue-initial fragment may use the sentence; a
      description or pronoun may use the preceding same-paragraph context); a
      pronoun with no antecedent is `unknown`. Negation, reporting, and modality are counterexamples.
- [x] An `unsupported` row refuses the answer. An `unknown` row is fatal to
      counts, thresholds, state questions, and `first`; a list shows its status.
- [x] Absence carries the admitted row count and rejected candidates with
      reasons. A count includes only selected rows.
- [x] `--test support` asserts the support gate visibly; JSON carries per-row
      and top-level `support`, plus `absence`.
- [x] Tests: alias phrases (not tokens), role swap, a role named in another
      clause, negation, reported speech, modality, unknown count vs list, and
      checked absence.
- [x] Discovery rows carry a lower-tier support: role-bearing rows check each
      role, mention rows check the label, and rows with no role frame are
      `provenance`. `--test support` forces JSON and fails on `unknown`.
- [x] `ask --answer-cert FILE` writes a profile answer certificate;
      `check-answer FILE --source DOC --profile DIR` verifies the hash, source
      and profile hashes, every quote, and every support status. A resealed
      role swap fails.
- [ ] **Next:** extend the certificate to discovery rows at the provenance tier.

**Falsifier:** a role-swapped row passes; `did not die` counts; reported speech
is `Observed`; a count includes `unknown`; `none` comes from lexical absence.

## N. Full support layers

**Question:** what remains before a profile row is fully supported, not merely
clause-bound and mention-checked?

- [x] **Role direction.** Active/passive voice, agent/patient order, profile
      `passive` markers, and the same direction check for discovery rows that
      carry `voice`. An undeclared cue has no direction frame; mention support
      remains.
- [x] **Temporal support.** Separate future and conditional markers from
      possibility; a future or conditional event is not an observed past event.
      The obligation remains one `modality` gate.
- [x] **Discovery tier.** `rheo-read` rows carry role direction where the graph
      has voice; rows without a frame stay `provenance`. No provider markers are
      invented; a row that cannot be checked abstains.
- [x] **Certificate absence.** `check-answer` re-derives absence from the
      source/profile scope, verifies the admitted row count, and verifies every
      rejected candidate's page/quote and reason. A resealed absence tamper
      fails.

**Falsifier:** a passive patient accepted before the cue; a future event counted
as past; a discovery row claims profile support; `check-answer` accepts a
resealed absence count.

## O. Discovery full support and candidate retry

**Question:** can the general reader use the full support markers, and can a
failed candidate be replaced without weakening the gate?

- [x] `SupportProfile` is data: `negation`, `reported`, `modal`, `future`,
      `conditional`, `pronoun`, `clause`, `passive`. English ships as
      `corpora/support/english.tsv`; `rheo-read --support-profile FILE|none`
      overrides it.
- [x] `rheo-read` applies the profile to row support. Definition evidence stays
      provenance; the claim carries the marker check.
- [x] Candidate retry: an unsupported profile row is replaced by a supported
      row for the same relation and answer slot, preferring the same page. The
      retry is carried in `retries` with the failed obligation; no gate is
      relaxed.
- [x] Tests: full discovery support, role direction, a supported candidate
      replacing an unsupported one, and no-alternative refusal.
- [ ] **Next:** the same retry inside `rheo-read` candidate selection, where the
      alternatives are graph candidates rather than profile rows.

**Falsifier:** discovery treats a negated/reported quote as supported; retry
changes the slot or hides the failed candidate; a retry is accepted by lowering
an obligation.

## P. Canon Ledger support

**Goal:** make the general discovery path certifiable and retryable before the
first reading pack.

- [x] **Candidate retry inside `rheo-read`.** A supported verdict row replaces
      an unsupported row for the same answer label; the retry is carried in
      `retries`. Graph-candidate selection (before the verdict) remains the next
      boundary.
- [x] **Sealed answer certificate for discovery.** `ask --answer-cert` covers
      discovery: source hash, rows, support status, retries, and a body hash.
      `check-answer` verifies without a profile. Any/all scope certificates
      remain a later extension.

**Falsifier:** a discovery retry crosses the answer slot; a certificate trusts
the header; `check-answer` needs the reader or a profile for a discovery answer.

## Q. Question autocorrect

**Goal:** a quick, conservative typo repair for lowercase question words.

- [x] Lowercase word length ≥5, absent from the source vocabulary, corrected to
      exactly one same-initial one-edit candidate. Capitalized words are never
      touched.
- [x] Warning on stderr: `autocorrect: "possesse" -> "possessed"`. JSON shape
      is unchanged.
- [x] Test: `who was possesse?` becomes `who was possessed?` and answers Alia.

**Falsifier:** a valid lowercase word is changed when two candidates exist; a
capitalized name is changed; no warning is printed.

## R. Session soft facts

**Question:** can a user assert a temporary identity in the prompt and have later
questions use it without upgrading it to source truth?

- [x] `rheo-host::soft`: extract explicit aliases (`is short for`, `means`,
      `refers to`, `also known as`, `also called`, `=`) and novel copula
      assertions (`Germany is a fun place`); a question is never parsed as a
      fact. A soft assertion answers only a matching yes/no question, and only
      when the source does not already state or contradict it.
- [x] CLI: soft facts are extracted from the prompt(s), applied to later
      questions in the same invocation, and printed as `soft fact: X -> Y` on
      stderr. A fact-only prompt records the fact.
- [x] Service: soft facts are derived from the user messages in the request
      history and applied to the last question. No persistence; the client's
      conversation history is the session.
- [x] Tests: host extraction/application, CLI `Pablo -> Paul`, service
      `Bobby -> bob` over a two-message history.
- [ ] **Next:** expose soft facts in the response/certificate as a labelled
      assumption, not only as a rewrite.

**Falsifier:** a question ending in `?` becomes a fact; a soft fact is persisted
across requests without history; a soft fact is reported as `Observed`.

## S. Working-copy undo — first slice

**Status:** simple CLI undo implemented; selective undo remains tabled in
[`docs/plan-undo.md`](./docs/plan-undo.md).

- [x] Every plan has a session-scoped plan ID; `--session`/`RHEO_SESSION`;
      plans with shell steps take a tree snapshot; edit-only plans record their
      files.
- [x] `rheo-llm undo` restores the latest plan in the session; a file changed
      after the plan is a conflict, never an overwrite.
- [x] The plan ID is printed in text and JSON.
- [ ] `undo last N`, `undo plan <id>`, `undo file`, `undo function`, and the
      OpenAI `rheo_undo` tool call remain the tabled design.

**Why the slice is small:** git covers most rollback; this gives a safe local
undo for non-git or dirty working trees now.

## T. Reproduction-first repair

**Loop:** red reproduction -> localize -> attested patch -> green reproduction ->
green existing suite. No red, no fix.

- [x] `rheo-llm fix --root DIR --repro "<cmd>" [--symptom TEXT] [--session ID]`.
      Requires the reproduction to fail before proposing a patch.
- [x] First vertical: LSP diagnostics -> `textDocument/codeAction` -> edit ->
      rerun the same reproduction. Pull diagnostics and pushed
      `publishDiagnostics` are both read. `--lsp auto|rust|go|typescript|none`.
      Go missing-import and Rust missing-import reproductions turn green; undo
      restores.
- [x] Rust compiler fallback: `cargo check --message-format=json` suggestions
      are candidate edits when the LSP has no usable diagnostic/action. The
      same red/green/rollback gate applies.
- [x] SARIF 2.1.0 adapter: `runs[].results[].fixes[]` replacements become
      candidates. The log is read from the red reproduction's stdout or stderr
      after any summary lines; `--sarif FILE|-` names a log explicitly. A
      result without a fix abstains; none is invented.
- [x] Fallback vertical: a Go handler reads `r.Form` / `r.PostForm` without
      `ParseForm`; insert `_ = r.ParseForm()` at the use site.
- [x] The fix is a plan with a plan ID and an undo backup; `undo` restores it.
- [x] Test: a Go `httptest` form reproduction is red, the patch turns it green,
      and undo restores the original.
- [ ] **Next:** non-SARIF JSON diagnostics (eslint, golangci-lint) as a last
      adapter; then more attestations behind the same red/green gate.

**Falsifier:** a fix is proposed without a failing reproduction; a failed patch
stays applied; a fix passes only by changing the reproduction; the patch is not
undoable.

## Order

A is complete (explicit pairs, `0129`). A2 generalised it to a state-consistency
engine (temporal, status, contrast) without a per-event branch. B is complete:
the coding exercise is a dependency-free Rust web server, with the one real
failure — a constructed function overwriting `main.rs` — guarded and regression
tested. C and D are complete. E (corpus-driven code) has the selection, routing,
and composition done; its assembly (fragment merge, parts, imports) is next. F
is the prose projection of the same law, proposed, unstarted.

## U. Dictionary axioms — experiment

The car-wash riddle is a planning question: the car must be at the wash, so
walking cannot satisfy the goal. The engine already plans; the missing piece is
the action model. This experiment asks whether dictionary glosses can supply it.

- [x] Download OEWN 2025 JSON (sense ids and glosses); Wiktionary supplies the
      `car wash` place sense that OEWN 2025 lacks (it has only the action).
- [x] `experiments/dictionary-riddle/compile.py` matches five glosses and emits
      a plan catalog; `rheo-llm plan` proves `drive` then `wash_car`.
- [x] Controls: removing `drive` or the car's vehicle effect yields no plan;
      removing the place precondition plans `wash_car` anywhere. The dictionary
      facts are load-bearing.
- [ ] Not a translator. Sense selection is template matching on gloss text; no
      spans, no disambiguation, no general gloss parser.
- [ ] **Next only if pursued:** a gloss parser with sense ids as spans, a
      spatial-action ontology, and a measured riddle set. Otherwise abstain.

## V. Riddle proof harness — experiment

The features are pure Rust in `crates/rheo-riddle`; the corpora are JSON.

- [x] `bind.rs`: compositional goal/choice grammar with byte spans. Handles
      goal-first and goal-last forms, `Should I use ...?`, `Which should I
      use, ...?`, option order, and coordinated goals (refused). Unlicensed
      options, non-vehicle cargo, and multiple distinct goals refuse.
- [x] `oewn.rs`: artifact senses, purpose clauses, `-ing` normalization, verb
      distance at most one hypernym/hyponym step, grounding, own-purpose over
      class, direct-hyponym narrowing (`brush` → `paintbrush`), and the
      liquid/vessel rule.
- [x] `effects.rs`: four general causal axioms from stated device effects
      (`moves_air`→cool, `heats`→warm, `emits_light`→see,
      `removes_closure`→open). The device effect comes from its gloss.
- [x] `verbnet.rs`: `walk` (`run-51.3.2`), `drive` (`drive-11.5`), and `take`
      (`get-13.5.1`) effects generated from the published frame; member and
      frame verified and cited. `wash`/`use` remain lexical OEWN effects.
- [x] `planner.rs`: schema instances become a catalog for the existing planner;
      proof spans carry the dictionary sense, VerbNet frame, and text span.
- [x] Frozen holdout: 30 text-only items, sha256 enforced; all 30 bind. Frozen
      paraphrase set: 30 variants, sha256 enforced.
- [x] Results: dev 30/30, precision 1.000, coverage 1.000; holdout 29/30,
      precision 1.000, coverage 0.967; paraphrases 30/30 identical bindings,
      29 correct, 0 wrong. One holdout abstention: `open bottle` (bottle opener
      and corkscrew both remove a closure).
- [x] Ablations: dev `--no-purpose` leaves 2/30; `--no-vehicle-type` leaves
      28/30. Neither produces a wrong answer.
- [x] Gate tests: no wrong holdout answer; no refused, different, or wrong
      paraphrase.
- [ ] The dev items are not independent; the holdout is the honest measure.
      Do not report 0.967 as wild coverage.
- [ ] **Next:** more frozen paraphrase forms, contextual sense selection,
      result effects from VerbNet/FrameNet, automatic frame selection.

## Guardrails

- No model in the default path; no summary, no “sounds logical”.
- Every answer keeps rows, spans, and the proof obligation.
- Unknown abstains: no claims, partial coverage, and ambiguity are `Unknown`.
- The web server is local, loopback-only, dependency-free, and git-ignored under
  `tmpagent/`.

## Definition of done

A user asks a document-level consistency question and gets a cited `yes`, `no`,
or `Unknown`; and `tmpagent/rust` serves a working HTML/JSON endpoint set that
`cargo check` and a curl test accept.
