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

# Exact arithmetic, LP, linear algebra, logic riddles, and seeded probability.
./target/release/rheo ask "What is 12% of 80?"
./target/release/rheo ask "Solve the system: x + y = 5, x - y = 1. What is x?"
./target/release/rheo ask "Socrates is a man. Every man is a mortal. Does it follow that Socrates is a mortal?"
./target/release/rheo ask "2d6: sum 7"

# Code: explain, audit, check, and gate a rewrite.
./target/release/rheo ask "explain separator_key in crates/rheo-reason/src/synth_body.rs"
./target/release/rheo ask "audit crates/rheo-read/src"
./target/release/rheo ask "check crates/rheo-reason/src/synth_body.rs:separator_key"
./target/release/rheo optimize crates/rheo-reason/src/optimize.rs
./target/release/rheo optimize crates/rheo-reason/src/optimize.rs --write
# Directory preview lists dead-code candidates; --write deletes only versioned
# clean targets behind the suite gate and .rheo/undo snapshot.
./target/release/rheo optimize .

# A whole-file change (the common case): the goal, the suite, and a red-before.
./target/release/rheo heal src/lib.rs --from new.rs --goal "returns the sum of values"

# A multi-file patch: the receipt, the suite, the red-before, then the copy.
./target/release/rheo heal --diff change.patch --goal "returns the sum of values" --write

# Feature document or explicit Feature: prompt → reviewed, cited additive code.
# Preview is the default; --write applies only through the ChangeSet gate.
./target/release/rheo generate doc.md --root ./new-project --json
./target/release/rheo generate doc.md --root ./new-project --write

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

# Learn a text-free shape model locally (stored under ./models/, git-ignored).
./target/release/rheo train library            # shape + domain models
./target/release/rheo train crates/rheo-host
./target/release/rheo train usage --root .
./target/release/rheo train domains library    # domain model only
./target/release/rheo train domains --root docs
./target/release/rheo model stats
./target/release/rheo model construction
./target/release/rheo model domains
./target/release/rheo model retract <domain_id> --reason "..."
./target/release/rheo model verify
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

**An LLM can propose; Rheo heals and admits.** A proposal is a `(goal,
change)` pair. Rheo reads the goal as a `Spec` and the change as a
`Body`/`Spec`; the change is admitted only when the two are the same operation
and the goal does not contradict the attested complex. A mismatch is a
two-citation finding: Rheo completes a missing test or guard, narrows an
overbroad diff, or repairs a contradiction, and keeps the original in the
ledger. The goal is the authority.

`receipt --assess FILE:FN --goal CLAIM` compares; `--heal` previews;
`heal ... --write` applies through the crate suite and restores on red. The
prose half is `receipt --assess FILE --prose --goal CLAIM`. Ten adversarial
cases are in `tasks.md`.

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
- **A global library with a ranked CLI winner.** Add files or folders once; a
  normal CLI prose question ranks the searchable documents and loads one
  entry. `--reader NAME` narrows the pool to one entry (e.g. `rheo ask -p
  "what is a canvas element" --reader html5-pocket-reference.txt`), and `--all`
  is the explicit scope quantifier, not the default. `rheo serve` without
  `--reader` keeps the whole-library scope (decision 0134). The library is the
  domain, not truth.
- **A learned shape model, not a corpus compression.** `rheo train library`
  and `rheo train <dir>` write ignored `./models/shape-model.rheom` plus a
  companion `shape-model.manifest.json` that caches trained file hashes and
  extractor version. The model stores only normalized schemes, typed slots,
  relation edges, and provenance digests/locators — no prose, definitions, or
  code bodies. Unchanged files are skipped by content hash; changed files are
  re-analyzed and new shapes are merged append-only under a new `parent_id`.
  Learned shapes are `Inferred` proposals: they can reorder library
  candidates for the question form (and report the `model_id` on the answer),
  but proofs, source spans, suites, and `ChangePlan` gates remain the authority.
  **Construction shapes** (`scheme: construction`) carry a nested role skeleton
  such as `Seq[Init, Loop(condition, Seq[Input, Logic, Render])]`, typed slots,
  phase constraints, surface bindings, and witnessed `composes_with`/`generalizes`
  edges; LGG requires specialization back to both witnesses. The bounded
  codegen consumer matches `game_loop` against a prompt, refuses a missing role
  by name, emits a deterministic Rust crate through the existing `ChangePlan`
  gate, and runs headless tick tests (init once, input changes state, resolve
  once per tick, render observes post-resolution state). Source documents also
  learn slotified `rule`/`law`/`equation` form shapes plus a compact line-range
  section index; domain training uses matching `rule`/`law`/`equation` sections
  to choose per-section extraction windows without storing source text.
- **A learned domain model, not copied prose.** `rheo train domains library`
  or `rheo train domains --root DIR` writes ignored
  `./models/domain-model.rheom` plus its manifest. A domain is a
  typed theory with canonical laws/rules compiled through the one `DomainPack`
  evaluator, source digests/locators, and an `Inferred` or scoped `Declared`
  tier; no source paragraphs or definitions are stored. Candidates are
  quarantined with named causes (`no_expectation`, `type_mismatch`,
  `counterexample`, `no_laws`, `description_only`, `unlicensed_source`, ...)
  unless they fill a typed expectation from existing domain or construction
  knowledge; promotion records a `ModelPlan` receipt naming the expectation,
  witness, and source hash. Model-only `ask` answers synthesize a canonical
  structural definition labelled `Inferred` with `model_id` and support digests;
  verbatim quotes refuse `no_licensed_source` without a licensed source.
  Shape-derived expectations carry the origin shape-model version and promotions
  record verifiable domain→shape links; `rheo model verify` checks both models
  and refuses dangling/stale cross-links. Both models share one learning
  substrate (`rheo_host::learn`) for source collection, PDF mirror resolution,
  canonical IDs, atomic pair saves, cache checks, and form/section parsing.
  Domain extraction is deliberately precision-first: books without a
  coherent canonical rule/equation theory never become active domains. A
  prose-only book with typed concepts/relations is quarantined as a text-free
  lexicon (`no_laws`, `lexicon-*` pack) for later law/expectation assembly;
  bounded natural conditionals (`If/When <copula/has atom>, then <atom>`) and
  unconditional copula/has sentences become canonical `classified_as` /
  `has_property` rules and facts. A conditional theory promotes only after an
  explicit typed expectation (a `requires` relation or construction role) and
  the `DomainPack` derivation gate; the learned conditional form guides
  extraction, never supplies a domain expectation by itself. A candidate needs
  a non-generic domain head and at least one law anchored to that head or a
  declared concept/kind; generic heads (`entity`, `great_example`, ...) and
  rule-local examples refuse (`untyped_domain_head`, `unanchored_theory`).
  `rheo model retract <domain_id>` appends a retraction receipt so a false
  positive stays in history but no longer answers. Compound, negated, pronoun,
  or non-copula clauses refuse instead of guessing. Library PDFs train through
  their fresh text mirrors without storing source prose.
- **Structured library induction and automated admission.** One shared
  document outline (`doc_outline`) owns normalized lines, markdown headings,
  fences, and recipe spans; one declarative schema table (`schema`) owns
  routes, upper-ontology kinds, role expectations, cue aliases, and allowed
  kinds. Structured books (recipe `Problem`/`Solution` blocks, page-form shell
  outlines with `$ ` prompts, page-form technical language declarations,
  generic markdown headings/bullets/declarations, and numbered page outlines
  with explicit definition/axiom/theorem/proposition/article/section claim
  blocks) emit text-free typed units
  and an `AdmissionEvidence` receipt stored once in the model evidence ledger.
  Ranked schema projections record structural density, heading cues, and
  distinct vocabulary cues; the highest supported projection supplies the
  primary schema and secondary projections remain evidence for cross-domain
  contributions. The structural router supplies schema expectations
  (`router:markup`, `router:shell`, `router:language`, ...), so root domains
  need no authored `expects/3`. Admission requires normative
  support, typed relations/recipes/signatures, 100% span replay, held-out
  section precision/recall ≥90% from training-only roles/types, and
  consistency; failures quarantine by
  name, stale auto-domains auto-retract with receipts, and license is
  provenance only. A pure admission-plan function decides auto quarantine,
  retraction, expectation, and supersession. Optional
  `<source>.proposals.json` sidecars accept LLM-proposed units only after
  `line:N` replay and label failures `Hypothesized`. Code regions (fences and
  page-form code blocks) bound JS/TS declarations so recipe examples and math
  notation do not route a book as a language. Reference-style markup books
  extract bare element/attribute entries without recipes; HTML5 Pocket
  Reference links as `covered_by html5`. Library v25 yields auto domains
  `html5`, `bash`, `go`, `rust`, `ethics`, and `bun` alongside the blessed
  branches; `calculus`, `constitution`, `wgsl`, and the HTML5 reference become
  `covered_by` links without overwriting blessed domains, and scoped
  `invokes_command`/`uses_term`/`example_instance`/`implements_contract`
  contributions feed active domains without polluting target packs. Explicit
  theory claims emit `asserted_claim` rules alongside the anchored
  `uses_component` fallback; shape-model section forms guide theory claim
  exploration (`shape_forms` evidence), and domain-discovered generic forms
  flow back as domain-neutral shape records/provenance while the shape model
  stays free of domain names/kinds/laws. One declarative shape-schema table
  owns slots/cues, surface bindings carry cues with source hashes, and `model
  stats` reports support by scheme with supported shapes ranked ahead of
  single-source witnesses; repeated family shapes generalize via LGG with
  witnessed `generalizes`/`specializes` edges, and form retrieval can consume
  support-ranked shape cues. The domain model carries canonical term and
  claim/rule fingerprint ledgers with distinct-source support, exact spans, and
  named conflict/consistency receipts; duplicate books resolve to verified
  `covered_by` witnesses by name or evidence overlap; `model stats` publishes
  ledger support histograms and receipt counts. Domain training orders sources
  by curiosity, gates deterministic hypotheses on held-out/counterexample
  evidence, records usefulness ablations and two-way model exchanges, and
  prints the exploration table. One append-only `learning-ledger.rheom` records
  observe/propose/judge/conflict/exchange/ablation events; `rheo model ledger`
  inspects the chain, cache hits require source observation events, and
  `model verify` replays ledger projections; `rheo ask --model-only` answers
  from the trained model even when library books exist, and `rheo model findings
  [QUERY]` / `--code FILE` expose canonical term, claim, form, and code-contract
  findings with exact spans. Manifest/report partitions explain
  each source as admitted, covered_by, quarantined, refused, or no structured
  surface.

- **Authored core and blessed branch domain packs.** `domains/core.rhl` is a
  blessed canonical DomainPack for bootstrapping: upper-ontology terms/relations,
  core rules, and typed `expects/3` role expectations. `domains/catalog.json`
  declares blessed branches with required license/curator/source/parent
  metadata and held-out derivations verified at load: formal logic (forall x:
  Calgary, CC BY 4.0), mathematics, calculus (OpenStax Calculus Volume 1,
  CC BY 4.0), Clifford algebra, common law (Blackstone, public domain),
  constitutional law (US Constitution, public domain), and WGSL
  (`tour-of-wgsl.md`, BSD-3-Clause). Parent packs may declare child role
  expectations; a pack's own expectation cannot approve its own candidate.
  `rheo train library` trains shape + domain models and defaults to core +
  catalog when present (`rheo train domains library` is domain-only;
  `--core FILE`, `--blessed-catalog FILE`, `$RHEO_DOMAIN_CORE` override).
  Text normalization (`learn::normalize_text`/`normalize_document` and
  `ocr_noise_reason`) repairs ligatures/soft hyphens/NBSP/repeated page
  furniture and skips damaged OCR lines while keeping line citations stable.
- **One envelope across CLI, service, and MCP.** The same status, rows, cites,
  reason code, and `next` step; an older sibling reader is a `stale_reader`
  refusal, not a silent old-shape answer.
- **Deterministic and local.** The engine is CPU-only, starts no process, and
  is content-addressed. A change is an interval; a repeated claim is one atom
  with many spans.

The measured state, the open acts, and the losers are in
[`tasks.md`](./tasks.md); the boundaries are in **What it refuses** below.

## Two hemispheres, one agent

The division is pattern vs. derivation, not model vs. engine.

- **The LLM is the right brain.** Broad, fluent, associative; it proposes the
  body, diff, or paragraph on the explicate surface.
- **Rheo is the left brain.** Exact, structural, accountable; it reads the
  goal, checks the change, heals the mismatch, and admits only the lawful form.

Neither is the whole agent. An LLM without Rheo is a confident draft with no
witness; Rheo without the LLM is a gate with nothing to admit. Together:
**propose, heal, admit.** The metaphor names two strengths, not brains.

The LDE is not better at everything. It is better where a wrong answer is
expensive and a cited refusal is useful. It predicts the derivation, not the
token; its reach is its laws, not a training corpus.

## The six acts

One engine, six acts, one contract: every claim a span, every inference
labelled, every act a witness, every unanswered question a named refusal.

| Act | The question | The witness | Example |
|---|---|---|---|
| **Observe** | What does the source say? | Every clause has a span; unparsed input is kept. | `rheo ask book.pdf "who was possessed?"` |
| **Verify** | Is it consistent and supported? | A two-citation receipt, a checked proof, a green oracle. | `rheo ask "check src/lib.rs:fn"` |
| **Compact** | What is the smallest set of distinctions? | A re-read ledger diff of zero, or the suite and the oracle. | `rheo ask "simplify src/lib.rs"` |
| **Summarize** | What is the essential form? | Exact spans; a labelled lossy projection, not the invariance witness. | `rheo ask book.pdf --overview` |
| **Heal** | What is the minimal repair? | The covering test red before, green after. | `rheo-lint --fix .` |
| **Generate** | What body realizes the spec? | A cited `FeatureSpec`, deterministic generator, and the project suite. | `rheo generate doc.md --write` |

`rheo demo <DIR>` runs all six through the shipped binary; each line cites, and
`acts: 6/6` with `unsupported: 0` is the gate.

The acts are not a pipeline: one complex, many projections. **Observe** is the
reader and census; **Verify** the contract, consistency, certificate, and
reference checks; **Compact** the cut; **Summarize** the labelled reading
render and cited essence; **Heal** the red→green repair; **Generate** the
inverse `Spec` → body/route/sentence, proved by the same key.

## The discourse graph

A text's own relations answer with exact cites, or refuse:

```bash
rheo-discourse docs/philosophy.md \
  "How does the implicate order differ from the explicate order?"
```

`define`, `compare`, `why`, `example`, and retrieval. A comparison is the
minimal contrast naming both sides; a retrieval prefers a definition or
contrast; a why-question matches the argument's conclusion by the span-free
`Spec` key. Every quote is a span; an unanswered question is a refusal.

The OpenAI service answers the same over an attached text. Attached code uses
the declaration line for `explain`/`describe`/`audit` and `check lib.rs:fn`.
`report <dir>` returns the cut ledger; a library term comparison returns the
cited JSON envelope. An `update function ...` chat turn is read-only; `...
and overwrite` applies it through the suite.

## The one complex

Prose and code share one contract IR. `CoreIR` lowers every body to eight
primitives — `Atom`, `App`, `Let`, `Branch`, `Fold`, `Loop`, `Seq`, `Law` — so
a prose mechanism and a code body can be the same operation. `Spec`, `Effect`,
and `Span` carry the claim, its effects, and its source; `Spec::key()` is the
ordered effects without the span, and the sentence is provenance.

The same key crosses domains: a real map+reduce and an authored claim; the real
`exclusive::discover` filter_map and an authored claim; a real guard and a state
claim; a conditional value and a guard-return; the lint's route spec and its
SQL body. A composed route spec (`kind: composed`) synthesizes one SQL
statement and one witness. The paired table covers 21 accepted operations, names
0 open gaps, and pins 4 tested refusals with falsifiers; a new unpaired
operation fails the gate.

The guarantees:

- **Exact finite closure** — function-free Datalog with a least fixpoint:
  decidable, reproducible, order-independent.
- **Provenance per derivation** — every answer points at a rule, premise, and
  span.
- **A checked certificate** — `.rheom` carries the closure and hashes; `check`
  verifies every step, tier, interval, and root without re-running it.
- **State as an interval** — change is not contradiction; `--as-of` decides.
- **`Unknown` is an answer** — a well-formed question the ledger cannot settle
  abstains with the missing link, never a zero or a guess.
- **Every cut and rewrite carries a witness** — prose re-extracts the ledger
  and demands zero diff; code demands a green suite plus a live oracle; logic
  demands an unchanged closure hash and a verified proof.

## What is proved today

The measured state is in [`tasks.md`](./tasks.md); the demos are
[`docs/experiments/2026-12-11-six-step.md`](./docs/experiments/2026-12-11-six-step.md)
and [`docs/experiments/2026-12-11-discourse.md`](./docs/experiments/2026-12-11-discourse.md).

**Code and contracts.**

- Surface classes: two-citation `contradicted`, `duplicate`, and `inert`
  receipts; `rheo-lint --routes` prints them. A public verb whose body is a
  read is `contradicted`; a local sum is coherent.
- Six-step: one Rust project ran observe, verify, compact, summarize, heal
  (red 7 vs 6 → fold), and generate (`count_values` + test, suite green). The
  same fixture took a **49.0%** duplicate+dead cut with a replayed certificate.
- Cut: cockpit `qoder_native_profile.rs`, 227 lines, **100%**, 6 compiler dead
  items, suite green before and after. `report` prints removed/retained spans,
  the covering-test oracle, the suite, and the lines/chars removed; a prose
  document adds the cut sentence/page, retained first page, zero-diff oracle,
  and characters removed.
- Verify/heal: the LSP reference oracle returns `Live`/`Dead`/`Unknown` (a
  missing server is `Unknown`, not `Dead`); `check cut` replays a recorded cut
  without re-running it; `repair/v1` records the red/green/edit digests, the
  frozen covering test, and the undo. Real red→green repairs include glow,
  miniflux `parseItemIDsFromRequest`, and the `clifford` `# Safety` docs.
- Generate: quantifier, `first`, `group_by`, `dedup`, and composite
  filter+map+sum requests write the body and a derived covering test; the
  applied crate is 2 green; expected values are evaluated from the body.
- Feature codegen: `rheo generate` parses explicit `Feature:` rows, reviews
  them against a project, and previews cited `Generate` rows; `--write` applies
  through the `ChangeSet` gate. Authored game-codegen corpus: the Pacman
  document (8 features, 1 program row) generates the maze family with 17
  non-test bodies and 9 tests, reviewing 8/8 implemented; a paddle-ball-brick
  prompt selected by behavior (paddle + ball + brick, not the name) generates
  11 non-test bodies and 8 tests. Name-only "breakout" and pong's
  bouncing-ball motion are named gaps; this is not general game synthesis.
- **Certified dead-code compaction.** `optimize <dir>` previews removable dead
  functions and private files from one shared LSP workspace ledger (compiler
  `dead_code` + zero LSP references + name-scan guard). `--write` deletes only
  when the target file's contents are tracked in `HEAD` and clean; before bytes
  are snapshotted in `.rheo/undo`, `cargo test` is the oracle, and a red tree
  restores the cut. Unversioned, dirty, staged, ignored, or non-git files are
  reported `removable (unversioned; not deleted)` and never mutated. `pub` API,
  trait/impl methods, FFI/`no_mangle`/`extern`, `cfg`-gated, macro/test-reached,
  and generated/vendored items stay guarded. `codegen`/`heal` never delete.
- **LSP-backed API reuse.** `generate`/`heal` resolve a typed need against
  existing project utilities first, then installed dependency crates, then the
  standard library through LSP completion/auto-import; missing or ambiguous LSP
  is `Unknown`/clarify, never a guessed call. Reuse preserves signatures, docs,
  and tests, applies the server's import edit, and records `reused_apis`,
  `imports_added`, and custom lines in the receipt. The old template remains a
  labelled fallback; no network dependency is installed and global-library
  prose is never code authority.
- **Missing-concept lookup.** When a feature gap names a missing component, codegen
  asks the global library for the concept and attaches cited passages (document,
  page, quote) from every matching book to the gap. The lookup is advisory
  reference material: it never turns book prose into code or truth; the gap
  remains until a declared law or template can discharge it. How-to questions
  from the implicit library use the same multi-book retrieval; a book-backed
  code example tries candidate books in order until one has a matching listing.

**Prose and discourse.**

- The discourse graph answers `define`, `compare`, `why`, `example`, and
  retrieval with exact cites or refuses: 16 hermetic tests, 265 `rheo-read`
  lib tests, and a book-scale gold over *The Undivided Universe* 4/4.
- The lossless span cut is 8.90% (safe causes) / 8.18% mean (40 docs), with a
  17.37% aggressive bound; the candidate class is kept, so ≥40% lossless is
  refused. The 60.2% reading condensation is labelled lossy.

**Service and adapters.**

- The OpenAI service returns the discourse answer as text or
  `{status, kind, answer, cites}`; attached code `explain`/`audit`/`check` and
  codegen preview/apply run through the same gate; a failing suite restores.
- WGSL is read-only: `dzog3d/rheo-dzog-render/src` is 14 files / 261 functions
  / 0 refused; `audit` checks unused helpers, depth, dynamic indexing, arrays,
  texture samples, struct copies, and `array<T, N>` against a sibling `MAX_*`;
  `check` and rewrites refuse (`WGSL reads`).

**Focus.** Human language + Rust; TS/Go are on hold. Open acts are the
apposition/glossary and Rust verb surface, general `Spec` pairing beyond the
mapped sum, the platform-specific dead body, and synthesis beyond the
count/sum/route fragment. They are named, not hidden.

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
- **Codegen is bounded and additive.** `generate`/`generate_code` needs an
  explicit `FeatureSpec`; an ambiguous input clarifies, a defined feature with
  no deterministic backend is a named gap, and generated writes never delete
  or overwrite. A global-library lookup on a missing concept cites reference
  passages only; it never admits prose as code. Only the authored maze/Pacman
  and paddle-ball-brick/Breakout behavior families are measured; arbitrary game
  prose and general high-level synthesis refuse. `heal` is the corrective
  gate; `optimize` is the separate deletion/fold path.
- **Deletion needs a witness and a versioned clean file.** A dead-code cut is
  refused unless compiler diagnostics, zero LSP references, and the name-scan
  guard agree; a whole-file cut also needs an unreferenced private `mod` and no
  `include!`, manifest, build-script, or string path. `optimize --write` refuses
  unversioned/dirty/staged/non-git content. Version control is durable
  recovery; `rheo undo` is only the session-local last-plan snapshot and restores
  a cut only when nothing changed afterward. There is no dedicated deletion flag; the read-only `audit --dead-code` report remains a separate alias over the same ledger.
- **One project session and one witness oracle.** A `ProjectSession` pins the
  canonical root, `rheo.toml` policy, frozen paths, skip list, and content
  snapshot; `WorkspaceView` caches the shared read derivations (pages, census,
  contracts, drift, dead-code/surface, LSP) behind that snapshot and refuses
  stale cache hits. Plan receipts and MCP envelopes carry the snapshot id, and
  stale reads refuse. Every admission gate runs a declarative `OracleSpec`
  (`command`, `shell`, postcondition, or file-set postcondition) and records a
  structured `Witness` with red-before, red-compile classification, baseline
  failures, output digests/tails, and before/after file hashes. Worktree
  content/diff gates store their green/red pair witness in `content/v1` and
  `diff/v1` receipts alongside the final plan witness.
  `receipt --verify --replay` re-executes the witness; `gate --plan` refuses a
  missing, failed, stale, or tampered witness.
- **One change transaction for every mutation.** `optimize`, `heal`,
  `generate`, content/structured writes, the typed `change` operation, and
  agent edit plans emit a `ChangePlan` with a deterministic `plan_hash`, cited
  rows, before/after hashes, pre/postconditions, workspace snapshots, one
  `.rheo/undo` snapshot, one fresh oracle pass (`fresh_oracle`/`oracle_passed`),
  restore-on-red, and a `change-plan/v1` receipt under `.rheo/plans`.
  `receipt --verify` checks the plan hash, fresh-oracle flag, witness,
  contract digest, and current touched-file after-images; it verifies
  historical receipts through `parent_plan_hash` lineage rather than requiring
  the whole workspace snapshot to match. `gate --plan` accepts a verified
  applied plan as a witness; `undo` restores the mixed plan byte-for-byte.
  Deletion still requires versioned-clean source; preview is the default.
- **API reuse is compiler-verified, not prose-guessed.** A candidate with only
  documentation overlap is not admitted, an uninstalled crate cannot be
  selected, a compatible project utility is preferred, and ambiguous or absent
  LSP resolution refuses or falls back to a labelled template. The compile/test
  gate decides acceptance, not the resolver.
- **A how-to question does not execute an unrelated book example.** A
  book-backed code example must match the request's artifact words (two for a
  multi-word artifact, one for a single-word artifact; generic "hello world
  output" may use the document's canonical example); when no listing matches,
  `ask` names the refusal instead of falling back to an unrelated opening
  example, and prose extracted after a code block never leaks into the heredoc.
  An implicit-library how-to cites matching passages across multiple books;
  explicit folder/reader/file scope stays scoped. A contextual how-to with a
  literal file keeps its file action.
- **A missing input is named.** A missing lexicon is a skip (a failure under
  `RHEO_REQUIRE_INPUTS=1`); a missing LSP is `Unknown`, not `Dead`; a missing
  corpus is named, never silently green.

The full ledger is `tasks.md`; the settled choices are `docs/decisions/`.

## For agents

Rheo is read-mostly with **one mutation**. The loop is read → plan → write →
verify; every answer carries spans, every refusal names a next command, and
nothing is written without `--write` (CLI) or `edit` (MCP).

### The CLI, by task

| Want | Command | Exit |
|---|---|---|
| What is this tree? | `rheo ask "report ./"` | 0 |
| What does this function do? | `rheo ask "explain src/lib.rs"` | 0 |
| Does the body match its docs? | `rheo ask "check src/lib.rs:main"` | 0/2 |
| Is this goal witnessed? | `rheo receipt --assess src/lib.rs:main --goal "returns the sum"` | 0/1/2 |
| Review a patch, read-only | `rheo receipt --diff change.patch` | 0/1/2/3 |
| Apply a change | `rheo heal … --write` | 0/1/2 |
| Preview or add cited code | `rheo generate <doc\|prompt> [--write]` | 0/1 |
| What is in this image or clip? | `rheo ask "assess shot.png"` / `"assess clip.mp4"` | 0/3 |

`ask` routes the read prompts: `report`, `explain`, `check`, `audit`,
`simplify`, `compact`, image, and prose. `@path` names a document target:
`rheo ask '@docs/philosophy.md How does the implicate order differ from the
explicate order?'`. The code verbs take the path directly; read prompts never
write.

```bash
rheo ask "report ./"                    # guide, operations, duplicates, tests
rheo ask "explain src/lib.rs"           # one line per function
rheo ask "check src/lib.rs:main"        # body vs doc, with spans
rheo ask "audit src/room.wgsl"          # WGSL: fn names, contracts, mechanisms
rheo ask "assess shot.png"              # local vision model; advisory
rheo ask "assess clip.mp4"              # 4s max; 4 sampled frames
```

WGSL is read-only: `audit` and `explain` work; `check` and rewrites refuse with
`WGSL reads`. `report` also prints `tests N public · M untested (lexical)` as a
worklist, not the LSP law.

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

# Feature document or explicit Feature: prompt: cited additive code, preview.
# --write applies through the same ChangeSet gate; existing targets refuse.
rheo generate doc.md --root ./new-project --json
rheo generate doc.md --root ./new-project --write
rheo generate --prompt "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: \`maze\` runs" --root ./new-project

# Optimize a file or project: certified rewrites, preview.
rheo optimize src/lib.rs
# The same combined operation under its other names.
rheo simplify src/lib.rs
rheo condense notes.md

# WGSL: static safe cuts (unreachable helpers, duplicate pure lets).
rheo optimize room.wgsl

# A prose file condenses only under the reader's invariance witness.
rheo optimize notes.md
# A shortened summary (labelled lossy; drops detail); --write saves a copy.
rheo optimize notes.md --lossy --write
# Summary is a different effect: condensed prose, read-only.
rheo summarize notes.md
rheo overview src/lib.rs
```

- **Additive codegen is not an optimizer.** `rheo generate` parses a document
  or explicit `Feature:` prompt into cited `FeatureSpec` rows, reviews them
  (`implemented | missing | broken | ambiguous`), and previews cited
  `Generate` rows with an oracle. `--write` uses the same `ChangeSet` gate:
  safe root, before-hash, oracle, restore on red. It never emits `Delete` and
  never overwrites an existing file; `heal` is the corrective `Update` gate
  and `optimize` is the separate deletion/fold path. An ambiguous prompt
  returns a `clarify` response; a missing backend is a named gap.
- **Commit first.** The tree must be clean; `--base REV` writes against an
  older revision. The apply happens in a sibling worktree; your tree is
  untouched until the copy.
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
  `--lib`/`--bins`. A test-only diff is `coverage`, not a repair. A whole-file
  `.py` write is syntax-gated; the diff write handles `.rs`/`.md`/`.txt`.
- **Refusals write nothing.** `1` is a refusal (suite, weak red, frozen path,
  scope); `2` is a contradiction. Each names a next step; JSON carries `next`.

**Why this is not a linter.** A linter judges the new code. Rheo also judges
the test: it reverts the production change, keeps the test, and runs the suite.
The test must fail. If it still passes, the change is unwitnessed:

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

The registry advertises **`ask`**, **`edit`**, **`optimize`**, **`summarize`**,
**`generate_code`**, **`inspect_media`**, plus the canonical **`change`**
(edit/optimize/generate over one `ChangePlan`), **`undo`**, **`verify`**, and
read-only **`gate`** tools. The server is named `rheo`, so agents see
`rheo.ask` — no double prefix. `ask` is read-only (report, audit, explain,
check, simplify); `edit`/`change` take a whole file or unified patch and
refuse without a discriminating test; `optimize` previews a code fold, dead
cut, or prose condensation, with `write` for the gated write; `summarize` is
read-only; `generate_code` exposes `document` or `prompt`, `root`, and `write`
for cited additive codegen; `inspect_media` assesses an image or short video;
`undo` restores the latest session plan; `verify` verifies a receipt/plan
hash and after-images; `gate --plan` accepts a verified applied plan as the
read-only witness. Calls execute in-process through one typed dispatcher and
return `structuredContent` beside text; the pre-rename names (`rheo_ask`,
`rheo_write`, `rheo_inspect_img`, `rheo_inspect_video`) remain aliases,
`read_image` and `read_screenshot` alias `inspect_media`,
and `RHEO_BIN` is the explicit diagnostic override. A refusal returns
`isError: true` and the named reason. After a rebuild,
`scripts/restart-mcp.sh [--build]` reconnects the workspace, `$HOME`,
`~/.config/opencode`, and the `../dzog3d` sibling; add paths with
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

`rheo ask "assess shot.png"` runs a local vision model once per image and
prints the overall scene, objects/regions with approximate boxes, and oddities.
It is an **advisory observation, not attested reasoning**; boxes can exceed the
frame and are checked. JPG/JPEG/PNG; a video is `.mp4`/`.webm` up to **4
seconds**. The server decodes the clip at **6 fps** with 1024 image tokens and a
32k context; the one-shot fallback samples up to four frames. A longer clip
refuses.

A question with an image is the focus (`assess <path> for clipping`). One or
two frames max per request: `--panels 2` splits a two-column strip; `--roles
a,b` labels them; `--region x1,y1,x2,y2` scopes one box. Each crop is assessed
on its own; a comparison question refuses. Higher panel counts refuse, and a
fast grid check refuses a tiled composite of more than two frames (MCP `panels`
above two also refuses instead of silently dropping it). MCP `inspect` is the
shortcut.

**Requires** `llama-server` (llama.cpp), the Gemma-4-12B model + projector, and
optionally the MTP draft head; the one-shot fallback needs `llama-mtmd-cli`.
`RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`, and `RHEO_VISION_DRAFT` default to
the installed `/mnt/storage/models/llama.cpp/gemma4` assets; override via the
environment or `~/.config/rheo-llm/vision.env` (environment wins);
`RHEO_VISION_BIN` and `RHEO_VISION_SERVER_BIN` override the binaries,
`RHEO_VISION_DRAFT` optionally selects the MTP draft head (`off` disables it),
`RHEO_VISION_URL` uses an external server, `RHEO_VISION_PORT` sets the shared
port (8936), and `RHEO_VISION_SERVER=0` selects the one-shot CLI. A missing
piece names the override; it never falls back to prose.

Measured: first image request 5.9–7.9 s cold, 3.4–3.7 s warm; a 4-panel sheet
22.1 s; speculative decoding lifts generation from 62 to 121 tokens/s. Direct
video at 6 fps/1024 tokens: a 3 s clip 9.8 s, a 4 s clip 13.3 s; a 5 s clip
refuses in 0.05 s.

### The service (optional)

An attached document is a session source; a later discourse question reuses it,
and a resent attachment is re-extracted. With no `user`/`session_id`, the
service derives a stable fingerprint from the first user message; the session
file stores documents only.

The service is **loopback-only**. The auto namespace prevents accidental
cross-chat mixing, but it is not authentication: a malicious client can set
the fields or derive the fingerprint. Add authentication and server-issued
sessions before exposing the port.

JSON mode (`response_format: {"type":"json_object"}`) returns
`{status, kind, answer, cites}`.

```bash
rheo serve start --bind 127.0.0.1:8787 --root . --reader book
rheo serve status
rheo serve stop
```

### Rule of thumb

One change, one gate, one receipt. `report` chooses, `receipt --assess` checks
a claim, `heal` writes, `receipt --diff` reviews. A refusal is an answer: it
names the missing citation, failing test, or frozen path. A proposal has an ID,
both citations, its oracle, and a diff; apply it with `accept N` or `--yes`. A
cut write needs `--suite=<cmd>`; preview is free.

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
