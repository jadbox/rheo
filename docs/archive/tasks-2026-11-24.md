# Tasks — live plan (2026-11-22)

**Archived ledgers:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md),
[`docs/archive/tasks-2026-11-22-qualifications.md`](./docs/archive/tasks-2026-11-22-qualifications.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md),
[`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md).

**Plan state:** P0 measured and **target met**: the held-out prompt gold is
**46/46 (1.00), 0 false answers**, target 0.90 (31/46 before the hyphen
normalization). The blind Rust definition gold is **20/20 (1.00), 0 false**. **P1.0 is measured and in:** the consensus question gate
(`0087`) abstains on 3 ambiguous prompts the single parse answered, keeps 4
controls correct, and does not change the Dune 30/30 or held-out 31/46 at the
time; 34/46 after the hyphen normalization. **P1.1 is in:** the blind Rust
definition gold is **16/20 (0.80), 0 false**; the additive definition claim did
not replace the evidence; P1.4 and the role short-name bridge raised the 46 to 43/46 (`0090`, `0091`). **P1.3 is in:**
unique two-token short names resolve; titles/ties do not; a one-mention
candidate is a labelled mention (`0091`). **P1.0b is in:** first/aggregate use an event-set consensus; yes/no and
comparison refuse a kind tie (`0092`). **P1.5 is in:** the derived
whole-document field (`0094`) fixed definition scope, phrase grouping, the two
p42 definitions, and the `trait` blind row; the checked counterfactual surface
is next. The P2 model parser is deferred until a measured syntax residual
appears. Design:
[`docs/brainstorming/2026-11-22-whole-document-field.md`](./docs/brainstorming/2026-11-22-whole-document-field.md). The next-task decision
is
[`docs/brainstorming/2026-11-22-next-task.md`](./docs/brainstorming/2026-11-22-next-task.md);
the definition measurement is
[`docs/decisions/0090-no-replacement-definition.md`](./docs/decisions/0090-no-replacement-definition.md);
the identity measurement is
[`docs/decisions/0091-short-name-identity.md`](./docs/decisions/0091-short-name-identity.md);
the consensus design is
[`docs/brainstorming/2026-11-22-consensus-question-form.md`](./docs/brainstorming/2026-11-22-consensus-question-form.md);
the measurement is [`docs/decisions/0087-consensus-question-form.md`](./docs/decisions/0087-consensus-question-form.md);
the two-tier/default design is
[`docs/brainstorming/2026-11-22-two-tier-proposer.md`](./docs/brainstorming/2026-11-22-two-tier-proposer.md):
the command default is **`auto`** (opt-out when the parser is installed and
gated), the base install stays model-free, and `--no-model` forces the
deterministic path. 447 tests, strict-green; daily 25/25; agent 36/36 citations,
0 false confirmations. The five items of the recurrence and closure ledger are
done; the interval state model is implemented (`0080`). The three DisCoCirc
probes are measured (`0079`): two dropped, one already satisfied. The 48-row Dune
role gold and the deterministic NP/clause parser are in (`0081`): patient 0.98,
exact 0.96. The prompt clause rules are in (`0085`): a 30-prompt Dune gold is
30/30 exact with 0 false answers. The held-out result is `0086`. The scientific
Bohm QA is recorded (`0082`). The reader certificate is implemented (`0083`) and
its authenticity is closed (`0084`): every answer row has a proof;
`--cert`/`check-reader` verify it, and `--rebuild` re-derives the facts.

## P1.33 Typed construction (`0125`)

- [x] `rheo-build`: recursive `Goal -> Artifact` solver, HTML and Rust
      renderers, strict parse, unknown tags/identifiers refuse.
- [x] `WriteStep` in `plugin-api`: preview, path confinement, optional
      verification; no shell.
- [x] `plugin-build` action before shell; `in <file>` writes, no destination
      reports `constructed, not observed`.
- [x] `rheo_build` service tool returns the artifact without host writes.
- [x] Source requests: pages and section titles; `make/create/develop/return/
      produce/build/generate` verbs.
- [x] Construction gold: 32 exact cases in `crates/rheo-build/tests/gold.rs`;
      quoted `and`, escaping, void children, child tags, Markdown, boundary prompts.
- [x] Target profiles: one verb/target table; HTML tag set is data.
- [x] Markdown target: list, table, heading; source section titles compose.
- [x] LSP move: `move the function <name> from <file> to <file>`; remove+create
      coalesce into one verified batch.
- [x] Overwrite preview is a unified diff; >1 MiB is named, not loaded.
- [x] Rust wrapper nests any target; source cues include chapter/headings.
- [x] Phrasing diagnostic: 24/30; the refusals are a missing document or an
      ambiguous target.
- [x] Surface rewrite lexicon: turn/save/write/list/put frames, ordered and
      unordered word order, table-in-markdown; canonical grammar is the
      authority.
- [x] 130 workspace suites; strict gate; clippy clean.

**Falsifier:** a construct falls through to shell `printf`; a write escapes the
root; an unknown tag renders; the service writes to its host.

## P1.34 Construction source scope (`0126`)

- [x] An explicit source wins; otherwise one `--document` / `document` binds the
      unnamed source into the `Request`.
- [x] Zero or more than one document refuses; the plan names the source and the
      basis (`explicit` or `scope`).
- [x] CLI and `rheo_build` service tests; phrasing 24/30 resolved, 3/30 scope,
      3/30 refused; gold 56.
- [x] Surface frozen: a new frame needs an exact gold case and an adversarial
      refusal. Proposer deferred until the refusal cost is measured.

## P1.32 How-to proximity gate (`0124`)

- [x] The how-to content fallback requires all query terms within a 12-token
      window; scattered attribute blocks are not passages.
- [x] `how_to_rejects_scattered_attribute_noise`: p1 rejected, p2 `ul`
      definition and p3 `Example` retained.
- [x] How-to rows expand to a bounded section; a next-page `Example` block is
      its own cited row.
- [x] Trailing `in/on/under/using/with` context falls back to the core phrase;
      the reply notes that the requested context is not attested.
- [x] 126 workspace suites; strict gate; clippy clean.

**Falsifier:** a scattered attribute block is returned as a how-to passage while
a local definition exists.

## P1.31 Service crate (`0123`)

- [x] `crates/rheo-serve` owns HTTP, OpenAI/SSE, MCP, tool schemas, lifecycle,
      and service tests.
- [x] `rheo-serve` depends on `rheo-host`, not `rheo-cli`; `rheo-llm serve`
      delegates to `rheo_serve::cli_command`.
- [x] PDF script resolution is explicit: `--pdf-script`, `RHEO_PDF_SCRIPT`, or
      checkout-relative ancestors.
- [x] 126 workspace suites; strict gate; clippy clean.

**Falsifier:** `rheo-serve` imports `rheo-cli`; the CLI builds its own server
state; standalone and wrapper entry points diverge.

## P1.30 Host facade (`0122`)

- [x] `rheo-host` owns exact query projection, document loading/cache,
      certificates, workspace resources, global-library resources, command
      help, and pure bash planning.
- [x] `Host::load` returns `QuerySession`; the CLI uses it for multiple
      queries, stats, and `--say`; `Host::query` is the one-shot service path.
- [x] CLI `answer_json` and `ask::load_document` delegate to the host.
- [x] Service query/check/document/resource paths delegate to the host; no
      private CLI helper calls.
- [x] `HostOptions` carries root, cache, PDF script, and library enablement.
- [x] 123 workspace suites; strict gate; clippy clean.

**Falsifier:** the service calls a CLI-private answer/document/resource helper;
the CLI and service build different query JSON; a second document cache or
resource enumerator appears.

## P1.29 Local OpenAI/MCP service (`0121`)

- [x] `rheo-llm serve start|stop|status|run`; PID/log/state keyed by bind port;
      `setsid` detach; `/health` wait; explicit `SandboxPolicy` untouched.
- [x] `GET /v1/models`, `POST /v1/chat/completions` (streaming and non-streaming,
      tools/tool_choice), `POST /mcp` with JSON-RPC tools/resources.
- [x] Tools: `rheo_query`, `rheo_check`, `rheo_read_resource`,
      `rheo_list_resources`, `rheo_help`, `rheo_plan`; resources are workspace `rheo:///`
      URIs plus the global library `rheo-library:///` (enabled by default,
      `--no-library` disables). `rheo_plan` is pure; the client executes.
- [x] Attachments: file parts and named `.txt`/`.md`/`.pdf` paths are read
      through `ask::load_document` and exposed as `uploads/` resources; an
      attached `.rhl` can supply the program.
- [x] Research: an unknown explicitly requested query with a declared
      Perplexity tool returns one `perplexity_*` tool call; result is external,
      not admitted.
- [x] OpenCode Perplexity test: one call for `capital(france,paris)` and one
      for the plain question `What is the capital of France?`; both returned a
      Britannica-cited answer.
- [x] 121 workspace suites; `crates/rheo-cli/tests/serve.rs` covers chat, tool
      call, resources, attachments, research, plan, and start/status/stop.
- [x] OpenCode non-interactive (`opencode run --standalone`) executed
      `rheo_rheo_query`, `rheo_rheo_list_resources`,
      `rheo_rheo_read_resource`, and `perplexity_perplexity_ask` against the
      service.

**Falsifier:** a chat answer without a proof or refusal; a tool call for an
undeclared tool; a resource read outside `--root`; a service start that
survives `stop`.

## P1.28 Composition root and sandbox (`0120`)

- [x] New `crates/rheo-cli` owns the `rheo-llm` binary, `ask`, `agent`,
      `plugin_host`, `cmd_help`, `library`, `repair`, `plugins`, and CLI tests.
- [x] `rheo-reason` depends only on `rheo-algebra`; `rheo-read` no longer builds
      `plugin-bash`/`plugin-lsp`.
- [x] `SandboxPolicy::{Bwrap, None}`; default refuses a missing `bwrap`;
      `--allow-unsandboxed` is the only opt-out; text and JSON report it.
- [x] 120 workspace suites; strict gate; clippy clean; wrapper and installer
      point at the CLI package.

**Falsifier:** the engine depends on a plugin; the reader builds the LSP/bash
clients; a missing sandbox runs without the explicit flag; a plan omits the
`sandbox` field.

## P1.27 Open plans and services (`0119`)

Phases 2.1–2.5 of the `0118` roadmap: open plan steps, one clause composer, a
verifier capability, language profiles, and one `plugin-api` contract for the
CLI and reader.

- [x] `plugin_api::Plan`/`StepKind`/`StepHost`; edit, shell, report, and
      located steps own preview, JSON, and execution; edits coalesce.
- [x] Host splits clauses once; `ClausePlanner`/`Claim`; `LspPlanner` opens
      its session lazily; `plugin-lsp` no longer calls `plugin-bash`.
- [x] `Verifier`/`CheckResult`; `CargoVerifier`; driver asks the registry.
- [x] `LanguageProfile` for server, language id, extension, index label,
      symbol prefix, and probe buffer.
- [x] One capability contract (`PrePlugin<Answer>`, `FallbackPlugin`,
      `RefinePlugin`, `NormalizePlugin`, `HelpProvider`) and one
      `PreContext`/`FallbackOutput`; CLI `PluginAnswer`, reader `Reply`.
- [x] 120 workspace suites; clippy clean; `rheo plugins` unchanged.

**Falsifier:** a new step kind edits `agent.rs`; a plugin splits the prompt; an
edit after a shell step executes; the driver names `Cargo.toml`; a verifier
appears in `rheo plugins`; a reader answer loses its typed verdict.

## P1.26 Plugin foundation (`0118`)

The CLI plugin host uses capability traits and neutral contexts instead of a
seven-hook grab bag. Phase 1 keeps behavior and names stable; the roadmap covers
open plan steps, one clause composer, a verifier capability, language profiles,
and optional plugin linkage.

- [x] `plugin-api` contexts (`Page`, `Basis`, `HelpLookup`, pre/fallback/action),
      `Plugin` + pre/normalize/fallback/help/action capabilities, typed
      `PlanFailure`; `rheo plugins` still `calc, math-lp, lsp, build, agent`;
      34 binary, 36 CLI, 120 workspace tests.

**Falsifier:** a plugin context names a plugin crate; a plugin name decides the
fallback; a new capability edits unrelated plugins; reader behavior changes.

## P1.25 Post-edit compiler gate (`0117`)

After a code edit, run `cargo check --message-format=json`; turn rustc's
machine-applicable and help-span suggestions into a previewed repair plan,
bounded to two rounds. No applicable fix stops with the errors.

- [x] JSON diagnostic parser, byte-to-UTF-16 spans, per-file repair edits,
      approval/`--yes`, E0384 `mut`, E0433 `use std::fs;`, standard LSP quick
      fixes as the fallback, no-fix exit 1, `--no-verify`, JSON verification;
      34 binary and 36 CLI tests.

**Falsifier:** a failed check exits 0; a non-machine suggestion is applied
without preview; more than two rounds; a warning fails the gate.

## P1.24 Concise answer block (`0116`)

Text answers open with `answer:` before the detailed ledger projection: one
row with relation/quote/origin, or a count plus up to six `Entity (pN)`
entries. JSON is unchanged.

- [x] `print_text` summary; multi-row count; single-row origin; 500 tests.

**Falsifier:** a multi-row answer prints one row as the answer; a summary line
has no page.

## P1.23 Typo, conjunction, and title cue (`0115`)

`How did Namri die and who killed Narmi in Dune?` no longer cross-document
refuses: the conjoined questions split, the transposition is a suggestion, and
`in Dune` is the document title.

- [x] `adjacent_transposition`, `split_conjoined_questions`,
      `strip_document_title`, `transposed_entity`, `PlanRefusal::unknown`;
      reader suggestion; tests.

**Falsifier:** a near miss merges identities; a coordinated noun phrase splits;
the title token reaches the reader as an entity.

## P1.22 Manner context (`0114`)

`How did …?` keeps the attested event row and adds up to two preceding
same-paragraph sentences that name a participant or carry a causal connective.
Relation-agnostic; labelled `context (preceding, not an assertion)`.

- [x] `rheo-reason::context::cause_context` + `origin`, `asks_manner`,
      text/JSON context and origin, unit tests, and
      `a_how_question_projects_preceding_context`; 35 `ask` tests.

**Falsifier:** a `who`/`how many` answer gains context; context crosses a page
or paragraph; context is presented as an assertion.

## P1.21 Counterfactual shape, one grammar (`0111`)

The hypothesis may lead or trail the question, and `could` is a yes/no
auxiliary. `rheo-reason::whatif_shape` owns the split, used by both the reader
and the CLI; a positive condition is refused as unretractable.

- [x] Leading, trailing (`Could X if Y had not …?`), no-cue
      (`X did not die, could Z?`), and `without` forms; `What if …? Who …?`
      never picks its hypothesis as the main question; positive conditionals
      refuse; gold 12/12, Dune modal integration, `READER_VERSION = 23`,
      447 tests.

**Falsifier:** a positive condition answers on the base ledger; the CLI and the
reader split one prompt differently.

## P1.22 LSP code intelligence (`0113`)

`plugin-lsp` starts rust-analyzer, reads symbols with signatures and doc
comments, and plans workspace edits (rename, format) that the host composes
with bash steps in prompt order.

- [x] stdio LSP client (framing, progress wait, retries, clean shutdown);
      UTF-16 ranges; atomic in-root edit application; `list`, `describe`,
      `where`, `rename`, `format`; symbol detail/signature/docs via hover;
      mixed edit-then-`cargo check`; literal function location with file,
      start/end lines, docs, and source span; 21 crate tests, 3 live tests,
      33 CLI tests.

## P1.21 One plan resolver (`0112`)

The agent planner detects and plans with one grammar; resolves `run` modifiers
only against the command's own help (set cover, documented values, subcommand
help); treats paths and the object after `for` as operands; and emits one
command per step.

- [x] shared `recognizes`; per-command steps; `--` before paths; copy/delete/
      move; help-value composition; subcommand help; lazy basis document;
      `--root` lifted before routing; 30 CLI, 9 plugin-bash, 27 binary tests.
- [x] literal, quote-aware text replacement in a named file (`sed -i`), single
      and double quotes, multiword spans; 31 CLI, 11 plugin-bash tests.
- [ ] Share one option table between `rheo ask` and the agent (deferred while
      the ask surface is in flight).

## P1.20 Library code-example plan (`0110`)

A “make a hello world rust file” prompt is satisfied from the selected
document’s attested `Filename:` block: write the code, then run the page’s
commands, with a page basis and approval. No prompt-specific template.

- [x] `plugin-bash` extractor, agent detection, library basis for plain files,
      block-only scoring, output-clause printing substitution; write, compile,
      and run are separate steps (30 CLI tests).

## P1.19 Dynamic `--help` fallback (`0108`)

The planner derives concrete values from the command's own help choices
(`created` -> `creation`, cross-reference `--sort=time`). Unresolved `run <cmd>`
steps fall back to the closest help options. No command- or prompt-specific
branch is hard-coded.

- [x] Partial help matcher, driver fallback, `cargo compile` subcommand test,
      26 CLI tests.

## P1.18 One CLI (`0109`)

`rheo-agent` is removed. The agent is the default `agent` plugin in
`rheo-llm`/`rheo`; math is `plugin-calc`/`plugin-lp`. The catalog/LP/learn/study
CLI tools are historical.

- [x] Remove `crates/plugin-agent`; update workspace/README/testing docs.

## P1.17 `plugin-bash` (`0108`)

The bash grammar, `bwrap` executor, and attested-catalog home are in
`crates/plugin-bash`; `rheo-reason` no longer exposes an `action` module.
`AgentPlugin` uses the existing `plan_action` hook.

- [x] `plugin-bash` crate, core `action` removal, bin imports, 4 crate tests.

## P1.16 `plugin-calc` before `plugin-lp` (`0107`)

Basic arithmetic/unit conversion is `plugin-calc`, registered before the LP
plugin; `plugin-lp` is LP-only. `rheo plugins` is `calc, math-lp, agent`.

- [x] `plugin-calc`, `CalcPlugin`, split `plugin-lp`, CLI/reader wiring, tests.

## P1.15 `rheo-lp` math library (`0106`)

Prompt arithmetic, units, and LP are one neutral library (`rheo-lp`), with the
reader keeping only the `Reply` adapter. The CLI `math-lp` plugin is real and
runs before `agent`; `--no-math-lp` is gone.

- [x] `rheo-lp`, reader adapter, CLI `resolve_pre`, `--no-math-lp` removal;
      math/agent order test, 23 CLI tests, workspace suite.

**Falsifier:** a normal question is answered by math; a document-grounded
optimization ignores the document; `--no-math-lp` still works.

## P1.14 Default `agent` plugin (`0105`)

Action prompts are planned and executed by the default `agent` plugin, not a
`--agent` flag. The former `bash-help` plugin is merged in, so `run <cmd>`
steps resolve attested flags from `--help`/`man`. The planner/executor lives in
`rheo_reason::action`; the CLI owns approval, JSON, and document basis.

- [x] `AgentPlugin`, `action` module, `--agent` removal, `tmpagent` test root.
- [x] Contextual how-to action prompts (shell context + framing stripped); payload `in it` tail dropped.
- [x] 22 CLI tests + 13 action-filtered library tests.

**Falsifier:** a question is hijacked; a plan runs without approval; a path
escapes the root; a flag lacks a help/man basis; `--agent` still exists.

## P1.13 Global library + BM25 ledger (`0104`)

The library directory is pure content: copied files and folder symlinks. A
single BM25 ledger next to it is the query cache (keyed by relative path,
validated by `(size, mtime_ns)`; corpus `avgdl` in the header; deterministic
tie-break). `add <file|folder>` ingests and syncs; folder PDFs convert to a
text mirror outside the folder (a sibling `.txt` wins); `ask` stat-syncs,
auto-converts new/stale folder PDFs, and prints ranked candidates (`--top N`);
`ls --index` / `ledger reindex` refit and re-embed; `rm` unlinks only — folder
contents are never deleted.

- [x] `crates/rheo-library` (dir/entry/ledger/bm25/ops), CLI shim, `ledger`
      subcommand, `--top`, folder + broken-link handling (`0104`).
- [x] 10 crate tests + 3 CLI library tests; `cargo build --workspace`.

**Falsifier:** empty folders accepted; `rm` deletes linked contents; same-size
edits pass; a corrupt ledger loads silently; a tie picks non-deterministically.

## P1.12 Ledger-grounded `suggest` (`0103`)

Opt-in `--suggest` on `ask` (the standalone `rheo suggest` command was later
removed; suggestion-intent prompts activate it automatically):
- **S1:** `suggest::queries` and `suggest::for_unknown` derive candidates from
  `FieldReport`, `IndexReport`, and `GraphReport`, and keep only queries
  verified to answer with citations through `reply_with_text`.
- **S2:** `suggest::for_reply` extracts attested command/code lines from cited
  `Verdict::Passages` rows, instantiates unattested user-quoted literals into
  redirection/stdin slots, and records `basis` (`src:p…`) plus `substitutions`.
- **S3:** Model proposer permanently on hold.

- [x] S1 + S2 (`rheo-read/src/query/suggest.rs`, `ask --suggest`),
      `0103`, 425 tests, 0 clippy warnings, daily 25/25, agent 36/36 citations.

**Falsifier:** a suggested query returns `unknown`; a template lacks a `src:p…`
basis; an unattested literal is substituted silently; default `ask` changes.

## P1.11 Procedural how-to passages (`0102`)

`Shape::HowTo` routes `how do/can/should/could/would i/we/you ` and `how to `
questions to scoped, exact-tier passages instead of `Shape::Intersection`:
attested quotes match directly, unattested quotes (`"hello cat"`) are dropped
from the search phrase and noted explicitly, trailing bare context (`in bash`)
falls back to the core phrase, and matching requires exact quote,
article-flexible phrase (`a`/`an`/`the`), or all content words in one sentence.
Answers carry `passages, not a procedure` and `src:p…` proofs; unattested
topics abstain. `READER_VERSION = 19`.

- [x] `Shape::HowTo`, quote attestation, exact-tier passage matching, `asks_how_to`,
      `READER_VERSION = 19`, and `how_to_questions_return_cited_passages_or_abstain`
      (`0102`); 425 tests, 0 false.

**Falsifier:** an unattested topic returns a passage; an unattested quote is
dropped silently; `How did X verb Y` or `How many` is captured by `HowTo`.

## P1.10 Prompt document routing (`0101`)

The default command routes to `ask` when a positional is a reader document
(`pdf`, `txt`, `md`) or when a prompt names one — `Use the file: <path>` or a
bare existing path (`./book.pdf who was luke?`). The clause is removed before
answering, `~` and `\ ` resolve exactly, and `.rhl` stays a program. PDF text is
extracted once into the cache keyed by canonical path and size.

- [x] Positional document routing and in-prompt marked/bare paths (`0101`).
- [x] Three CLI tests plus two `ask` unit tests; 424 tests, 0 false.

**Falsifier:** a `.rhl` program is diverted; a path with spaces is truncated; a
missing file is treated as a document.

## P1.9 Generic LP models and prompt optimization (measured, `0100`)

The generic `rheo-math::lp::Model` already covers min/max, equality, and arbitrary
linear constraints. `make` is a flow template, not the general surface. The next
layer is a declarative model with source ids and units, a multi-parameter
`study` binder, exact unit checks, and intervals for approximate values. Design:
[`docs/brainstorming/2026-11-22-generic-lp.md`](./docs/brainstorming/2026-11-22-generic-lp.md).

- [x] P1.9a Declarative `rheo_math::spec::Spec` with source ids, units, and
      intervals (`0100`).
- [x] P1.9b `rheo-agent study <spec.json> [--text <doc>]`: binds live
      `{"measure": "..."}` document measurements with page citations; refuses
      missing text or unattested measurements (`0100`).
- [x] P1.9c `rheo-math::units`: exact-rational unit table (length, mass, volume,
      time, area, energy, board measure, digital, currencies, named resources)
      and dimensional checks; mismatches refuse; unit calculations wired into
      `rheo-read` (`0100`).
- [x] P1.9d Soyster worst-case robust LP for explicit intervals (`A to B`,
      `{"lo", "hi"}`); vague qualifiers (`about 10`) and interval equalities
      refuse (`0100`).
- [x] P1.9e Domain-free prompt compiler (`rheo-read/src/query/optimize.rs`):
      20/20 gold across algebraic, workshop, diet, farm, cloud, staffing,
      budget, cutting, robust intervals, refusals, and document pass-through,
      plus document-grounded cutting on `Carpentry for Boys` (3 boards, p72)
      and 3 data-only `study` specs (`farm`, `diet`, `carpentry`), zero
      per-domain Rust (`0100`).
- [x] P1.9f Templates as data (`tests/gold/lp/*.json`); no Rust per domain.
- [ ] P1.9g Model proposer deferred; trigger is a blind model gold after P1.9e.

**Falsifier:** a new domain needs Rust; a coefficient lacks a span or unit; an
approximate value is exact; a model is infeasible.
**Losers:** per-domain modules, `make` as the universal surface, an LLM model
proposer now, exact-only coefficients.

## P1.8 Book measurement → LP (first gold, `0099`)

The guide is local (`sources/`, git-ignored). The reader answers measurement
questions with a span; `rheo-agent make --param action.resource=value` binds the
cited number into the model.

- [x] `how long/wide/high/large ...` measurement path with `Verdict::Measurement`;
      6/6 guide gold, 0 false.
- [x] `--param` override for one `consumes` value; the certificate covers the
      modified model.
- [x] First book+LP gold: 7-inch/37-inch/31-inch facing boards → `119/18` board
      feet → `make_table.lumber`; cost **27**, counts 2 tables / 3 chairs.
- [ ] A second domain (diet or farm) with two or three bound parameters.
- [ ] Unit normalization (inches/feet, grams/servings) with exact factors.
- [ ] Approximate phrases (`about 2`, `up to 15`) as intervals or refusals.
- [ ] A `study` command that binds several `@ask` results in one certificate.

**Falsifier:** a measurement without the dimension word; a param without a
citation; a plan that violates demand after the override.
**Losers:** measurement-as-conversion; auto-extracted catalogs; uncited params.

## P1.7 Math and LP (make plan wired, `0098`)

`rheo-math` is a workspace member with an exact `BigRational` core and an
optional `good_lp` + `microlp` MILP layer. `good_lp` is MIT, `microlp` is
Apache-2.0, both pure Rust; `default-features = false` avoids `coin_cbc` and the
C toolchain. The crate has 9 tests; the workspace is 387. It is not wired into
`rheo-read` or `rheo-agent` yet.

- [x] Exact arithmetic: parse/eval/format integers, decimals, fractions,
      percentages; division by zero refuses.
- [x] LP model and solve: bounds, constraints, integer variables, tolerance
      check, deterministic FNV-1a certificate.
- [x] 20-question calculation gold with exact answers, 0 false.
- [x] 10-model LP gold (transport, diet, budget, scheduling), 0 unsupported.
- [x] Wire `rheo-read` calculation questions; exact `Verdict::Calculated`
      (`0097`).
- [x] Wire `rheo-agent solve <model.json>`; a declared model returns a checked
      solution and certificate (`0097`).
- [x] Wire the catalog/plan layer to an LP: `cost`, `consumes`, `produces`,
      `integer`, `supply`, `capacity`, `demand`; `rheo-agent make` solves the
      three-goal gold at 37/21/36 with a certificate (`0098`).
- [ ] Combine make counts with the ordered plan: quantity from the LP, order
      from the boolean planner.
- [ ] A fourth unseen-document gold before any parser.

**Falsifier:** a native/C or non-permissive dependency; a float presented as
exact; a solution violating a bound; an unattested model.
**Losers:** HiGHS/CBC now, Clarabel for MILP, `lp-solvers`, `minilp`, a float
answer path.

## P1.5 Whole-document field (measured, `0094`)

The design is
[`docs/brainstorming/2026-11-22-whole-document-field.md`](./docs/brainstorming/2026-11-22-whole-document-field.md).
The field is a derived `FieldReport` over `IndexReport` + `GraphReport` +
`DocScope`, never a store.

- [x] P1.5a `FieldReport` per region: roster + kinds + claims + definition
      candidates + scope; reconstructs from the ledger; two field tests.
- [x] P1.5b Definition scope rank: a scope title that names the term outranks a
      later contextual usage; blind 19/20 -> 20/20 (`trait`), held-out p42
      definitions; 0 false.
- [x] P1.5c Phrase grouping from the roster: `Dzogpa Chenpo meditation` is one
      mention in yes/no; held-out 43/46 -> 46/46; no new false.
- [x] P1.5d `ask --what-if <row>=false` and prompt-derived `if`/`suppose`/
      `had`/`what if`/`without` forms: retracted row, changed answers, branch
      certificate; 12-row gold, 12 changed, 0 unsupported (`0095`).
- [ ] P2 parser: deferred. Trigger: a measured syntax residual after P1.5.
- [ ] P1.6 Reader → reasoner branch bridge: map the ledger to `BranchDelta` for
      arbitrary ground-atom retraction and a `.rheom` branch certificate; the
      row-level what-if (`0095`) is the measured first slice.
- [ ] A fourth unseen-document gold before any parser: the 46/46 and 20/20 are
      three golds, not general prose coverage.

**Falsifier:** the field moves no gold row; a field row lacks a span/proof; the
field needs a manual sync hook; a counterfactual changes a fact without a branch
certificate.
**Losers:** open-domain breadth, the P2 parser now, a persisted field store, a
chat UI before an auditable surface.

## P1.0 Consensus question form (measured, `0087`)

**Question:** when the plausible readings of a question disagree, should the
reader commit to one parse or abstain? The design is
[`docs/brainstorming/2026-11-22-consensus-question-form.md`](./docs/brainstorming/2026-11-22-consensus-question-form.md);
the measurement is
[`docs/decisions/0087-consensus-question-form.md`](./docs/decisions/0087-consensus-question-form.md).

- [x] Enumerate the plausible readings at the `Selection` level: top-score
      kinds, primary and opposite-side entities, no-mention when no entity.
- [x] Consensus gate: answer only when every non-empty reading selects the same
      answer slot and the same entities; disagreement is `unknown` with the
      readings.
- [x] Measure: Dune 30/30 and held-out 31/46 at the time (34/46 after the hyphen
      normalization); 3 ambiguous prompts that
      the single parse answered now abstain; 4 controls still answer; 370 tests.
- [ ] Full `QuestionForm`/`Binding` with relative/coordination/scope
      annotations; expose the binding in `--json` and the certificate.
- [x] Apply the gate to `first`, `aggregate`, `yes_no`, and `comparison`: an
      event-set consensus for first/aggregate; a kind-tie refusal for yes/no and
      comparison (`0092`).
- [ ] Extract English surface data into `lang/en` with no behavior change; a
      second pack only with a gold and a form-neutral check.
- [ ] Model tie-breaker only if the ambiguous set is material: shadow, gated,
      UDPipe 1 English (~15 MB, CC BY-NC-SA, downloaded, not committed);
      measure abstention reduction and wrong answers.

**Result:** the gate prevents a silent committed answer on the measured
ambiguity class without losing a gold answer.
**Falsifier:** the gate loses a correct control answer; an ambiguous prompt still
answers; a consensus of wrong readings hides a wrong answer.
**Losers:** a single committed parse; a model parser now; a confidence score; a
second engine per language.

## Robustness: held-out generalization (measured, `0086`)

**Question:** does the clause parser generalize beyond Dune, or is the 30/30 a
self-graded exam? The measurement is
[`docs/decisions/0086-heldout-generalization.md`](./docs/decisions/0086-heldout-generalization.md);
the two-tier/default design is
[`docs/brainstorming/2026-11-22-two-tier-proposer.md`](./docs/brainstorming/2026-11-22-two-tier-proposer.md).

- [x] 29 Atiyoga + 17 HTML5 Cookbook prompts, authored from the source before
      running; status plus cited page/quote, not a Dune event id.
- [x] Measured **31/46 at the time; 34/46 (0.74) after the hyphen normalization
      (`0088`), 0 false answers**. The 0.90 target is not met.
- [x] Residual: evidence/definition selection 6, identity/short name 3,
      morphology 2, definition-term phrase 1, possessive/relative definition 2,
      query slot 1.
- [x] P1.1a Blind definition gold: 20 `what is X` prompts on *The Rust
      Programming Language* (a third document), authored from the source before
      running; baseline **7/20 (0.35), 0 false** (`0089`).
- [x] P1.1b Definition claim/appositive extractor, **no replacement**: a
      cue-bearing sentence added to `claims` with the mention/passage rows kept
      as `evidence`. Blind Rust **7/20 → 16/20 (0.80)**; held-out **34/46 →
      36/46 (0.78)**; 0 false (`0090`). The four residual Rust rows are
      closure/lifetime/macro/trait section selection.
- [x] P1.2 Hyphen normalization: `self-light` / `self light`,
      `heat-assimilated` / `heat assimilated`, `accom- plishment` / `accomplishment`;
      keep the source surface in the row. Held-out 31/46 → 34/46, 0 false.
- [x] P1.3 Identity short-name gate with provenance: a unique two-token first
      name resolves (`Gurney`, `Mipham`, `Duncan`); a tie/title/modifier does
      not (`Paul`, `Baron`, `Bohr`); a one-mention candidate is a labelled
      mention (`Milarepa`). Dune 30/30; daily 25/25; 0 false merges (`0091`).
- [x] P1.4 Head/possessive/relative definition rules: an alias must cover the
      term head; `X's Y`/`X that is Y` requirements; appositive/parenthetical/
      colon/`Use the`/`allows for`/API shapes. Held-out 36/46 → 43/46 after
      P1.4, 46/46 after `0094`; blind Rust 16/20 → 19/20 after `0093`, 20/20
      after `0094`; 0 false (`0090`, `0091`, `0093`, `0094`).
- [ ] P2.0 `QuestionForm`/proposer seam; the deterministic proposer is the first
      implementation; the model is a tie-breaker, not the default; no new
      dependency.
- [ ] P2.1 UDPipe sidecar prototype, **no ONNX**; CoNLL-U/JSON lines; pinned
      weights; shadow mode; measure abstention reduction, held-out exact,
      p50/p95, peak RSS. Use the UDPipe 1 English UD 2.5 model (~15 MB,
      **CC BY-NC-SA 4.0**), downloaded into `training/parsers/` (git-ignored)
      with a pinned SHA-256; never commit it. The base install stays model-free.
- [ ] P2.2 Gate manifest `parser.gate = passed` keyed by model hash; `auto`
      resolves to the model only when it matches; `--no-model` forces
      deterministic. Base install model-free; `--with-parser` is opt-out.
- [ ] P2.3 Certificate `parser <name> <version> <hash>`; `--rebuild` re-runs the
      same parser and fails on a different one.
- [ ] P3 multilingual plan only: language module, UD model per language,
      per-language predicate frames, 20-prompt gold.
- [ ] P4 coreference only with a 100-pronoun gold at ≥ 0.95 and 0 wrong
      bindings.

**Gate:** P1 raises exact above the 0.60 regression floor on the same 46 rows
without a false answer; P2 changes a gate on the held-out gold, and the `auto`
path is enabled only with a matching gate manifest. The target is 0.90.
**Falsifier:** P1 fixes fewer than half of the 15 misses; the parser changes no
gate; a parser-proposed fact has no span; a resealed certificate passes with a
different parser; the `auto` path violates the latency/RSS budget.
**Losers:** a hard model dependency in the base install; default-on before the
gate; a model parser alone; the first mention as the answer; a prefix short-name
merge; ONNX; a hand-rolled full parser; a second ontology.

## Proof-carrying reader (done, `0083`)

**Question:** every reader answer should carry a source-attested certificate,
checked independently, instead of `proof: null` or an uncheckable trace string.
The meeting is
[`docs/brainstorming/2026-11-22-proof-carrying-reader.md`](./docs/brainstorming/2026-11-22-proof-carrying-reader.md).

- [x] Define the `reader 1` certificate: observed facts (`id`, `kind`, `page`,
      `roles`, `quote`), entities, and a text hash; quotes are checked against
      the text.
- [x] Emit from `rheo-read` and the profile path (`--cert`); the answer rows
      name fact ids or `src:pN:<hash>` proofs; no second store.
- [x] `check-reader <cert> --text <text>` verifies text hash, certificate hash,
      page, quote, role entity, and fact ids; a tampered quote/page/role/hash
      fails; unknown/refused carry no rows.
- [x] `ask --json` rows carry a non-null `proof` on both paths; the readable
      trace is retired.
- [x] Measured: Dune 1,094 facts / 166,599 B / 204 ms fast / 4.49 s rebuild;
      Bohm 130 facts / 40,167 B / 52 ms; certificate 0.72–0.75× `events.tsv`.
- [x] `check-reader --rebuild` re-runs the profile/reader extraction and
      compares every fact; a resealed role swap fails on both paths (`0084`).

**Gate:** tamper tests for quote, page, role, hashes, and text; **370 tests**;
daily 25/25; agent 32/32.
**Residual:** none for the local tamper model; the rebuild needs the same
roster/lexicon/profile settings, and there is no signature.
**Falsifier:** a resealed role swap passes the rebuild; an answer row has
`proof: null`; a proof-checked answer differs from the uncertified answer.

## Deferred

- **Same-prompt pronoun resolution** (P4): trigger is a frequent coreference
  residual in the held-out gold; its own pronoun gold, gate ≥ 0.95 and 0 wrong
  bindings. The 0.45 resolver in `0079` is the warning.
- **Multilingual** (P3): planned only; language module, UD model per language,
  per-language predicate frames; 20-prompt gold. No implementation now.
- **Two-tier proposer** (P2): the design is accepted; the base install stays
  model-free, `auto` uses a pinned/gated sidecar when installed, `--no-model`
  is the escape. The parser is measured on the same 46-prompt gold and deleted
  if it changes no gate.

## What was worth borrowing (DisCoCirc; measured, not adopted)

Source: *Talking quantum circuits* and
[`2301.10595`](https://arxiv.org/abs/2301.10595). The circuit/vector algebra is
not adopted; the engine stays symbolic. All three probes were run; full
evidence, wrong-binding examples, and falsifiers are in
[`docs/decisions/0079-discocirc-review.md`](./docs/decisions/0079-discocirc-review.md).

1. **Discourse-reference resolver — dropped.** The Dune ledger has 11,099
   pronoun rows; a number/kind filter resolves 3,397 to one candidate. A
   100-row hand-check is **45 correct / 55 wrong** (precision 0.45; gate 0.95).
   “Who possessed **her**?” has no antecedent in the question. Keep abstention;
   revisit only with a real 100-pronoun gold at ≥0.95 and zero wrong bindings.
2. **Narrative projection — dropped.** The Dune `--overview` is 345 B; the
   lossless `events.tsv` is 66,159 B (192×). A projection that preserves every
   event, role, page, and span cannot fit the ≤2× overview gate. The event table
   is already the lossless projection. Revisit with a sensible bound and a
   demonstrated continuity error the table hides.
3. **Circuit normal form — already satisfied.** `tests/gold/html5-paraphrase.rhl`
   plus `tests/html5_compaction.rs` already quotient body order, alpha-renaming,
   duplicate literals/facts, and subsumed rules: **2.16× clauses**, state and
   pointwise hashes equal. A surface sentence split is the translator’s exact
   mapping; the event id keeps the sentence hash by design. No new normal form.

## Done

- Closure on term answers, later activity on both paths, temporal profile from
  the schema, and a 48-query QA ledger over four documents (`0077`, `0078`).
- Profile interval state model: `state` relations and `--as-of`; the synthetic
  `alive → dead → alive` corpus answers p1 alive, p2 dead, p3 alive, with the
  interval derived from the event table (`0080`). Gate:
  `profile_state_interval_answers_as_of`.
- Dune relation/role gold: 48 hand-checked rows and a deterministic NP/clause
  parser; patient **0.08 → 0.98**, exact **0.06 → 0.96** (`0081`); two
  structural rows remain. Gate: `dune_role_gold_measures_binding`.
- Prompt clause rules (`0085`): a multi-sentence prompt answers its last
  interrogative; a relative or infinitive verb is not the matrix kind; a
  possessive names the possessor, not the head noun; coordinated entities
  compile per entity and intersect. 30-prompt Dune gold **30/30 exact, 0 false
  answers**. Gate: `dune_prompt_gold_answers_or_refuses`.
- Scientific/philosophical QA on *The Undivided Universe*: 22 questions; TOC and
  index passages filtered, term questions no longer refuse a capitalised term,
  “what does Bohm say about X” is an About query (`0082`). Gate: the ledger;
  daily 25/25; agent 32/32.
- Reader certificates: `reader 1`, `--cert`, `check-reader`, non-null row
  proofs; tamper gate; Dune 166 KB/204 ms fast, 4.49 s rebuild (`0083`,
  `0084`).
- Document reference is a no-op; a foreign document refuses; a profile falls
  back to discovery for a shape it cannot express.
- LLM tool contract: [`rheo.tools.md`](./rheo.tools.md).

## Guardrails

- One document per question; one ledger.
- Every answer keeps rows, spans, and the proof obligation.
- No model in the default path; no summary, no paraphrase.
- A caveat is a fact about the answer, not a mood: it must be derivable from the
  ledger.
- No per-kind code branch outside the declared schema.

## Falsifier

A reader takes an answer as final or as world-complete when the qualifications
say otherwise; or a foreign document is answered from this ledger. A natural
question is answered wrongly, or refused where the document attests it.

## Definition of done

A user asks a question about one document, gets rows with pages and quotes, and
sees (a) what the cue matched, (b) what the set excludes by label, (c) whether
the fact is an event or a state, (d) later activity in scope, and (e) the page
boundary — or `unknown` with the missing link.
