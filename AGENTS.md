# Rheo — a Language Derivation Engine (LDE)

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled;
> unknown abstains.

Rheo is a **partial function from a prompt to `(answer, support, status)`**
over one attested complex of prose and code. It predicts the derivation, not
the token. The six acts are **observe, verify, compact, summarize, heal,
generate**. An LLM may propose; the gate admits; the proof decides.

This file is the working summary for agents. The authoritative laws are in
[`docs/whitepaper.md`](./docs/whitepaper.md), the settled choices in
[`docs/decisions/`](./docs/decisions), and the measurements in
[`tasks.md`](./tasks.md). If this summary and the whitepaper disagree, the
whitepaper wins.

## Current focus

- **Human language and Rust.** The TypeScript and Go adapters are on hold:
  they stay in the tree, but do not extend them or add a TS/Go law until the
  focus changes.
- Active surfaces: the discourse graph, the prose reader, and the Rust reader.
- The six acts are `[~]` or `[ ]`, not met. The spec loop is a closed-lexicon
  seed; the evaluator is exact on a subset; the discourse graph is an explicate
  index; natural prose is far below general reasoning. Keep claims bounded.

## Read first

1. [`README.md`](./README.md) — the vision and the CLI surfaces.
2. [`docs/whitepaper.md`](./docs/whitepaper.md) — the LDE contract and laws.
3. [`docs/philosophy.md`](./docs/philosophy.md) — the inherited ontology.
4. [`tasks.md`](./tasks.md) — the fresh six-act list, status, and measurements.
5. [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
6. [`docs/decisions/`](./docs/decisions) — the settled choices.
7. [`training/README.md`](./training/README.md) — downloaded lexical resources.
8. [`skills.md`](./skills.md) — second-opinion tools.

Measured demos: [`docs/experiments/2026-12-11-six-step.md`](./docs/experiments/2026-12-11-six-step.md) and [`docs/experiments/2026-12-11-discourse.md`](./docs/experiments/2026-12-11-discourse.md).

## Build and gate

```bash
cargo build --workspace
cargo test -p rheo-reason -p rheo-read -p rheo-rust -p rheo-host -p rheo-cli -p rheo-lint
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
cargo clippy --workspace --all-targets
```

The tracked Cargo config uses the default linker. For the author's lld and
test-thread settings, run `scripts/local-cargo.sh cargo test …`.

Format this workspace by name; **do not run `cargo fmt --all`**:

```bash
cargo fmt -p rheo-reason -p rheo-read -p rheo-rust -p rheo-host -p rheo-cli -p rheo-lint
```

A gate run is strict. Gold tests skip when a corpus or lexicon is absent, so a
green suite can mean nothing ran. `RHEO_REQUIRE_INPUTS=1` turns a missing
input into a failure.

### Local derived data

The public tree ships authored data only. Derived lexicons and book gold are
local:

```bash
scripts/install-lexicons.sh
scripts/install-golds.sh
cargo test -p rheo-reason --features derived-lexicons
cargo test -p rheo-read --features derived-gold
cargo test -p rheo-cli --features derived-lexicons --test ask
```

Lexicons live under `${RHEO_LEXICON_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/rheo-llm/lexicons}`.
Book-derived gold lives under `tests/golds/untracked/` and is git-ignored.
The install scripts create git-ignored links into the test paths.

## Project boundary

This is a separate Cargo project. It consumes `rheo-algebra` by a pinned git
rev from `jadbox/rheo-algebra-rs`, not by editing a sibling.

- **Never modify `../dzog3d`** — including `rheo-algebra`, `rheo-dzog`, the
  renderer, the shaders, or the graphics tests — unless the user explicitly
  asks. The graphics engine has active work.
- `rheo-algebra` is read-only. If a change is needed, propose it, measure it in
  dzog3d first, and keep the graphics gates green.
- The core is CPU-only: no `wgpu`, no `bevy`, no `rheo-dzog`.
- Corpora (PDFs, ZIM, extracted text, `.rheom` files) are local and
  git-ignored. Never commit them.
- The repository is **`rheo-lde`**; the project is **Rheo**; the category is
  **LDE**; `rheo-reason` is the engine. The rename is recorded in decision
  0211; do not rename again without a decision in `tasks.md`.

## North star

A domain master over prose and code:

- **Prose → code.** A feature request becomes a spec, and the spec becomes
  code: deterministic synthesis from the IR, tests, and a contract proof or a
  named refusal.
- **Code → prose.** A body projects to its contract and to an explanation: what
  it does, what it requires, what it refuses.
- **Prose analysis with code-like reasoning.** Claims are clauses with spans;
  the laws that judge a body judge a document. Illogicality is an explicit
  contradiction with a proof, or `Unknown` — never a guess.

Prose and code share one effect/contract representation (`Spec`/`Effect`/
`Span`), and the judgment runs both ways. Synthesis is deterministic from the
IR; an LLM may propose outside the answer path but is never the authority.

**Dogfood.** `rheo ask` runs over this repository's own prose and code. If
`rheo` cannot explain a function, find a contradiction in a doc, or turn a
feature request into a checked spec, that is an engine gap and a measured
target — not a special case to code around.

The consumer rule is relaxed for this goal: an abstraction needs a consumer
**or** a falsifier and a bounded claim. Capability may precede a corpus when it
serves the north star; every such move records the falsifier, the refusal
boundary, and the bounded claim in the same work. The engine's answer path
still admits only source-attested facts.

## Values

- **Avoid Cartesian atomism.** Do not bolt a Prolog engine onto an embedding
  store. Facts, rules, proofs, time, and provenance share one law. If two
  subsystems need a manual sync hook, the design is split.
- **Identity is provenance, not type.** The reasoner may carry ids for indexing
  and debug, but it must not branch on entity names, game genres, or document
  types. It branches on schema, relation, interval, and provenance.
- **Form, not magnitude.** Repeating a claim five hundred times is one atom
  with five hundred spans, not a stronger truth. A confidence score never
  overrides an observed contradiction.
- **Soundness before features.** A smaller fragment that is exact beats a
  larger one that guesses. When in doubt, refuse the clause and return
  `Unknown` with the missing link.
- **Elegance is robustness.** Remove duplication, name the invariant, keep the
  smallest exact fragment green.

## Standing reasoning rules

The full measured list is in the whitepaper and `tasks.md`. These are the
review rules that matter most.

1. The symbolic stratum is the engine; a symbolic rule never needs a blade.
2. The translator is a separate, measured stage: explicit lexicon only, no similarity/stemming/embedding fallback, a span per clause.
3. Spiders live on terms, not truth; compact by canonical identity and subsumption with a proof obligation.
4. Entailment is a category (DAG/free); groupoids are for alias renamings and world-event deltas.
5. Unification is syntactic; PGA meet/join is for geometric constraints, not rule matching.
6. Function-free v0.1: constants and variables only, events reified, no nested terms/equality/aggregates.
7. State change is not contradiction; facts carry intervals and `--as-of` decides.
8. Provenance is traceability, not veracity; a misparse is still `Observed`.
9. Every gate is measured: machine, corpus, percentile, falsifier.
10. One logic, one algebra; no second execution model.
11. A certificate is checked, not trusted; `check` replays every step without re-running the closure.
12. The table is the query path; retrieval controls stay lab-only without a Pareto win and a proof story.
13. Language and prose neutrality: a claim/effect/contract/span/fold is the same object in prose and code.
14. Adapter thinness: syntax only; a mechanism branch is a misplaced law, a spelling branch is a table row.
15. Validate a commit from a clean checkout; stage only a file you own end-to-end or use `git add -p`.
16. A name the tool prints is a name it accepts; one separator style; a duplicate is owner-qualified.
17. Form is carried by the sentence; `t += v` ≠ `t = t + v`; a writer that cannot tell spellings apart refuses.
18. A decline is not a fix when the next reading is wrong; hand a shape over only if it round-trips.
19. A bucket is not a cause; name the bodies and reproduce one before blaming the harness.
20. A verb belongs to a language only after a real package of that language and every verb has been run on it.
21. A projection is shared only when a paired fixture proves `Body::key()` / `Spec` equality; a difference is a named gap.
22. A gate reports its denominator: accepted bodies/claims and named refusal causes.
23. A green test is not live until it kills the revert; record the red-before digest and a mutant-killed verdict.
24. A numeric claim is matched by its words, not its layout; normalize line breaks and terminal periods.
25. The clean render is the invariance witness; the annotated render carries the cut ledger.
26. A semantic law names its pair and constraint; a cut is legal only when the rebuilt ledger is unchanged.
27. A skipped sentence names its coverage cause with characters; "other unparsed" is not a measurement.
28. The partition chooses the law: the largest cause is the next law.
29. A shape miss is the admitted-pattern table; admission is precision-gated.
30. A claim is a clause; the sentence is provenance; one clause parse per clause.
31. A clause has one matrix verb; an event may have several.
32. A parse miss names its cue (negative/copula/auxiliary/no-shape); event and claim are independent supports.
33. A copula predicate has a kind (`property`/`value`/`state`); a predicate adjective is an adjective before a noun.
34. A contradiction needs a shared predicate, not just a subject; a code contract finding is the same two-span receipt.
35. Quoted speech is attributed, not asserted; a cross-page action is a revision; an example paragraph is a candidate context.
36. A rewrite is a value law, not a paired row; the differential grid and live oracle are the proof.
37. An e-graph proof is replayed; extraction is the Pareto minimum; a rewrite is live only when a seeded mutant dies.
38. A text law is gated by its oracle; no rewrite without a certificate, and `|| None` refuses.
39. A real site lands only when its covering test names it; a write is re-read, and a sibling failure reverts the file.
40. A 25–50% code core needs a product target; a peephole line count is not a core, a round trip is not a reduction.
41. Natural expository prose states facts once, not their closure; the natural-book core is 0%, the authored closed corpora are the control.
42. A condensation gate is a derivation, not a ratio: layout or entailed cuts only, UDR = 0, two citations.
43. A generated tree is a projection; edit the generator, never the generated file.
44. A law preserves the contract around the body: no `const`/`async`/`unsafe`/visibility/signature change to compile.
45. A finding is not a rewrite; a rewrite needs an oracle and a red→green test; a frozen path is a digest commitment.
46. An LLM proposal is a candidate; a proposed rule is scanned for counterexamples; an assumption is `Hypothetical`, never `Observed`.
47. A pack declares the terms; the reader never invents one; a pack rule is domain data.
48. A project scan never rewrites a generated or vendored file; use the one skipped-directory list.

## Working method

> If stuck, stop and consider the hardest cases. Critique your assumptions.
> Then self-validate critically and update the docs. Confirmed design belongs
> in `docs/whitepaper.md`; status and new work belong in `tasks.md`.

> Work with elegance. Write code like a zen master: minimal conditionals, no
> magic numbers. If stuck, hold a brainstorming session between John Carmack
> (the smallest thing that ships and can be measured) and Prof. Basil Hiley
> (the whole is prior to its parts). Record the losers.

- **Iteration hygiene.** Commit a green baseline before a risky refactor, so
  one `git checkout -- <paths>` restores a known state. Keep the core
  dependency-free enough to test in seconds. Reserve full corpus runs for a
  gate.
- **The root is a virtual workspace.** `members = ["crates/*"]` covers every
  crate; a bare `cargo build`/`cargo test` at the root includes every member.
  Add a crate by creating `crates/<name>/Cargo.toml`.
- **Observability before archaeology.** When a bug resists, add a verbose
  trace that follows the logic, then fix the law it exposes.
- **Docs by altitude.** Laws and design go to `docs/whitepaper.md`;
  measurements, losers, and status go to `tasks.md`. Never put progress
  numbers in the whitepaper.
- **Stuck ≠ guess.** Consult `docs/brainstorming.md`, then Neon
  (`skills.md`). Prefer a named refusal or `Unknown` over a plausible answer.
- **Dogfood as a Gödel machine.** Run rheo on its own prose and code; use the connected `rheo_*` MCP tools (`rheo_read`, `rheo_grep`, `rheo_change`) to make changes to Rheo itself instead of shell/Python/native edits; adopt a self-rewrite only when a measured gate proves it better. Read the answer before acting; rheo never writes project files directly.

## Test targets

- `implicatemodel` is a failed project: do **not** use it as a test target.
  Never edit its main tree.
- `../dzog3d` is the active external target: test a rewrite in a separate
  worktree/branch, never its main tree, and merge only with authorization.
- Dogfood **rheo on itself** first. A self-reduction with an identical ledger
  and a green covering scope is the default receipt.

## Storage

Heavy corpora live under `<corpus-root>` (for example
`$RHEO_DATA` or a local data directory), never under `/tmp`. `/tmp` is tmpfs
and has wedged the machine before.

- Keep the corpus root under **10 GB**; prune failed windows whose verdict is
  recorded. Point `CARGO_TARGET_DIR` at storage or prune it; a clean-gate
  worktree's `target/` is heavy.
- Books, ZIM files, OCR text, and model weights stay out of the repository.
- A single dense run may exceed the budget transiently; prune it before the
  next window.

## Delegation

**Always run subagents in the background.** Do not stop work to wait for one;
continue on non-overlapping files and integrate their reports when they
arrive. Launch independent read-only investigations freely; keep edit
subagents on disjoint files. Foreground only when a subagent's result
genuinely gates the next edit. Delegate in small chunks, include the context
and the limits of what to touch, then review the work against the active task.

## Directory map

- `crates/rheo-reason` — engine: IR, laws, entailment, compaction.
- `crates/rheo-read` — prose reader, discourse graph, reader binary.
- `crates/rheo-rust` — Rust adapter and AST lens.
- `crates/rheo-ts`, `crates/rheo-py`, `crates/rheo-go` — adapters on hold.
- `crates/rheo-host` — host/update surface and line laws.
- `crates/rheo-cli` — `rheo` CLI composition root.
- `crates/rheo-ops` — typed operation kernel and tool registry shared by CLI, MCP, and service.
- `crates/rheo-serve` — OpenAI-compatible service.
- `crates/rheo-effect` — the one envelope contract.
- `crates/rheo-library` — global library index.
- `crates/plugin-*` — plugin and language surfaces.
- `docs/` — whitepaper, philosophy, decisions, experiments, testing.
- `corpora/` — local corpora and the authored sample profile.
- `tests/golds/untracked/` — local book-derived gold (git-ignored).

## Session checklist

1. Read the files listed under **Read first**.
2. Check `tasks.md` for the active six-act slice.
3. Make the smallest change that is exact; add the falsifier.
4. Run the named crate tests, then the gate if the change crosses crates.
5. Run clippy and format by crate name.
6. After any Rheo fixes or upgrades, run `scripts/restart-mcp.sh --build` to rebuild and restart the MCP servers.
7. Dogfood `rheo` on the changed surface.
8. Record the measurement or the named refusal in `tasks.md`.
