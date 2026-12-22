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

> One complex, two projections, one order, one ledger.
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled;
> unknown abstains.

This repository is `rheo-lde`; the project is **Rheo**; the category is **LDE**.

**Start here:** [Quick start](#quick-start) ·
[Practical guide](#practical-guide) · [For agents](#for-agents) ·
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
./target/release/rheo heal --diff change.patch --test "cargo test" --write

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
- **Workspace state:** `.rheo/{plans,undo,reports,heal}/` hold receipts, session
  backups, test reports, and heal receipts. `rheo undo --root DIR` restores the
  latest session plan when post-plan hashes still match. `rheo gc [--root DIR]
  [--keep N] [--max-age-days N] [--dry-run] [--json]` prunes stale staging
  worktrees, temp files, and old undo/proposal/heal/plan state while preserving
  the latest `keep` backups per session and referenced parent-plan chains. MCP
  startup runs GC; each write auto-prunes undo/proposal/heal backups.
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
exit `2`.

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

`rheo train` learns text-free shape and domain models in ignored `./models/`.
A shape is a canonical scheme, typed slots, normalized effect or discourse
pattern, provenance locator, and `Inferred` tier; no source prose, verbatim
definitions, or code bodies are stored. Domain candidates compile through
`DomainPack`, carry an anchored theory, and pass a held-out derivation gate;
prose-only books quarantine as text-free lexicons.

Learning is one **holomovement**:

- **One append-only ledger.** Observations, proposals, judgments, retractions,
  feedback, and enfolded distinctions live in `learning-ledger.rheom`; shape,
  domain, structural, guide, and form views are verified projections with one
  snapshot digest.
- **Enfold and unfold.** `rheo model unfold <form|key> --surface NAME` projects
  one form to prose, code, plan, test, answer, game loop, CLI pipeline, HTTP
  route, or storage flow; re-enfolding returns the same key, spans, relations,
  scope, body, and counterexamples. `model enfold` attaches a cited span.
- **Higher forms and feedback.** Anti-unification derives higher forms that must
  reconstruct both parents; failed tests, contradictions, and counterexamples
  revise or retract governing forms through the same ledger.
- **Bounded proposals.** Learned forms may guide retrieval and plans under
  guarded margins, but never supply a citation, upgrade a tier, or enter codegen
  without the ordinary proof, test, and `ChangePlan` gate. `model retract` and
  `model feedback` keep false positives in history but remove them from answers.

### Generated applications and the testing planner

`rheo generate` and `rheo ask "build ... into ..."` turn a feature document or
explicit behavior prompt into cited, deterministic code:

- **One application plan IR.** Board, CLI, HTTP, storage, and game backends
  share `ProgramPlan`/`PlanSurface` and a capability partial order. Learned
  templates, laws, spatial/kinetic forms, and construction forms reach non-game
  code; a learned template changes the emitted plan/code/test and is recorded
  causally.
- **Form concepts, not product names.** `game_loop` is the generic stateful
  turn loop; `maze`, `collect`, `chase`, `move`, `cli_pipeline`, `http_route`,
  and `storage_flow` refine it by obligations. Renaming a template or game keeps
  the same form; dropping an obligation refuses. Presentation is explicit input
  (`Graphics:`/`graphics:`); unknown tokens refuse.
- **Per-case `TestPlan`/`TestReport`.** A deterministic plan names typed actions
  and assertions run by process/shell/HTTP/display drivers and text/file/SQLite/
  frame/OCR observers. Every assertion is `matched`, `mismatch`, or `refused`;
  missing tools refuse before write. Reports live under `.rheo/reports/` and pin
  a stable digest in the `change-plan/v1` receipt; `receipt --verify --replay`
  re-runs the plan. Every `Acceptance:` row becomes a runnable case; unmodeled
  behavior and unexposed acceptance identifiers refuse by name.
- **Bounded repair.** A failed pass may re-emit templates through the same
  writer and re-run, capped at three iterations. A generated tree is a
  projection: edit the generator, never the generated file.
- **Honest families.** Authored game, CLI, HTTP, storage, and construction
  surfaces are measured; arbitrary prose-to-app synthesis is not. Unsupported
  domain nouns (`tower defense`) and missing concepts (path-following,
  projectile, placement) refuse by name.

### Change safety: one `ChangePlan`

Every mutation — `optimize`, `heal`, `generate`, structured/content writes,
typed `change`, and agent edit plans — uses one transaction. A project session
pins root, policy, frozen paths, skipped directories, and a content snapshot;
`WorkspaceView` caches derived reports behind that snapshot and refuses stale
reads. An oracle declares the command/shell/postcondition and baseline policy;
the witness records red-before, compile behavior, output digests, and
after-images.

`ChangePlan` records a deterministic plan hash, cited rows, before/after hashes,
one `.rheo/undo` snapshot, a fresh oracle pass, restore-on-red, and a
`change-plan/v1` receipt under `.rheo/plans`. `receipt --verify` checks plan
hash, witness, contract digest, and current after-images; historical receipts
verify through `parent_plan_hash` lineage; `receipt --verify --replay`
re-executes the witness. `gate --plan` accepts a verified applied plan. Deletion
is separate: `optimize --write` deletes only versioned-clean targets where
compiler `dead_code`, zero LSP references, and the name-scan guard agree;
codegen/heal never emit `Delete`; version control is durable recovery.

### Library, service, and surfaces

- **Library as domain.** Add plain files or folders once; CLI prose questions
  rank searchable documents and load one winner, `--reader NAME` narrows to one
  entry, and `--all` is the explicit multi-document quantifier. `rheo serve`
  without `--reader` uses the whole-library scope; coverage reports indexed and
  total members and names clean negatives. Reader children are bounded by a
  wall-clock budget, killed and reaped on expiry, and release their lock.
- **One shared turn pipeline.** Normal chat turns share one typed `TurnOutcome`;
  CLI, MCP, and the OpenAI service render the same status/reason/rows/cites.
- **Observed host facts.** The service, CLI, and MCP answer narrow local
  environment intents (OS/kernel/arch, cwd, hostname, user, home, shell, CPU,
  memory, local date/time) from host state, not the library.
- **One verified snapshot.** Model projections compile into one verified
  snapshot digest; answers and receipts pin it, and a changed layer invalidates
  the cache or refuses.
- **Trace logs.** One JSONL event per request carries params, output sample,
  character count, error, time, and a raw-answer sidecar; logs are diagnostic,
  never answer authority.

### Media assessment (advisory)

Images and short videos are assessed by a local vision model under two passes
(`DESCRIPTION` + `REVIEW`; `RHEO_VISION_COMBINE=1` combines them). For video
and still review, a deterministic temporal scan decodes frames, scores
persistent unstable regions and localized transition spikes, and passes
telemetry to the review prompt. The service accepts attached image data URLs,
`image` blocks, and `file`/`input_file` image parts in chat messages, saves
them under `uploads/`, inherits them for follow-ups, and routes them through
the same advisory review; remote URLs are refused. One frame per chat request
is accepted; tile grids require an explicit panel choice through CLI/MCP.
Evidence is advisory observation, never attested reasoning.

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

## What it refuses

The fragment is exact and the boundaries are named, never smoothed over.

- **Natural prose does not state its closure.** A text that asserts premises
  without a conclusion derives nothing; authored closed taxonomies are the
  positive control.
- **A code core is a contract/mechanism summary, not a 25–50% rewrite.**
  Feature-level cuts and peephole line counts are refused.
- **A duplicate is not a contradiction.** A repeated claim is a labelled cut; a
  contradiction needs one subject, one predicate, opposite polarity, and two
  citations.
- **A quote is attributed, not asserted.** Quoted speech, thought frames, and
  example paragraphs are not premises; a cross-page action is a revision.
- **No LLM in the answer path; learning is symbolic.** A model may propose;
  Rheo heals and admits. Learned shapes/domains are text-free `Inferred`
  proposals; disagreeing projections refuse; a write that cannot be checked
  refuses.
- **Codegen is bounded, additive, and form-driven.** `generate` requires an
  explicit `FeatureSpec`; ambiguous input clarifies; a defined feature without a
  deterministic backend is a named gap. Generated writes never delete or
  overwrite. Authored game, CLI, HTTP, storage, and construction families are
  bounded; arbitrary game prose, unsupported domain nouns, unsupported
  path/projectile/placement laws, and general high-level synthesis refuse.
  `heal` is corrective; `optimize` is the deletion/fold path; a missing test tool
  or skipped assertion refuses before write.
- **Deletion needs a witness and a versioned clean file.** A dead-code cut
  requires compiler diagnostics, zero LSP references, and the name-scan guard;
  whole-file cuts also require an unreferenced private `mod` with no `include!`,
  manifest, build-script, or string path. `optimize --write` refuses
  unversioned/dirty/staged/ignored/non-git content; `rheo undo` restores only
  when post-plan hashes still match; `audit --dead-code` is read-only.
- **One session and one witness oracle.** A project session pins root, policy,
  frozen paths, skip list, and content snapshot; stale reads refuse. Every
  admission gate records an oracle and structured witness; `receipt --verify
  --replay` re-executes it, and `gate --plan` refuses missing, failed, stale, or
  tampered witnesses.
- **One change transaction for every mutation.** Every writer emits a
  `ChangePlan` with plan hash, cited rows, before/after hashes, preconditions,
  snapshot, undo, fresh oracle, restore-on-red, and receipt; preview is default.
- **API reuse is compiler-verified.** Documentation cannot admit a candidate;
  an uninstalled crate cannot be selected; a compatible project utility wins;
  missing or ambiguous LSP refuses or falls back to a labelled template.
- **A how-to question does not execute an unrelated book example.** A
  book-backed example must match the request's artifact words; unmatched
  requests refuse; prose after a code block never leaks into a heredoc. Multiple
  books may answer one implicit-library how-to with cited passages, labelled as
  passages rather than a procedure; explicit scope stays scoped.
- **Reader scope is explicit and bounded.** Whole-library scope is a scope, not
  a ranking claim; coverage reports indexed/total members; a clean negative is
  about the searched scope, not the world. A reader timeout kills and reaps the
  child and returns a named refusal.
- **Media is advisory, not attested.** Temporal telemetry is not a verdict; the
  model must inspect flagged regions and state evidence. Four-or-more images,
  mixed grids, and malformed composites refuse. Host environment answers are
  observed narrow facts, not library answers.
- **A missing input is named.** A missing lexicon skips (or fails under
  `RHEO_REQUIRE_INPUTS=1`); a missing LSP is `Unknown`, not `Dead`; a missing
  corpus is named, never silently green.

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
`review <doc> against <code>` accepts Python declarations. CLI `heal --test CMD`
and MCP `suite` override the derived test command.

```bash
rheo ask "report ./"                    # guide, operations, duplicates, tests
rheo ask "explain src/lib.rs"           # one line per function
rheo ask "check src/lib.rs:main"        # body vs doc, with spans
rheo ask "audit src/room.wgsl"          # WGSL: fn names, contracts, mechanisms
rheo ask "assess shot.png"              # local vision model; advisory
rheo ask "assess clip.mp4"              # 4s max; temporal telemetry + review
```

WGSL is read-only: `audit`, `explain`, and static review `check` work; `check`
names its non-round-trip scope and reports compile-time factors/bindings, and
rewrites refuse with `WGSL reads`. `read`, `audit`, `check`, and `optimize`
share line-cited static WGSL footgun heuristics scoped to the read/checked line
range and labelled as heuristics. `report` prints `tests N public · M untested
(lexical)` as a worklist, not the LSP law.

### The one write

Two shapes, one gate. Preview by default; add `--write` to apply.

```bash
# Whole file or patch.
rheo heal src/lib.rs --from new.rs --goal "returns the sum of values" --write
rheo heal --diff change.patch --goal "returns the sum of values" --write
# Feature-gated code: name the suite that can see the change.
rheo heal --diff change.patch --test "cargo test" --write
# Read-only checks before commit / in CI.
rheo heal --diff change.patch --check
rheo gate
./scripts/gate-ci.sh --test "cargo test -q"

# Compound movement: up to 8 steps; any failure restores all files.
rheo move --root . --json \
  'answer "What is 2 + 2?"; write config.json with "{\"ready\":true}"; verify "test -f config.json"'

# Feature document or explicit Feature: prompt; --write never overwrites.
rheo generate --review doc.md
rheo generate doc.md --root ./new-project --write
rheo ask "build a 20x20 maze with ghosts, pellets, walls, score, and arrows into ./new-project"

# Certified folds/dead cuts and prose condensation.
rheo optimize src/lib.rs
rheo simplify src/lib.rs
rheo condense notes.md
rheo optimize notes.md --lossy --write
rheo summarize notes.md
```

- **Additive codegen is not an optimizer.** `generate` parses a document or
  `Feature:` prompt into cited `FeatureSpec` rows, reviews them (`implemented |
  missing | broken | ambiguous`), and previews cited `Generate`/`Update` rows
  with an oracle and `TestPlan` when supported. `--write` uses the same
  `ChangePlan` gate and never deletes or overwrites; `heal` is corrective and
  `optimize` is the deletion/fold path. Ambiguity returns `clarify`; missing
  backends are named gaps with advisory library passages; unmodeled behavior
  and unmatched acceptance identifiers refuse by name. Every declared
  `Acceptance:` row becomes a `TestPlan`/`TestReport` case.
- **The gate.** The tree must be clean; a detached staging worktree runs the
  changed suite, keeps the test, reverts production for the red-before, and
  copies back only on green. `red: assert` is behavioral; `red: compile` on a
  new surface is a compile witness. `--test CMD` overrides the derived command.
  A manifest, bench, example, or build script is unchecked: `--check` returns
  `partial`, and `--write` refuses mixed diffs so unjudged files cannot land.
- **Scopes and formats.** An integration file runs `--test stem`; a `src` file
  runs `--lib`/`--bins`, narrowed to changed `#[test]` functions. Top-level/doc
  edits are a content witness. Rust, Python (`Raises:` contracts,
  `unittest`/`py_compile`), TypeScript (`node --test`), Markdown, text, shell
  (`bash -n`), JSON/YAML, and WGSL (static review) are handled; `.wgsl` is a
  content witness.
- **Dirty tree and hints.** A new file needs no snapshot; a dirty edited target
  is auto-snapshotted (`dirty-snapshot`), and `snapshot_files` overlays other
  working files explicitly. `--goal` narrows to the changed function it names;
  `--base REV` writes against an older revision. A successful write reports the
  backup directory, `restore: rheo undo --root <root>`, and the plan receipt.
- **Refusals write nothing.** `1` is a refusal (suite, weak red, frozen path,
  scope); `2` is a contradiction. Each names a next step; JSON carries `next`.

**Why this is not a linter.** A linter judges the new code; Rheo also judges
the test by reverting production and requiring the test to fail. If it still
passes, the change is unwitnessed: CLI `heal` refuses by default, while MCP
`change` defaults to `red_before: optional` (a green suite writes with a
`weak_oracle` warning; set `red_before: required` to refuse).

```text
status: refused
reason: the test passes on the reverted production (UnknownWeakOracle)
```

A green suite says “this code passes these tests.” The red-before says “these
tests would notice if this code were wrong.” For a patch you did not author,
`rheo receipt --diff change.patch` is the read-only receipt (`0` clean, `2`
finding, `1` refused, `3` stale).

### MCP

Rheo ships a stdio MCP server; the HTTP service is separate. Add it to a client:

```json
{"mcp":{"rheo":{"type":"local","command":["rheo","mcp","serve"]}}}
```

Call `help` once for the build hash and compact operating guide (`full: true`
returns this README). Tool names are prefix-neutral: raw MCP lists
`read`/`change`/`write`, while clients may expose them as
`rheo_read`/`rheo_change`/`rheo_write`.

| Tool | Purpose |
| --- | --- |
| `help` | Build hash and operating guide. |
| `read` | File or range content plus outline, contracts, coverage, hashes, impact, and next calls. Use `function`, `sections`, `reads` (batch), or `meta_only`. |
| `grep` | Matches grouped by enclosing function or heading with insights and next reads; `pattern`, `patterns`, `greps`, `regex`, `context_lines`; default cap 32. |
| `ask` | Read-only cited answers over prose, documents, library, and code; typed follow-ups and single-task `agent_task` requests. |
| `review` | Read-only code review: `mode: audit \| explain \| check \| report`. |
| `change` / `write` | Gated project edits; preview by default, `write: true` applies. |
| `optimize` | Fold/dead-cut rewrites or prose condensation (`write: true` applies). |
| `generate_code` | Cited additive codegen from `document` or `prompt` (`write: true` applies). |
| `gate` | Witness a diff/patch or applied plan, or verify a persisted receipt. |
| `undo` | Restore the latest session plan. |
| `inspect_image`, `inspect_video` | Advisory local vision assessment. |

Compatibility names (`edit`, `summarize`, `move`, `verify`, `rheo-write`,
`rheo_write`, `rheo-help`) remain callable but are not advertised; legacy
`rheo_write` applies immediately when `write` is omitted. `ask` also runs
`tasks.md` queues (`solve next open task`; add `--write` to apply through
`change` and flip `[x]`/`[~]` from `Falsifier:` exit codes) and repeated
`refused -> verified` recoveries become session-private one-shot rules
(`rheo session rules`, `rheo session forget`).

#### Read and search

`read` returns content plus structural insight: code outline, contracts,
coverage, hashes, `next` calls, and a cross-file `impact` panel for a focused
`function` read. Batch with `sections` (ranges/functions in one file) or
`reads` (up to 32 items with merged `expect_hashes`); `meta_only: true` returns
hashes/outline without body bytes.

`grep` groups matches by enclosing function or Markdown heading, with compact
mechanisms and `next` reads. `patterns` searches several strings under one
path; `greps` batches items sharing cached file reads; `regex` enables regular
expressions; `max_total_matches` defaults to 32. Impacts are labelled
`identifier-scan` (text hits, not LSP-resolved references). The CLI equivalent
is `rheo grep PATTERN PATH`; service `/mcp` exposes the same tool as
`rheo_grep`.

#### Writes

Prefer `read`, `grep`, and `change` (or its alias `write`) over shell/Python
edits. Preview first (`write: false`, the default) and apply with `write: true`.

`change` accepts:

- **Whole file**: `path` + `content` (omit `base`).
- **Symbol edit**: `path` + `symbol` (or `symbol: "path::name"`) with `content`
  or `old_string`/`new_string`; guard with `expect_hashes` from `read`
  `function_hashes`.
- **Incremental**: `path` + `old_string`/`new_string`, optional `replace_all`.
- **Multi-file transaction**: atomic `edits: [{path, old_string, new_string} | {path, content}]`.
- **Patch**: unified `content` with no `path` (optional `base`, default `HEAD`).

Writes run through one `ChangePlan` gate in a detached worktree: the changed
suite runs, the production change is reverted for the red-before, and the
result is copied back only on green. A weak test, failing suite, doc
contradiction, frozen path, or unchecked mixed diff refuses without writing.
Use `goal` for the checked claim, `intent` for echoed metadata, and
`suggest: false` to skip follow-up hints; `suite` overrides the derived command
and `snapshot_files` overlays dirty working files. Code edits default
`red_before: optional` (a green suite writes with a `weak_oracle` warning);
set `red_before: required` to demand a covering red test.

Text and JSON carry one canonical `report` (`receipt`, `oracle`,
`diff_summary`, `accepted`, `impact`, `warnings`, `tips`, `next`) beside
`structuredContent`. Refusals return `isError: true` and name the reason.
`root` scopes relative paths; stdio MCP calls run in-process.

The service `/mcp` endpoint projects the same registry under service names
(`rheo_read`, `rheo_grep`, `rheo_ask`, `rheo_review`, `rheo_change`, ...,
`rheo-help`) plus legacy native tools (`rheo_query`, `rheo_check`, ...). Its
root is fixed to the configured workspace; per-call `root` values are ignored.
Calls share the same dispatcher and return `structuredContent` beside text.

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

After a rebuild, run `scripts/restart-mcp.sh [--build]` to reconnect configured
MCP workspaces; add paths with `RHEO_MCP_DIRS`. Set `RHEO_BIN` if the client
config points elsewhere.

### Trace logs

MCP, CLI, and the service write one JSONL event per request to
`~/.cache/rheo/trace/trace-YYYY-MM-DD.jsonl` (UTC day): `surface`, `method`,
params, output sample/chars, raw-answer sidecar, error, and latency. Logging is
on by default; `RHEO_TRACE_LOG=0` disables it or a directory overrides the
location. A new UTC day prunes earlier traces and sidecars. `rheo logs tail
[PATTERN] [-f]` reads or follows today's log by substring.

### Image and video assessment (advisory)

`rheo ask "assess shot.png"` returns one **advisory** response: a description
(sketchable 130–190-word scene paragraph, labelled pixel boxes, visual-language
cues) and a review (direct answer, oddities, focus check, requested verdict).
The default two-pass path runs `DESCRIPTION` then `REVIEW`;
`RHEO_VISION_COMBINE=1` opts into one combined call. Boxes are frame-checked,
and legacy normalized/y-first boxes are converted to labelled pixels. Supports
JPG/JPEG/PNG and `.mp4`/`.webm` clips up to **4 seconds**; video decodes at
**6 fps** (1024 image tokens, 32k context; one-shot fallback samples up to four
frames), and longer clips refuse.

Before a video or review image reaches the model, a deterministic temporal scan
decodes frames at 160x90 RGB, checks a 4x4 grid for persistent unstable regions
and localized spikes, and flags abrupt scene changes with `ffprobe` timestamps
(`temporal_scan.scene_changes`). Telemetry is included in the prompt and
output. Review prompts require visible evidence, treat patterned-surface
popping/reshuffling/holes/seams/clipping as defects rather than style, use the
question's verdict labels, and mark source fidelity `Unknown` without a
reference. Vibe readings stay hedged to visible cues. Two global llama.cpp slots
bound concurrent CLI/MCP/service calls in FIFO order.

Pass one image, 2–3 independent images (`paths` in MCP, optional `roles`), or
one explicit single-strip grid (`--panels 1`, `2x1`, `1x2`, `3x1`, or `1x3` with
up to three `--roles`; `--panels 1` is the single-frame default). **At most 3
images/panels are accepted per call, in one horizontal or vertical strip only;
4+ or mixed grids like `2x2` refuse.** Multi-image calls run independently
(`mode: per_image`); tiles are cropped and assessed one at a time
(`mode: per_panel`), and the caller compares returned descriptions as text.
`--region x1,y1,x2,y2` scopes one box; a grid check auto-detects a composite and
names the exact `panels:"COLSxROWS"` option. MCP exposes `inspect_image` and
`inspect_video`; `inspect_media` is a compatibility alias.

**Requires** `llama-server` (llama.cpp), the Gemma-4-12B model + projector, and
optionally the MTP draft head; one-shot fallback uses `llama-mtmd-cli`. Set
`RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, `RHEO_VISION_DRAFT` (or
`~/.config/rheo-llm/vision.env`); binaries use `RHEO_VISION_BIN` /
`RHEO_VISION_SERVER_BIN`, `RHEO_VISION_PORT` sets the shared port (8936),
`RHEO_VISION_URL` uses an external server, and `RHEO_VISION_SERVER=0` selects
the one-shot CLI. Missing assets name the override and never fall back to prose.

### The service (optional)

The service is a local OpenAI-compatible chat endpoint sharing the turn
pipeline with CLI and MCP. Attached documents become session sources and are
reused on later discourse questions; a resent attachment is re-extracted. With
no `user`/`session_id`, a stable fingerprint of the first user message keys the
session, which stores documents only.

It answers narrow observed host facts (OS/kernel/arch, cwd, hostname, user,
home, shell, CPU, memory, local date/time), routes prose through the bounded
reader (`--reader NAME`; without a reader, attachments stay resource reports and
prose questions use the global-library scope), uses the verified model
snapshot, and returns the original `unknown:` reason plus a request for a
covering document when no passage exists. JSON mode
(`response_format: {"type":"json_object"}`) returns `{status, kind, answer,
cites}` and includes `next` on unknown. Image attachments route to advisory
vision.

The service is **loopback-only**. The auto namespace prevents accidental
cross-chat mixing but is not authentication: clients can forge fields or derive
the fingerprint. Add authentication and server-issued sessions before exposing
the port. Reader children are bounded by `RHEO_READER_TIMEOUT_SECS` (default
30s), killed and reaped on timeout.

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
  philosophy, and architecture.
- [`docs/philosophy.md`](./docs/philosophy.md) — process ontology, implicate/
  explicate order, active information, explanatory economy.
- [`docs/architecture-stores.md`](./docs/architecture-stores.md) — store
  authority and derived/session boundaries.
- [`docs/decisions/`](./docs/decisions) — settled design choices.
- [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
- [`AGENTS.md`](./AGENTS.md) — the bootstrap cheat sheet for agents.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](./LICENSE-MIT),
[LICENSE-APACHE](./LICENSE-APACHE), and [THIRD_PARTY.md](./THIRD_PARTY.md).

## Author

Research and development author: Jonathan Dunlap (jdunlap@outlook.com)
