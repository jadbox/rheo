# rheo-llm

**Exact, cited reasoning over prose and code — with no model in the answer path.**

> One complex, two projections, one order, one ledger.
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
>
> Deduction unfolds (⊓); Equivalence relates shadows (≡);
> Anti-Unification enfolds (⊔); Abduction probes the boundary (Δ).
> Form, not magnitude. Observed never upgrades; inference is labelled;
> unknown abstains.

`rheo` reads a document, a codebase, or both into one canonical complex of
typed facts, rules, intervals, and proofs. It answers queries over that complex
and returns `Unknown` when the premises are missing. Every admitted fact
carries a source span; every inference is labelled; every answer is a set of
rows you can defend or a named refusal. There is no token prediction, embedding
retrieval, or generated paragraph anywhere in the answer path.

```text
$ ./rheo ask children-of-dune.pdf "who was possessed?"
question: who was possessed?
plan: possession events (document: children-of-dune.pdf; scope: through p191)

possession events (source-attested; role: patient):
  - Alia — p79 — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen"
    [agent=Baron Harkonnen, patient=Alia]

caveats:
  - `possession events` coverage is the admitted subset; absence is not evidence of absence.
```

## What it is

Two things share one engine:

- **A discourse reasoner.** A document becomes a ledger of entities, events,
  roles, claims, numeric constraints, and spans. Questions are answered from
  admitted rows; a contradiction is reported with both citations; a missing
  premise abstains.
- **A symbolic code reasoner.** A function body projects to a contract and a
  mechanism sentence, and back. That projection drives `explain`, `audit`,
  `check`, `simplify`, and the project-level `condense` report.

The engine is `rheo-reason`. The CLI is `rheo`. A translator, a reader, an LSP,
and a language model may all **propose** structure; a source or lexicon gate
**admits** it; only the proof decides. The engine is CPU-only and executes no
process. The CLI is the impure boundary that reads files, approves plans, runs
commands in a sandbox, and observes effects.

### Where Rheo is structurally ahead

Rheo is not a competitor to a language model at generation. It is a
different category of artifact: where an LLM produces text, Rheo produces
certificates a third party can check without trusting Rheo.

| Capability | LLM failure mode | Rheo's proof |
|---|---|---|
| **Cited answers** (exact spans, page+sentence) | Fluent paraphrase, invented quotes | Quote is a substring of the source at a named span, or a named refusal |
| **Contradiction receipts** (doc vs code, guide vs manifest) | "Looks consistent to me" | Two-citation receipt — both spans, derivation stated |
| **Certified rewrites** (e-graph proof + compiled differential + mutant kills) | Plausible code, untested | Accepted only if the proof replays, compiled cases agree, seeded mutants die |
| **Exact probability** (finite-world enumeration) | Arithmetic vibes ("about 60%") | Exact `(favourable, total)` over surviving worlds |
| **Lossless compaction** | Summary silently drops or invents facts | Re-read ledger diff of zero claims/events/numbers, or the cut is refused |
| **Named refusals** | Confabulation under uncertainty | Closed disconnect kind + coverage + one typed next step |
| **Determinism** | Same prompt, different answer tomorrow | Hashes and digests; replays are byte-identical |

## Inspiration

- **David Bohm's implicate and explicate order** ([`docs/philosophy.md`](./docs/philosophy.md)).
  One operation is enfolded in many lawful surface forms. Compaction is the act
  of finding the smallest set of distinctions from which the rest unfolds; prose
  and code are two projections of the same order, not two systems.
- **Commander Data.** The target is reasoning to the essential function, not
  pattern matching: state the contract, cite the support, refuse what the
  evidence cannot settle.
- **A reaction to divide-and-conquer overcomplexity.** Humans and LLMs multiply
  local branches, copy-pasted helpers, and repetitive paragraphs. Rheo is built
  to ascend to the highest common law and fold scattered forms into their
  purest realization — when, and only when, a witness proves the fold.

## What it is useful for

- **Answers that must be defended.** Ask a question of a PDF, a text, or a
  library entry and get cited rows, support checks, and an explicit `Unknown`.
- **Document auditing.** Find contradictions between explicit claims, with both
  spans; separate a state change from a denial; weed dimensional or numeric
  conflicts.
- **Code comprehension and condensation.** Explain a body in one sentence, audit
  a file for what the reader can and cannot read, check a body against its own
  doc contract, and propose a smaller realization only when a law, a covering
  test, and an oracle agree.
- **Project review.** Read a repository's guide, entry points, and source, then
  report the operation basis, duplicate groups, and guide-to-body frontier.
- **A smart code tool for LLM agents.** Let an agent call `rheo` through its
  shell tool for exact analysis, gated optimization, and cited edits: the agent
  supplies the intent, rheo answers with rows or a named refusal, and nothing is
  written without a preview and an oracle.
- **An LLM-facing service without LLM truth.** Expose the exact engine over an
  OpenAI-compatible endpoint and MCP, so a client can call a reasoner instead of
  a generator.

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
   proof. Unparsed or unwitnessed input is kept, not silently dropped.

The fragment is deliberately small: function-free, range-restricted Datalog
with mandatory spans, validity intervals, stratified negation, and a proof DAG.
Anything outside it is a refusal, not an interpretation. Prolog is an oracle;
`egg` is a lab experiment; `rheo-algebra` is the one algebraic layer.

## High-level capabilities

| Capability | What it means |
|---|---|
| **Cited answers** | Rows with page and quote, or `Unknown` with the missing link. |
| **Exact finite closure** | Least-fixpoint Datalog: decidable, reproducible, order-independent. |
| **Provenance per derivation** | Every answer points at a rule, premise, and span. |
| **Checked certificates** | `.rheom` carries the closure and hashes; `check` verifies every step without re-running it. |
| **State as an interval** | Change is not contradiction; `--as-of` decides the state. |
| **Two-span contradiction receipts** | A finding names both supports, the derivation, and whether a cut exists. |
| **Exact arithmetic, LP, probability** | `BigRational` math, LP/MILP with tested relaxation, and exact finite probability and rolls. |
| **Code explain / audit / check** | One body becomes a sentence; a file becomes an inventory; a body is judged against its documented contract. |
| **Gated simplification** | A law's diff is previewed, re-read, tested, and applied with a backup. |
| **Project condensation** | A directory is read guide-first; operations, duplicates, and gaps are reported read-only. |
| **OpenAI-compatible service** | Chat completions with tools/SSE, plus MCP tools and resources over loopback. |
| **Sandboxed actions** | Plans preview, require approval, and run under `bwrap` with no silent fallback. |

### The engine's four questions

The design keeps four operations on one lattice of distinctions:

- **Deduction (⊓)** — what follows from the rules and facts.
- **Equivalence (≡)** — which spellings are the same operation.
- **Generalization (⊔)** — which instances share one higher law.
- **Abduction (Δ)** — the smallest missing premise that would settle `Unknown`.

Code and prose share one contract IR (`CoreIR`: `Atom`, `App`, `Let`, `Branch`,
`Fold`, `Loop`, `Seq`, `Law`), so a prose mechanism and a code body can be the
same operation. The current measured state — what is shipped, what is a slice,
and what is still open — is in [`tasks.md`](./tasks.md). The general-intelligence
aim is not met; the bounds are in the same file.

## Key CLI examples

```bash
# A cited answer, or a refusal that names what the ledger holds.
./rheo ask book.pdf "who was possessed?"
./rheo ask book.pdf "how many summarize events"
./rheo ask book.pdf --overview

# Deterministic question structure: scope, counts, thresholds, what-if.
./rheo ask book.pdf "who died in chapter 5"
./rheo ask book.pdf "did more than 2 summarize events happen"
./rheo ask book.txt "If Mipham had not summarized the meditation, who would summarize it?"

# Exact arithmetic and LP (not floats, not a guess).
./rheo ask "What is 12% of 80?"
./rheo -p "Maximize 3x + 2y subject to x + y <= 4, x <= 2, y <= 3"

# Exact probability and seeded rolls.
./rheo ask "2d6: sum 7"
./rheo ask "roll 3d6 5 times"
./rheo ask "roll 2d6" --seed 42

# Code: explain, audit, check, and gate a rewrite.
./rheo ask "explain separator_key in crates/rheo-reason/src/synth_body.rs"
./rheo ask "audit crates/rheo-read/src"
./rheo ask "check crates/rheo-reason/src/synth_body.rs:separator_key"
./rheo ask "simplify crates/rheo-reason/src/optimize.rs"      # unified diff, read-only
./rheo ask "simplify crates/rheo-reason/src/optimize.rs and overwrite"

# Project-level, guide-first, read-only.
./rheo ask "report ./"

# Global library: add once, ask by name.
./rheo add book.pdf
./rheo ls --index
./rheo ask books "does any of the books mention gold?"
```

Exit codes: `0` proven/valid, `1` unknown or refused, `2` contradiction,
`3` error. `--json` returns `status`, `reason`, and `rows`; `rows` is empty
unless the status is an answer.

## For Agents: compacting a project and spec-driven proposals

An agent can use `rheo` as a deterministic, preview-first reviewer and super-compiler over any repository. Nothing is written unless the prompt explicitly says `accept N`, `accept all`, `and save`, `and overwrite`, or passes `--yes` / `--write`.

### 1. Compact & audit a project folder

```bash
# Guide-first project inventory: operations, duplicates, workspace duplicates,
# architecture contradictions, missing tests, and proposals (read-only).
./rheo ask "report ./"
./rheo ask "report ./crates" --json

# Preview unified diffs for every law-backed simplification (read-only).
./rheo ask "simplify ./"
./rheo ask "simplify crates/rheo-reason/src/optimize.rs"

# Apply only when a covering test / oracle passes (reverts on failure).
./rheo ask "simplify crates/rheo-reason/src/optimize.rs and overwrite"
```

### 2. Propose improvements from a project whitepaper (or update the whitepaper)

```bash
# Compare the codebase against its whitepaper (shallow search finds docs/whitepaper.md).
./rheo ask "Does the code match whitepaper?"
./rheo ask "Using docs/whitepaper.md, suggest improvements to ./"
./rheo ask "Does the code match whitepaper?" --json

# Filter to deletions or reverse direction (propose prose updates to the spec).
./rheo ask "What can I delete in the code that doesn't follow the whitepaper?"
./rheo ask "Update whitepaper to reflect the code"

# Select specific 1-based proposal(s) from the preview changelog.
./rheo ask "Does the code match whitepaper? accept 1"
./rheo ask "Does the code match whitepaper? accept 1,3"
./rheo ask "Does the code match whitepaper? accept all"
```

Every proposal carries a deterministic short ID, both citations (`spec` and `code`), its `oracle`, and a unified git-style diff when edits are present. Unproven generations and cross-boundary hoists (where no `Cargo.toml` dependency edge exists) are refused by name rather than guessed.

### 3. Generate and edit code from prose prompts

The same preview-first contract applies: nothing is written without `--yes` (or `and overwrite`), and every applied edit is verified — compile (`cargo check --tests`), then the crate's own tests when it has them — and **reverted with the diagnostic named** when verification fails. A bad change is rejected or healed by revert, never shipped broken.

```bash
# Whole program from one sentence: assembled from laws + declared templates,
# accepted only if its own tests pass and the demo runs.
./rheo ask "build a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls into ./game"
./rheo ask "build a cli that reads words from stdin and prints the ten most common ones into ./wc"
# The create/make form assembles into the current directory instead
# (refuses by name if a crate already lives there).
./rheo ask --root ./game "create a 30x15 snake game that wraps, eats food, grows, keeps score, wasd controls"

# Add a function: the body is synthesized from the stated claim.
./rheo ask --root ./crate -p "add a function named count_lines(text: &str) -> usize that returns the number of lines in text to src/text.rs"
./rheo ask --root ./crate --yes -p "add a function named count_lines(text: &str) -> usize that returns the number of lines in text to src/text.rs"

# Remove or replace a function (LSP-backed; basis cited per step).
./rheo ask --root ./crate --yes -p "remove function count_lines from src/text.rs"
./rheo ask --root ./crate --yes -p "replace the function count_words in src/text.rs with \"pub fn count_words(text: &str) -> usize { text.split_whitespace().collect::<std::collections::HashSet<_>>().len() }\""

# Prose mechanism updates: preview by default, --yes applies through the
# guarded write/test/revert boundary. Mechanisms outside the declared
# table (e.g. counting unique values) refuse by name, never guess.
./rheo ask --root ./crate -p "update function count_words in src/text.rs to return the number of words"
./rheo ask --root ./crate --yes -p "update function count_words in src/text.rs to return the number of words"

# How-to command questions answer from attested --help flags, without
# executing; the imperative form executes (sandboxed) only with --yes.
./rheo ask -p "how do I list files in bash by date modified?"
./rheo ask --yes -p "List files in bash by date modified?"
```

CLI ergonomics worth knowing:

- **Flag order:** `--yes` may precede or follow `-p "<prompt>"`; `-p` never swallows a following flag as its prompt. Consent flags (`--yes`/`-y`/`--write`) are consumed by the shared parser, never treated as a second question.
- **Scratch crates inside a workspace tree** need an empty `[workspace]` table in their `Cargo.toml`, or LSP indexing fails on `cargo metadata` and edits abort after the indexing timeout.
- **Verification scope:** edits are judged by `cargo check --tests` plus the crate's own tests (`cargo test --lib --tests`; doctests cannot run inside the sandbox). A removal that breaks a test import reverts naming the diagnostic.
- **Refusals name the working form:** a `create …` the grammar cannot build, or a game with no attested source, names `build <description> into <dir>` as the remedy.
- **Global binary:** symlink the dev build onto `PATH` so `rheo` always tracks `target/debug/rheo`, e.g. `ln -sf "$PWD/target/debug/rheo" ~/.local/bin/rheo`.
- **Document essence:** `Summarize X`, `Essence of X`, `Brief me on X`, `Tell me about X`, `Explain X` (and `What is X?` when X names a document) return the condensed essential sentences in the source's own words, cited — never a paraphrase.

## Start the OpenAI-compatible service

The service binds to loopback by default and has no authentication. It serves
`POST /v1/chat/completions` (tools and SSE streaming) and JSON-RPC `/mcp`
(`tools/list`, `tools/call`, `resources/list`, `resources/read`).

```bash
# Build once.
cargo build --release

# Start in the background. --reader routes normal prompts to the document
# reader (a library entry from `rheo add`, or a text file); without it the
# adapter is exact-only.
./rheo add book.pdf
./rheo serve start --bind 127.0.0.1:8787 --root . --reader book

# Health and lifecycle.
./rheo serve status
./rheo serve stop
./rheo serve restart          # keeps flags, e.g. --reader

# Foreground (for a container or a supervisor).
./rheo serve run --bind 127.0.0.1:8787 --root . --reader books

# MCP is opt-in. With no --mcp the service sees only the tools the client's
# harness sends in `tools[]` (read, glob, grep, edit, write, patch, shell,
# webfetch, websearch, ...). One operator-configured stdio server, when wanted:
# discovered tools are exposed as `server__tool`; an explicit call is executed
# by the service and answered as an `External` envelope. Repeat --mcp for up to
# two servers per request, and at most two webfetch calls per request.
# A read-only lookup plan is the request
# {"lookup":{"url":"...","query":"..."}}; the chat returns the plan envelope.
./rheo serve start --bind 127.0.0.1:8787 --root . \
  --mcp 'docs=npx -y @modelcontextprotocol/server-filesystem /srv/docs'
```

The simplest form is a question, like any assistant CLI:

```bash
./rheo "what does notes.txt say about the treaty?" --root .
./rheo -p "what does notes.txt say about the treaty?"
```

The tools also have a plain CLI, with no JSON prompt:

```bash
./rheo tool read notes.md
./rheo tool grep dogs
./rheo tool glob '**/*.md'
./rheo tool plan https://example.com/ --query changes
./rheo tool replace dogs cats --in notes.md          # preview
./rheo tool replace dogs cats --in notes.md --write  # apply
./rheo tool download https://example.com/a.html --to a.html < page.html
./rheo tool fetch https://example.com/               # the agent's call
./rheo tool search rust
```

A prose span edit is an exact-word transform with a certificate: only the
matched spans change, and the diff is the receipt. It is preview-first; write
with `--write` (or say `and overwrite`).

```bash
./rheo ask --root . 'replace "dogs" with "cats" in notes.md'            # preview
./rheo ask --root . --write 'replace "dogs" with "cats" in notes.md'    # apply
./rheo ask --root . --json 'replace "dogs" with "cats" in notes.md'     # envelope

# A download is validated before it writes: public URL, byte cap,
# content/extension match, then a re-read hash. The agent fetches the bytes.
./rheo ask --root . '{"tool":"download","arguments":{"url":"https://example.com/a.html","filePath":"a.html","content":"<h1>hi</h1>"}}'

# The harness's local read tools execute under --root and return envelopes.
./rheo ask --root . --json '{"tool":"read","arguments":{"filePath":"notes.md"}}'
./rheo ask --root . '{"tool":"grep","arguments":{"pattern":"dogs"}}'
./rheo ask --root . '{"tool":"glob","arguments":{"pattern":"**/*.md"}}'

# A read-only lookup plan over the harness tools (the service returns the
# same envelope from the same tools[]).
./rheo ask '{"lookup":{"url":"https://example.com/","query":"changes"}}'
```

Point any OpenAI client at it:

```bash
curl http://127.0.0.1:8787/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{
    "model": "rheo",
    "messages": [{"role": "user", "content": "who was possessed?"}]
  }'
```

Tools are `rheo_query`, `rheo_check`, `rheo_read_resource`,
`rheo_list_resources`, `rheo_help`, `rheo_build`, and `rheo_plan`.
`rheo_plan` returns commands only; the client executes them. Workspace files and
the global library are exposed as `rheo:///` and `rheo-library:///` resources;
uploaded text, Markdown, and PDF files become resources, and an uploaded `.rhl`
can supply the program. An unknown explicitly requested fact may call a declared
external search tool, and its result is labelled `External`, never admitted.

The service holds its binary from launch, so **restart it after a rebuild**:

```bash
cargo serve     # build, then stop + start the service with its saved flags
bacon serve     # watch, rebuild, restart only after a successful build
```

## Quick start

```bash
git clone https://github.com/jadbox/rheo-llm && cd rheo-llm

# Optional lexical resources (WordNet, OEWN, VerbNet), git-ignored and idempotent.
scripts/fetch-training.sh --dry-run
scripts/fetch-training.sh

# Install a global `rheo` (or just use ./rheo from the checkout).
scripts/install.sh --dev

./rheo ask book.pdf "who was possessed?"
```

A PDF is extracted once into the cache; `--refresh` re-extracts. If no profile
matches the document, `ask` falls back to discovery.

The strict gate turns a missing corpus or lexicon into a failure instead of a
skip:

```bash
cargo test                                     # quick loop
RHEO_REQUIRE_INPUTS=1 cargo test --workspace   # the gate
```

## Status and limits

Rheo is a measured seed, not a finished reasoner. The honest boundaries:

- **Prose reasoning is lexical.** Explicit claims, WordNet synonyms, and a few
  declared alternations are handled; general paraphrase is not. The
  contradiction corpus has high precision and roughly 0.6–0.8 recall on
  correction sentences, lower on fresh wording.
- **The deductive prose core is small.** Definitional and property chains are
  checked; the prose core of a real book is well under one percent.
- **Code coverage is a diagnostic, not a claim.** The reader explains the shapes
  it has laws for and refuses the rest by name. A refusal is honest; a wrong
  explanation is not shipped.
- **Code rewrites are small.** Folds, forwarders, duplicate predicates, and a
  few derived algorithms are real; a 25–50% feature-level rewrite is a named
  refusal until a target with a redundant feature exists.
- **No general synthesis, no neural model, no Prolog runtime** in the answer
  path. A model may propose; it never decides.

Current numbers, refusal partitions, and open work are in
[`tasks.md`](./tasks.md). The design laws are in
[`docs/whitepaper.md`](./docs/whitepaper.md).

## Layout

```text
crates/rheo-reason/   engine: parser, closure, proofs, certificates, CoreIR,
                      translator, reader/code laws
crates/rheo-read/     document reader library + rheo-read binary
crates/rheo-code/     shared code reader, adapters, transforms
crates/rheo-rust/     Rust AST and syntax adapter
crates/rheo-ts/       TypeScript adapter
crates/rheo-py/       Python adapter
crates/rheo-host/     query sessions, documents, resources, certificates
crates/rheo-effect/   one request/answer envelope and artifact catalog
crates/rheo-build/    typed Goal -> Artifact solver
crates/rheo-simplify/ TargetKind x AskIntent router and compaction projections
crates/rheo-catalog/  closed artifact catalog for rendered pages
crates/rheo-serve/    local HTTP/OpenAI/MCP service
crates/rheo-cli/      the composition root: rheo ask/serve/library/undo
crates/plugin-*/      calc, LP, LSP, bash, and world capabilities
crates/rheo-math/     exact rational arithmetic and MILP
crates/rheo-library/  global library and BM25 ledger
docs/                 whitepaper, philosophy, testing, demo, decisions
scripts/              extraction, install, gates, trials
training/             downloaded lexicons (git-ignored)
corpora/              committed lexicon, profiles; local text is git-ignored
```

The workspace is virtual: `cargo build` and `cargo test` cover every member.

## Relationship to dzog3d

The shared algebra is a read-only path dependency:

```toml
rheo-algebra = { path = "../dzog3d/crates/rheo-algebra", default-features = false }
```

No `rheo-dzog`, renderer, `wgpu`, or `bevy`. The graphics workspace is never
modified from here; see [`AGENTS.md`](./AGENTS.md).

## Workspace policy (`rheo.toml`)

An optional `rheo.toml` at the workspace root declares the write policy. The
root is the nearest ancestor with a `Cargo.toml` or `.git`, walking up from the
file being edited; every `simplify`/`optimize` and every `receipt` in that tree
inherits it.

```toml
frozen = ["src/lib.rs", "crates/core/src/generated.rs"]
test = "cargo test -p my-crate --lib"
write = false
strict = true
```

| Key | Type | Effect |
|---|---|---|
| `frozen` | array of strings | Exact workspace-relative paths the write gate must not edit. A write refuses before touching the file. |
| `test` | string | The suite the write gate runs instead of the whole crate (`cargo test` when absent). A failing command reverts the batch. |
| `write` | bool | `true` makes the naked verb write; `false` or absent keeps preview-first. |
| `strict` | bool | Exit `1` when the report carries a refusal or a no-test skip. |

Receipts carry the policy, so a result names the contract that judged it:

```text
policy: 3f6a1c0d9e2b4a71
```

The JSON `policy` object repeats `digest`, `frozen`, `test`, `write`, and
`strict`. Editing `rheo.toml` changes the digest, so a tampered policy cannot
reuse an old receipt. The format is a deliberately small TOML subset: scalar
keys and an array of strings; an unknown key or a malformed value is a named
refusal, not a silent default.

```bash
rheo ask "simplify src/lib.rs"          # preview (or write, if write = true)
rheo ask "simplify src/lib.rs --write"  # explicit write, gated by `test`
rheo receipt --assess src/lib.rs        # receipt carries the policy digest
```

## License

MIT OR Apache-2.0.