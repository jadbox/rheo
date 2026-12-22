# Rheo — the Language Derivation Engine (LDE)

**Attested reason over prose and code. No language model in the answer path;
a model may propose, Rheo heals and admits.**

Rheo is a CLI, stdio MCP server, and local OpenAI-compatible service that keeps
answers and writes honest. Give it a question, a document, a codebase, or a
change with a stated goal: it answers from attested spans or refuses by name,
and it admits a change only when a proof, a covering test, or a fresh oracle
agrees.

- **Code.** Reads functions against their contracts and docs, heals return/guard/
  doc mismatches, runs the crate suite, and restores on red.
- **Prose.** Rheo reads a PDF or text into claims, definitions, arguments,
  events, numbers, and a discourse graph; it compacts without changing the ledger.
- **Generated applications.** Turns a feature document or behavior prompt into
  a planned, cited program with a per-case test plan, bounded repair, and a
  replayable receipt.
- **Learning.** Learns text-free shape, domain, and form models in one
  append-only movement ledger; every projection is verified and every active
  contribution is causal or marked advisory.
- **Answers.** Every admitted claim carries a source span; a missing premise is
  `Unknown` or a named refusal, never a guess. The local OpenAI service asks
  for a document when it has no attested passage.
- **V3.** Order-guided generation (`order_contract` + replay), cross-IR
  prose↔code questions, natural order questions, multi-book evidence aspects,
  outcome re-enfoldment, one compound movement transaction, and bounded codegen
  with request-fidelity refusals and acceptance-backed test plans. See
  [`tasks.md`](./tasks.md#v3--connector-application-and-output-witness) and
  [`docs/decisions/0226-order-of-orders.md`](./docs/decisions/0226-order-of-orders.md).

> One complex, two projections, one order, one ledger.
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled;
> unknown abstains.

This repository is `rheo-lde`; the project is **Rheo**; the category is **LDE**.

**Start here:** [Quick start](#quick-start) ·
[Practical guide](#practical-guide) · [For agents](#for-agents) ·
[What is proved today](#what-is-proved-today) ·
[What it refuses](#what-it-refuses)

**Contents:** [Practical guide](#practical-guide) ·
[What an LDE is](#what-an-lde-is) ·
[What Rheo uniquely does](#what-rheo-uniquely-does) ·
[Two hemispheres](#two-hemispheres-one-agent) ·
[The six acts](#the-six-acts) · [The one complex](#the-one-complex) ·
[Philosophy](#philosophy-in-six-statements) · [Read next](#read-next)

---

## Quick start

The fastest path is: build once, check the environment, run the bundled demo,
then use the surface that matches your task. `book.pdf` below is a placeholder
for a PDF/text file you have; `examples/demo` is self-contained.

### 1. Build, check, and run the demo

```bash
cargo build --release
# or: cargo install --path crates/rheo-cli   (installs `rheo` on PATH)

# Lexicons (WordNet/VerbNet), optional tools, and local setup.
./target/release/rheo doctor --fix

# One command, six acts, on a scratch copy of a bundled crate (writes the copy).
scratch="$(mktemp -d)/demo"; cp -r examples/demo "$scratch"
./target/release/rheo demo "$scratch"
```

`rheo demo` must end with `acts: 6/6` and `unsupported: 0`. Exit codes are
stable across commands: `0` proven/valid, `1` unknown or refused, `2`
contradiction, `3` error.

### 2. Ask a cited question

```bash
# A document you have; replace book.pdf with your file.
./target/release/rheo ask book.pdf "who was possessed?"
./target/release/rheo ask book.pdf "how many summarize events"
./target/release/rheo ask book.pdf --overview

# A narrow observed host fact (no model, no library).
./target/release/rheo ask "what is my current operating system?"

# Exact arithmetic, linear algebra, logic, and seeded probability.
./target/release/rheo ask "What is 12% of 80?"
./target/release/rheo ask "Solve the system: x + y = 5, x - y = 1. What is x?"
./target/release/rheo ask "Socrates is a man. Every man is a mortal. Does it follow that Socrates is a mortal?"
./target/release/rheo ask "2d6: sum 7"

# Add documents once, then ask the library.
./target/release/rheo add book.pdf
./target/release/rheo ask books "does any of the books mention gold?"
./target/release/rheo ask --reader books "what is a closure in Rust?"
```

Use `--json` when another program consumes the answer. Prose, code, and
library answers carry `status`, `reason`, `reason_code`, `next`, and `rows`
(plus `source`/`target`/`model_id` when applicable); exact math and host-fact
answers use typed fields such as `exact`, `answer`, and `basis`. A refused or
unknown answer is still structured and names the missing input or next step.

Truth-value questions shaped `true, false, or uncertain: <statement>` answer
from the supplied premises only. Propositional claim/factive frames use exact
SAT; quantified and relational arguments use a bounded first-order engine
(unary and binary local predicates, active/passive voice projection, tableau
plus finite-model/CNF fallback) with source spans and `model_terms` for
`UNCERTAIN`. Alternative
readings are evaluated separately and disagreement refuses by name
(`first_order_ambiguous_reading`); unsupported forms, inconsistent premises,
and bounds refuse as `first_order_out_of_fragment`,
`first_order_inconsistent_premises`, or `first_order_tableau_bound`. A
quantified sentence is never answered as an opaque atom.

### 3. Review, change, and verify code

```bash
# Read-only code review.
./target/release/rheo ask "report ./"
./target/release/rheo ask "explain separator_key in crates/rheo-reason/src/synth_body.rs"
./target/release/rheo ask "audit crates/rheo-read/src"
./target/release/rheo ask "check crates/rheo-reason/src/synth_body.rs:separator_key"

# Certified folds/dead cuts, preview then gate: git must be clean.
./target/release/rheo optimize crates/rheo-reason/src/optimize.rs
./target/release/rheo optimize crates/rheo-reason/src/optimize.rs --write
./target/release/rheo optimize .                 # directory preview

# Whole-file or multi-file change with one ChangePlan gate.
./target/release/rheo heal src/lib.rs --from new.rs --goal "returns the sum of values"
./target/release/rheo heal src/lib.rs --from new.rs --goal "returns the sum of values" --write
./target/release/rheo heal --diff change.patch --goal "returns the sum of values" --write
./target/release/rheo heal --diff change.patch --test "cargo test --features v7" --write

# Read-only checks before commit / in CI.
./target/release/rheo heal --diff change.patch --check
./target/release/rheo gate
./scripts/gate-ci.sh --test "cargo test -q"
```

A write is preview unless `--write` is present (or `write: true` on MCP). The
gate runs the covering test, keeps the test while reverting production for the
red-before, restores on red, and leaves a receipt under `.rheo/plans/`.

### 4. Generate bounded code and run a compound movement

```bash
# Feature document or explicit Feature:/Inputs:/Outputs:/Acceptance: prompt.
# Preview is the default; --write uses the same ChangePlan gate and never overwrites.
./target/release/rheo generate --review doc.md
./target/release/rheo generate doc.md --root ./feature-project --json
./target/release/rheo generate doc.md --root ./feature-project --write
./target/release/rheo generate --prompt \
  'Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: `maze` runs and the suite passes' \
  --root ./maze-project --write

# One behavior prompt -> a bounded program (fresh target directory).
./target/release/rheo ask "build a 20x20 maze with ghosts, pellets, score, and arrows into ./prompt-project"

# Compound movement: answer, write, generate, fix, verify under one transaction.
# Steps are separated by `;` or newline (max 8); any failure restores all files.
./target/release/rheo move --root . --json \
  'answer "What is 2 + 2?"; write config.json with "{\"ready\":true}"; verify "test -f config.json"'
```

### 5. Learn, serve, and inspect

```bash
# Text-free shape/domain/form models live under ./models/ (git-ignored).
./target/release/rheo train library
./target/release/rheo train crates/rheo-host
./target/release/rheo model verify
./target/release/rheo model movement

# OpenAI-compatible local service (loopback only).
./target/release/rheo serve start --bind 127.0.0.1:8787 --root .
./target/release/rheo serve status
./target/release/rheo serve stop

# Advisory image/short-video assessment (local VLM; never attested).
./target/release/rheo ask "assess shot.png"
./target/release/rheo ask "assess clip.mp4"
```

The launch gate is `scripts/release-gate.sh`: build, clippy with `-D warnings`,
the strict workspace suite, the bundled demo, and `doctor`. The strict gate
turns absence into a failure: a missing corpus, lexicon, or binary is named,
never silently green.

---

## Practical guide

### Choose the surface

| You want to... | Use | Notes |
|---|---|---|
| Ask a cited question over a file, folder, codebase, or library | `rheo ask ...` | Read-only; `--json` envelope; `--reader NAME` narrows the library; `--all` expands multi-document scope |
| Review or change code | `rheo ask "audit/explain/check ..."`, `rheo heal`, `rheo gate`, `rheo optimize` | Preview by default; `--write` runs the witness; clean git tree for code writes |
| Turn a feature spec into an app | `rheo generate ...` | Feature document or explicit `Feature:` fields; bounded backends; acceptance TestPlan/Report |
| Run several acts atomically | `rheo move --root DIR "<steps>"` | `answer/write/generate/fix/verify`; rollback restores the exact pre-plan tree |
| Let an agent call Rheo tools | `rheo mcp serve` (stdio) or `/mcp` on the service | Call `help` first; `ask` is read-only, `change` previews by default |
| Chat from an OpenAI client | `rheo serve start ...` | `/v1/chat/completions` (JSON or SSE); loopback-only, not authentication |
| Teach/retrain symbolic models | `rheo train ...`, `rheo model ...` | Text-free projections of one learning ledger; `model verify` checks consistency |
| Inspect an image or short clip | `rheo ask "assess ..."` | Advisory local VLM; temporal scan + review; never `Observed` |

### What you get back

- **Text answer:** rendered rows with spans/citations and a status.
- **JSON answer:** `rheo ask --json` returns a machine-readable envelope:
  prose/code/library answers carry `status`, `reason`, `reason_code`, `next`,
  `rows`, and when relevant `source`, `target`, and `model_id`; exact math and
  host-fact answers carry typed fields (`exact`, `answer`, `basis`).
- **Refusal/unknown:** a named reason and `next` step, never a silent zero or a
  guessed fact. If the service knows no cited passage, it asks you to provide a
  document covering the topic.
- **Write receipt:** plan id/hash, applied files, oracle/witness, undo path,
  and receipt path under `.rheo/plans/`; `receipt --verify [--replay]` checks it.
- **Generated app report:** `FeatureSpec` review, cited changes, `TestPlan`,
  `TestReport`, write receipt, and bound limits; unsupported request claims and
  acceptance identifiers refuse before writing.

### Six common workflows

1. **Answer from a document or the library**
   ```bash
   rheo add path/to/book.pdf
   rheo ask path/to/notes.md "what is the lamp?"
   rheo ask --reader books "what is a closure in Rust?"
   rheo ask books "does any of the books mention gold?"
   ```
   If the answer is missing, add a document that covers the topic and ask again;
   a clean negative is about the searched scope, never a claim about the world.

2. **Review code, then land one gated change**
   ```bash
   rheo ask "report ./"
   rheo ask "audit src/lib.rs"
   rheo ask "check src/lib.rs:main"
   git diff > change.patch
   rheo heal --diff change.patch --check
   rheo heal --diff change.patch --goal "returns the sum of values" --write
   rheo receipt --verify <receipt-path> --replay
   ```
   Use native writes to bootstrap new/untracked scaffolding, then commit before
   using the gated write paths. `optimize` is the separate certified fold/dead
   cut path; `heal` is corrective.

3. **Generate a bounded app from a feature spec**
   ```bash
   rheo generate --review feature.md
   rheo generate feature.md --root ./new-project --json
   rheo generate feature.md --root ./new-project --write
   ```
   The generator is form-driven and additive. Unsupported behavior (for
   example AI/opponent policy, conditional gates, HTTP storage/redirects, or
   arbitrary domains) refuses by name; an unmatched acceptance identifier also
   refuses. Check the preview before `--write`.

4. **Do several things under one rollback boundary**
   ```bash
   rheo move --root . --json \
     'write config.json with "{\"ready\":true}"; verify "test -f config.json"'
   rheo move --root . --json \
     'write notes.txt with "draft\\n"; fix "cargo test"; verify "cargo test"'
   ```
   A failure at any step restores every earlier file change and records a
   restored outcome; the applied movement receipt is written only on success.

5. **Serve a chat or MCP client**
   ```bash
   rheo serve start --bind 127.0.0.1:8787 --root .
   curl -sS http://127.0.0.1:8787/v1/chat/completions \
     -H 'Content-Type: application/json' \
     -d '{"model":"rheo","messages":[{"role":"user","content":"what is the difference between the liver and the kidney?"}]}'
   ```
   Add `--reader books` or `--reader path/to/book.txt` for a scoped prose
   reader. Without `--reader`, the service searches every readable text
   resource in the global library; attached prose stays a resource report.
   Unknown chat answers include a request to provide a covering document.

6. **Ask what two forms share, or match prose to code**
   ```bash
   rheo ask "what do maze and collect have in common?"
   rheo ask "how are game loop and collect related?"
   rheo model connect maze collect
   # Cross-IR: a Rust body file against a prose mechanism sentence.
   rheo ask body.rs 'does `t` returns `2.5` when `n > 0`; otherwise `1.5`. share a form with this body?'
   ```
   Order questions resolve catalog forms by name or alias and return the highest
   connector, common core, differences, parent provenance, and uncovered
   members, or a frontier/named refusal listing candidates. Cross-IR questions
   cite `file:function` with its line or refuse with a named cause such as
   `unparsed_prose_claim`, `missing_code_body`, or `no_common_form`.

### Local state, configuration, and cleanup

- **Global library:** `$RHEO_LIBRARY_DIR` or
  `~/.config/rheo-llm/library` (plain files/symlinked folders; BM25 index is
  disposable).
- **Models:** `./models/` unless `RHEO_MODEL_DIR` is set; `learning-ledger.rheom`
  is the authoritative history, model files are verified projections.
- **Workspace state:** `.rheo/plans/` receipts, `.rheo/undo/` session backups,
  `.rheo/reports/` test reports, `.rheo/heal/` receipts; all local and safe to
  inspect before deleting. `rheo undo --root DIR` restores the latest session
  plan only when post-plan hashes still match. `rheo gc [--root DIR] [--keep N]
  [--max-age-days N] [--dry-run] [--json]` removes stale staging worktrees,
  dead temp files, and old undo/proposal/heal/plan state while keeping the
  latest `keep` backups per session and the parent-plan chain retained plan
  receipts reference. MCP startup runs a full GC and each write auto-prunes
  undo/proposal/heal backups; plan receipts stay small and are pruned at
  startup/manual GC.
- **Service state/cache:** `$XDG_STATE_HOME/rheo` or `~/.local/state/rheo`;
  `rheo serve clear` resets documents/reader cache as named.
- **Trace logs:** `~/.cache/rheo/trace/` (one JSONL event per request plus raw
  answer sidecar); diagnostic only, never an answer source. `RHEO_TRACE_LOG=0`
  disables them.
- **Tools and sandboxes:** `rheo doctor --fix` installs/checks lexicons; use
  `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` for a strict gate that turns a
  missing corpus, lexicon, or binary into a failure.

### Troubleshooting

| Symptom | Check |
|---|---|
| `missing WordNet` / no lexicons | `rheo doctor --fix` or `scripts/install-lexicons.sh`; set `RHEO_LEXICONS` |
| Library question answers `unknown` | `rheo ls` and add the covering document with `rheo add`; a clean negative names its scope |
| Write refuses `stale_snapshot`/`stale_plan` | Commit or clean the workspace, then rerun; preview first |
| Write refuses untracked/dirty file | Commit the file and use a clean tree; bootstrap scaffolding natively first |
| `check` returns no test result | `check` is round-trip/contract only; use `rheo gate`, `rheo heal --write`, or the crate suite |
| Reader timeout / service slow | Raise `RHEO_READER_TIMEOUT_SECS` for a cold index; check `rheo serve status` |
| Service accessible beyond loopback | It is loopback-only by default; add authentication before exposing it |

---

## What an LDE is

An LLM is a large language model: a statistical function from a prompt to a
likely continuation. Rheo is a **Language Derivation Engine**: a partial
function from a prompt to a checked answer over an attested complex.

```text
A(prompt) = (answer, support, status)
```

The prompt compiles to a goal; the engine observes, verifies, compacts,
summarizes, heals, or generates over the complex; `answer` is a projection, and
`support` is the spans and premises. The status is the claim's provenance:
`proved`, `supported`, `hypothetical`, or `refused`. The wire envelope has its
own status (`ok`, `unknown`, `refused`); a contradiction is a `reason_code` with
exit `2` (decision 0215).

| Dimension | LLM | LDE (Rheo) |
|---|---|---|
| **Unit** | next token | next claim / derivation |
| **Knowledge** | a parametric training distribution | attested sources, read into one complex |
| **Method** | statistical interpolation | lawful derivation and composition |
| **Proposal** | a plausible diff | a goal/change pair, healed and admitted with a witness |
| **Answer** | fluent text | text + support + status |
| **Evidence** | none by construction | exact spans, proofs, certificates |
| **Uncertainty** | a confident guess | `Unknown` or a named refusal |
| **Change** | retrain or replace the model | add or retract a source; projections update |
| **Learning** | parameters | text-free forms/domains in one movement ledger |
| **Audit** | a token has no source | every claim traces to a span |
| **Failure** | confabulation | refusal |

Rheo is also not a proof solver or an NLP pipeline. A solver begins with formal
axioms already supplied; an NLP stack extracts or ranks text but has no shared
proof/change order. Rheo is the layer that observes sources into one complex,
derives lawfully, projects prose and code through one spec, learns text-free
forms with causal receipts, and gates every change by a witness. The full
comparison is in the [whitepaper §2](./docs/whitepaper.md#2-position-what-an-lde-uniquely-composes).

**An LLM can propose; Rheo heals and admits.** A proposal is a `(goal,
change)` pair. Rheo reads the goal as a `Spec` and the change as a
`Body`/`Spec`; admission requires the same operation and no contradiction with
the complex. A mismatch is a two-citation finding, not a pass.

## What Rheo uniquely does

### Cited answers, or a named refusal

Every claim carries a span, a tier, and a proof or receipt. There is no model
in the answer path. Missing premises are `Unknown`; malformed prompts are
`Refused`; a contradiction cites both sides. The same envelope is shared by
CLI, MCP, and the OpenAI service.

### One representation for prose and code

A claim, an effect, a contract, a span, and a fold are the same object.
`CoreIR` lowers bodies to eight primitives (`Atom`, `App`, `Let`, `Branch`,
`Fold`, `Loop`, `Seq`, `Law`); `Spec::key()` is ordered effects without spans;
a prose claim and a code body are one operation when their keys are equal. The
paired fixture table gates prose → spec → code and code → contract → prose.

### Order, active information, and movement

- **One order law.** Forms, terms, prose specs, and code bodies lower to one
  distinction grid. `rheo ask "what do maze and collect have in common?"`,
  `rheo model connect`, and MCP `rheo_connect` return the highest connector,
  common core, differences, parents, and uncovered members, or a frontier or
  named refusal. Cross-IR `rheo ask` compares a prose claim with a Rust body
  and cites `file:function`.
- **Active information.** A connector is causal only when applying it changes
  emitted work: a generated plan and replayable `order_contract`, the real
  answer envelope, or the real `TestReport` digest. An unchanged or
  inapplicable connector is advisory and says so. Higher-order connectors join
  same-level forms up to a named cap; feedback retracts their dependents.
- **One compound movement.** `rheo move` and MCP `move` run up to eight typed
  steps (`answer`, `write`, `generate`, `fix`, `verify`) under one workspace
  snapshot and outcome chain. Any failure restores the pre-plan bytes exactly;
  replay on an unchanged workspace is idempotent, and a changed workspace
  refuses `stale_plan`.

### Proof-carrying compaction and certified rewrites

Compaction is not summarization. A cut is legal only when the re-read
claim/event/number ledger is unchanged, or when a checked derivation retains
its premises; `.rheom` and cut certificates replay offline. A rewrite is an
e-graph proof, a CEGIS certificate, a compiled differential, a covering test,
and a red-before digest. A surviving seeded mutant is `Unknown`, never `Live`.

### Discourse, direct clause frames, and exact complex prompts

- **Discourse graph.** `define`, `compare`, `why`, `example`, and retrieval
  cite exact spans or refuse. Quoted speech is attributed; a cross-page action
  is a revision; a contradiction needs a shared proposition and two citations.
- **Direct questions.** Ordinary wh/auxiliary questions are answered from typed
  clause frames over a declared frame pack, with named missing slots or
  attested kinds/properties; out-of-shape prompts fall through or refuse.
- **Exact complex prompts.** Rational linear algebra, linear word problems,
  deductive logic, ordering, and finite knights/knaves riddles run as exact
  prompt semantics with clause citations, not library guesses. CLI, MCP, and
  the service share the same projection.

### Learning as active information, not a corpus compression

`rheo train` learns a text-free shape model and a typed domain model in ignored
`./models/`. A shape is a canonical scheme, typed slots, normalized effect or
discourse pattern, provenance locator, and `Inferred` tier; no source prose,
verbatim definitions, or code bodies are stored. Domain candidates must compile
through `DomainPack`, carry a non-generic anchored theory, and pass a held-out
derivation gate; prose-only books quarantine as text-free lexicons rather than
becoming active domains.

The newer architecture unifies learning as a **holomovement**:

- **One append-only learning ledger.** Observations, proposals, judgments,
  conflicts, exchanges, ablations, retractions, feedback, query participation,
  and enfolded distinctions live in `learning-ledger.rheom`. Shape, domain,
  structural, guide, and form-catalog views are verified projections of that
  movement; one `CompiledModelSnapshot` carries one snapshot digest and one
  holomovement digest. A snapshot can reconstruct its layers from ledger
  projections; a stale or disagreeing projection refuses.
- **Enfold and unfold.** `rheo model unfold <form|key> --surface NAME` projects
  one canonical form key to prose, code, plan, test, answer, game loop, CLI
  pipeline, HTTP route, or storage flow. Re-enfolding returns the same key,
  spans, relations, scope, body, and counterexamples. `model enfold` attaches a
  cited source span.
- **Higher forms and two-way feedback.** Anti-unification derives higher forms
  across domains and must reconstruct both parents. Lower verified outcomes
  (failed tests, contradictions, counterexamples) feed back to revise or retract
  the governing form or domain insight through the same tiered ledger.
- **Active-information receipts.** A `ProgramPlan` and `GeneratedProgram` link
  every emitted template, function, test, and answer artifact to the premise
  that guided it. A learned form that changes a plan/template/layout/code/test
  digest is causal; an unmatched citation is demoted to advisory. Participation
  names active forms, latent eligible forms with missing requirements,
  conflicts, and falsifiers. Mirror reports name scope, omissions, assumptions,
  and revision triggers. `rheo model movement` publishes the full movement with
  denominators and a stable digest.
- **Model proposals stay bounded.** Learned forms may reorder library
  candidates only under a guarded margin and may guide plans through the
  catalog; they never supply a citation, upgrade a tier, or enter codegen
  without the ordinary proof, test, and `ChangePlan` gate. `model retract` and
  `model feedback` keep false positives in history but remove them from
  answers.

### Generated applications and the testing planner

`rheo generate` and `rheo ask "build ... into ..."` turn a feature document or
explicit behavior prompt into cited, deterministic code:

- **One application plan IR.** Board, CLI, HTTP, storage, and game backends
  share `ProgramPlan`/`PlanSurface` and a capability partial order. Learned
  templates, laws, spatial/kinetic forms, and construction forms reach non-game
  code; a learned template changes the emitted plan/code/test and is recorded
  causally, not as a comment.
- **Form concepts, not product names.** `game_loop` is the generic stateful
  turn loop; `maze`, `collect`, `chase`, `move`, `cli_pipeline`, `http_route`,
  and `storage_flow` refine it by obligations. Renaming a template or game
  keeps the same form; dropping an obligation refuses. Presentation is explicit
  input (`Graphics:`/`graphics:`); unknown graphics tokens refuse.
- **Per-case `TestPlan` and `TestReport`.** A deterministic plan names typed
  actions and assertions; one runner executes process/shell/HTTP/display
  drivers and text/file/SQLite/frame/OCR observers in isolated directories.
  Every assertion is `matched`, `mismatch`, or `refused`; missing tools refuse
  before write; OCR reuses one shared Tesseract path. Reports are written under
  `.rheo/reports/<plan_id>.json` and pinned by stable digest in the
  `change-plan/v1` receipt; `receipt --verify --replay` re-runs the plan. Every
  declared `Acceptance:` row becomes a runnable plan case; unmodeled requested
  behavior and unexposed acceptance identifiers refuse by name before write.
- **Bounded repair.** A failed pass may re-emit templates through the same
  writer and re-run, capped at three iterations (or lower via
  `RHEO_TEST_ITERATIONS`). A generated tree is a projection: edit the
  generator, never the generated file.
- **Honest families.** Authored maze/collect/chase/move game surfaces, CLI,
  HTTP, storage, and construction plans are measured; arbitrary prose-to-app
  synthesis is not. Unsupported domain nouns (for example `tower defense`) and
  missing concepts (path-following, projectile, placement) refuse by name.
  User testing and remaining limits are recorded in
  [`docs/experiments/2026-12-17-rust-game-user-testing.md`](./docs/experiments/2026-12-17-rust-game-user-testing.md).

### Change safety: one `ChangePlan`

Every mutation — `optimize`, `heal`, `generate`, structured/content writes,
typed `change`, and agent edit plans — uses one transaction. A
`ProjectSession` pins the root, policy, frozen paths, skipped directories, and
content snapshot; `WorkspaceView` caches derived reports behind that snapshot
and refuses stale reads. An `OracleSpec` declares the command/shell/postcondition
and baseline policy; `witness` captures red-before, compile behavior, output
digests, and after-images.

`ChangePlan` records a deterministic plan hash, cited rows, before/after
hashes, one `.rheo/undo` snapshot, one fresh oracle pass, restore-on-red, and a
`change-plan/v1` receipt under `.rheo/plans`. `receipt --verify` checks the
plan hash, fresh-oracle flag, witness, contract digest, and current after-images;
historical receipts verify through `parent_plan_hash` lineage; `receipt --verify
--replay` re-executes the witness. `gate --plan` accepts a verified applied plan
as its witness; `undo` restores a mixed plan byte-for-byte only when post-plan
hashes still match.

Deletion is a separate certified path: `optimize --write` deletes only
versioned-clean targets where compiler `dead_code`, zero LSP references, and the
name-scan guard agree; codegen/heal never emit `Delete`; `undo` is a session
snapshot, version control is durable recovery. API reuse is compiler-verified
through LSP before templates or refusal.

### Library, service, and surfaces

- **Library as domain.** Add plain files or folders once; CLI prose questions
  rank searchable documents and load one winner, `--reader NAME` narrows to one
  entry, `--all` is the explicit multi-document quantifier. `rheo serve` without
  `--reader` keeps the whole-library scope (decision 0134). Source titles
  matching the whole question term rank first; a trailing context qualifier
  (`closure in Rust`) scopes title-matching sources while other members remain
  in coverage as named clean negatives (decision 0225). Reader children are
  bounded by a wall-clock budget, killed/reaped on expiry, and return a named
  refusal that releases the lock.
- **One shared turn pipeline and parity gate.** Normal chat turns share one
  typed `TurnOutcome` in `rheo-host::turn`; CLI, MCP, and OpenAI service render
  the same status/reason/rows/cites. The surface-parity gate exercises plain,
  JSON-directive, soft-assertion, writing, and attachment prompts across all
  three. Explicit CLI-only operations remain named delegated boundaries.
- **Observed host facts.** The service, CLI, and MCP answer narrow local
  environment intents (OS/kernel/arch, cwd, hostname, user, home, shell, CPU,
  memory, local date/time) from observed host state, not from the library.
- **One verified snapshot.** Shape, domain, structural, guide, ledger
  projections, and form admissions compile into one verified snapshot digest;
  answers and receipts pin it, and a changed layer invalidates the cache or
  refuses. Reads of `model_snapshot` in service completions verify the snapshot.
- **Trace logs.** One JSONL event per request carries full params, output
  sample, character count, error, time, and a plain-text raw-answer sidecar;
  logs are diagnostic, never answer authority.

### Media assessment (advisory)

Images and short videos can be assessed by a local vision model. For a still
image, the default path runs the `DESCRIPTION` and `REVIEW` passes (two calls);
`RHEO_VISION_COMBINE=1` opts into one combined call. For video and still review, a deterministic temporal scan runs
before the model: it decodes native frames, scores persistent unstable regions
and localized transition spikes, and passes the telemetry to the review
prompt. Description prompts ask for a sketchable scene paragraph plus
objects/vibe; review prompts require a direct answer, visible evidence,
critical checks for patterned surfaces and geometry, and the requested
`VERDICT:` label (or `Unknown` for source fidelity without a reference). Two
global inspection slots bound llama.cpp calls across processes. OpenAI
`/v1/chat/completions` accepts images attached to `messages[].content` as
`image_url`/`input_image` base64 data URLs, `image` source blocks, or
`file`/`input_file` image parts; the service saves them under `uploads/`,
inherits them for follow-ups, and routes them to the same advisory combined
review. Remote image URLs are refused rather than fetched. One frame per
request is accepted by the chat attachment path; a tiled composite refuses
unless an explicit panel grid (at most 4 panels) is selected through CLI/MCP.
This is advisory observation, never attested reasoning.

## Two hemispheres, one agent

The division is pattern vs. derivation, not model vs. engine.

- **The LLM is the right brain.** Broad, fluent, associative; it proposes the
  body, diff, or paragraph on the explicate surface.
- **Rheo is the left brain.** Exact, structural, accountable; it reads the
  goal, checks the change, heals the mismatch, and admits only the lawful form.

Neither is the whole agent. An LLM without Rheo is a confident draft with no
witness; Rheo without the LLM is a gate with nothing to admit. Together:
**propose, heal, admit.** In learning, the same relation is the **movement**:
source distinctions are enfolded into forms, forms unfold across surfaces,
active contributions change code/plans/tests, and verified feedback revises
the forms or retracts them.

The LDE is not better at everything. It is better where a wrong answer is
expensive and a cited refusal is useful. It predicts the derivation, not the
token; its reach is its laws, not a training corpus.

## The six acts

One engine, six acts, one contract: every claim a span, every inference
labelled, every act a witness, every unanswered question a named refusal.

| Act | The question | The witness | Example |
|---|---|---|---|
| **Observe** | What does the source say? | Every clause has a span; unparsed input is kept. | `rheo ask book.pdf "who was possessed?"` |
| **Verify** | Is it consistent and supported? | A two-citation receipt, a checked proof, a green oracle, a matched test case. | `rheo ask "check src/lib.rs:fn"` |
| **Compact** | What is the smallest set of distinctions? | A re-read ledger diff of zero, or the suite and the oracle. | `rheo ask "simplify src/lib.rs"` |
| **Summarize** | What is the essential form? | Exact spans; a labelled lossy projection, not the invariance witness. | `rheo ask book.pdf --overview` |
| **Heal** | What is the minimal repair? | The covering test red before, green after; restore on red. | `rheo-lint --fix .` |
| **Generate** | What body realizes the spec? | A cited `FeatureSpec`, `ProgramPlan`, active-information graph, `TestPlan`/`TestReport`, and the project suite. | `rheo generate doc.md --write` |

`rheo demo <DIR>` runs all six through the shipped binary; each line cites, and
`acts: 6/6` with `unsupported: 0` is the gate.

The acts are not a pipeline: one complex, many projections. **Observe** is the
reader, frames, and census; **Verify** is contract, consistency, certificate,
reference, and test checks; **Compact** is the cut; **Summarize** is the
labelled reading render and cited essence; **Heal** is red→green repair;
**Generate** is `Spec`/form → body/route/sentence/plan/test, proved by the same
key and oracle.

## The discourse graph

A text's own relations answer with exact cites, or refuse:

```bash
rheo-discourse docs/philosophy.md \
  "How does the implicate order differ from the explicate order?"
```

`define`, `compare`, `why`, `example`, and retrieval. A comparison is the
minimal contrast naming both sides; retrieval prefers a definition or contrast;
a why-question matches the argument's conclusion by the span-free `Spec` key.
Every quote is a span; an unanswered question is a refusal.

The OpenAI service answers the same over an attached text. Attached code uses
the declaration line for `explain`/`describe`/`audit` and `check lib.rs:fn`;
`report <dir>` returns the cut ledger; a library term comparison returns the
cited JSON envelope. An `update function ...` chat turn is read-only unless
`... and overwrite` applies it through the suite.

## The one complex

Prose and code share one contract IR. `CoreIR` lowers every body to eight
primitives — `Atom`, `App`, `Let`, `Branch`, `Fold`, `Loop`, `Seq`, `Law` — so
a prose mechanism and a code body can be the same operation. `Spec`, `Effect`,
and `Span` carry the claim, its effects, and its source; `Spec::key()` is the
ordered effects without the span, and the sentence is provenance.

The same key crosses domains: a real map+reduce and an authored claim; the
exclusive `filter_map` and an authored claim; a real guard and a state claim; a
conditional value and a guard-return; the lint's route spec and its SQL body. A
composed route spec (`kind: composed`) synthesizes one SQL statement and one
witness. A new unpaired operation fails the gate.

The guarantees:

- **Exact finite closure** — function-free Datalog with a least fixpoint:
  decidable, reproducible, order-independent. The materialized closure is the
  table; it is the query path.
- **Provenance per derivation** — every answer points at a rule, premise, and
  span.
- **A checked certificate** — `.rheom` carries the closure and hashes; `check`
  verifies every step, tier, interval, and root without re-running it.
- **State as an interval** — change is not contradiction; `--as-of` decides.
- **`Unknown` is an answer** — a well-formed question the ledger cannot settle
  abstains with the missing link, never a zero or a guess.
- **Every cut and rewrite carries a witness** — prose re-extracts the ledger and
  demands zero diff; code demands a green suite plus a live oracle; logic
  demands an unchanged closure hash and a verified proof.

Architecture in one line: `rheo-core` owns pure laws; `rheo-reason` owns the
complex, forms, and proofs; `rheo-host` owns host I/O, snapshots, learning, and
witnesses; `rheo-read`/`rheo-read-plugins` own prose observation; `rheo-code`
and language adapters own code reading and construction; `rheo-library`,
`rheo-effect`, `rheo-tool`, `rheo-serve`, and `rheo-cli` own the boundary. The
full store authority map is in
[`docs/architecture-stores.md`](./docs/architecture-stores.md).

## What is proved today

The current task list and measurements are in [`tasks.md`](./tasks.md); the
design laws are in [`docs/whitepaper.md`](./docs/whitepaper.md); the archive of
the last two days is under [`docs/archive/`](./docs/archive/).

**Code, change, and receipts.**

- Surface classes: two-citation `contradicted`, `duplicate`, and `inert`
  receipts; `rheo-lint --routes` prints them. A public verb whose body is a read
  is `contradicted`; a local sum is coherent.
- Six-step: one Rust project ran observe, verify, compact, summarize, heal
  (red 7 vs 6 → fold), and generate (`count_values` + test, suite green). The
  same fixture took a 49.0% duplicate+dead cut with a replayed certificate.
- Cut: cockpit `qoder_native_profile.rs`, 227 lines, 100%, 6 compiler dead
  items, suite green before and after. `report` prints removed/retained spans,
  the covering-test oracle, the suite, lines/chars removed; prose adds the cut
  sentence/page, retained first page, zero-diff oracle, and characters removed.
- Verify/heal: the LSP reference oracle returns `Live`/`Dead`/`Unknown`; `check
  cut` replays a recorded cut without re-running it; `repair/v1` records the
  red/green/edit digests, frozen covering test, and undo. Real red→green repairs
  include glow, miniflux `parseItemIDsFromRequest`, and the `clifford` `# Safety`
  docs.
- Generate: quantifier, `first`, `group_by`, `dedup`, and composite
  filter+map+sum requests write the body and a derived covering test; the
  applied crate is green. The testing planner adds per-case `TestPlan`/
  `TestReport` for authored surfaces:
  - SQLite KV CLI: 4/4 matched, with every declared command covered and
    `receipt --verify --replay` verified.
  - HTTP/display drivers: start-service + HTTP assertions and Xvfb/display/
    xdotool/OCR cases, including mutant rejection.
  - Pacman dogfood: 3/3 matched with generic `maze` form assertions and input
    families, `iterations: 1/3` after a bounded repair; a snake build gets
    `game_loop`.
  - Game user testing: chase/collect/snake/tetris/breakout/full-role maze
    prompts build, test, and match their plans; `tower defense`, unsupported
    domain nouns, and missing law concepts refuse by name. Learned forms change
    layout/kinetic/template/test output causally; remaining limits (ranked
    fallback across learned forms, test-plan depth outside formed families) are
    recorded in the experiment.
- Certified dead-code compaction and LSP-backed API reuse are gated as
  described above; missing-concept library lookup attaches cited advisory
  passages to named gaps and never admits them as code.

**Learning and active information.**

- **29-source library training** with `shape-extractor/v11`: 163
  `document_form` shapes (33 multi-source, 273 source-skeleton observations,
  143 = 52.4% repeated across at least one other source), 409 total shapes, 625
  relations, 29/29 sources contributing, 0 refused, 0 source prose leaked.
  Block roles include paragraph 88, procedure 87, list 69, code 57, note 54,
  example 47, definition 39, claim 36, table 36, proof 23, constraint 23,
  reference 6. Canonical single-block forms are 10/11 multi-source (98.5%
  cross-source covered); supported top forms include `doc_procedure` (10
  sources), `doc_code` (7), `doc_constraint` (5), `doc_table` (4).
- **Domain model**: 13 domains, 61 candidates, 1319 terms, 273 fingerprints;
  domain and shape links verify; no domain admission gate was loosened by
  learning. `model verify` passes and the model contains no source text.
- **Holomovement**: one learning ledger, one snapshot/holomovement digest;
  train and second-train replay; ledger-only reconstruction; enfold/unfold
  round-trip across all nine projection surfaces; active-information graph;
  higher forms reconstruct both parents; two-way feedback retracts dependents;
  participation/latent query records; mirror reports; movement report with
  declared/active denominators. CLI tests cover unfurl, feedback, JSON
  receipt, and replay.
- **Usefulness is explicit**: shape/domain projections guide retrieval and plans
  under guarded margins; learned constraints/laws contribute causal plan
  components and generated law-replay tests; model-only answers are `Inferred`
  with source digests; verbatim quotes refuse `no_licensed_source`.

**Prose, discourse, and exact prompts.**

- The discourse graph answers `define`, `compare`, `why`, `example`, and
  retrieval with exact cites or refuses. Ordinary clause-frame questions,
  declared frame packs, temporal frames, cross-document contradictions, and
  surface parity are covered by the reader, CLI, MCP, and service gates.
- Complex questions: the 51-row linear-algebra, word-problem, deduction,
  ordering, and knights/knaves corpus passes through CLI JSON and MCP; the
  service answers representative turns and preserves prompt clauses from soft
  facts.
- The lossless span cut is 8.90% (safe causes) / 8.18% mean (40 docs), with a
  17.37% aggressive bound; the candidate class is kept, so ≥40% lossless is
  refused. The 60.2% reading condensation is labelled lossy.
- Whole-library service reader: `what is Rust?` now cites the Rust book's
  definition first (~4s warm), `what is closure in Rust?` cites Rust book p357
  as a definition (~1s), and `what is the capital of France?` returns honest
  `Unknown` (~2s). A 12-question general set measured 10/12 expected source or
  honest refusal (mean 2.9s, median 2.4s, p95 5.3s including first cold model
  snapshot); remaining weak cases (`prime number` homonym, `operating system`
  broad passage) are `U4` in `tasks.md`.

**Service, adapters, and media.**

- The OpenAI service returns the discourse answer as text or
  `{status, kind, answer, cites}`; attached code `explain`/`audit`/`check` and
  codegen preview/apply run through the same gate; a failing suite restores.
  Local environment facts answer from host state (~0.02s warm); normal turns
  share one pipeline across CLI/MCP/service; model snapshot caching reports
  ~0.02s warm vs ~2.8s cold and still invalidates on model edits.
- WGSL is read-only: `dzog3d/rheo-dzog-render/src` is 14 files / 261 functions /
  0 refused; `audit` checks helpers, depth, dynamic indexing, arrays, texture
  samples, struct copies, and `array<T, N>` limits; `check` runs that static
  review with an explicit non-round-trip scope, while rewrites still refuse
  (`WGSL reads`).
- Media: deterministic temporal scan caught floor popping/reshuffling and
  localized spikes in a 2.00s 24-frame clip (and 4/4 injected still glitches);
  explicit critical review prompts returned `VERDICT: critical defects present`
  while clean controls stayed clean. Scene inventories matched 43/43 visible
  elements on five sourced screenshots; two global inspection slots bound
  concurrent llama.cpp calls across processes.

**Focus.** Human language + Rust are active; TypeScript and Go adapters remain
in the tree but are on hold. Open acts named in `tasks.md`: general prose
definition precision (`U4`), ranked fallback across learned structural forms,
deeper test plans outside formed families, and broader corpus/runtime
coverage. They are named, not hidden.

## What it refuses

The fragment is exact and the boundaries are measured. A claim that crosses
one is refused by name, never smoothed over.

- **Natural prose does not state its closure.** The derived core over *The
  Undivided Universe* is **0%**: the book states **542 argument forms** and
  **18 demonstrative conclusions**, and its proposed "general order" derives a
  **hypothetical** property, never a stated class chain. An authored closed
  taxonomy is the positive control (`claim-combined.md`, **41.9%**). A text
  that asserts premises without a conclusion derives nothing. That is the
  result, not a bug.
- **A code core is a contract/mechanism summary, not a 25–50% rewrite.** The
  code core is **93.7%** (contract plus essential mechanism per function); a
  feature-level cut on canonical public crates is a named refusal; a peephole
  line count is not a code core.
- **A duplicate is not a contradiction.** A repeated claim is a labelled cut; a
  contradiction needs one subject, one predicate, and opposite polarity, with
  two citations. A pair with a different object is not a denial.
- **A quote is attributed, not asserted.** Quoted speech, a thought frame, and
  an example paragraph are not premises; a cross-page action is a revision, not
  a contradiction.
- **No LLM in the answer path; learning is symbolic.** A model may propose; Rheo
  heals and admits. Learned shapes/domains are text-free, `Inferred` proposals;
  a projection disagreeing with its ledger refuses; an active form without a
  causal digest or a hidden mirror omission is a failure; a write that cannot be
  checked refuses.
- **Codegen is bounded, additive, and form-driven.** `generate` requires an
  explicit `FeatureSpec`; ambiguous input clarifies; a defined feature without a
  deterministic backend is a named gap. Generated writes never delete or
  overwrite; a global-library lookup cites advisory passages only. Authored game
  surfaces, CLI, HTTP, storage, and construction families are bounded and
  measured; arbitrary game prose, unsupported domain nouns, path-following/
  projectile/placement laws without templates, and general high-level synthesis
  refuse. `heal` is the corrective gate; `optimize` is the separate
  deletion/fold path. A missing test tool or skipped assertion refuses before
  write.
- **Deletion needs a witness and a versioned clean file.** A dead-code cut is
  refused unless compiler diagnostics, zero LSP references, and the name-scan
  guard agree; whole-file cuts also need an unreferenced private `mod` and no
  `include!`, manifest, build-script, or string path. `optimize --write` refuses
  unversioned/dirty/staged/ignored/non-git content. Version control is durable
  recovery; `rheo undo` restores only when post-plan hashes still match. There
  is no dedicated deletion flag; `audit --dead-code` is a read-only alias over
  the same ledger.
- **One project session and one witness oracle.** A `ProjectSession` pins the
  canonical root, policy, frozen paths, skip list, and content snapshot; stale
  reads refuse. `WorkspaceView` caches read derivations behind that snapshot.
  Every admission gate records a declarative `OracleSpec` and a structured
  `Witness`; `receipt --verify --replay` re-executes it; `gate --plan` refuses a
  missing, failed, stale, or tampered witness.
- **One change transaction for every mutation.** Every writer emits a
  `ChangePlan` with plan hash, cited rows, before/after hashes, pre/postconditions,
  workspace snapshot, undo, fresh oracle, restore-on-red, and receipt. Deletion
  still requires versioned-clean source; preview is default.
- **API reuse is compiler-verified, not prose-guessed.** Documentation cannot
  admit a candidate; an uninstalled crate cannot be selected; a compatible
  project utility wins; missing or ambiguous LSP refuses or falls back to a
  labelled template. The compile/test gate decides acceptance.
- **A how-to question does not execute an unrelated book example.** A
  book-backed code example must match the request's artifact words; unmatched
  requests refuse instead of using the opening example; prose after a code block
  never leaks into the heredoc. Multiple books may answer one implicit-library
  how-to with cited passages, labelled passages rather than a procedure; explicit
  folder/reader/file scope stays scoped.
- **Reader scope is explicit and bounded.** The service whole-library scope is
  decision 0134, not a ranking claim; coverage reports indexed/total members; a
  clean negative is about the searched scope, not the world. A reader timeout
  kills/reaps the child and returns a named refusal; a missing tool or a
  failure cannot hang the lock or fake an answer.
- **Media is advisory, not attested.** Temporal telemetry is not a verdict;
  the model must still inspect flagged regions and state its evidence. Panel
  counts above two or malformed composites refuse. Local host environment
  answers are observed narrow facts, not library answers or general knowledge.
- **A missing input is named.** A missing lexicon is a skip (a failure under
  `RHEO_REQUIRE_INPUTS=1`); a missing LSP is `Unknown`, not `Dead`; a missing
  corpus is named, never silently green.

The full ledger is `tasks.md`; the settled choices are `docs/decisions/`.

## For agents

Rheo is read-mostly with **one mutation**. The loop is read → plan → write →
verify; every answer carries spans, every refusal names a next command, and
nothing is written without `--write` (CLI) or `change` with `write:true` (MCP).

### The CLI, by task

| Want | Command | Exit |
|---|---|---|
| What is this tree? | `rheo ask "report ./"` | 0 |
| Read/search with structural insight | `rheo read <path> [--function NAME] [--meta-only] [--batch-json JSON]`; `rheo grep <pattern> [path] [--max-total N] [--batch-json JSON]` | 0/1 |
| What does this function do? | `rheo ask "explain src/lib.rs"` | 0 |
| Does the body match its docs? | `rheo ask "check src/lib.rs:main"` | 0/2 |
| Is this goal witnessed? | `rheo receipt --assess src/lib.rs:main --goal "returns the sum"` | 0/1/2 |
| Review a patch, read-only | `rheo receipt --diff change.patch` | 0/1/2/3 |
| Apply a change | `rheo heal … --write` | 0/1/2 |
| Plan/generate a feature app | `rheo generate doc.md --root ./new-project [--write]` | 0/1 |
| Build from a behavior prompt | `rheo ask "build <prompt> into <fresh-dir>"` | 0/1/3 |
| Compound answer/edit/fix/generate/verify | `rheo move --root DIR "<steps>"` | 0/1/3 |
| Learn or inspect models | `rheo train library`; `rheo model verify\|movement\|unfold` | 0/1/3 |
| What is in this image or clip? | `rheo ask "assess shot.png"` / `"assess clip.mp4"` | 0/3 |
| Prune stale worktrees and old `.rheo` backups | `rheo gc [--dry-run]` | 0/3 |

`ask` routes read prompts: `report`, `explain`, `check`, `audit`, `simplify`,
`compact`, image, and prose. `@path` names a document target:
`rheo ask '@docs/philosophy.md How does the implicate order differ from the
explicate order?'`. Code verbs take the path directly; read prompts never write.
`check` reports round-trip fidelity (plus the documented contract for
`check <path>:<fn>`) and never runs tests; use `gate` or the crate suite for
test results. Python `check`/`explain` include docstring `Raises:` contracts,
`audit --docstring` keeps contract sections out of prose claims, and
`review <doc> against <code>` accepts Python declarations. MCP writes accept
an optional `suite` command override (the derived covering command is used
when omitted); when `suite` is given, each red-before/after run over 180s
(three minutes) is cancelled and the write still lands with a stern warning
(`RHEO_MCP_SUITE_TIMEOUT_MS` overrides). CLI `heal --test CMD` is the same
optional override, with `--test-timeout-ms N` for the same cancellation route.

```bash
rheo ask "report ./"                    # guide, operations, duplicates, tests
rheo ask "explain src/lib.rs"           # one line per function
rheo ask "check src/lib.rs:main"        # body vs doc, with spans
rheo ask "audit src/room.wgsl"          # WGSL: fn names, contracts, mechanisms
rheo ask "assess shot.png"              # local vision model; advisory
rheo ask "assess clip.mp4"              # 4s max; temporal telemetry + review
```

WGSL is read-only: `audit`, `explain`, and static review `check` work; `check`
names its non-round-trip scope and reports compile-time factors/bindings;
rewrites still refuse with `WGSL reads`. `read`, `audit`, `check`, and
`optimize` also share line-cited static WGSL footgun heuristics (nested loops,
loop-calling-loop, texture/math/dynamic-local-array inside loops, high-bound
loops, large local arrays, late `discard`, derivatives in branches, and large
helper fanout; scoped to the read/checked line range when provided, labelled as
heuristics rather than a GPU benchmark). `report` also prints `tests N public ·
M untested (lexical)` as a worklist, not the LSP law.

### The one write

Two shapes, one gate.

```bash
# Whole file, proposal on stdin: nothing exists on disk before the gate.
rheo heal src/lib.rs --from - < new.rs

# Whole file, explicit goal.
rheo heal src/lib.rs --from new.rs --goal "returns the sum of values" --write

# A patch: one or more files, the changed test target.
rheo heal --diff change.patch --write

# Feature-gated code: name the suite that can see the change.
rheo heal --diff change.patch --test "cargo test --features v7" --write

# Check a working diff without writing it: the agent's pre-commit question.
rheo heal --diff change.patch --check

# The commit gate: the working diff, read-only.
rheo gate
# In CI/pre-commit, block on weak or compile-only changes.
./scripts/gate-ci.sh --test "cargo test -q"

# Compound movement: answer, write, generate, fix, verify under one transaction.
# Steps are separated by `;` or newline (max 8); any failure restores all files.
rheo move --root . --json \
  'answer "What is 2 + 2?"; write config.json with "{\"ready\":true}"; verify "test -f config.json"'

# Feature document or explicit Feature: prompt: cited, planned, tested code.
# --write applies through the same ChangePlan gate; existing targets refuse.
rheo generate --review doc.md
rheo generate doc.md --root ./new-project --json
rheo generate doc.md --root ./new-project --write
rheo ask "build a 20x20 maze with ghosts, pellets, walls, score, and arrows into ./new-project"

# Optimize a file or project: certified rewrites, preview.
rheo optimize src/lib.rs
rheo simplify src/lib.rs
rheo condense notes.md

# WGSL: static safe cuts (unreachable helpers, duplicate pure lets).
rheo optimize room.wgsl

# A prose file condenses only under the reader's invariance witness.
rheo optimize notes.md
# A shortened summary (labelled lossy; drops detail); --write saves a copy.
rheo optimize notes.md --lossy --write
# Summary is a different effect, condensed prose, read-only.
rheo summarize notes.md
rheo overview src/lib.rs
```

- **Additive codegen is not an optimizer.** `rheo generate` parses a document
  or explicit `Feature:` prompt into cited `FeatureSpec` rows, reviews them
  (`implemented | missing | broken | ambiguous`), and previews cited
  `Generate`/`Update` rows with an oracle and a `TestPlan` when the backend
  provides one. `--write` uses the same `ChangePlan` gate: safe root, before-hash,
  oracle, test report, restore on red. It never emits `Delete` and never overwrites
  an existing file; `heal` is the corrective `Update` gate and `optimize` is the
  separate deletion/fold path. An ambiguous prompt returns `clarify`; a missing
  backend is a named gap with advisory library passages. The request is checked
  against the backend's capability boundary before write: unmodeled behaviors
  (AI/opponent policies, conditional gates, HTTP storage/redirects, snake
  obstacles) and unmatched acceptance identifiers refuse by name. Every declared
  acceptance row is carried into the runnable `TestPlan`/`TestReport` and
  receipt; learned forms are optional and never fail a deterministic base plan.
- **Test reports.** A generated plan is previewed and run before write. Reports
  live under `.rheo/reports/<plan_id>.json`; `receipt --verify --replay` re-runs
  the plan and compares the stable digest. `RHEO_TEST_ITERATIONS` lowers the
  three-pass repair cap. A missing tool refuses before write.
- **Commit first.** The tree must be clean; `--base REV` writes against an older
  revision. The apply happens in a detached staging worktree under `.git`; your tree is untouched
  until the copy.
- **The subject is the changed code.** Every changed function with a `///` doc
  is checked; `--goal` only narrows to the function it names. A goal naming no
  changed function is a clarify.
- **The gate** reads the doc, runs the changed test target, reverts the
  production for the red-before, and copies back only on green. It keeps a
  `.rheo/proposal/<digest>/` backup, a `restore:` line, and a receipt.
  `red: assert` is behavioral; `red: compile` on a new surface is a compile
  witness, not behavior. `--test CMD` overrides the derived command; a test
  behind a non-default feature is invisible without it. The red keeps tests
  anywhere in the file, not only a tail module. A manifest, bench, example, or
  build script is **unchecked**: `--check` returns `partial` with a digest per
  file, and `--write` refuses the mixed diff so it cannot land unjudged files.
- **Tiers.** `documented` = the doc predates the body; `self-attested` = they
  arrived together (agreement, not evidence); `proved` = the shared key;
  `finding` = a two-citation mismatch; `unread` = the suite is the only witness.
- **Scope.** An integration file runs `--test stem`; a `src` file runs
  `--lib`/`--bins`, narrowed to changed `#[test]` functions when there are
  any. A test-only diff is `coverage`, not a repair. Top-level/doc edits
  (`const`, `pub use`, script config lists, comments/docstrings) are a plain
  **content witness**: syntax/gate checks plus a green suite, receipt
  `red: none (content witness)`, no fake red-before. An existing `.py` write
  runs the changed functions' `Raises:` contract, checks an explicit goal
  against the body/docstring, runs `unittest` (with a bare pytest-style
  fallback) when test files exist, and requires red-before; a project with no
  Python test files uses the short `python3 -B -m py_compile <file>` source
  check instead of the inline test shim. A new `.py` file is syntax-gated.
  TypeScript existing whole-file and diff writes run the same red-before gate
  with `node --test`; Python also supports `rebuild`. `.sh`/`.bash` writes use
  a syntax-only `bash -n` gate (receipt `red: none (syntax)`). The diff write
  handles `.rs`/`.py`/`.ts`/`.tsx`/`.js`/`.mjs`/`.cjs`/`.md`/`.txt`/`.sh`/`.bash`;
  `.wgsl` is a content witness (static WGSL review, no behavioral red-before).
  A new file needs no working-tree snapshot; when the edited file itself is
  dirty, the gate auto-snapshots that target (`dirty-snapshot`) while refusing
  to pull unrelated dirty files in silently; pass `snapshot_files` to overlay
  those explicitly (`base` works on patches and `edits`). Diff summaries use
  git-style line deltas (Myers for large multi-hunk files), so a small edit
  in a long document reports its real delta, not whole-file churn. Diff
  restore hints use `cp -a --no-preserve=timestamps` so restored sources get
  fresh mtimes and Cargo rebuilds. MCP follow-up hints are bounded to changed
  functions and skip oversized scans.
- **Refusals write nothing.** `1` is a refusal (suite, weak red, frozen path,
  scope); `2` is a contradiction. Each names a next step; JSON carries `next`.

**Why this is not a linter.** A linter judges the new code. Rheo also judges
the test: it reverts the production change, keeps the test, and runs the suite.
The test must fail. If it still passes, the change is unwitnessed; CLI `heal`
refuses by default, while MCP `change` defaults to `red_before:optional`
(writes on a green suite with a labelled `weak_oracle` warning; set
`red_before:required` to refuse).

```text
status: refused
reason: the test passes on the reverted production (UnknownWeakOracle)
```

A green suite says “this code passes these tests.” The red-before says “these
tests would notice if this code were wrong.” For a patch you did not author,
`rheo receipt --diff change.patch` is the read-only receipt (`0` clean, `2`
finding, `1` refused, `3` stale).

### MCP

The MCP server is stdio, not the HTTP service:

```json
{"mcp":{"rheo":{"type":"local","command":["rheo","mcp","serve"]}}}
```

`ask` also solves single task requests (`replace "old" with "new" in file`,
`compare a.md and b.md`, `check path`, `what rules have you learned?`) and
`tasks.md` queues (`rheo ask tasks.md "solve next open task"` / `"solve all open
tasks"`; add `--write` to apply edits through `change` and flip `[x]`/`[~]`
from `Falsifier:` exit codes). Verified `refused -> verified` recoveries
auto-distill into session-private 1-shot rules (`k >= 2` blinded for shared
promotion) and attach `self_heal` on repeat refusals; inspect with
`rheo session rules [--party P]` or erase with `rheo session forget <party>`.

The registry advertises a compact 14-tool surface, ordered **`help`**,
**`read`**, **`grep`**, **`ask`**, **`agent_task`**, **`review`**, **`change`**,
**`write`** (alias for **`change`**), **`optimize`**, **`generate_code`**,
**`gate`**, **`undo`**, **`inspect_image`**, **`inspect_video`**. Tool names
are prefix-neutral: raw MCP lists `read`/`change`/`write`, and OpenCode's direct tool
exposure prefixes them once as `rheo_read`/`rheo_change`/`rheo_write` (no `rheo_rheo-*`). `help` takes no arguments and
returns the build git hash plus a compact operating guide (`full: true` for
this README); call it once to discover the read/grep-first workflow.
Compatibility names **`edit`**, **`summarize`**, **`move`**, **`verify`**,
**`rheo-write`**, **`rheo_write`** (legacy direct-write default), and
**`rheo-help`** remain callable by old clients but are not advertised.
`read` returns the requested content plus outline/contract/coverage insights,
hashes, next calls, and (for a focused `function` read) a cross-file `impact`
panel with source references, test mentions, and doc mentions; it supports
`sections:[...]` (multiple line ranges/functions from one `path`),
`reads:[...]` (up to 32 multi-file/section items in one call with per-file
dedup, inline per-item errors, and merged `expect_hashes`), and
`meta_only:true` (hashes, line count, outline, and insights without body bytes).
In-process `CODE_META_CACHE` reuses parsed `line_index`/`symbol_slices` only
when `(canonical_path, content_digest)` matches fresh bytes from disk. Large
range slices (>128 KB) skip whole-file `check_file_lines`/`duplicate_groups`
and compact huge (>200-line) enclosing function summaries; range errors return
swapped-line hints or the file's hash, tail lines, and `meta_only:true` tip.
Rust inline tests and nested module functions are named by module path
(`tests::name`, `mod::name`) in the outline, `function_hashes`, and `grep`.
`grep` uses ripgrep candidate-file discovery when available (bounded walker
fallback), then groups matches under one header per enclosing function or
heading with compact `mechanism: composes` lists, match-windowed `next` reads,
and compact `impacts` for up to three matched symbols. It supports
`patterns:[...]` (multiple patterns under one `path`) and `greps:[...]` (up to
16 multi-pattern/path items sharing cached file reads), and flags unflagged
0-match regex-like patterns (`a|b`) with a `regex:true` hint. Impact locations
are labelled `identifier-scan` (text identifier hits, not LSP-resolved
references).

```json
{"name":"grep","arguments":{"pattern":"accepted_from","path":"crates/rheo-host","limit":20,"max_total_matches":32}}
```

The CLI equivalent is `rheo grep accepted_from crates/rheo-host`; on the
service `/mcp` the same tool is `rheo_grep`. `grep` accepts `path`, `regex`,
`ignore_case`, `limit` (1–200 per file, default 50), `max_total_matches`
(1–300 across all files, default **32**), `context_lines` (0–3), `patterns`,
`greps`, and `root`; it returns grouped matches, symbols or headings,
insights, and `next` reads.

Write responses include one canonical `report` (`receipt` for writes,
`oracle`, `diff_summary`, `accepted`, `impact`, structured `warnings`, `tips`,
`next`) plus `follow_up` hints. Because direct clients often render only the
text part, MCP text, CLI human output, and OpenAI service text all carry the
same compact `--- rheo report ---` block (oracle command/cwd/staging, diff,
warnings, next) and `--- rheo write tips ---` inline; JSON modes keep the
`report` object, and duplicated top-level report fields and text `body` are
omitted from MCP `structuredContent`. Generic footer tips are removed. `ask`
is read-only: while coding use the typed `review` tool (`path`,
`mode: audit|explain|check|report`, optional `function` for `explain`/`check`)
or `ask` with `audit <path>`, `explain <path>[:<fn>]`, `check <path>[:<fn>]`,
and `report <dir>`; it also answers report/audit/explain/check/simplify
library and prose questions. `check` is round-trip and documented-contract only
and never runs tests (WGSL `check` is its static review with the scope named,
not a write round-trip); `change` takes a whole file (an absent `path` +
`content` creates it; `create: true` refuses an existing target), an exact
`old_string`/`new_string` replacement (`replace_all` optional), an atomic
`edits: [{path, old_string, new_string, replace_all} | {path, content, create}]`
transaction across files, or a unified patch. Multi-file edits preview, diff,
gate, and receipt as one transaction; any bad edit refuses before writing.
`.sh`/`.bash` files are syntax-gated with `bash -n`. It refuses without a
discriminating test and a tracked existing file with a clean before-image;
a new file needs no snapshot, and a dirty edited target is auto-snapshotted
(receipt labelled `dirty-snapshot`). Pass `snapshot_files` to overlay other
working files explicitly; unrelated dirty files are never pulled in silently.
`change` with `write: false` previews by default: a whole file shows
full-function diffs (visibility, docs, attributes, and tests) and planned
red-before; a patch or `edits` transaction runs the read-only gate check;
`write: true` applies through the plan. `edits[]` validates all independent
files (and subsequent misses in the same unmodified file) in one round-trip,
dirty-tree refusals print ready-to-paste `snapshot_files: [...]` JSON, and
cross-repo path refusals suggest passing `root`. Writes accept
optional `intent` metadata (echoed in output and stored in the receipt; omitted
writes record `intent: unset`) and `suggest` (default true) to append
change-anchored read-only hints after a successful code write (rewrites,
duplicate groups, contract findings, coverage) with stable ids, diffs, and
hash-guarded `expect_hashes` apply arguments; `goal` remains the checked claim.
Markdown preview/write shows the unified diff, parsed/skipped claim counts,
internal contradictions, advisory library citations, and a bounded library
comparison; markdown skips the optimize follow-up. A successful write reports
the actual undo backup directory, `restore: rheo undo --root <root>`, and the
plan receipt; `optimize` previews/applies a code fold, dead cut, or prose
condensation (`write`); `generate_code` exposes `document` or `prompt`, `root`,
and `write` for cited additive codegen; `inspect_image` assesses one image,
2-3 independent `paths`, or a single-strip grid (`panels` `1`, `2x1`, `1x2`,
`3x1`, or `1x3` + optional `roles`; max 3 panels per call, never mixed grids
like `2x2`; each image/panel is assessed independently and the caller compares
the returned descriptions), `inspect_video` assesses one short clip;
`undo` restores the latest session plan; `gate` witnesses a
working diff/patch or applied `plan`, and verifies a persisted `receipt` or
plan (`receipt`). Compatibility tool names still resolve, and `rheo-`/`rheo_`
aliases resolve to the same operations; `RHEO_BIN` remains the explicit
diagnostic override. The service `/mcp` endpoint projects the same registry
as `rheo_read`, `rheo_grep`, `rheo_ask`, `rheo_review`, `rheo_change`,
`rheo_optimize`, `rheo_gate`, `rheo_undo`, and `rheo-help`, plus legacy native
tools (`rheo_query`, `rheo_check`, `rheo_connect`, ...). Its root is fixed to
the configured workspace; per-call `root` values are ignored. Calls execute
in-process through the same typed dispatcher and return `structuredContent`
beside text. A refusal returns `isError: true` and the named reason.

#### MCP write operation (`change` / `write`)

Prefer `read`, `grep`, and `change` (or its advertised alias `write`) over
shell/Python file writes; do not
modify project files through Bash/Python heredocs, sed, or redirection. Use
`change`/`write`: preview first (`write: false` is the default) and apply with
`write: true`. `edit` (and legacy `rheo_write`) remain compatibility aliases;
`rheo_write` applies immediately when `write` is omitted. They are not
advertised.

- **Whole file**: pass `path` and `content` (the complete new file). Omit
  `base`. Use for tracked, clean files with a discriminating test; new or
  untracked scaffolding belongs in native writes before committing.
- **Symbol+hash addressed**: pass `path` and `symbol` (or `symbol:
  "path::name"`). With `content`, the symbol's declaration/body slice is
  replaced (leading doc comments/attributes are included); with `old_string`
  and `new_string`, the replacement is scoped inside that symbol. Module
  functions use their path (`tests::total_adds`, `mod::helper`); a unique bare
  name still resolves, while an ambiguous bare name lists the qualified
  candidates. Guard with `expect_hashes: {"path:function": hash}` (for
  example `{"src/lib.rs:tests::total_adds": hash}`) from `read`
  `function_hashes`. Missing symbols list available/closest names. `symbol`
  also works in `edits[]` items.
- **Incremental**: pass `path`, `old_string`, and `new_string` (or aliases
  `old`/`new`); `replace_all: true` replaces every occurrence, otherwise an
  ambiguous match refuses with the matching line numbers. Misses return a
  compact LCS line diff against the nearest matching block (`M of N lines
  match`, `-` old / `+ line:` file), and double-escaped literal `\n`/`\"`
  misses point directly to the offending `old_string` line(s). The resulting
  file byte-exact content goes through the same gate.
- **Dirty tree snapshot**: on a dirty tree pass `snapshot_files` (paths
  relative to root) to overlay those working files into the detached gate
  worktree; the response/receipt carries `tree: {state: "dirty-snapshot",
  clean: false, snapshot_files: [...]}` and the rest of the tree stays at base.
  Without `snapshot_files` the existing clean-tree refusal stands.
- **Patch**: pass unified `content` and omit `path` (optional `base`, default
  `HEAD`). One patch may touch multiple files; `snapshot_files` overlays extra
  dirty files that the patch does not touch.
- **Gate**: Rheo applies in a detached worktree (inside `.git` unless an escaping relative path dependency needs a sibling), runs the changed suite, keeps
  tests, reverts production for the red-before, and copies back only on green.
  A weak test, failing suite, doc contradiction, goal contradiction, frozen
  path, or unchecked mixed diff refuses; nothing is written. All whole-file
  gates (code, prose, structured JSON/YAML) share one plan-backed write
  transaction, backup/restore, receipt, and one `EditKind` dispatch table.
  Previews and refusals carry `oracle: {command, command_template, source,
  root, cwd, staging, env}` with the exact worktree command/cwd, and the
  `UnknownWeakOracle` refusal reports that resolution before the next step.
- **Metadata**: `goal` is the checked claim; `intent` is echoed and stored in
  the receipt (omitted = `unset`); `suggest` defaults to `true` and appends
  read-only, change-anchored, ranked hints (code rewrites, duplicates,
  contract findings, coverage, cross-file impact; doc broken links and
  unparsed claims) with `rank`/`priority`, stable ids, diffs where applicable,
  and executable `apply` tool arguments (hash-guarded for rewrites).
  `changed_units` and `checks` are returned in the receipt and
  `structuredContent`; previews include a `change_impact` panel; pass
  `expect_hashes` from a hint or receipt to refuse if the file,
  `path:function`, `path#section`, or `path:claim@line` changed; stale hashes
  refuse before writing. Derived Rust suites narrow to covering test filters
  when workspace tests name the changed function.
- **`suite` override (optional)**: replaces the derived test command for code
  writes and runs as the explicit verification oracle for prose/structured
  writes. When given, each red-before/after run over 180s (three minutes) is
  cancelled (process group killed), the write still lands, and the response
  carries: `WARNING: suite was cancelled after running for too long (180s
  timeout); the write was made to the file anyway, without suite verification.`
  in text and `report.warnings`. `RHEO_MCP_SUITE_TIMEOUT_MS` overrides the
  limit; the derived suite is uncapped. Failures under the limit still refuse
  normally.
- **Result**: `structuredContent` keeps native gate fields (`status`,
  `changed_units`, `checks`, `follow_up`, `snapshot`, `view`, `intent`) and one
  canonical `report` with `receipt`, `oracle` evidence, `diff_summary`,
  `accepted`, `impact`, structured `warnings`, `tips`, and `next` actions
  (`verify`, `undo`, `review`, `suite`); it does not duplicate the report at
  top level or copy the text `body`. Previews return the plan shape without
  writing and report planned oracle/red; writes add the receipt summary and
  backup/restore paths. `root` scopes relative paths; calls run in-process.
- **OpenAI service**: chat exposes the same gate through the shared
  `rheo_change` tool (`path`+`content` or patch, `write: true` to apply;
  default preview) and `/mcp tools/call`; the result carries the full JSON
  report.
  Harness-declared `write`/`edit` tools are honored only for explicit tool
  calls, never as a silent second write after a service-side write.

```json
{
  "name": "change",
  "arguments": {
    "path": "src/lib.rs",
    "content": "...",
    "goal": "returns the sum of values",
    "intent": "replace count with sum",
    "suite": "cargo test -p app --lib",
    "root": "/repo"
  }
}
```

After a rebuild, `scripts/restart-mcp.sh [--build]` reconnects the workspace,
`$HOME`, `~/.config/opencode`, and the `../dzog3d` sibling; add paths with
`RHEO_MCP_DIRS`. Set `RHEO_BIN` if the config points elsewhere.

### Trace logs

MCP, CLI, and the OpenAI-compatible service write one JSONL event per request
to `~/.cache/rheo/trace/trace-YYYY-MM-DD.jsonl` (UTC day). Each row records
`surface` (`mcp`, `cli`, `openai`, `serve-mcp`), `method`, full `params`, a
144-character `output_sample`, `output_chars`, `raw_answer_file` (plain-text
sidecar with the full output), `error`, and `ms`. Logging is enabled by
default; `RHEO_TRACE_LOG=0` disables it, or set `RHEO_TRACE_LOG` to a directory
to override the location. When the first event of a new UTC day is written,
earlier `trace-*.jsonl` files and `raw/` sidecars are deleted. `rheo logs tail
[PATTERN] [-f]` reads or follows today's log; `PATTERN` is a substring match
over the JSONL line.

### Image and video assessment (advisory)

`rheo ask "assess shot.png"` runs the detailed description and review passes
per still image by default and returns one advisory response with both: a
description (vivid 130-190-word sketchable scene paragraph, objects/regions
with labelled pixel boxes, visual-language/vibe) and a review (direct answer,
oddities, focus check, and the requested verdict). `RHEO_VISION_COMBINE=1`
opts into one combined call (half the calls, less detail in A/B). Boxes are
checked against the frame; legacy normalized/y-first boxes are converted to
labelled pixels before reporting. JPG/JPEG/PNG; a video is `.mp4`/`.webm` up to
**4 seconds**. The server decodes the clip at **6 fps** with 1024 image tokens
and a 32k context; the one-shot fallback samples up to four frames. A longer
clip refuses.

Before the model runs on a video or review image, a deterministic temporal scan
decodes every native frame at 160x90 RGB and checks a 4x4 grid for persistent
unstable regions and localized transition spikes; it also flags abrupt scene
changes with `ffprobe`-derived timestamps (`Abrupt scene change at X.XXs` /
JSON `temporal_scan.scene_changes`) using global frame delta, per-cell changed
fraction, local baseline, and neighbour prominence. The telemetry is included
in the prompt and output. The description prompt asks for a sketchable scene
paragraph (viewpoint/framing, focal point, depth layers, left/centre/right
anchors, light, materials, palette) and keeps pixel boxes out of that prose.
The review prompt answers the reviewer first, marks source fidelity `Unknown`
when no reference image is supplied, uses the question's verdict labels when
given, and treats patterned-surface popping, reshuffling, holes, seams, and
clipping as defects, not style. The visual-language/vibe reading is hedged and
anchored to visible cues (palette, lighting, materials, era cues). Two global
llama.cpp inspection slots bound concurrent CLI/MCP/service calls; a queued
call waits in FIFO order.

A question with an image is the focus (`assess <path> for clipping`). Pass one
image path, 2-3 independent image paths (`paths` in MCP, optional `roles`), or
one explicit single-strip grid (`--panels 2`/`2x1`, `1x2`, `3`/`3x1`, or
`1x3`, with optional `--roles` up to three names and MCP `panels`/`roles`).
**At most 3 images/panels are accepted per call, in a single horizontal or
vertical strip only (never mixed grids like `2x2`)**; 4+ or mixed grids refuse. Multiple images are each assessed with
their own call(s) (`mode: per_image`), and tiles are cropped and assessed one
panel at a time (`mode: per_panel`); each returns a labelled description, and
the caller compares the descriptions as text, never a model comparison.
Comparison and "side by side" prompts are allowed and follow the same workflow:
each image/panel is described independently with no cross-image comparison.
`--panels 1` is the single-frame default; `--region x1,y1,x2,y2` scopes one
box. A fast grid check auto-detects a tiled composite and names the exact
`panels:"COLSxROWS"` option instead of silently dropping frames. MCP exposes
`inspect_image` (stills, multi-image `paths`, tile grids) and `inspect_video`
(one short clip) separately; `inspect_media` remains a compatibility alias.

**Requires** `llama-server` (llama.cpp), the Gemma-4-12B model + projector, and
optionally the MTP draft head; the one-shot fallback needs `llama-mtmd-cli`.
Set `RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, and `RHEO_VISION_DRAFT` to the
installed assets (or `~/.config/rheo-llm/vision.env`); `RHEO_VISION_BIN` and
`RHEO_VISION_SERVER_BIN` override binaries, `RHEO_VISION_DRAFT=off` disables
the draft head, `RHEO_VISION_URL` uses an external server, `RHEO_VISION_PORT`
sets the shared port (8936), and `RHEO_VISION_SERVER=0` selects the one-shot
CLI. A missing piece names the override; it never falls back to prose.

Measured A/B on 9 stills (4 clean game-engine captures, 4 injected-defect
variants, 1 vector capture; shared llama.cpp server): default two-pass produced
7,645 words vs 6,106 combined, found all 4 injected defects (combined missed
the torn-band defect), returned `FOCUS CHECK` in 9/9 (combined 6/9), and was
faster in 8/9 pairs (combined is opt-in with `RHEO_VISION_COMBINE=1`).
A 4-panel sheet runs independent passes per tile; speculative decoding lifts
generation from 62 to 121 tokens/s. Direct video at
6 fps/1024 tokens: a 3 s clip 9.8 s, a 4 s clip 13.3 s; a 5 s clip refuses in
0.05 s. Review evidence: temporal scan caught floor popping/
reshuffling in a 2.00s clip that the generic prompt called clean; critical
prompts caught 4/4 injected still glitches and 4/4 glitched 3s clips; clean
controls stayed clean; scene inventories matched 43/43 visible elements.

### The service (optional)

An attached document is a session source; a later discourse question reuses it,
and a resent attachment is re-extracted. With no `user`/`session_id`, the
service derives a stable fingerprint from the first user message; the session
file stores documents only.

The service answers narrow observed host facts (OS/kernel/arch, cwd, hostname,
user, home, shell, CPU, memory, local date/time), routes prose to the bounded
reader, uses the verified snapshot digest (cached by model-file metadata), and
keeps the normal turn pipeline shared with CLI/MCP. The surface-parity gate
runs plain, JSON, soft-assertion, writing, and attachment turns across all
three surfaces. Image attachments route to advisory vision. With `--reader NAME`
attached prose uses that reader; without a reader, attachments are returned as
resources and the global-library text scope answers prose questions. An
unknown answer returns the original `unknown:` reason plus a request to provide
a document covering the topic; JSON direct answers carry the same `next` step.

The service is **loopback-only**. The auto namespace prevents accidental
cross-chat mixing, but it is not authentication: a malicious client can set
the fields or derive the fingerprint. Add authentication and server-issued
sessions before exposing the port. Reader children are bounded by
`RHEO_READER_TIMEOUT_SECS` (default 30s), killed and reaped on timeout.

JSON mode (`response_format: {"type":"json_object"}`) returns
`{status, kind, answer, cites}` and carries `next` when the answer is unknown.

```bash
rheo serve start --bind 127.0.0.1:8787 --root . --reader book
rheo serve status
curl -sS http://127.0.0.1:8787/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"rheo","messages":[{"role":"user","content":"what is the difference between the liver and the kidney?"}]}'
rheo serve stop
```

### Rule of thumb

One change, one gate, one receipt. `report` chooses, `receipt --assess` checks
a claim, `heal` writes, `receipt --diff` reviews. A refusal is an answer: it
names the missing citation, failing test, or frozen path. Preview is the
default; applying a change with `--write` (or MCP `write: true`) runs the
derived oracle and suite, or the explicit `--test`/`suite` override. Use
`receipt --verify --replay` to re-run a stored oracle witness.

## Philosophy, in six statements

1. **Process and active information.** A stable form is a pattern of activity
   that organizes a larger activity; the whole is prior to its isolated parts.
   The implicate order is enfolded in each explicit projection.
2. **A fact is a distinction.** Repetition is not truth: a claim attested five
   hundred times is one atom with five hundred spans.
3. **Identity is provenance, not type.** The engine branches on schema,
   relation, interval, and tier — never on an entity's name, a file's language,
   or a document's genre.
4. **Observation never upgrades.** `Observed`, `Inferred`, `Predicted`,
   `Hypothesized`, `Hypothetical`. A misparse is still `Observed`; the guarantee
   is attribution and a checkable proof, not correct English understanding.
5. **`Unknown` is an answer.** A well-formed question the ledger cannot settle
   abstains with a hint at what it does hold — never a zero, never a guess.
6. **Every cut and rewrite carries a witness.** Prose re-extracts the ledger and
   demands zero diff; code demands a green suite plus a live mutant-kill oracle;
   logic demands an unchanged closure hash and a verified proof; learning
   records causal digests, latent potentials, and revision triggers.

## Inspiration

- **David Bohm's implicate and explicate order, active information, and the
  holomovement** ([`docs/philosophy.md`](./docs/philosophy.md)). The implicate
  order is a literal claim about enfoldment, not a metaphor: the whole is
  enfolded in each region, and explicate forms are sustained by enfoldment and
  unfoldment. The engine's complex is the generative whole; a graph is an
  explicate index, not the implicate order. Learning is the same movement in
  symbolic form: enfold, unfold, activate, verify, revise.
- **Commander Data.** The target is reasoning to the essential function, not
  pattern matching: state the contract, cite the support, refuse what the
  evidence cannot settle.
- **A reaction to divide-and-conquer overcomplexity.** Rheo ascends to the
  highest common law and folds scattered forms into their purest realization —
  when, and only when, a witness proves the fold.

## Read next

- [`docs/whitepaper.md`](./docs/whitepaper.md) — the LDE contract, positioning,
  philosophy, and architecture as a blueprint.
- [`docs/philosophy.md`](./docs/philosophy.md) — process ontology, implicate/
  explicate order, active information, explanatory economy.
- [`tasks.md`](./tasks.md) — the fresh task list and measured state.
- [`docs/architecture-stores.md`](./docs/architecture-stores.md) — store
  authority and derived/session boundaries.
- [`docs/decisions/`](./docs/decisions) — settled choices, including
  [`0224`](./docs/decisions/0224-codegen-testing-planner.md) (testing planner
  and codegen), [`0225`](./docs/decisions/0225-reader-context-and-budget.md)
  (library ranking and reader budget), and
  [`0226`](./docs/decisions/0226-order-of-orders.md) (V3 order of orders and
  active information).
- [`docs/experiments/2026-12-17-rust-game-user-testing.md`](./docs/experiments/2026-12-17-rust-game-user-testing.md)
  — game-codegen battery and generality limits.
- [`docs/experiments/2026-12-17-mcp-codegen-workflow.md`](./docs/experiments/2026-12-17-mcp-codegen-workflow.md)
  — monitored Rust codegen loop and MCP workflow plan.
- [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
- [`AGENTS.md`](./AGENTS.md) — the bootstrap cheat sheet for agents.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](./LICENSE-MIT),
[LICENSE-APACHE](./LICENSE-APACHE), and [THIRD_PARTY.md](./THIRD_PARTY.md).
