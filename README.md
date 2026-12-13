# Rheo — the Language Derivation Engine (LDE)

**Attested reason over prose and code. No language model in the answer path;
a model may propose, Rheo heals and admits.**

**Rheo is a CLI and MCP server that keeps a write honest.** Give it a change
and the goal it claims: Rheo checks both against the project, refuses a
contradiction with the two sentences that decide it, and repairs the mismatch
when it can prove the repair. Code and prose go through the same law; nothing
gets a pass just because a model said so.

- **Code.** It reads a function against its stated goal and its own doc, heals a
  return/guard/doc mismatch, runs the crate suite, and restores on red.
- **Prose.** It reads a sentence against the document's claim pack, adds or
  replaces it only when it introduces no new contradiction, and cites both
  sides when it refuses.
- **Structured data.** It parses a proposed JSON or YAML document, reports the
  shape change against the existing file, and refuses a malformed write with
  the parser's line and column.
- **Answers.** Every admitted claim carries a source span; a missing premise is
  `Unknown` or a named refusal, never a guess.

> One complex, two projections, one order, one ledger.
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled;
> unknown abstains.

Rheo reads a document, a codebase, or both into one canonical complex of typed
facts, laws, intervals, and proofs. It answers from that complex and returns a
named refusal when the premises are missing. Every admitted fact carries a
source span; every inference is labelled; every answer is a set of rows you can
defend, or an explicit `Unknown`.

This repository is `rheo-lde`; the project is **Rheo**; the category is
**LDE**.

**Start here:** [Quick start](#quick-start) · [For agents](#for-agents) ·
[What is proved today](#what-is-proved-today)

**Contents:** [What an LDE is](#what-an-lde-is) ·
[Two hemispheres](#two-hemispheres-one-agent) ·
[The six acts](#the-six-acts) · [The discourse graph](#the-discourse-graph) ·
[The one complex](#the-one-complex) · [What it refuses](#what-it-refuses) ·
[Philosophy](#philosophy-in-five-statements) · [Read next](#read-next)

---

## Quick start

```bash
cargo build --release
# or: cargo install --path crates/rheo-cli   (installs `rheo` on PATH)

# First run: fetch the lexicons (WordNet, VerbNet) and check the setup.
./target/release/rheo doctor --fix

# One command, six acts, on a scratch copy of a bundled crate
# (no corpus needed; the demo writes to the copy).
scratch="$(mktemp -d)/demo"; cp -r examples/demo "$scratch"
./target/release/rheo demo "$scratch"

# A cited answer, or a refusal that names what the ledger holds.
./target/release/rheo ask book.pdf "who was possessed?"
./target/release/rheo ask book.pdf "how many summarize events"
./target/release/rheo ask book.pdf --overview

# Exact arithmetic, LP, and seeded probability.
./target/release/rheo ask "What is 12% of 80?"
./target/release/rheo ask "2d6: sum 7"

# Code: explain, audit, check, and gate a rewrite.
./target/release/rheo ask "explain separator_key in crates/rheo-reason/src/synth_body.rs"
./target/release/rheo ask "audit crates/rheo-read/src"
./target/release/rheo ask "check crates/rheo-reason/src/synth_body.rs:separator_key"
./target/release/rheo ask "simplify crates/rheo-reason/src/optimize.rs"
./target/release/rheo ask "simplify crates/rheo-reason/src/optimize.rs and overwrite"

# A whole-file change (the common case): the goal, the suite, and a red-before.
./target/release/rheo heal src/lib.rs --from new.rs --goal "returns the sum of values"

# A multi-file patch: the receipt, the suite, the red-before, then the copy.
./target/release/rheo heal --diff change.patch --goal "returns the sum of values" --write

# Project-level, guide-first, read-only.
./target/release/rheo ask "report ./"

# A patch is audited read-only in a detached worktree: frozen paths,
# doc/body contracts, architecture, and proved prose contradictions.
./target/release/rheo receipt --diff change.patch --scope src

# The discourse graph: a text's own definitions, arguments, contrasts, examples.
./target/release/rheo-discourse docs/philosophy.md \
  "How does the implicate order differ from the explicate order?"

# Global library: add once, ask by name.
./target/release/rheo add book.pdf
./target/release/rheo ask books "does any of the books mention gold?"
```

Exit codes: `0` proven/valid, `1` unknown or refused, `2` contradiction, `3`
error. `--json` returns `status`, `reason`, and `rows`; `rows` is empty unless
the status is an answer.

The launch gate is `scripts/release-gate.sh`: build, clippy with `-D warnings`,
the strict workspace suite, the bundled demo, and `doctor`.


## What an LDE is

An LLM is a large language model: a statistical function from a prompt to a
likely continuation. Rheo is a **Language Derivation Engine**: a partial
function from a prompt to a checked answer over an attested complex.

```text
A(prompt) = (answer, support, status)
```

The prompt compiles to a goal; the engine observes, verifies, compacts,
summarizes, heals, or generates over the complex; `answer` is a projection of
that work, `support` is the spans and premises, and `status` is the claim's
provenance: `proved`, `supported`, `hypothetical`, or `refused`. The wire
envelope has its own status (`ok`, `unknown`, `refused`); a contradiction is a
`reason_code` with exit `2` (decision 0215).

| Dimension | LLM | LDE (Rheo) |
|---|---|---|
| **Unit** | next token | next claim / derivation |
| **Knowledge** | a parametric training distribution | attested sources, read into one complex |
| **Method** | statistical interpolation | lawful derivation and composition |
| **Proposal** | a plausible diff | a goal/change pair, healed and admitted with a witness |
| **Answer** | fluent text | text + support + status |
| **Evidence** | none by construction | exact spans, proofs, certificates |
| **Uncertainty** | a confident guess | `Unknown` or a named refusal |
| **Change** | retrain or replace the model | add or retract a source; the ledger updates |
| **Audit** | a token has no source | every claim traces to a span |
| **Strength** | breadth and fluency | correctness and auditability |
| **Failure** | confabulation | refusal |

**An LLM can propose; Rheo heals and admits.** A proposal is a `(goal, change)`
pair ([decision 0212](./docs/decisions/0212-proposal-contract.md)). Rheo reads the goal as a `Spec` and the change as a `Body`/`Spec`; the
change is admitted only when it is the same operation as the goal and the goal
does not contradict the attested complex. A mismatch is a two-citation finding:
Rheo completes a missing test, aligns a return or guard, narrows an overbroad
diff, or repairs a contradiction, and keeps the original proposal in the
ledger. The goal is the authority; Rheo never invents it. `rheo receipt
--assess FILE:FN --goal CLAIM` compares the goal and the body; `--heal` prints
the healed body and its derived test, read-only. `rheo heal FILE:FN --goal
CLAIM` previews the diff; `--write` applies the healed function, runs the crate
suite, and restores on red. A goal that contradicts the function's own doc is
`contradicted` with both citations, and `heal` refuses without writing. A
write records `.rheo/heal/heal_<stamp>.json` (`heal/v1`); `receipt --ledger`
verifies the file digest, recomputes the keys, and reports `admitted` or
`restored`. `receipt --assess FILE --prose --goal CLAIM` is the prose half:
the goal and each paragraph claim project to `Spec` keys; a mismatch is a
two-citation finding, and `--heal` prints the goal's sentence and re-projects
it. The contract is measured on ten adversarial cases — code heals, prose
heals, contradictions, and refusals; the table is in `tasks.md`.

## What is unusually strong

These are the capabilities worth leading with, each with a witness and a
boundary:

- **A cited answer or a named refusal.** Every claim carries a span, a tier,
  and a proof or a receipt. There is no model in the answer path; a missing
  premise is `Unknown`, not a fluent guess.
- **One representation for prose and code.** A claim, an effect, a contract, a
  span, and a fold are the same object. A prose claim and a code body are the
  same operation when their `Spec`/`Body` key is equal; the judgment runs both
  ways (`prose → spec → code`, `code → contract → prose`).
- **Proof-carrying compaction.** A cut is legal only when the re-read
  claim/event/number ledger is unchanged, or when a checked derivation retains
  its premises. `.rheom` and cut certificates replay offline; a tampered step
  fails even if the header is recomputed.
- **Certified rewrites.** A code rewrite is an e-graph proof, a CEGIS
  certificate, a compiled differential, a covering test, and a red-before
  digest. A seeded mutant that survives is `Unknown`, never `Live`.
- **Derivation, not retrieval.** Definitional chains, class/property
  inheritance, Cesare/Darii/Ferio/Festino/Baroco/Dimatis, modus ponens and
  modus tollens, and transitive reduction produce two-premise proofs with
  spans; a stated conclusion is cut, an unstated one is a labelled derivation.
- **A discourse graph that argues.** Definition, comparison, why, example, and
  passage retrieval answer with exact cites or refuse. A contradiction is a
  two-citation receipt; quoted speech is attributed, not asserted; a
  cross-page action is a revision.
- **A global library as one cited scope.** Add files or folders once; every
  normal prose question scopes every readable text resource by default, and
  `--reader NAME` narrows it. The library is the domain, not truth.
- **One envelope across CLI, service, and MCP.** The same status, rows, cites,
  reason code, and `next` step; an older sibling reader is a `stale_reader`
  refusal, not a silent old-shape answer.
- **Deterministic and local.** The engine is CPU-only, starts no process, and
  is content-addressed. A change is an interval; a repeated claim is one atom
  with many spans.

The measured state, the open acts, and the losers are in
[`tasks.md`](./tasks.md); the boundaries are in **What it refuses** below.

## Two hemispheres, one agent

The division is not model vs. engine; it is pattern vs. derivation.

- **The LLM is the right brain.** Broad, fluent, associative. It proposes the
  candidate — the body, the diff, the paragraph — and it is strongest on the
  explicate surface.
- **Rheo is the left brain.** Exact, structural, accountable. It reads the
  goal, checks the change, heals the mismatch, and admits only the lawful
  form. It is strongest on the implicate order.

Neither is the whole agent. An LLM without Rheo is a confident draft with no
witness; Rheo without the LLM is a gate with nothing to admit. Together:
**propose, heal, admit.** The union is the product: a model that can write,
and an engine that can say *why* the writing is the operation it claims to be.

This is an engineering metaphor, not a claim about brain hemispheres. It names
the two strengths the system needs.

The LDE is not better at everything. It is better where a wrong answer is
expensive and a cited refusal is useful.

Rheo predicts the derivation, not the token. Its generality is the reach of its
laws, not the breadth of a training corpus: the same engine runs over physics,
code, contracts, and configuration; the domain supplies the facts.

## The six acts

One engine, six acts, one epistemic contract: every claim a span, every
inference labelled, every act a witness, every unanswered question a named
refusal.

| Act | The question | The witness | Example |
|---|---|---|---|
| **Observe** | What does the source say? | Every clause has a span; unparsed input is kept. | `rheo ask book.pdf "who was possessed?"` |
| **Verify** | Is it consistent and supported? | A two-citation receipt, a checked proof, a green oracle. | `rheo ask "check src/lib.rs:fn"` |
| **Compact** | What is the smallest set of distinctions? | A re-read ledger diff of zero, or the suite and the oracle. | `rheo ask "simplify src/lib.rs"` |
| **Summarize** | What is the essential form? | Exact spans; a labelled lossy projection, not the invariance witness. | `rheo ask book.pdf --overview` |
| **Heal** | What is the minimal repair? | The covering test red before, green after. | `rheo-lint --fix .` |
| **Generate** | What body realizes the spec? | A paired `Spec`/`Body` key and the project suite. | `rheo ask -p "add a function ..."` |

**One command, one ledger.** `rheo demo <DIR>` reads the pinned repo's
`demo.json` and runs the six acts through the shipped binary: observe,
verify, compact, summarize, heal, generate. Each line carries a citation;
`unsupported: 0` and `acts: 6/6` are the gate. The fixture's verify is a real
finding, the heal is suite-gated, and the generate adds a tested function.

The acts are not a pipeline. A query may observe and verify in one pass; a
repair may compact and generate; a summary may observe and assemble. The engine
is one complex; the acts are projections of the same law. Each act's law is in
the whitepaper; the measured receipts are in `tasks.md`.

**Observe** is the reader and the census: a document becomes claims, events,
numbers, definitions, arguments, and a discourse graph; a codebase becomes
functions, operations, contracts, and a surface. **Verify** is the contract
checker, the consistency checker, the certificate checker, and the reference
oracle. **Compact** is the cut: the interior is removed only when the surface
and the ledger are unchanged. **Summarize** is the reading render and the cited
essence; it is labelled, never the proof. **Heal** is the repair: the lint fix,
the drift repair, the red→green covering test. **Generate** is the inverse: the
spec becomes a body, a route, or a sentence, and the same `Spec` key proves the
pair; a clause outside the fragment refuses by name.

## The discourse graph

A text's own relations answer a question, with exact cites, or refuse:

```bash
rheo-discourse docs/philosophy.md \
  "How does the implicate order differ from the explicate order?"
```

**Shapes.** `define`, `compare`, `why`, `example`, and retrieval. A comparison
is the minimal contrast that names both sides; a retrieval is one passage,
preferring a definition or contrast over a bare claim; a why-question projects
its candidate declaratives to the engine's `Spec` and matches the argument's
conclusion by the span-free key; every quote is a span; a question the text does
not answer is a refusal.

**Service.** The OpenAI service answers the same over an attached text, with an
auto session namespace and a JSON envelope.

**Attached code.** `explain`, `describe`, and `audit` use the attachment's name
and declaration line (`inc: ... [lib.rs:1]`); `check lib.rs:fn` runs the
contract checker with the same cite.

**Codegen.** `add a function named total that returns the sum of xs to
src/lib.rs` previews the generated body and its test; `and overwrite` applies
it, runs the crate suite, and the generated body re-reads exactly (`check`).

**Report and library.** `report <dir>` returns the cut ledger and the prose cut
rows in text or JSON. A term comparison over the library (e.g. liver vs kidney)
returns `{status: supported, kind: comparison, answer, cites, source}` in JSON
mode, or the cited passages in text mode.

An applied body that fails its covering test is refused and the source is
restored; an `update function ...` chat turn is the read-only proposal (the
derived body and test), and `... and overwrite` applies it through the suite.

## The one complex

Prose and code share one contract IR. `CoreIR` lowers every body to eight
primitives — `Atom`, `App`, `Let`, `Branch`, `Fold`, `Loop`, `Seq`, `Law` — so
a prose mechanism and a code body can be the same operation. `Spec`, `Effect`,
and `Span` carry the claim, its effects, and its source. `Spec::key()` is the
ordered effects without the span; the claim sentence is provenance.

The same key crosses domains:

- a real production map+reduce (`attestation_rows`) and an authored claim;
- the real `exclusive::discover` filter_map and an authored claim;
- a real guard (`avgdl_drift`) and a state claim;
- a conditional value and a guard-return (the key folds the guard-return, the
  emitted body keeps its form; a 20-case differential is the value witness);
- the lint's prose route spec and its SQL body (`sum|tiles|page_id|w`).

A composed route spec (`kind: composed`, a count+sum operation list)
synthesizes one SQL statement and one witness from the same spec. The paired
table covers **21 accepted operations**, names **0 open gaps**, and pins **4
tested refusals** (`recover`, `path_tail`, `guarded_join`, `json_pairs`) with
falsifiers; `filter_map` is paired by the AST lens, `fold_by` by the Rust fold
reader, and `scan` by the Rust scan reader. A new unpaired operation fails the
gate, and a named gap that closes fails until its pin is removed. The census
fact is one type for every adapter.

The guarantees:

- **Exact finite closure** — a function-free Datalog fragment with a least
  fixpoint: decidable, reproducible, independent of insertion order.
- **Provenance per derivation** — every answer points at a rule, premise, and
  span.
- **A checked certificate** — `.rheom` carries the closure and its hashes;
  `check` verifies every step, tier, interval, and root without re-running it.
- **State as an interval** — change is not contradiction; `--as-of` decides the
  state.
- **`Unknown` is an answer** — a well-formed question the ledger cannot settle
  abstains with the missing link, never a zero or a guess.
- **Every cut and rewrite carries a witness** — prose re-extracts the ledger and
  demands zero diff; code demands a green suite plus a live oracle; logic
  demands an unchanged closure hash and a verified proof.

## What is proved today

The measured state is in [`tasks.md`](./tasks.md); the demos are
[`docs/experiments/2026-12-11-six-step.md`](./docs/experiments/2026-12-11-six-step.md)
and [`docs/experiments/2026-12-11-discourse.md`](./docs/experiments/2026-12-11-discourse.md).

### Code and contracts

- **Surface:** glow `6 documented · 6 implemented · 0 missing · 5 hidden`;
  cockpit `6 · 5 · 0 missing · 1 foreign · 0 hidden`; an etymology backend
  `91 routes · 3 coherent · 88 hidden · 1 mount · 0 missing`.
- **Surface classes:** the code binder returns two-citation `contradicted`,
  `duplicate` (two realizations, not a repeated guide line), and `inert`
  receipts; `rheo-lint --routes` prints the bind findings. The Rust verb
  surface reads a public function's name verb as its promise and its body as
  the realization: `add_item` with a read body is a two-citation
  `contradicted` row; a local sum is coherent.
- **Six-step:** one project (`tmpagent/six-step-red`, a Rust lib + README)
  ran observe, verify, compact, summarize, heal (red 7 vs 6 -> fold), and
  generate (`count_values` + test; suite green); the same fixture cut **25 of
  51 lines (49.0%)** as a duplicate+dead block, with a verified cut certificate
  and a 2-test green suite.
- **Three Rheo-first toys:** `tmpagent/toy-codegen` (Rheo wrote `dedup` +
  `group_by_mod3` and their tests; 2 green), `tmpagent/toy-simplify`
  (`count_kinds`'s two filtered counts fused to one loop; suite green), and
  `tmpagent/toy-report` (`report` + `goal: proved` + a `a call` core; suite
  green).
- **Cut:** cockpit `qoder_native_profile.rs`, 227 lines, **100%**, 6 compiler
  dead items, suite green before and after; `report` prints the cut ledger —
  removed and retained `file:line` spans, the covering-test oracle, the suite,
  and the lines/chars removed; a prose document adds a row with the cut
  sentence/page, the retained first page, the zero-diff render oracle, and the
  chars removed.
- **Verify:** the Rust LSP reference oracle returns `Live`/`Dead`/`Unknown`
  for a function, with `audit --dead-code` printing the verdict; a missing
  rust-analyzer is a named `Unknown`, not a dead guess; a `#[cfg(...)]` body is
  `Unknown` (platform-specific), never dead. `check cut
  <cert.json>` replays a recorded cut's spans, oracle/suite, and digest
  without re-running the cut. `report` prints the surface `contradicted`,
  `duplicate`, and `inert` rows with both cites.
- **Repair ledger:** the `repair/v1` ledger records the red/green/edit
  digests, the frozen covering test and its digest, the undo, and the live
  witness; a changed frozen test refuses by name. The real miniflux receipt
  names `internal/googlereader/item.go:51` and the frozen `item_test.go`.
- **Heal:** glow `main.go:486` inert binding, red→green with
  `binding_test.go`; the whitepaper `--rebuild` drift repaired (1 missing → 0);
  miniflux `parseItemIDsFromRequest` read `r.Form` without `ParseForm`,
  red→green with the frozen `item_test.go`; the public `clifford` crate's seven
  safe `new_unchecked` docs claimed a `# Safety` contract, red→green with the
  frozen `api_safety.rs`, and the `repair/v1` receipt names `wrappers.rs:139`.
- **Generate:** the quantifier requests (`has_positive` any, `all_positive`
  all), the `first` shape (`first_positive`), the `group_by` shape
  (`group_by_parity`), and the `dedup` shape (`dedup`) write the function and a
  derived covering test (empty, satisfying, failing; a skipped first element;
  every input once and each bucket key is the key expression evaluated on the
  value, `% 2` or `/ 10`; the first occurrence of each value, in source order)
  in a new module or an existing file; the applied crate is 2 green; the bodies
  are the paired `quantify_any`, `quantify_all`, `first_positive`,
  `group_by_parity`, and `dedup` rows. A composite filter+map+sum request writes
  two derived tests (the sum and the filter); the expected values are evaluated
  from the body, not hard-coded.
- **Code focus:** a code file plus a free-form question prints the named
  functions (or the file's functions) with line, stated contract, body, and
  mechanism. A semantic claim is `unattested`; the packet is evidence, not an
  LLM answer. `explain <file>:<fn>` and `audit` rows carry the start line.

### Prose and discourse

- **Lossless ceiling:** the span cut is 8.90% (whitepaper safe causes) /
  8.18% mean (40 docs), aggressive bound 17.37%; the candidate class is kept,
  so ≥40% lossless is refused (decision 0191); the 60.2% reading condensation
  is labelled lossy.
- **Subject appositive:** `The implicate order, a holistic order, is universal`
  reads the matrix claim `implicate order is universal`; a content verb does
  the same (`... unfolds the whole` -> `implicate order | whole`); the
  appositive is not part of the subject.
- **Glossary:** a glossary/definition table row (`term\tdefinition`, or a
  column gap) is a structural `table row` skip, not a claim.
- **Summarize:** the discourse graph answers `define`, `compare`, `why`,
  `example`, and retrieval with exact cites, or refuses; 16 hermetic tests, 265
  `rheo-read` lib tests; a live two-citation comparison on
  `docs/philosophy.md`; a book-scale gold over *The Undivided Universe* 4/4
  (definition, comparison, passage, refusal), including through
  `/v1/chat/completions`.

### Service and adapters

- **Service:** the discourse book gold through `/v1/chat/completions` (text and
  the `{status, kind, answer, cites}` JSON envelope); an attached code
  document's `explain`/`audit` and its contract `check` with `name:line` cites;
  a codegen add preview/apply with the crate suite, and the suite-gated update
  (a failing test restores the source).
- **WGSL (read-only):** the thin adapter reads `fn` names, the declaration
  contract, and the shared mechanism sentence. `dzog3d/rheo-dzog-render/src`
  is **14 files / 261 functions / 0 refused**; `room.wgsl` is **214 / 214** in
  1.05 s. `audit` adds a compile-time review: unused helpers, the largest and
  deepest functions, dynamic indexing, arrays, texture samples, and by-value
  struct copies (unused means unreachable from a stage entry point; `shade` 286
  lines / depth 8, 38 struct copies with a 23-field `Hit` on `room.wgsl`).
  Global `array<T, N>` bindings whose comment names a `MAX_*` constant are
  checked against that constant in the sibling `.rs`: `spheres` 512 vs
  `MAX_SPHERES = 512` (`room.rs:129`) matches; a mismatch is a cited
  `MISMATCH`. This is count-only: per-element layout and upload stride are the
  host's `naga` layout test, not this audit. `check` and the rewrite passes
  refuse by name (`WGSL reads`). The
  Tour of WGSL (BSD-3) is the global-library manual (decision 0218).

### Suite

- **Tests:** `rheo-reason` lib 751; `rheo-rust` 60 suites; `rheo-host` surface
  6; `rheo-cli` green; `rheo-read` 265; `rheo-lint` green.

### Current focus

**The current focus is human language + Rust; TS/Go are on hold.** WGSL is a
read-only adapter for a Rust-shaped shader dialect, not a focus shift. The
historical six-step run is a composite: glow (repair), cockpit (cut), etymology
(routes). The focused single project is `tmpagent/six-step-red` (Rust lib +
README): report, check + LSP, simplify, discourse, a red→green heal to the
fold, and `count_values` generation; the same fixture takes a **49.0%**
duplicate+dead cut (`cut.json` replays, suite green). The **open acts** are
O1's apposition/glossary and Rust verb surface, S1's general `Spec` pairing
beyond the mapped sum, H1's platform-specific dead body, and G1's synthesis
beyond the count/sum/route fragment. Those are named, not hidden.

## What it refuses

The fragment is exact and the boundaries are measured. A claim that crosses
one is refused by name, never smoothed over.

- **Natural prose does not state its closure.** The derived core over *The
  Undivided Universe* is **0%**: the book states **542 argument forms** and
  **18 demonstrative conclusions**, and its proposed "general order" derives a
  **hypothetical** property (`explicate order is universal`), never a stated
  class chain. An authored closed taxonomy is the positive control
  (`claim-combined.md`, **41.9%**). A text that asserts premises without a
  conclusion derives nothing. That is the result, not a bug.
- **A code core is a contract/mechanism summary, not a 25–50% rewrite.** The
  code core is **93.7%** (a contract plus its essential mechanism per
  function). A feature-level cut on canonical public crates is a named
  refusal, and a peephole line count is not a code core.
- **A duplicate is not a contradiction.** A repeated claim is a labelled cut;
  a contradiction needs one subject, one predicate, and opposite polarity,
  with two citations. A pair with a different object is not a denial.
- **A quote is attributed, not asserted.** Quoted speech, a thought frame, and
  an example paragraph are not premises; a cross-page action is a revision,
  not a contradiction.
- **No LLM in the answer path.** A model may propose; Rheo heals and admits.
  A write that cannot be checked is refused, not guessed.
- **A missing input is named.** A missing lexicon is a skip (a failure under
  `RHEO_REQUIRE_INPUTS=1`); a missing LSP is `Unknown`, not `Dead`; a missing
  corpus is named, never silently green.

The full ledger is `tasks.md`; the settled choices are `docs/decisions/`.

## For agents

Rheo is a read-mostly tool with **one mutation**. The loop is **read → plan →
write → verify**: every answer carries spans, every refusal names a next
command, and nothing is written unless you ask for it with `--write` (CLI) or
`rheo_write` (MCP).

### The CLI, by task

| Want | Command | Exit |
|---|---|---|
| What is this tree? | `rheo ask "report ./"` | 0 |
| What does this function do? | `rheo ask "explain src/lib.rs"` | 0 |
| Does the body match its docs? | `rheo ask "check src/lib.rs:main"` | 0/2 |
| Is this goal witnessed? | `rheo receipt --assess src/lib.rs:main --goal "returns the sum"` | 0/1/2 |
| Review a patch, read-only | `rheo receipt --diff change.patch` | 0/1/2/3 |
| Apply a change | `rheo heal … --write` | 0/1/2 |
| What is in this image? | `rheo ask "assess shot.png"` | 0/3 |

`ask` routes the read prompts: `report`, `explain`, `check`, `audit`,
`simplify`, `compact`, image questions, and prose questions. `@path` names a document target:
`rheo ask '@docs/philosophy.md How does the implicate order differ from the
explicate order?'`. The code verbs take the path directly. Read prompts never
write.

```bash
rheo ask "report ./"                    # guide, operations, duplicates, tests
rheo ask "explain src/lib.rs"           # one line per function, state summary
rheo ask "check src/lib.rs:main"        # body vs doc, with spans
rheo ask "audit src/room.wgsl"          # WGSL: fn names, contracts, mechanisms
rheo ask src/room.wgsl "Audit this shader."   # the same audit, source first
rheo ask "assess shot.png"              # local Gemma-4-12B; advisory, not attested
```

WGSL is **read-only**: `audit` and `explain` work; `check` and the rewrite
passes refuse with the true capability (`WGSL reads`).

`report` also prints `tests N public · M untested (lexical)`: the plan line for
what to cover next. It is lexical, not the LSP law; treat it as a worklist.

### The one write

Two shapes, one gate.

```bash
# Whole file, proposal on stdin: nothing exists on disk before the gate.
rheo heal src/lib.rs --from - < new.rs

# Whole file, explicit goal.
rheo heal src/lib.rs --from new.rs --goal "returns the sum of values" --write

# A patch: one or more files, the changed test target.
rheo heal --diff change.patch --write
```

- **Commit first.** The tree must be clean; `--base REV` writes against an
  older revision. The apply happens in a sibling worktree; your tree is
  untouched until the copy.
- **The subject is the changed code.** Every changed function with a `///` doc
  is checked. `--goal` only narrows to the function it names; omit it and each
  changed doc is the claim. A goal naming no changed function is a clarify.
- **The gate** reads the doc, runs the changed test target, reverts the
  production for the red-before, and copies back only on green. It keeps a
  `.rheo/proposal/<digest>/` backup, a `restore:` line, and a receipt.
- **Scope.** An integration file runs `--test stem`; a `src` file runs
  `--lib`/`--bins`. A `tests/*.rs` change is a coverage write gated by the
  suite; a production body still needs the inline witness. A new test file
  under a missing `tests/` is created.
- **Other file types.** A whole-file `.py` write is syntax-gated by `ast.parse`
  with backup/receipt; the diff write still handles only `.rs`/`.md`/`.txt`.
- **Local state.** The first receipt/backup writes `.rheo/.gitignore` with `*`,
  so the backup tree never appears in `git status`.
- **Tiers.** `documented` means the doc predates the body; `self-attested`
  means the doc and body arrived together — agreement, not evidence. `proved`
  is the shared key; `finding` is a two-citation mismatch; `unread` means the
  reader could not match and the suite is the only witness.
- **Reds.** `red: assert` is behavioral. `red: compile` on a new surface is a
  compile witness, not behavior. A test-only diff is `coverage`, not a repair.
- **Refusals write nothing.** `1` is a refusal (suite, weak red, frozen path,
  scope); `2` is a contradiction (the goal denies the doc). Read the reason
  before retrying; each names a next step. The text ends with `next: …` and the
  JSON carries `next` (for example, an `UnknownWeakOracle` says to add a test
  that fails against the old production, or to use a test-only coverage write).

**Why this is not a linter or a compiler.** Both judge the new code. Rheo also
judges the test: it reverts the production change, keeps the test, and runs the
suite again. The test must fail. If it still passes, the change is unwitnessed
and the write refuses:

```text
status: refused
reason: the test passes on the reverted production (UnknownWeakOracle)
```

A green suite says “this code passes these tests.” The red-before says “these
tests would notice if this code were wrong.” That counterfactual is the part a
linter cannot check. The gate runs the target that can witness the change, not
every test in the crate: a timing test in another module is not a red-before
oracle for a geometry split.

The same gate is the preview: drop `--write` for the diff and the plan. For a
patch you did not author, `rheo receipt --diff change.patch` is the read-only
receipt (`0` clean, `2` finding, `1` refused, `3` stale).

### MCP

The MCP server is stdio, not the HTTP service. Point the client at it:

```json
{
  "mcp": {
    "rheo": {
      "type": "local",
      "command": ["rheo", "mcp", "serve"]
    }
  }
}
```

The four tools are `rheo_ask`, `rheo_write`, `rheo_inspect_img`, and `rheo_demo`.

- `rheo_ask { question, source?, panels?, region?, roles?, root? }` — the same
  read prompts as the CLI; read-only. The image arguments apply only to an
  image source.
- `rheo_write { path?, content, goal?, base?, root? }` — **the one mutation.**
  `content` is a whole file (prose, Rust, Python, JSON/YAML) or a unified patch
  (detected by shape);
  `path` names the file, or is ignored when `content` is a patch; `base` names
  the clean revision for a patch on a dirty tree; `root` sets the working
  directory. It applies immediately: preview with the CLI first. A refusal
  returns `isError: true` and the receipt text.
- `rheo_inspect_img { path, question?, panels?, region?, roles?, root? }` — the
  same local image assessment (`assess`/`inspect`), as a shortcut; `region` is
  one `x1,y1,x2,y2` focus box and `roles` labels the two panels left to right.
- `rheo_demo { dir }` — the six acts over a pinned repo.

The MCP is a thin transport over the same CLI. Do not invent a second
workflow for it: one tool call is one `heal` with `--write`.

After a rebuild, `scripts/restart-mcp.sh [--build]` stops the running
`rheo mcp serve` children for the configured binary, reconnects the OpenCode
`rheo` server through its API, and restarts the HTTP service if it was running.
Set `RHEO_BIN` when the OpenCode config points at a different binary. A session
that cached its tool list before the reconnect may need a fresh session to see
a newly added tool.

### Image assessment (advisory)

`rheo ask "assess shot.png"` (or `inspect`, or the source-first
`rheo ask shot.png "Analyze this frame for clipping." --panels 2`) runs a local vision
model once per image and prints an overall impression, the objects and regions
it sees, and any oddities. It is an **advisory observation, not attested
reasoning**; the pixel boxes are model estimates and can exceed the frame.
JPG/JPEG and PNG only.

A question with an image source is the **focus** of the assessment: it is
prepended to the canned prompt ("The reviewer asks: …") and the model is told
to address it inside the three sections, without repeating the summary.
`assess <path> for clipping` works too. MCP `rheo_ask { source, question, panels?, region?, roles?, root }`
is the focused form; `rheo_inspect_img { path, question?, panels?, region?, roles?, root }` is the
shortcut — no question is the default overall/objects/oddities review, a
question focuses it, `panels: 2` splits a contact sheet into two columns,
`roles` labels the two panels left to right, and `region` (`x1,y1,x2,y2`)
scopes the focus to one box.

**Method.** A shared `llama-server` on `127.0.0.1:8936` (override with
`RHEO_VISION_PORT`) with Gemma-4-12B, its projector, and the matching MTP draft
head. The first image request starts it; later requests reuse the same process.
A detached reaper tracks `active/<pid>` request leases and
`sessions/<mcp-pid>` session leases, prunes dead PIDs, and stops the server
after `RHEO_VISION_IDLE_SECS` (default 120) with no request. When an MCP server
dies, its session lease is dead and the reaper stops the server; a CLI-only
server has no session lease and stays for the idle window. The fixed port is
what lets separate CLI and MCP processes share it.

The server decodes with the draft head (`--spec-type draft-mtp
--spec-draft-n-max 2`), reuses the KV cache (`--cache-reuse 256`), and uses one
slot (`--parallel 1`), so the whole 16384 context is available to one image.
The draft is a verification aid: the target model still decides every token.

The model is asked, in order, for:

1. the overall kind of image, setting, composition, and visual impression;
2. every distinct object, person, creature, text block, UI element, or region,
   with an approximate `[x1, y1, x2, y2]`;
3. oddities — artifacts, broken layout, clipping, missing or duplicated
   elements, inconsistent lighting, corrupted text, aliasing, impossible
   geometry, watermarks; `clean` if none.

Output is capped at 1024 tokens, temperature 0.1, GPU offload when available.
Every box is checked against the frame: an impossible coordinate is reported as
`box check: N of M boxes out of frame`, not silently trusted. When the question
names defects, the model is asked to finish with a `FOCUS CHECK` line per item
(present / not visible / uncertain).

For a contact sheet, `--panels 2` (or MCP `panels: 2`) splits the image into
two equal columns; that is the supported experimental form, and higher counts
refuse by name. `--roles a,b` (MCP `roles`) names the two panels left to right,
so a photo and a render tile are not read as one kind. For a 4x2 contact sheet,
review single frames: a two-panel strip of a mixed sheet can still conflate the
kinds. `--region x1,y1,x2,y2`
(MCP `region`) scopes the focus to one pixel box; defects outside it are marked
`outside the region`. Panels and a region refuse together. No file is written
and the engine's answer path is untouched.

**Requires.** `llama-server` (llama.cpp), the Gemma-4-12B model + projector, and
(optionally) the MTP draft head. The one-shot fallback needs
`llama-mtmd-cli`. Defaults:

```text
/mnt/storage/models/llama.cpp/gemma4/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf
/mnt/storage/models/llama.cpp/gemma4/mmproj-BF16.gguf
/mnt/storage/models/llama.cpp/gemma4/mtp-gemma-4-12B-it.gguf
```

These are the author's machine defaults. Override them with
`RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, and `RHEO_VISION_BIN`; the
defaults are not part of the engine contract.

Without the draft file the server still works; it only loses the speculative
speedup. If a required piece is missing, the command names it and the override;
it never falls back to prose:

```text
rheo: the shared vision server needs `llama-server` (install llama.cpp; or set
  RHEO_VISION_SERVER_BIN, RHEO_VISION_URL, or RHEO_VISION_SERVER=0 for the
  one-shot CLI)
```

| Override | What it sets |
|---|---|
| `RHEO_VISION_URL` | External `llama-server`; disables management |
| `RHEO_VISION_PORT` | Shared port (default 8936) |
| `RHEO_VISION_IDLE_SECS` | Idle shutdown (default 120) |
| `RHEO_VISION_SERVER_BIN` | `llama-server` path |
| `RHEO_VISION_MODEL` | Gemma-4-12B GGUF |
| `RHEO_VISION_MMPROJ` | Multimodal projector GGUF |
| `RHEO_VISION_DRAFT` | MTP draft head (default path; `off` disables) |
| `RHEO_VISION_BIN` | `llama-mtmd-cli` fallback path |
| `RHEO_VISION_SERVER=0` | Use the one-shot `llama-mtmd-cli` |
| `RHEO_VISION_TIMEOUT` | Seconds (default 180) |
| `RHEO_VISION_DIR` | Cache and lease directory |

`--root` resolves a relative image path. MCP exposes the same tool as
`rheo_inspect_img { path, question?, panels?, region?, roles?, root? }`. Measured: first request
**5.9–7.9 s** cold, second **3.4–3.7 s** on the same server; the 4-panel One
Wave sheet **22.1 s** (was 44.1 s without the draft). Speculative decoding
lifts generation from **62 to 121 tokens/s**; `RHEO_VISION_IDLE_SECS=5` stopped
the server after the window; killing the MCP session stopped it through the
session lease.

### The service (optional)

An attached document is a session source: a later discourse question reuses it
when the graph answers from it, a named turn always can, and a stale upload is
not pulled into an unrelated question. The full message history is the context:
a resent attachment is re-extracted, and soft facts are re-derived from every
user turn. With no `user`/`session_id`, the service derives a stable session
fingerprint from the first user message; the session file stores documents
only.

**The service is loopback-only.** The auto namespace (first user message plus
system message) prevents accidental cross-chat mixing; `user`/`session_id` are
explicit overrides. It is not authentication: a malicious client can set the
fields or derive the fingerprint, and the `default` session is shared. For the
intended single-user loopback service that is enough; add authentication and
server-issued sessions only if you expose the port to untrusted users.

A JSON-mode request (`response_format: {"type":"json_object"}`) returns a
discourse answer as `{status, kind, answer, cites}`.

```bash
rheo serve start --bind 127.0.0.1:8787 --root . --reader book
rheo serve status
rheo serve stop
```

### Rule of thumb

One change, one gate, one receipt. Use `report` to choose, `receipt --assess`
to check a claim, `heal` to write, and `receipt --diff` to review. A refusal is
an answer: it names the missing citation, the failing test, or the frozen path.
A proposal has an ID, both citations, its oracle, and a diff; apply it with
`accept N` in the prompt or `--yes`. A cut write needs `--suite=<cmd>`; a
preview is free.

## Philosophy, in five statements

1. **A fact is a distinction.** Repetition is not truth: a claim attested five
   hundred times is one atom with five hundred spans.
2. **Identity is provenance, not type.** The engine branches on schema,
   relation, interval, and tier — never on an entity's name, a file's language,
   or a document's genre.
3. **Observation never upgrades.** `Observed`, `Inferred`, `Predicted`,
   `Hypothesized`, `Hypothetical`. A misparse is still `Observed`; the guarantee
   is attribution and a checkable proof, not correct English understanding.
4. **`Unknown` is an answer.** A well-formed question the ledger cannot settle
   abstains with a hint at what it does hold — never a zero, never a guess.
5. **Every cut and every rewrite carries a witness.** Prose re-extracts the
   ledger and demands zero diff; code demands a green suite plus a live
   mutant-kill oracle; logic demands an unchanged closure hash and a verified
   proof.

## Inspiration

- **David Bohm's implicate and explicate order**
  ([`docs/philosophy.md`](./docs/philosophy.md)). The implicate order is a
  literal claim about enfoldment, not a metaphor: the whole is enfolded in each
  region, and explicate forms are sustained by enfoldment and unfoldment. The
  engine's complex is the generative whole; a graph is an explicate index, not
  the implicate order.
- **Commander Data.** The target is reasoning to the essential function, not
  pattern matching: state the contract, cite the support, refuse what the
  evidence cannot settle.
- **A reaction to divide-and-conquer overcomplexity.** Rheo ascends to the
  highest common law and folds scattered forms into their purest realization —
  when, and only when, a witness proves the fold.

## Read next

- [`docs/whitepaper.md`](./docs/whitepaper.md) — the LDE contract, the six acts,
  and the laws.
- [`docs/philosophy.md`](./docs/philosophy.md) — the inherited ontology.
- [`tasks.md`](./tasks.md) — the fresh six-act task list and the measured state.
- [`AGENTS.md`](./AGENTS.md) — the bootstrap cheat sheet for agents.
- [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
- [`docs/experiments/2026-12-11-six-step.md`](./docs/experiments/2026-12-11-six-step.md)
  and [`docs/experiments/2026-12-11-discourse.md`](./docs/experiments/2026-12-11-discourse.md)
  — the measured demos.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](./LICENSE-MIT),
[LICENSE-APACHE](./LICENSE-APACHE), and [THIRD_PARTY.md](./THIRD_PARTY.md).
