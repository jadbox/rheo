# Agent wisdom — Rheo, the Language Derivation Engine (LDE)

**Before starting work, read every file below in full. Not a skim, not a grep,
not "the relevant sections".**

- [`tasks.md`](./tasks.md) — the fresh six-act task list and current status.
- [`README.md`](./README.md) — **required reading**: the LDE vision, the six acts, the CLI surfaces, and how to start the service.
- [`docs/whitepaper.md`](./docs/whitepaper.md) — the authoritative design: the LDE contract, the six acts, and the laws.
- [`docs/philosophy.md`](./docs/philosophy.md) — the inherited ontology.
- [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
- [`docs/demo.md`](./docs/demo.md) — the counterfactual compliance demo and translator boundary.
- [`training/README.md`](./training/README.md) — downloaded lexical resources; not reasoner training.
- [`docs/decisions/*.md`](./docs/) — Decision papers
- [`skills.md`](./skills.md) — second-opinion and search tools.

<TIP>
Remember the project motto:

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.
</TIP>

## Bootstrap (read this first)

**The category.** Rheo is a **Language Derivation Engine (LDE)**: a partial
function from a prompt to `(answer, support, status)` over one attested complex
of prose and code. It predicts the derivation, not the token. The six acts are
**observe, verify, compact, summarize, heal, generate**. An LLM may propose; the
gate admits; the proof decides.

**Current focus.** Human language and Rust. The TypeScript and Go adapters are
**on hold**: they remain in the tree, but do not extend them or add a TS/Go law
until the focus changes. The discourse graph, the prose reader, and the Rust
reader are the active surfaces.

**Read in this order.** `README.md` (the vision) → `docs/whitepaper.md` (the LDE
contract and the six acts) → `docs/philosophy.md` (the ontology) → `tasks.md`
(the fresh six-act list) → `docs/testing.md` (the gates) → `docs/decisions/*.md`
(the settled choices) → `training/README.md` (the lexicons) → `skills.md`
(second opinions). Read `docs/experiments/2026-12-11-six-step.md` and
`docs/experiments/2026-12-11-discourse.md` for the measured demos.

**Free sources to read and test on.** Use public-domain or openly licensed
texts; store them under `/mnt/storage/opencode/rheo-llm` (the corpus root; the
old working title is kept for the data directory, never in the repo, never
commit a corpus).

- **Project Gutenberg** (`gutenberg.org`) and **Standard Ebooks**
  (`standardebooks.org`): public-domain prose for the reader and the discourse
  graph.
- **Simple English Wikipedia** (`simple.wikipedia.org`): a free, small
  encyclopedia; a natural-prose holdout (it states facts once, not their
  closure).
- **The Rust Reference** (`doc.rust-lang.org/reference`, pinned): normative
  code prose; the expressions and boolean sections are the measured pair.
- **OpenStax Biology** (`openstax.org`, CC BY): a closed taxonomy for the
  chain/closure laws.
- **forallx** (`forallx.openlogicproject.org`, CC BY 4.0): a logic corpus with
  stated premises and conclusions.
- **The local Bohm/Hiley source**: `../The_Undivided_universe.md` and
  `corpora/text/undivided/implicate.txt` (local, never commit). The
  active-information and implicate-order passages are the ontology; the
  discourse graph is an *explicate* index, not the implicate order.
- **WordNet 3.1 / VerbNet 3.3** under `training/lexicons/`: the declared
  lexicon; download, do not hand-edit.
- **This repository**: `docs/philosophy.md`, `docs/whitepaper.md`, the code, and
  the guides are the first dogfood corpus.

**How to work.**

```bash
cargo build --workspace
cargo test -p rheo-reason -p rheo-read -p rheo-rust -p rheo-host -p rheo-cli -p rheo-lint
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt -p rheo-reason -p rheo-read -p rheo-rust -p rheo-host -p rheo-cli -p rheo-lint
./target/debug/rheo ask "report ./"
./target/debug/rheo-discourse docs/philosophy.md \
  "How does the implicate order differ from the explicate order?"
```

- **One law, many projections.** A new language is a lexer, a block splitter,
  and a statement table; no new law in an adapter. The law lives in the engine.
- **Attested reason.** Every claim carries a span; every inference is labelled;
  a missing link is `Unknown`, not a guess.
- **A gate or a refusal.** No "fast", "tiny", or "instant" without a machine,
  a corpus, and a percentile. A claim without a gate is a hypothesis.
- **Dogfood.** Run `rheo` on this repository; read the answer before acting.
  No LLM in the answer path.
- **The demo.** The six-step held-out ledger is the claim; a per-ecosystem
  receipt is evidence of a part, never the whole.
- **The boundary.** Never modify `../dzog3d`; `rheo-algebra` is read-only.
  Corpora are local and git-ignored. The repository is `rheo-lde`; the category
  is LDE; the rename is recorded in decision 0211.

## Project boundary

This is a separate Cargo project at
`~/github/jadbox/implicate_order/rheo-lde`. It consumes
`../dzog3d/crates/rheo-algebra` by path.

- **Never modify `../dzog3d`** — including `rheo-algebra`, `rheo-dzog`, the
  renderer, the shaders, or the graphics tests — unless the user explicitly
  asks. The graphics engine has active work; a change here must not break it.
- `rheo-algebra` is read-only. If a change is genuinely needed, propose it,
  measure it in dzog3d first, and keep the graphics gates green. Do not edit it
  from this project as a shortcut.
- The core is CPU-only: no `wgpu`, no `bevy`, no `rheo-dzog`.
- Corpora (PDFs, ZIM, extracted text, `.rheom` files) are local and git-ignored.
  Never commit them.
- The repository is **`rheo-lde`**; the project is **Rheo**; the category is
  **LDE**; `rheo-reason` is the engine. The rename is recorded in decision 0211;
  do not rename again without a decision in `tasks.md`.

## North star: a domain master over prose and code

Rheo is a **Language Derivation Engine**: it observes, verifies, compacts,
summarizes, heals, and generates code and prose from attested reason. The aim is
**generalized intelligence over Rust, code in general, and prose** — Commander
Data reasoning to the essential function, not a pattern matcher:

- **Prose → code.** A feature request in prose becomes a spec, and the spec
  becomes code: deterministic synthesis from the IR, tests, and a contract
  proof or a named refusal.
- **Code → prose.** A body projects to its contract and to an explanation in
  prose: what the function does, what it requires, what it refuses.
- **Prose analysis with code-like reasoning.** Claims are clauses with spans;
  the laws that judge a body judge a document. Illogicality is an explicit
  contradiction with a proof, or `Unknown` — never a guess.

Prose and code share one effect/contract representation (`Spec`/`Effect`/
`Span`), and the judgment runs both ways: prose → spec → code and code → spec →
prose. Synthesis is deterministic from the IR; an LLM may propose outside the
answer path but is never the authority.

**Dogfood.** `rheo ask` runs over this repository's own prose and code. Its
answers are a falsifier for the engine: if `rheo` cannot explain a function,
find a contradiction in a doc, or turn a feature request into a checked spec,
that is an engine gap and a measured target — not a special case to code
around.

**The consumer rule is relaxed for this goal.** An abstraction needs a
consumer **or** a falsifier and a bounded claim. Capability may precede a
corpus when it serves the north star; every such move records the falsifier,
the refusal boundary, and the bounded claim in the same work. This supersedes
the strict "no abstraction without a consumer" for this goal, not for the
engine's answer path, which still admits only source-attested facts.

The current measured state is in `tasks.md`; the six acts are `[~]` or `[ ]`,
not met. The spec loop is a closed-lexicon seed, the evaluator is exact on a
subset, the discourse graph is an explicate index, and external prose is far
below general reasoning. Keep the claim bounded.

## Values

Use your own judgement, within these values.

**Avoid Cartesian atomism.** Do not bolt a Prolog engine onto an embedding
store. Build one discourse complex where facts, rules, proofs, time, and
provenance share one law. If two subsystems need a manual sync hook, the design
is split.

**Identity is provenance, not type.** The reasoner may carry ids for indexing
and debug, but it must not branch on entity names, game genres, or document
types. It branches on schema, relation, interval, and provenance.

**Form, not magnitude.** Repeating a claim five hundred times is one atom with
five hundred spans, not a stronger truth. A confidence score never overrides an
observed contradiction.

**Soundness before features.** A smaller fragment that is exact beats a larger
one that guesses. When in doubt, refuse the clause and return `Unknown` with the
missing link.

## Reasoning rules

This section is the standing review rule for every reasoner change.

1. **The symbolic stratum is the engine.** The geometric Clifford bridge was
   measured and deleted (R5); reintroduce it only with a measured win. A
   symbolic rule never needs a blade.
2. **The translator is a separate, measured stage.** It maps surface text to
   `.rhl` only through the explicit lexicon. No string similarity, stemming, or
   embedding fallback. An unmapped or ambiguous term refuses; every clause
   carries a span. Never hide translator error inside an end-to-end score.
3. **Spiders live on terms, not truth.** Copy/merge entity wires; compact
   propositions by canonical identity and subsumption, with a proof obligation.
4. **Entailment is a category, not a groupoid.** Proofs are a DAG/free category.
   Groupoids are for alias renamings and world-event deltas.
5. **Unification is syntactic.** PGA meet/join is for geometric constraints,
   not for rule matching.
6. **Function-free v0.1.** Constants and variables only; reify events. No nested
   terms, no equality axioms, no aggregates.
7. **State change is not contradiction.** Facts carry validity intervals over
   the discourse span order. `--as-of` decides the state.
8. **Provenance is traceability, not veracity.** Every clause has a span. A
   misparse is still `Observed`; the guarantee is attribution and a checkable
   proof, not correct English understanding.
9. **Every gate is measured.** No "sub-millisecond", "tiny", or "instant"
   without a machine, corpus size, percentile, and falsifier.
10. **One logic, one algebra.** The fragment is Datalog-shaped; Prolog/Scryer is
   an oracle, `egg` is a lab experiment, and `rheo-algebra` is the one GA layer.
   Do not add a second execution model or a second algebra.
11. **A certificate is checked, not trusted.** `.rheom` carries the closed
   model and its hashes. `check` verifies every rule step, support, tier,
   interval, root, and hash without re-running the closure. A tampered step
   must fail even when the header is recomputed.
12. **The table is the query path.** R4.1 measured BM25, BFS, and a lazy slice;
   all lost on selective p95 or recall. BM25/BFS remain lab-only controls; the
   lazy path was deleted. Do not put a retrieval control in the default engine
   without a measured Pareto win and a proof story.
13. **Language and prose neutrality.** The laws are language-neutral: a claim,
   an effect, a contract, a span, and a fold are the same object in Rust,
   another language, or prose. Rust is the first code adapter, not the
   subject. A rule that only makes sense for Rust belongs in a named adapter
   with its own lexicon, corpus, and falsifier — never in the engine's law.
   Prefer the fold that unifies a requirement at its proper level; when it
   fails, name the counter-fold (the missing or contradicting support) and
   refuse. No new Rust-only rule without a second surface or an explicit
   bounded claim.

   **Adapter thinness.** An adapter owns syntax: lexing, block structure, and
   the surface→clause table. It does not decide mechanisms. A branch that
   reads one idiom as a mechanism is a smell: either the sentence belongs to
   the shared clause grammar, or the rule is syntax and must be a table row,
   not a law. A new language is a lexer, a block splitter, and a statement
   table — not a second reader. When an adapter grows a law, ask what the
   shared grammar is missing. The test is mechanism or spelling: a branch that
   names a mechanism is a misplaced law; a branch that names a spelling is a
   table row. A shape moves into the core only when its predicate is
   measurably the same across adapters; distinct readers stay distinct
   (decision 0163).

## Laws the gate has measured

Each of these was learned by a measured failure, not by preference. They are
review rules for every change.

14. **A commit is validated from a clean checkout.** The shared working tree
    compiles with other agents' uncommitted work, so a commit can be missing its
    own dependency: a committed `rheo-serve` once called an `audit_report` that
    existed only in the tree, and `HEAD` did not build. Build and gate `HEAD` in
    a separate checkout, and record a corpus figure beside the tree that
    produced it (working tree and clean checkout differ by untracked sources).
    Staging a whole file stages another agent's hunks too: stage only a file you
    own end-to-end, or `git add -p`, or the clean gate catches a dependency you
    never meant to commit (a 96-line `ask.rs` from a concurrent agent was once
    committed by a one-line visibility edit and `HEAD` stopped building).

15. **A name the tool prints is a name it accepts.** `audit`/`explain` print a
    function's name; `check`, `optimize` and `edit` must resolve exactly that
    string. One identifier with one separator style (`.`, or `::`); a slice the
    caller has already bounded *is* the function (`explain_slice`); and a name
    that occurs more than once is qualified by its owner (`Left.get`), because a
    bare duplicate silently drops a body. A TypeScript private member keeps its
    `#` (`MCPStore.#name`) and `$` is an identifier character. An old wording a user may type
    (`sets `x` to `x + 1``) is normalised through the reader's own builder, not
    broken.

16. **Form is carried by the sentence, or the writer must not invent it.**
    `t += v` and `t = t + v` are different clauses; a terminated call
    (`f(x);`) is a step, not a value, and an unterminated call is the body's
    value; a branch that ends in an exit is bracketed. A `let` with a braced
    struct-literal value (`let page = Page { parts };`) is a statement and
    keeps its `;`: the next statement is separate (`terminator.rs`, three
    shapes: tail, following statement, second binding). A method's name is not
    its return type (`HashMap::insert` returns the old value, `Vec::insert`
    does not), so the source's terminator decides, never a list of mutating
    names. A writer that cannot tell two spellings apart must refuse or the
    IR must gain the relation — never pick one silently. Corollary: a
    canonicalisation that loses a source spelling is a stated loser, recorded
    with its measurement.

17. **A decline is not a fix when the next reading is wrong.** Handing a shape
    to another law is only sound if that law round-trips it. Two measured
    losers: promoting every statement clause to a step, and generalising the
    step law to nested bodies — each moved `refused_spec` or `differs` off zero.

18. **A bucket is not a cause.** Before a refusal class is called a harness
    artifact, a metric gap, or a parser limit, name the bodies in it and
    reproduce one. The last nine `refused_synth` were all real functions; the
    "four harness artifacts" note was a guess, and the sample printing the
    body's name exposed it.

19. **A verb belongs to a language only when a real package of that language
    has been written and every verb run on it.** This workspace is Rust-shaped.
    A real TypeScript package caught a write that emitted `*value` and a tuple
    and reported success; a real Rust crate caught a duplicate-name collapse
    and a tail call read as a step; a Go directory reported zero functions with
    exit success. A directory that reads nothing refuses, and a write re-reads
    its own emission before it keeps it.

20. **A projection is shared only when a paired fixture proves it.** A prose
    sentence and its adapter body are the same operation iff `Body::key()` /
    `Spec` is equal on a paired fixture. A known difference is a named gap in
    the table, never a skip; a closed gap is removed and its law recorded; a
    new difference fails the gate. The table lives with the adapter, the law
    with the engine: the engine must not depend on an adapter to run the test.
21. **A gate reports its denominator.** A fold or prose gate names the accepted
    bodies/claims it starts from and the named refusal causes; "all passed"
    over a fragment is a report, not coverage. A phase accepts only the proof
    of the thing it claims.

22. **A green test is not a live test until it kills the revert.** A repair
    receipt records the red-before digest and a mutant-killed verdict; the
    first seed is the pre-move body. A test that was never red, or survives the
    reverted patch, is `Unknown`, never proof. A path with no reversible edit
    (a multi-step plan) prints `unknown`; silence is a false claim.

23. **A numeric claim is matched by its words, not its layout.** The sentence
    reader and the numeric audit may disagree on a line break or a terminal
    period; a cut normalizes both before it is called a loss. A raw-string
    match is a hidden cut. Measured: The Undivided Universe lost three `two N`
    claims to a wrapped line, then rendered sound at 180 -> 180.

24. **An audit appendix is not the compacted text.** The clean render is the
    invariance witness; the annotated render carries the cut ledger. A footnote
    appendix that erases the compaction is a loser. Measured: the full ledger
    grew 905,720 -> 926,234; grouping layout cuts and keeping the clean text
    separate restored 910,352.

25. **A semantic law names its pair and its constraint.** Definitional
    subsumption is a noun head plus an intersective postpositive adjective, and
    the conclusion is a retained claim; the law reports the edge and cuts
    nothing unless every claim in the sentence is derived. A law with no real
    pair is a gap, not a feature. Measured: doc-036 `query is observer
    idempotent` -> `query is observer`, sound, zero diff.

26. **A cross-document cut names both documents and the carried claim.** A set
    cut is legal only when the weaker sentence is the conclusion's only
    admitted claim; the set ledger is the union minus exactly that conclusion.
    Measured: doc-036 `query is observer idempotent` -> doc-010 `The query is
    an observer.`, zero diff, one sentence cut.

27. **A set law is measured across the whole set.** One pair proves the rule;
    the all-documents run catches the conclusion that carries a second clause.
    Measured: the 40-doc run tried doc-036 `The query is an observer; it may
    propose a cut` and the clause guard refused it; the surviving cut is one
    unique sentence with 0 other claim diff.

28. **A compaction is bounded by its reader.** Measure characters by skip cause
    before adding another fold law. Measured: 67.4% of 40-doc characters are
    unparsed, the essential class is 28.8%, the render is only 2.3% shorter,
    and the 1,758 read skips are led by no-verb 25,157 chars and no terminal
    period 9,732.

29. **A candidate is visible, not admitted.** A speculative or hedged claim is
    its own compact class: counted, kept, and never an essential claim or a
    cut. Measured: 240 sentences / 33,232 chars (10.5%) in the 40 docs, 0
    contradictions.

30. **A frozen path is a digest commitment, not a flag.** The repair ledger
    records each frozen path and digest; the receipt recomputes it, and a
    candidate that edits one refuses by name. An assess receipt is read-only:
    operation/contract/goal/refusal, no write, no suite. Measured: the Go
    attested fix records `main_test.go`, refuses a source edit, and fails the
    receipt when the frozen test changes.

31. **A skipped sentence is a cause, not a bucket.** Every compact `unparsed`
    sentence names its coverage cause (code, table, heading, page furniture,
    no-verb, no-terminal, not declarative, other), with characters. A cause
    with no reader law is a named gap; "other unparsed" is not a measurement.

32. **A coverage cause must be actionable.** When the largest unparsed causes
    are `claim_not_admitted` and `other`, the next move is admission or
    mapping, not another reader law. Measured on the 40 docs: 769 sentences /
    80,806 chars `claim_not_admitted`, 708 / 85,195 `other`, 148 / 9,463
    `no_verb`.

33. **The partition chooses the law.** The largest cause is the next law.
    Measured after page-line mapping: `claim_index_miss` **771 / 75,454**
    chars, `no_verb` **310 / 21,870**, `claim_negative` 191 / 23,083,
    `claim_speculative` 182 / 23,594, `other` 116 / 18,999. The next move is
    index admission, not another verb rule.

34. **A shape miss is the admitted-pattern table, not a reader gap; admission
    is gated by precision.** When the graph parses a sentence into a pattern it
    does not admit, the next law is pattern admission or a named refusal, not a
    verb heuristic. Measured after the C7.10 split: `claim_shape_miss` **540 /
    58,998** chars, `claim_parse_miss` **244 / 18,065**, `claim_index_miss` 2 /
    156, `candidate` 598 / 78,144. Admitting those 540 relation parses raised
    Go chapter 2 candidates 46 -> 266 and dropped precision 72% -> **15.4%**, so
    the lawful outcome is the named `claim_relation_refused` (**542 / 59,154**
    chars), not an admission. The next move is a precision-gated relation
    class, never the whole parsed set.

35. **A claim is a clause; its sentence is provenance.** A multi-clause
    sentence yields one clause parse per clause: the clause is the comparison
    and certificate span, the sentence is the citation. A ledger carries both
    (an older eight-column ledger reads its quote as the clause). A comma
    before `and` is a clause boundary only when both sides carry a verb; noun
    coordination stays one clause. Measured: clause identity plus the
    verb-guarded split moves Go ch2 from **P=33/46, R=48/66, F1=72%** to
    **P=36/49, R=50/66, F1=75%**, and the 40-doc relation refusal from
    542/59,154 to **540/58,711**. A gate counts clause witnesses and uses the
    parent sentence only as a recall fallback, never as a second witness.

36. **A clause has one matrix verb; an event may have several.** A noun that is
    also a verb is not finite without an auxiliary or inflection. The matrix
    selector requires a subject head noun/pronoun/name and an object
    noun-phrase start, rejects a copula-owned candidate and a noun-before-copula
    object, admits proper names outside the lexicon, and refuses a one-word
    adjective+verb as intransitive. **Claims use the selector; events keep the
    full parse set**, because serial predicates (`glanced ..., saw ...`) are
    multiple events. Measured: Go ch2 **P=38/52 (73%), R=54/66 (82%), F1=77%**
    (was 33/46, 48/66, 72%); the 40-doc relation refusal falls from 540/58,711
    to **205/26,950**, essential claims rise to **1291**. Falsifier: a gold
    relation whose verb is a noun homograph is lost, or a spurious parse
    survives; a claim that survives its own retraction without a second
    attested support.

37. **A parse miss names the cue it lacks.** `claim_parse_miss` is partitioned
    into `claim_negative_miss`, `claim_copula_miss`, `claim_auxiliary_miss`,
    and `claim_no_shape_miss`, each with the per-sentence sentence and cause.
    A copular negative (`X is not Y`) is a visible negative candidate; a
    content verb after `not` (`was not possessed by`) keeps its own predicate.
    Measured (40 docs): negative **158/13,193**, copula **117/10,370**,
    no-shape **112/8,685**, auxiliary **7/461**; candidate 677. An event and a
    claim are independent supports: retracting either leaves the other answer,
    removing both abstains. Falsifier: a negative sentence admitted as a
    positive claim, or a copular negative with no named cause.

38. **A copula predicate has a kind.** A copula that is not the article/plural
    definition is `property` (bare adjective or hyphenated shape), `value`
    (numeric or proper value), or `state` (clause complement or progressive).
    A contrast apposition (`X <verb> Y, not Z`) reads the positive clause and
    adds one negative candidate with the same predicate. Measured: 40-doc
    essential rises to **1358**, copula miss falls to **88/7,796**; *The
    Undivided Universe* is **sound**, `numbers 180 -> 180`, 2478 essential,
    3722 claims (`property` 226, `state` 78, `value` 24). Falsifier: a clause
    complement flattened into a definition, or a bare-noun object read as a
    property.

39. **A predicate adjective is an adjective before it is a noun.** WordNet's
    adjective lemmas are loaded and cached (`wn-full 3` / `wn-ask 4`), so
    `is local`, `is green`, and `is complete` are properties even when the
    surface is also a noun. Leading temporal/focus adverbs are skipped; a
    manner adverb before a determiner stays a comment, not a definition.
    Coordinate predicates keep `property`; clause complements keep `state`.
    Measured: 40-doc essential **1400**, copula miss **57/4,991**;
    *The Undivided Universe* 2512 essential, copula miss **522/60,380**,
    sound, `numbers 180 -> 180`; the HTML5 holdout is sound,
    `numbers 12 -> 12`, 1842 sentences, 630 essential, 915 claims. Falsifier: a
    manner adverb becomes a definition, or an adjective predicate is refused
    because the same surface is a noun.

40. **A relative clause inside the subject is part of the subject span.** A
    subject of the form `All that is clear about X is that ...` keeps the
    relative clause and takes the matrix copula after it; a complementizer
    `that` after a copula is not this shape. A coordinated subject keeps its
    leading determiner (`a and b`, not `and b`). Measured: 40-doc essential
    **1401**, copula miss **57/4,991**; Go ch2 **P=39/54 (72%), R=56/66 (85%),
    F1=78%**; *The Undivided Universe* 2517 essential, copula miss
    **518/60,045**, sound, `numbers 180 -> 180`; HTML5 634 essential, sound,
    `numbers 12 -> 12`; prompt holdout 46/46. Falsifier: a relative clause is
    read as the whole claim, or a coordinated subject loses a conjunct.

41. **A contradiction needs a shared predicate, not just a subject.** Two empty
    states, or one empty object and one non-empty object, are different states,
    not a denial. `CompactReport::illogicality_receipt` emits one receipt: a
    contradiction with two citations, else a duplicate cut with its retained
    span, derivation, and soundness; a clean document reports `none`. The same
    shape is the projection of a code contract finding (subject/predicate/
    polarity, doc span + body span). Measured: *The Undivided Universe* drops
    the false p202/p178 pair, reports **0 contradictions**, a duplicate receipt
    with two page citations, and a sound `numbers 180 -> 180` render. Falsifier:
    a pair with different objects is called a contradiction, or a receipt cites
    one side.

42. **A code contract finding is the same receipt as a prose contradiction.**
    `IllogicalityReceipt::from_contract` projects `Verdict::Violated` into the
    same two-span shape: doc citation, body citation, derivation, checked
    soundness. The real fixture is
    `../dzoglang2d/crates/dzog-core/src/fracture.rs:50 carve_cleavage_fissure`
    (doc `energy >= 1.8`, body `energy >= 1.75`); a doc atom outside the body is
    a named refusal with no citations. A code finding must not need a
    prose-only field. Falsifier: the receipt cites one side, or a refused check
    is reported as a finding.

43. **A finding is not a rewrite; a rewrite needs an oracle and a red→green
    test.** A fixture copy of the doc/body guard (`doc energy >= 1.8`, `body
    energy >= 1.75`) fails its covering test, the edit changes the body to
    `1.8`, and the same test passes. The receipt carries the doc/body citations,
    the derivation, the cut, and soundness. Without a covering test it is a
    named refusal: `no covering test names the authoritative side`. A frozen
    path is a digest commitment, not a flag. Falsifier: an edit with no oracle,
    a red test that stays red, a receipt that claims green without running the
    test, or a frozen path edited without a digest.

44. **A real finding without an oracle refuses the rewrite.** The real
    `../dzoglang2d/crates/dzog-core/src/fracture.rs:50 carve_cleavage_fissure`
    guard is a two-citation finding (doc `energy >= 1.8`, body `energy >= 1.75`),
    but the file is outside this workspace and has no covering test naming the
    authoritative side. The repair receipt is the named refusal `no covering
    test names the authoritative side`, not a guess. The fixture copy remains
    the red-then-green proof. Falsifier: a real-file edit with no oracle, or a
    refusal that cites one side.

45. **A cross-document set cut is a two-citation receipt.** `SetCut` carries the
    retained premise page/sentence and exposes `receipt()`. The real `doc-036 ->
    doc-010` definitional cut is a `set-cut` receipt: the `observer idempotent`
    premise, the `observer` conclusion, the `set-definitional-subsumption`
    derivation, the cut sentence removed from the body and quoted only in the
    ledger, and **0 other claim diff** with a sound render. The code receipt and
    the prose set-cut receipt are the same shape. Falsifier: a set cut with one
    citation, or a render that changes another claim or number.

46. **A duplicate operation cut is proven by a one-definition oracle.** The host
    and the code reader carried byte-identical `matching_brace` helpers; the
    host already depends on `rheo-code`. The code reader's matcher is public,
    the host imports it, and the duplicate is removed. The covering test is the
    one-definition scan: **red before** (`host=1 code=1`), **green after**
    (`host=0 code=1`). The receipt names the removed span, the retained span,
    both frozen file digests, the derivation, and soundness. Host 76 tests and
    `rheo-code` 23 tests stay green. Falsifier: a second definition returns, or
    the cut changes behavior without a covering test.

47. **One syntax utility, three adapters.** The host, code reader, and Rust
    emitter each carried the same simple `matching_brace`. The engine's
    `code_source` owns one public matcher; `rheo_reason::adapter` re-exports it
    as the thin API; the adapters import it. The contract's comment-aware matcher
    is a different law and is named `matching_brace_ignoring_comments`. The
    covering test scans host/code/rust/engine for `fn matching_brace(` and
    requires one definition; the receipt names the removed group, the retained
    engine span, the frozen digests, and soundness. The adapter ratchet stays
    green. Falsifier: a second definition returns, or an adapter reaches past
    the adapter API.

48. **A duplicate predicate inside one file is one operation.**
    `rheo-probability/src/event.rs` had byte-identical `list_continues` and
    `sum_continues`; the sum caller now uses `list_continues` and the duplicate
    is removed. The covering test scans the file for one definition: red before
    (2), green after (1). The receipt names the removed span, the retained span,
    the frozen digest, the derivation, and soundness. The probability suite
    stays green (25 + 7 tests). Falsifier: a second definition returns, or the
    cut changes arithmetic behavior without a covering test.

49. **An authorized worktree is a real oracle; a landing is a branch.**
    The `dzoglang2d` `carve_cleavage_fissure` guard (doc `energy >= 1.8`, body
    `energy >= 1.75`) is repaired in a temporary worktree: a fresh asteroid at
    1.79 must not fully cleave (red at the body), and 1.8 must (green after the
    edit). The patch is merged as PR #2 (dzog2d, MERGED, merge commit `5e1c763`);
    `main` is `5e1c763`. The same receipt names the doc, the body, the `1.75 -> 1.8`
    cut, and soundness. Falsifier: a threshold edit with no oracle, a test that
    passes before the body edit, or a push without authorization.

50. **The CLI page parser is the reader page parser.** `rheo-cli/src/ask.rs`
    carried a byte-identical copy of `rheo-read/src/reader.rs::pages`, including
    its two markdown-page helpers. The CLI imports the reader's `Page` and
    `pages as parse_pages`; the copy is removed. The covering test scans ask.rs
    and reader.rs and requires one definition: red before (2), green after (1).
    The receipt names the removed CLI span, the retained reader span, the frozen
    digest, the derivation, and soundness. The `rheo-cli` tests stay green.
    Falsifier: a second page parser returns, or page numbers/body text change
    without a covering test.

51. **Quoted speech is attributed, not asserted; a cross-page action is a
    revision.** Dune reported seven contradictions: four were dialogue
    attributions and three were cross-page narrative actions. A quote with an
    attribution, or a reporting state, is not truth-apt. A past-tense action
    with no year across pages is a revision candidate, not a denial. Dune now
    reports **0 contradictions and 3 revisions**. Tests:
    `quoted_speech_and_cross_page_actions_are_not_contradictions`,
    `dune_reports_no_quoted_speech_contradiction`. Falsifier: a quoted line or a
    cross-page action is reported as a contradiction, or a genuine state
    contradiction is downgraded without an interval.

52. **`never ... without ...` is a necessary condition, not a denial.** The
    whitepaper's "A clause is never asserted without a span" does not contradict
    "The clause is the comparison and certificate span." The polarity pair skips
    `never`/`not ... without`; the whitepaper gate and the unit case assert zero
    false contradictions. Dune remains 0 contradictions, 3 revisions. Falsifier:
    a `never ... without ...` sentence is reported as a denial, or a genuine
    denial using the same words is skipped.

53. **A known true positive is an oracle for the positive path.** The repo's
    consistency gold pairs `The door is open.` with `The door is not open.` The
    consistency check returns one pair, and the same `IllogicalityReceipt` names
    both spans, the positive/negative derivation, **no cut**, and soundness.
    Test: `a_known_true_positive_has_a_two_citation_receipt`. This is the second
    independent true positive; the first is the merged dzog2d doc/body guard.
    Falsifier: a known pair yields one citation, or a contradiction is turned
    into a cut without a derivation.

54. **A code-like sentence is not a prose event.** The full Go book's
    compression was unsound: a struct/example sentence on p355 produced a
    spurious `call` event (`agent=best_adapted_screenplay_nomin`) that the
    render removed. The event projection skips code-like sentences; claims are
    unchanged, so Go ch2 stays **P=39/54 (72%), R=56/66 (85%), F1=78%**. The
    full Go book is sound: 7157 sentences, 2381 essential, 4237 claims, zero
    claim/event/number diff. The number ledger held **222** before C7.36 and
    **181** after: the 41 difference is table rows, now data outside the prose
    ledger (they are still kept in the render). Test: `the_go_book_is_sound`.
    Falsifier: a code block yields an event, or a real prose claim is dropped by
    the code filter.

55. **An escaped quote does not split a match arm.** `separator_key` was
    refused with `an arm has no \`=>\`` because arm splitting ended a string at an
    escaped quote and then split on the comma inside it. `split_arms` tracks the
    escape; the whole `synth_body.rs` is explained **52/52**, and the dogfood
    test `rheo_explains_its_own_separator_key` asserts no refusal. Falsifier: an
    escaped quote splits an arm, or the dogfood assess refuses a function it
    previously explained.

56. **A page-local code example is not a document-wide subject.** The Rust book
    reported "this code will compile" (p102) against "this code won't compile"
    (p145); the referent is one example on one page. Deictic sentences (`this
    code`, `this example`, `the program`, ...) now require the same page. The
    Rust book reports **0 contradictions, 10 revisions**, sound over 7909
    sentences. `CompactReport::illogicality_receipts` returns every duplicate
    receipt; the Rust book yields 14 two-citation duplicate receipts with a
    sound render. The Go book's five earlier duplicate receipts were
    heading-glued code-output rows; the title-line boundary (rule 61) keeps
    them, so the Go book now has zero duplicate cuts and the Rust book is the
    multi-cut witness. Falsifier: a deictic code example is compared across
    pages, or a duplicate receipt cites one side.

57. **A fragment subject is not a contradiction; shell code is data.** The Bash
    book's "you own the file" / "you do not own the file" came from two branches
    of one script/output block; the parser subject was `own the`, a fragment
    ending in a determiner. A contradiction now requires a real subject, shell
    statements are code-like, and second-person subjects are deictic. The Bash
    book reports **0 contradictions**. The Rust book exposes 14 duplicate
    receipts and the Go book 5; all two-citation and sound. The Bash render
    still reports `sound=false` from 15 claim and 7 number diffs in tables/code;
    that is the next target, not hidden. Falsifier: a fragment subject is called
    a contradiction, or the Bash table defect is reported sound.

58. **An unsound compaction names its first lost row and number.**
    `CompactReport.refusal` carries the claim/event/number counts and the first
    diff of each. The Bash book's table/code render reports **15 claim, 0 event,
    7 number diffs** and names the first lost claim and number instead of
    silently `sound=false`. The refusal is the diagnostic; it is not the fix.
    Falsifier: an unsound render has no refusal, or a table row is called sound
    while a number disappears.

59. **A multi-cut rewrite has one receipt per cut.** The Rust book's sound render
    has **14** two-citation duplicate receipts and a cut ledger with at least two
    `[duplicate]` rows. The gate asserts the multi-cut ledger and every receipt's
    two citations and soundness. This is a real multi-sentence trim of a
    7909-sentence book, not the single doc-036 -> doc-010 set cut. Falsifier: a
    duplicate receipt cites one side, or the ledger row is missing.

60. **A sound render keeps an unproven cut.** The clean render is the source
    bytes minus the cut spans for **every** page; reflowing a page to its kept
    sentences loses table columns and line-sensitive rows. A table row (a
    sentence with two or more column gaps) is data, outside the invariance claim
    and number ledger, and a number's identity is its unit, dimension, value, role,
    and subject, not the sentence that carries it. A cut is legal only when the
    rebuilt ledger is unchanged; when it is not, a duplicate, meta-discourse
    sentence, or table header is **retained** (`kept: its cut changes the
    ledger`) while a bare folio stays a safe cut. Measured: the Bash book is
    sound with **491** folio cuts and **160** retained cuts, zero claim/event/
    number diff; the Rust and Go books stay sound. Falsifier: a page is reflowed
    to its kept sentences, a header cut reflows a table into a new claim, or an
    unsound render drops a cut instead of naming the diff.

61. **A numbered title is not the next claim's subject.** Bun reported
    "Node.js does not support TypeScript natively" against "Bun natively
    supports TypeScript" because the numbered title `1. Running TypeScript in
    Node.js` was glued to the assertion and became its subject (`running
    typescript`). A numbered title line with no terminator, ending in a noun,
    followed by a subject-bearing sentence, is its own passage. Bun reports
    **0 contradictions** over 6427 sentences; the Undivided Universe, Rust,
    Go, and Bash stay sound. The Go book's five duplicate cuts were
    heading-glued code rows and are now kept. Falsifier: a title becomes the
    claim's subject, or a wrapped list item is split.

62. **A condensation is labelled lossy; its core is the admitted ledger.**
    `CompactReport.condensation` is a second projection, not a better
    compaction: it keeps the exact spans of essential (admitted
    claim/event/number) sentences and drops candidates, unparsed prose,
    scaffolding, duplicates, and entailed sentences, with a per-class drop
    receipt and `lossy: true`. It never sets `sound=true`; the lossless render
    remains the invariance witness. Measured: the Undivided Universe condenses
    **921,801 -> 353,241 chars (61.7%)**, keeping 2,546 of 8,318 sentences and
    dropping candidate 1,742, unparsed 3,858, scaffolding 172; Rust 65.1%, Go
    61.3%, Bash 61.9%, all with the lossless witness sound. Falsifier: a
    condensation claims soundness, or a kept claim loses its citation.

63. **A law core is a bounded, lossy *candidate* selection.** `rheo-read
    --core` keeps a definition claim or a sentence with a normative cue
    (`must`/`invariant`/`contract`/`guarantee`/`law`/`principle`) and drops the
    rest with the same class receipt. It is a citation-backed distillation, not
    a proof that the dropped claims are consequences. Measured: Undivided
    **921,801 -> 5,359 chars (99.4%)**, 36 sentences kept; the cue table has a
    known precision problem: the broad `definition` pattern admits parse
    artifacts (`nor`, `important`, `first`, `2.5`), and a named "principle" is
    a term, not a law. A term-frequency order is a recorded loser (it puts
    common terms, not fundamental ones, first). A real law core needs a
    derivation graph; until it is measured, the core is `Unknown`. The shipped
    projection is a **definitional term basis** (`kind: term_basis`,
    `derives_claims: false`), never a deductive core. Falsifier: a core drops a
    real term definition, or a copular classification is counted as a law and
    the result is called sound.

64. **A code core is the assessed contract and mechanism, not the body.**
    `rheo receipt --assess FILE --core` projects each function to its contract
    (arguments, return) and essential mechanism, with `lossy: true` and a
    source/core character receipt. It reuses the code reader; it is not a
    second parser. Measured: `ops.rs` **147,948 -> 9,323 chars (93.7%)**, 81
    functions, 0 refused; `consistency.rs` **163,918 -> 12,502 (92.4%)**. The
    core is a distillation, not runnable code; a rewrite still needs a test
    oracle. Falsifier: a core drops a function's contract, or a projection is
    called an essential rewrite without a green oracle.

65. **A deductive core is the roots of a checked entailment relation.**
    `CompactReport::to_json["core"]` reports `status`, `admitted`, `entailed`,
    `roots`, `udr`, `closure_coverage`, and `unparsed_frontier`. Only entailed
    claims may be dropped; `UDR` is the non-entailed drop rate and must be `0`.
    On the Undivided Universe the checked relation covers **18 of 2,579**
    admitted claims (0.7%), so the core is nearly the full ledger; the 30-claim
    gold measures the term basis (**4/10** laws kept, **3/3** artifacts
    excluded), not the core. A 50% prose core has no proof yet. Falsifier: a
    non-entailed claim is dropped, or the unparsed/OCR frontier is hidden.

66. **A peephole line count is not a code core.** The code core
    (`receipt --assess FILE --core`) is a **93.7%** contract/mechanism summary,
    not a rewrite. The optimizer on `consistency.rs` applied **6** law-witness
    rewrites (**net -7 lines**) with the crate suite green, but the inlining
    reduced clarity and is not an essential-operation reduction; the change was
    reverted. A 25–50% code rewrite needs a synthesis oracle, not a peephole
    pass. Falsifier: a peephole line count is called a code core, or a rewrite
    is shipped without a green oracle and a readability check.

67. **A round trip is not a reduction.** `check` (formerly `rebuild`) on four
    real functions (`quantity_scope`, `clean_sentence`, `contains_word_ci`,
    `first_copula_at`) is **exact**: the synthesizer re-emits the source, so it
    proves reading, not a shorter operation. The optimizer's 6 law-witness
    rewrites (net **-7** lines) were green but a readability regression and
    were reverted. The code core remains a **93.7%** contract/mechanism spec.
    A real code core needs a higher-law synthesis (fold/pattern unification)
    with a red→green test. Falsifier: an exact round trip is called a
    reduction, or a shorter body is applied without the crate suite green.

68. **A fold is read exactly but is not a line reduction.** `quantity_claims`
    was rewritten from a nested accumulator loop to
    `pages().flat_map(...).filter_map(...).collect()`. The crate suite is
    **green** and `check` on the new body is **exact**, but the diff is **9/9
    lines (net 0)**. The higher-law form is verified; the 25–50% code-core claim
    is a named refusal. A real reduction needs an accumulator whose fold
    actually removes lines. Falsifier: a fold is sold as a reduction with an
    unchanged line count, or the crate suite is not green.

69. **A fold can remove a line, but the code is already dense.** `parse_sentence_with`
    rewrote its clause accumulator as
    `clauses.into_iter().flat_map(|clause| parse_clause(...)).collect()`:
    **4 insertions / 5 deletions (net -1 line)**, crate suite green, `check`
    exact. That is a verified higher-law reduction, but a 25–50% code core is a
    named refusal: the remaining bulk is features and contracts, not loop
    boilerplate. A larger reduction needs a feature-level deletion or a
    synthesis law, not another fold. Falsifier: a fold is sold as a reduction
    with an unchanged line count, or the suite is not green.

70. **A reading render keeps paragraphs, headings, and antecedents.** The
    condensation preserves source paragraph breaks from span gaps, keeps a
    numbered section heading as `##` structure (never a claim), and carries the
    nearest complete admitted antecedent for a deictic opener. Measured on the
    Undivided Universe: **60.2%** (367,271 chars), **1,211** paragraphs, **50**
    headings, **205** antecedents; lossless witness sound. The antecedent is
    the nearest complete admitted sentence, not a resolved semantic referent.
    Falsifier: a page is one blob, a numbered heading disappears, or a deictic
    opener has no antecedent.

71. **One identifier predicate; the emitter imports it.** The engine's
    `block::identifier` and the Rust emitter's `is_identifier` were
    byte-identical. The engine owns the predicate, `rheo_reason::adapter`
    re-exports it, and the emitter imports it: **5 insertions / 16 deletions
    (net -11 lines)**, `rheo-reason` + `rheo-rust` green. The one-definition
    oracle is `crates/rheo-rust/tests/one_identifier.rs`. This is a duplicate
    operation cut, not a 25–50% essential rewrite. Falsifier: a second
    predicate returns, or the adapter reaches past the thin API.

72. **The core keeps OCR equation law spans.** An unparsed span with `=` or an
    `(N.N)` reference is a law-bearing span, not prose to drop. It is kept in
    the core with its page citation, ranked after definitions. Measured on the
    Undivided Universe: **415 sentences / 57,835 chars (93.7%)**, **379 law
    spans**; the gold `(3.1)`, `(4.1)`, `(8.2)` are present and term-basis
    recall rises **4/10 -> 9/10**, 3/3 artifacts excluded. The equation is kept
    as an OCR span, not parsed into a checked law. Falsifier: a gold equation
    law is absent, or a copular fragment is kept while an equation is dropped.

73. **A 25–50% code core needs a product-level target, not this engine.** On
    real crates, `tmpagent/adler2` is already canonical (0 rewrites, suite
    green) and `tmpagent/itoa` proposes 4 peephole `let`-inlines, not a feature
    deletion. The engine's own code is a public foundation with no redundant
    feature. Folds and duplicate predicates are real but small (net -1, -11).
    The claim waits on a user-provided mundane app with a green suite and a
    redundant feature. Falsifier: a feature is deleted without its covering
    test, or a peephole is sold as the code core.

74. **The core reports its definitional support and undefined frontier.** The
    `core` receipt carries `support` (defined terms, supported claims, top-20
    undefined terms). On the Undivided Universe: **51 defined terms**, **554 /
    2,579** admitted claims use one (21.5%), and the frontier is led by
    `theory`, `function`, `particle`. That is a support graph, not an
    entailment: a supported claim is still kept. Falsifier: a support count is
    reported without the frontier, or a supported claim is called entailed.

75. **A leading adjective does not reject a definition.** The subject's head
    noun is the term; requiring the *first* content word to be a noun rejected
    `ontological interpretation`, `quantum theory`, and `relativistic particle`.
    The fix raises defined terms **15 -> 34** and supported claims **138 -> 334
    / 2,579 (13.0%)**; the frontier is `theory` 72, `function` 65, `particle`
    63, `interpretation` 54. The core is **436 sentences / 60,412 chars
    (93.4%)**, 379 law spans; gold **9/10**, 3/3 artifacts. Falsifier: a leading
    adjective rejects a term definition again.

76. **A frontier term is a review item, not a missing definition.** The top
    undefined terms are common nouns (`theory`, `function`, `particle`,
    `interpretation`). Their copular sentences are state claims ("the particle
    is at rest", "the theory is valid"), not definitions; a frontier reader
    would admit states as laws. The frontier is a review list; the next law is
    a technical-term filter (multi-word/rare), not a blanket reader. Falsifier:
    a state claim is admitted as a definition, or a technical term is dropped
    with the common ones.

77. **The undefined frontier splits common from technical.** A term used by at
    least **2% of admitted claims** is `common`; the rest is the `technical`
    review list, noun-filtered. Undivided: common `theory`, `function`,
    `particle`; technical `way`, `particles`, `space`, `approach`, `equation`,
    `field`, `universe`, `momentum`, `physics`, `apparatus`. Residual
    noise (`above`, plural `particles`) is a review-list limitation. Falsifier:
    a state claim is admitted as a definition, or a technical term is dropped
    with the common ones.

78. **A technical frontier term is used, not defined.** The technical terms
    occur in claims/specifications, not definitions: `order` -> "the implicate
    order is universal"; `field` -> "this field is given by R and S"; `state`
    -> "this state is stable"; `universe` -> "the universe is essentially
    participatory"; `apparatus` -> "the apparatus is in a well-defined state";
    `physics` -> "what physics is all about". A technical definition reader
    would admit those as laws. The book assumes these terms. Falsifier: a state
    claim is admitted as a definition, or a term definition is dropped.

80. **A cue definition widens the term basis, not the deductive core.** The cue
    reader raises defined terms to **51** and supported claims to **554 / 2,579
    (21.5%)**, but the deductive core stays **18 / 2,579 (0.7%)**: a cue defines
    a term (0-cell), not a claim (1-cell). The book's "we call the implicate
    order" yields no premise chain. A deductive core needs claim-level
    entailment, which the text supplies 18 times. Falsifier: a cue definition is
    counted as an entailment, or the core count rises without a checked premise.

81. **A definitional chain is a checked entailment, but the book has none.** The
    relation gains `definitional-chain`: `A is B` and `B is C` (a definition)
    give `A is C`, with a noun kind-of gate and a single-claim conclusion cut.
    Fixture: robin/bird/animal -> **1 entailment, 1 removed, sound**. The
    Undivided Universe supplies **0** chains under the gate, so the core stays
    **18 / 2,579 (0.7%)**. Falsifier: a property chain is admitted, or the
    conclusion is cut when its sentence carries another claim.

82. **Mundane apps are canonical; the chain corpus is empty.** Three real apps
    with green suites are already canonical: `gen-pacman` (6 tests),
    `daily-rust` (14 tests; `inventory.rs`, `csv.rs`), `gen-cli` (1 test). The
    40-doc gold has **31 entailments / 0 definitional chains**; the Rust book
    **35 / 0**. The chain rule fires only on the robin/bird/animal fixture. A
    verified 25–50% deletion or a natural chain corpus needs a user target.
    Falsifier: a canonical app is claimed reduced, or a chain is reported
    without the triple.

83. **A genuine five-chain taxonomy fires 4 chains; a candidate bridge is
    refused.** `tests/gold/claim-chain.md` has five explicit chains; 4 fire and
    the tree chain is refused because "A plant is an organism" is a `candidate`,
    not an admitted definition. Measured: **16 admitted, 5 entailed, 11 roots,
    31.3% core coverage, 4 removed, UDR 0, sound**. The Undivided book still has
    0 chains. Falsifier: a candidate bridge is used as a premise, or a chain
    conclusion is cut when its sentence carries another claim.

84. **Natural corpora do not chain definitions; real apps are canonical or
    peephole.** Definitional-chain count is 0 on HTML5 (42 entailments), Bash
    (69), Go (393), the 40-doc gold (31), and the Rust book (35); the rule
    fires only on the authored taxonomy. The feature audit is empty: `opt-ext`
    and `real-rust` propose peephole inlines (11/11 tests green), `daily-rust`
    and `gen-pacman` have 0 dead functions, `adler2`/`gen-cli` are canonical.
    Falsifier: a chain is reported without the triple, or a peephole inline is
    called a feature deletion.

85. **No local ZIM; every available natural text has zero definitional chains.**
    There is no `*.zim` under `/mnt/storage` (depth 5 and files >1G searched) and
    no `zimdump`/`kiwix-serve`; the local Wikipedia corpus cannot be extracted.
    The remaining texts chain 0 times: dzogchen-atiyoga (0/136),
    dzogchen-introduction (0/152), HTML5 (42), Bash (69), Go (393), 40 docs
    (31), Rust (35). Only the authored taxonomy fires (4, 31.3%). Falsifier: a
    chain is reported without the triple, or a missing ZIM is claimed measured.

86. **A natural encyclopedia does not state the chain closure.** Simple English
    Wikipedia **Dog** says "Dogs are mammals, usually to be kept as pets…" and
    gives the classification as a table; **Mammal** says "Mammals are in the
    class Mammalia. They are a group of vertebrate animals." No article states
    "Dogs are animals". The triple is absent, so the chain rule fires 0 times.
    An encyclopedia states each fact once, not its closure; the rule needs a
    closed taxonomy/spec that states the conclusion. Falsifier: a chain is
    reported without the triple, or a natural article is called chain-bearing.

87. **A closed explanatory page states the chain; an additive suffix hid it.**
    `koragraph.in/learn/type-hierarchies` says "A dog is a mammal. … a mammal
    is an animal, so a dog is an animal too." The object was `animal too`; a
    sentence-final additive adverb (`too`, `also`, `as well`, `either`, `even`)
    is now stripped. Measured: **66 admitted, 1 chain, 65 roots, UDR 0, sound,
    removed 0** (the sentence carries the premise and the conclusion). The
    encyclopedia Dog/Mammal pages still yield 0. Falsifier: an additive adverb
    is part of the object, or a chain is reported without the triple.

88. **A public app is canonical; a textbook taxonomy does not state the closure.**
    Public `rust-cli/human-panic` (5 tests) is already canonical in all four
    files and has 0 dead functions. OpenStax Biology 20.1 has **61 admitted /
    0 chains**. The Koragraph closed page remains the only natural text with an
    explicit conclusion (1 chain, 1.5%). A 25–50% prose core needs a closed spec
    that states its conclusions. Falsifier: a canonical app is claimed reduced,
    or a chain is reported without the triple.

89. **A larger closed taxonomy reaches a 43.1% core.**
    `tests/gold/claim-chain-large.md` is a real biological classification with
    31 explicit chains. Measured: **72 admitted, 31 chains, 41 roots, 43.1%
    coverage, 31 removed, UDR 0, sound**. This is the first corpus-scale core in
    the 25–50% range; the Undivided book still has 0 chains (0.7%). The corpus
    is a closed authored taxonomy, not encyclopedic prose. Falsifier: a chain is
    reported without the triple, or a conclusion is cut when its sentence
    carries another claim.

90. **A property syllogism is not a kind-of chain; a plural copula is unparsed.**
    Wikipedia **Syllogism** (45,852 chars) gives 130 admitted / **0** kind-of
    chains: its example is a property syllogism ("All men are mortal"), and the
    HTML extraction glues citation brackets and `therefore` to the subject. A
    clean "Mammals are animals." is `claim_copula_miss`; the plural bridge never
    enters the graph, so a plural/singular lemma comparison has no consumer and
    was reverted. The singular-bridge taxonomy remains 31 chains / 43.1%.
    Falsifier: a property chain is admitted as kind-of, or a plural bridge is
    silently dropped.

91. **A plural generic copula is a definition and chains by lemma.**
    `Mammals are animals.` was `claim_copula_miss`. A bare plural noun object
    after `are` is now a definition (`is_noun && !is_adjective`), while a bare
    adjective (`Variables are local.`, `All men are mortal.`) stays a property.
    The chain compares terms by WordNet lemma, so `A dog is a mammal.` and
    `Mammals are animals.` form one chain. Measured: the plural fixture is
    **3 admitted, 1 chain, 1 removed, sound**; the singular taxonomy is
    unchanged (**31 chains / 43.1%**), the Undivided book unchanged
    (**18/2,579, 0 chains**), Koragraph 1 chain. Falsifier: an adjective object
    is admitted as a definition, or a plural bridge is silently dropped.

92. **A general colon clause boundary regresses event prompts.**
    Splitting `X: Y` whenever both sides carry a verb raises the Decision Lab
    page from 0 to **2** chains, but Dune prompt accuracy falls **0.90 (27/30)
    -> 0.87 (26/30)**: event questions become `unknown`/`refused` because the
    split separates a reporting verb from its report. The discourse strip alone
    is neutral and has no consumer, so both are reverted. Refusing quoted speech
    and a reporting/cognition verb list (`said`, `thought`, `wondering`, ...)
    still leaves **0.87**: the corpus has **1,518** colon candidates, led by
    dialogue/thought frames and narrative explanations. A colon split must be a
    cataphoric lead-in cue (`following:`, `as follows:`), not a general boundary.
    Falsifier: a colon split loses a reported or narrated event.

93. **A cataphoric lead-in colon splits; a thought frame does not.**
    A colon introduces a claim only after a cataphoric lead-in noun
    (`following`, `structure`, `syllogism`, `example`, `rule`, `step`,
    `definition`, `claim`, `argument`, `premise`, `conclusion`, `taxonomy`,
    ...), only when the right side has a verb and no quoted speech. A dialogue
    or thought frame (`He thought: ...`) is refused. A leading
    `therefore/thus/hence/consequently/accordingly` is stripped from the
    subject. Measured: Decision Lab **117 admitted, 2 chains, 2 removed,
    sound**; Dune prompts stay **0.90 (27/30)**; the large taxonomy unchanged
    (**31 chains / 43.1%**); the Undivided book **18/2,577, 0 chains, sound**
    (the denominator moves 2,579 -> 2,577 from `therefore`-led normalization;
    entailed is unchanged). The cue class is a closed lexicon; a lead-in
    outside it is missed. Falsifier: a lead-in outside the cue class is missed,
    or a dialogue/thought frame is split.

94. **A speculative cue is a word, not a substring.**
    `speculative` matched substrings: `plants` contained `plan`, `division`
    contained `vision`, `greatest` contained `test`; all were falsely candidate.
    The **claim** gate now matches whole words/lemmas, while the **event** gate
    keeps the measured legacy substring behavior (the event gold is the
    authority; a reported thought stays an event). The fix unlocks the plant
    chains. Measured: plural corpus **75 admitted, 34 chains, 34 removed, UDR
    0, 45.3%, sound**; five-chain taxonomy **5/5**; singular large **35/77 =
    45.5%**; Undivided **18/2,536 (0.71%)**, 0 chains, sound, term basis **52
    terms / 535 supported (21.1%)**; Dune roles **44/48 exact (0.92)**, events
    exact, prompts **0.90**. The event gate retains the legacy substring list;
    the claim path is precise. Falsifier: a plant/division/greatest claim is
    candidate, or a modal event is admitted.

95. **A modal gates the event verb it precedes.**
    The event gate was a whole-sentence substring match; it caught `plan` in
    `plants` and any modal anywhere in the sentence, including an embedded
    complement after the event verb. `speculative_event` now tokenizes the
    sentence, finds the event verb, and checks for a modal **before** it. A
    modal in an embedded complement after the verb (`told Alia that his strength
    would contain`) does not gate the reporting event. Measured: Dune roles
    **45 found / 44 exact (0.92)**, events **exact** (0 failures), prompts
    **0.90**; the Undivided **18/2,536**, 0 chains, sound; the plural corpus
    **34 chains**; the five-chain taxonomy **5/5**. The claim and event paths are
    both precise now. Falsifier: a plant event is candidate, or a modal in an
    embedded complement hides an observed event.

96. **The reader binary imports the library hash.**
    `crates/rheo-read/src/bin/rheo-read.rs::fnv` was byte-identical to
    `crates/rheo-read/src/index.rs::document_hash`. The binary now calls the
    library at all 3 roster-hash sites: **net -9 lines** (3 insertions / 12
    deletions), `rheo-read` suite green, clippy clean. The covering test
    `one_document_hash.rs` is red before (`fn fnv(`) and green after. A public
    `heck` clone (112 + 16 tests) had no duplicate body. This is a duplicate
    operation cut, not a 25-50% feature rewrite; the code core remains the
    **93.7%** contract/mechanism summary. Falsifier: a second FNV definition
    returns, or the hash changes without a covering test.

97. **One identifier predicate, four callers.**
    `block::identifier` is the engine's one predicate; `synth_body::identifier`,
    `rheo-py::simple`, and `rheo-ts::simple` were byte-identical copies.
    `synth_body` imports `crate::block::identifier`; `rheo-py` and `rheo-ts`
    import `rheo_reason::adapter::identifier as simple`. Source cut: **4
    insertions / 25 deletions (net -21 lines)**; the one-definition test gains
    21 lines, so the repo diff is net 0. The `one_identifier` test now scans
    all three (red before: three copies; green after). `rheo-reason`, `rheo-py`,
    `rheo-ts`, and `rheo-rust` are green; clippy clean. This is a thin-adapter
    duplicate cut, not a 25-50% feature rewrite. Falsifier: a second identifier
    predicate returns, or an adapter reaches past the thin API.

98. **Canonical public crates have no dead production module.**
    Four public crates with green suites: `semver` **88 functions, 0
    unreferenced**; `heck` 112 + 16 tests, no duplicate body; `zoxide` 18 tests,
    **112 functions, 1 candidate = the `#[test] write_preserves_permissions`**;
    `sd` **46 functions, 0** in the library, and `main` the only candidate in
    the CLI. `human-panic` is 0 dead (C7.66). The engine's own duplicate cuts
    remain the real wins: C7.74 (net -9) and C7.75 (net -21). A 25-50% feature
    deletion needs a product with a genuinely redundant feature; canonical
    public crates do not have one. Falsifier: a public crate with a dead
    production function or module and a green suite is found, or an audit
    candidate is a non-test, non-main function.

99. **The dead-code audit excludes entry points and tests.**
    The audit called `entry_point` with the qualified name, so a nested
    `#[test]` slipped through, and `main` had no rule. `code_reader::entry_point`
    now treats `main` as an entry point; `lsp_dead_code` checks the **bare**
    name; `rheo_rust::code_prose::entry_point` scans for a `#[test]`/
    `#[cfg(test)]` attribute above the `fn`, including inside `mod tests`.
    Measured: `zoxide` **112 functions / 0 candidates** (was 1, the `#[test]`);
    `sd-cli` **2 / 0** (was `main`); `sd/src` 46/0; `semver` 88/0. Test:
    `main_and_nested_tests_are_entry_points`. Falsifier: a `#[test]` or `main`
    is reported as a dead candidate, or a real production dead function is
    excluded.

100. **Property inheritance: `A is B`, `B has P` gives `A has P`.**
    A second syllogism form, not only kind-of chains. The `entailments_with`
    rule `property-inheritance` joins a definition premise with a `has` bridge
    and a `has` conclusion; the `has` path now uses the shared `subject_phrase`,
    so `Therefore, cats have lungs` strips the discourse marker. Measured on the
    natural 25-example deductive corpus (`maestrovirtuale.com`): **115 admitted,
    4 property chains, 8 entailed, 107 roots, UDR 0, sound**. Witnesses:
    elephants/hair, cats/lungs, this object/triangles/three sides, birds/cells.
    The kind-of taxonomies are unchanged (35/77, 34/75); the Undivided is
    unchanged **18/2,536**, 0 property chains, sound. Test:
    `property_inheritance_entails_the_conclusion`. The remaining examples are
    property syllogisms polluted by list labels (`Premise II:`, `Conclusion:`), a
    named normalization gap. Falsifier: a property chain is admitted without a
    `has` conclusion, or a `has` conclusion is cut when its sentence carries
    another claim.

101. **A list label is not part of the subject.**
    `Premise II:`, `4-Premise I:`, and `Conclusion:` were glued to the claim
    subject because the colon rule required the left to end with a cataphoric cue
    and the generic clause guard required 3 words on each side.
    `is_cataphoric_lead_in` now splits the left on non-alphanumeric and matches a
    cue in a <=4-word label; the label colon may have a one-word left. Measured
    on the natural 25-example corpus: **111 admitted, 7 property chains, 11
    entailed, 100 roots, UDR 0, sound** (was 115/4/8). New witnesses:
    nightingales/feathers, Prius/doors, Sun/light. The kind-of taxonomies are
    unchanged (35/77, 34/75); the Undivided is unchanged **18/2,536**, 0 property
    chains, sound. Test: `a_cataphoric_lead_in_splits_but_a_thought_frame_does_
    not` includes the `Premise II:` label. Falsifier: a list label is part of the
    subject, or a label colon loses a reported event.

102. **A 25-chain property corpus is a 44.6% core.**
    `crates/rheo-read/tests/gold/claim-property.md` has 25 explicit `A is B`,
    `B has P`, `A has P` triples across mammals (hair/lungs), birds (feathers),
    fish (scales), reptiles (scales), and plants (chlorophyll). Measured: **56
    admitted, 25 property chains, 31 roots, 25 removed, UDR 0, 44.6%, sound**.
    This is the property analogue of the 43.1% class taxonomy and the first
    corpus-scale property core in the 25-50% range. Test:
    `the_property_chain_taxonomy_has_a_quarter_core`. Falsifier: a property
    chain is reported without a `has` conclusion, or a conclusion is cut when
    its sentence carries another claim.

103. **A multi-word noun phrase is judged by its head.**
    The kind-of gate called `is_noun` on the whole phrase, so `Snakes are
    cold-blooded animals` was refused. The gate now checks the last word (the
    head) of the lemma for both the bridge object and subject. Measured on the
    natural 25-example corpus: **111 admitted, 7 property + 1 kind-of = 8 chains,
    12 entailed, 99 roots, 6 removed, UDR 0, sound**. The new witness is `Snakes
    are reptiles.` and `Reptiles are cold-blooded animals.` The class taxonomies
    are unchanged (35/77, 34/75); the property corpus unchanged (25/56); the
    Undivided unchanged **18/2,536**, 0 chains, sound. Test:
    `a_multi_word_noun_head_chains`. Falsifier: an adjective object is admitted
    as a kind-of chain, or a multi-word noun head is refused.

104. **A particular quantifier is not a universal definition.**
    The WPI logic worksheet (`web.cs.wpi.edu/~dd/ALL/class-1.pdf`) exposed `Some
    professors are musicians` admitted as a definition, chaining with `Some
    musicians are golfers` to derive `Some professors are golfers` — an invalid
    particular syllogism (undistributed middle). `particular_subject` (`some`,
    `many`, `most`, `few`, `several`, `certain`, `various`, `a few`) now blocks
    the copula definition and `has` paths. Measured: **102 admitted, 24 entailed,
    3 kind-of chains, 0 property, 2 removed, UDR 0, sound** (was 106/26/4; the
    invalid chain is gone). The Undivided is **18/2,533**, 0 chains, sound
    (admitted 2,536 -> 2,533; entailed unchanged). Taxonomies unchanged (35/77,
    34/75, 25/56). Test: `a_particular_quantifier_is_not_a_universal_definition`.
    Falsifier: a `Some` premise is used as a universal chain premise, or a
    universal `All` definition is refused.

105. **One prose-path predicate, three callers.**
    `rheo-code::code_reader::is_prose_path` is the canonical extension check;
    `rheo-cli::code_prompts::is_prose_doc` and `rheo-cli::docs::is_doc` were
    byte-identical copies. The CLI now calls the code reader's predicate; both
    duplicates are removed: **5 insertions / 19 deletions (net -14 lines)**. The
    `one_prose_path` test is red before (two `fn` copies) and green after.
    `rheo-cli` and `rheo-code` are green; clippy clean. This is a thin-adapter
    duplicate cut, not a 25-50% feature rewrite. Falsifier: a second prose-path
    predicate returns, or a real prose extension is missed.

106. **Canonical public crates have no duplicate module.**
    Scanned `zoxide` (112 functions), `tealdeer` (89), `semver` (88), `heck`
    (112 + 16 tests), `sd` (46 library), and `human-panic` (16): **0 dead
    production functions and 0 duplicate function bodies**. The audit now
    excludes `main`/`#[test]` (C7.77), so the 0 is a production count. The
    engine's own duplicate cuts are the real wins: C7.74 (FNV, net -9), C7.75
    (identifier, net -21), C7.83 (prose path, net -14), **total net -44 source
    lines**. A 25-50% feature deletion needs a product with a genuinely redundant
    feature; canonical public crates do not carry one. Falsifier: a public crate
    with a duplicate production module or function and a green suite is found.

107. **Negative class inheritance: `No B are P`, `A is B` gives `No A are P`.**
    `No X are Y` is parsed as a `negative_definition` (a universal negative
    class claim) and admitted; a negative sentence with another verb or an
    indefinite subject (`No one is able to employ ...`) is refused, because it
    describes an event/clause, not a class. The `negative-inheritance` rule
    joins a definition `A is B` with a negative bridge `No B are P` and a
    negative conclusion `No A are P`. Measured on the studylib 17-syllogism
    worksheet: **41 admitted, 1 negative chain, 1 removed, UDR 0, sound**; the
    Celarent witness is `All Greeks are philosophers.` and `No philosophers are
    evil.` The WPI worksheet is 105 admitted / 25 entailed / 3 kind / 0 negative
    / sound; the Undivided is **18/2,533**, 0 negative, sound; the taxonomies are
    unchanged (35/77, 34/75, 25/56). Tests:
    `negative_inheritance_entails_the_conclusion`; the Bohm gold is 21/21 after
    the clause guard. Falsifier: a `No X are Y` class claim is used as a positive
    chain, an event clause is admitted as a class negative, or the negative
    conclusion is cut when its sentence carries another claim.

108. **Cesare: `All A are B` and `No C are B` give `No C are A`.**
    The studylib worksheet's fourth syllogism is `All students are eligible for
    student government.` + `No teachers are eligible for student government.` +
    `No teachers are students.` The positive premise is a copular `rule`, not a
    definition; `cesare` indexes copular positives (`definition`/`property`/
    `rule`) by object and joins a negative bridge whose object matches, with a
    negative `No C are A` conclusion. Measured on the studylib worksheet: **41
    admitted, 1 cesare + 1 negative-inheritance = 2 negative-form chains, 2
    removed, UDR 0, sound**. The Undivided is unchanged **18/2,533**, 0 cesare,
    sound; the WPI is unchanged 105/25/0/0/sound; the taxonomies are unchanged.
    Test: `cesare_entails_the_conclusion`. Falsifier: Cesare is admitted from a
    particular or negative positive premise, or the conclusion is cut when its
    sentence carries another claim.

109. **Darii and Ferio: particular premises.**
    `Some X are Y` is a `particular_definition` and `Some X are not Y` a
    `particular_negative`; both are admitted only when the subject is a
    particular quantifier and the predicate has no other verb. **Darii** (`All A
    are B` + `Some C are A` gives `Some C are B`) is the existing chain labeled
    `darii` when the premise is particular. **Ferio** (`No A are B` + `Some C are
    A` gives `Some C are not B`) is a new `ferio` rule. The positive chain now
    skips negative premises. Fixtures: Darii **1 chain / 1 removed / sound**;
    Ferio **1 chain / 1 removed / sound**. The studylib worksheet is **41
    admitted, 2 entailed (Celarent + Cesare), 0 Darii, 0 Ferio, sound**: its
    particular examples are invalid (#13) or term-mismatched (#7), a named
    boundary, not a parser failure. The Undivided is unchanged **18/2,533**, 0
    Darii/Ferio, sound; the taxonomies are unchanged. Tests:
    `darii_entails_the_conclusion`, `ferio_entails_the_conclusion`. Falsifier: a
    negative particular is used as a positive premise, or a Darii/Ferio
    conclusion is derived without a matching particular.

110. **Festino and Baroco: the second-figure particular forms.**
    **Festino** (`No A are B` + `Some C are B` gives `Some C are not A`) and
    **Baroco** (`All A are B` + `Some C are not B` gives `Some C are not A`)
    join the particular's object with the bridge's matching object and fire a
    `particular_negative` conclusion. Fixtures: Festino `No Greeks are Romans.`
    + `Some Athenians are Romans.` gives `Some Athenians are not Greeks.` —
    **1 chain / 1 removed / sound**; Baroco `All Greeks are philosophers.` +
    `Some Athenians are not philosophers.` gives `Some Athenians are not
    Greeks.` — **1 chain / 1 removed / sound**. The studylib worksheet is **41
    admitted, 2 entailed (Celarent + Cesare), 0 Festino, 0 Baroco, sound**: it
    has no second-figure shape. The Undivided is unchanged **18/2,533**, 0
    Festino/Baroco, sound; the taxonomies are unchanged. Tests:
    `festino_entails_the_conclusion`, `baroco_entails_the_conclusion`.
    Falsifier: a second-figure conclusion is derived without a matching
    particular, or the conclusion is cut when its sentence carries another
    claim.

111. **Dimatis and Bramantip: the figure-4 forms.**
    **Dimatis** (`Some P are M` + `All M are S` gives `Some S are P`) fires;
    fixture `Some Greeks are philosophers.` + `All philosophers are mortal.`
    gives `Some mortals are Greeks.` — **1 chain / 1 removed / sound**.
    **Bramantip** (`All P are M` + `All M are S` gives `Some S are P`) is
    **refused** without an existence premise: the two universals do not entail
    the existential. Fixture `All Greeks are philosophers.` + `All philosophers
    are mortal.` + `Some mortals are Greeks.` leaves the existential `essential`
    (not entailed), 0 `bramantip` edges, sound. The sound conclusion is the
    universal `All P are S` (Barbara), which the chain rule already handles when
    stated. The studylib worksheet is **41 admitted, 2 entailed (Celarent +
    Cesare), 0 Dimatis, 0 Bramantip, sound**; the Undivided is **18/2,533**, 0
    Dimatis, sound; the taxonomies are unchanged. Tests:
    `dimatis_entails_the_conclusion`, `bramantip_existential_is_refused`.
    Falsifier: Dimatis is derived without a matching particular, or an
    existential is derived from universals alone.

112. **The natural Wikipedia syllogism page fires its chain.**
    Re-ran `en.wikipedia.org/wiki/Syllogism` (fetched at C7.68) with the current
    fragment: **135 admitted, 5 entailed, 2 kind-of chains, sound** (was 130
    admitted, 0 chains). The witness is `Socrates is a man.` + `All men are
    mortals.` -> `Socrates is mortal.`, which the page states twice. The
    bookdown categorical-logic page is **66 admitted, 3 entailed, 0 chains**: its
    `All dogs are animals` conclusion is glued to the following clause (no
    terminal), a named extraction boundary. The WPI worksheet is 109 admitted /
    26 entailed / 3 kind; the studylib worksheet is 41 admitted / 2 entailed
    (Celarent + Cesare). The Undivided is unchanged **18/2,533**, sound.
    Falsifier: a natural syllogism with clean premises and a stated conclusion
    fails the chain, or a polluted conclusion is counted as a chain.

113. **The class corpus reaches 66 chains.**
    `claim-chain-large.md` grew from 35 to **66** explicit chains with insects
    (6), arachnids (4), crustaceans (4), mollusks (4), worms (3), flowering
    plants (6), and conifers (4). Measured: **146 admitted, 66 kind-of chains, 80
    roots, 66 entailed, 66 removed, UDR 0, 45.2%, sound**. This is a larger
    closed class corpus in the 25-50% range; the natural Wikipedia page fires 2
    chains (C7.90); the Undivided is unchanged **18/2,533**. Test:
    `the_large_chain_taxonomy_has_a_quarter_core` (66/146). Falsifier: a chain
    is reported without the triple, or a conclusion is cut when its sentence
    carries another claim.

114. **No feature-level redundant command in the scanned public CLIs.**
    `zoxide` has distinct `add`, `edit`, `import` (atuin/autojump/fasd/z/
    z.lua/zsh-z), `init`, `query`, `remove`. `tealdeer` has distinct `--list`,
    `--edit-page`, `--edit-patch`, `--render`, `--platform`, `--language`,
    `--update`, `--no-auto-update`, `--clear-cache`, `--config-path`,
    `--override`, `--pager`, `--raw`, `--quiet`, `--show-paths`, `--seed-config`,
    `--color`. `bat`'s `--plain` is an intentional alias for `--style=plain`
    (and `--style=plain --paging=never`), not redundant code; its duplicate-body
    scan found only trait signatures/parser artifacts. The dead/duplicate audits
    are 0 across zoxide (112 functions), tealdeer (89), semver (88), heck (112
    + 16 tests), sd (46), and human-panic (16). The engine's own cuts are net
    -44. A 25-50% feature cut needs a product with a genuinely redundant
    feature; none is in the scanned set. Falsifier: a public CLI with two
    commands of the same effect and a green suite.

115. **A cue definition with a definiens is a claim.**
    `We call X Y` now emits a `definition` claim `X is Y`; a bare `we call X`
    remains a 0-cell naming (no claim). The defined-term noun gate accepts a
    text-defined term (`holomovement`) that is not in WordNet. Fixture: `We call
    the implicate order the holomovement.` + `The holomovement is a process.` ->
    `The implicate order is a process.` — **1 definitional-chain, 1 removed,
    sound**. The Undivided still has **0 cue chains** (its cue sentences are
    namings without a definiens); the term-basis *projection* remains 52/535 and
    `derives_claims=false`, but a cue with a definiens is now a claim-level
    premise in the graph. Test: `cue_definition_entails_the_conclusion`.
    Falsifier: a bare naming is admitted as a claim, or a cue definition with a
    definiens is refused.

116. **A 20-chain cue-definition corpus is a 32.8% core.**
    `crates/rheo-read/tests/gold/claim-cue.md` has 20 explicit `We call X Y` +
    `Y is a Z` + `X is a Z` triples with coined terms (holomovement, enfoldment,
    soma, quantum potential, ...). Measured: **61 admitted, 20 cue chains, 38
    roots, 23 entailed, 20 removed, UDR 0, 32.8%, sound**. This is the
    claim-level cue analogue of the class/property corpora: the cue definition is
    a premise, not a 0-cell. The term-basis *projection* flag remains
    `derives_claims=false`; the **cue-definition graph** derives 20 claims. The
    Undivided still has 0 cue chains (its cues are namings). Test:
    `the_cue_definition_corpus_has_a_quarter_core`. Falsifier: a cue chain is
    reported without the `X is Y` premise, or a conclusion is cut when its
    sentence carries another claim.

117. **A 111-chain combined closed corpus is a 41.9% core.**
    `crates/rheo-read/tests/gold/claim-combined.md` concatenates the class (66),
    property (25), and cue (20) corpora. Measured: **265 admitted, 111 chains (86
    class + 25 property), 151 roots, 114 entailed, 111 removed, UDR 0, 41.9%,
    sound**. This is the combined closed spec: all three forms in one corpus,
    111 chains. The Undivided is unchanged **18/2,533**; the natural Wikipedia
    page fires 2 chains. Test: `the_combined_closed_corpus_has_a_quarter_core`.
    Falsifier: a chain is reported without its premise, or a conclusion is cut
    when its sentence carries another claim.

118. **A 20-example natural page yields 0 chains.**
    `intellspot.com/deductive-reasoning-examples/` (20 examples, 21,031 chars):
    **115 admitted, 0 class/property/negative chains, sound**. The examples are
    premise/conclusion labels (`Premise 1:`, `Conclusion:`), if/then rules, and
    term-mismatched (`A robin is a type of bird`, not `a robin is a bird`), so no
    clean `A is B`/`B is C`/`A is C` or `B has P` triple. This is the
    natural-corpus boundary: lesson prose states premises, not the closure. The
    authored closed specs are the chain-bearing corpora: class **66/146 =
    45.2%**, property **25/56 = 44.6%**, cue **20/61 = 32.8%**, combined
    **111/265 = 41.9%**. Falsifier: a clean triple in the page is missed.

119. **The definitional closure is a read-only projection with witnesses.**
    A design review (`docs/brainstorming/2026-12-04-closure.md`,
    Carmack/Hiley/Data) decided the closure is a **definitional** projection,
    not a class proof: counts are not proof, so each derived link carries its
    two-premise middle; `roots` was renamed `top`; a class term is bounded at 8
    words. `class_closure` reports `direct`, `derived`, `covered`, `top`, and
    `pairs`. Fixture: 3 direct -> **3 derived** (`alpha -> gamma via beta`,
    `alpha -> delta via gamma`, `beta -> delta via gamma`), covered 6, top 1,
    sound. Combined corpus: direct 207, **derived 26**, covered 233, top 90, 26
    clean pairs (`bats -> animal via mammal`). The Undivided: direct 66,
    **derived 0**, covered 66, top 64 — its 66 class definitions are a flat
    list, not an order; the initial 1 derived pair was a long OCR artifact,
    removed by the term bound. The closure is read-only: no new claim rows, no
    cut, the stated core/render unchanged. Test:
    `the_closure_derives_unstated_class_links`. Falsifier: a derived pair with no
    middle, a long OCR term as a distinction, or a closure that changes the
    stated entailments/render.

120. **The closure answers a class question; a class term prefers its noun lemma.**
    `closure_answer(report, wordnet, subject, object)` answers a
    class-membership question: a stated link is `subject -> object (stated)`; a
    derived link is `subject -> middle; middle -> object`; an absent link is
    `None` (a refusal). Fixture: `alpha -> delta` gives `alpha -> gamma via
    beta; gamma -> delta`. Combined corpus: `rose -> organism` gives `rose ->
    plant (stated); plant -> organism`. The Undivided closure has **0 derived**;
    an absent query returns `None`. `WordNet::noun_lemma` prefers a noun lemma
    over a verb exception (`rose` is a flower, not the past of `rise`), so
    singular and plural agree; the class chain rules use it. Tests:
    `closure_answers_a_class_question_with_a_two_premise_proof`,
    `closure_answers_the_combined_corpus_and_refuses_absence`,
    `the_undivided_closure_derives_nothing`. Falsifier: a derived answer without
    a middle, a stated link reported as derived, or a class term normalized to a
    verb exception.

121. **The transitive reduction measures the smallest distinctions.**
    `class_closure` now reports `reduction` (the minimal direct edges whose
    closure equals the full closure) and `redundant` (stated direct edges implied
    by a path), with `redundant_pairs`. Fixture (`alpha->beta`, `beta->gamma`,
    `gamma->delta`, `alpha->gamma`): direct 4, derived 2, **reduction 3,
    redundant 1** (`alpha -> gamma via beta`), sound. The class corpus is
    **reduction 80 / redundant 66** (45.2% of the direct edges are implied by a
    path); the combined is **121 / 86** (41.5%); the Undivided is **66 / 0**
    (flat definitions). A `transitive-reduction` sentence cut was attempted; it
    adds no cut beyond the chain (the chain already composes the admitted
    definitions), so it was reverted; the reduction is a read-only measure. The
    dream's >60% is **not confirmed** on these corpora. Test:
    `the_reduction_measures_the_smallest_distinctions`. Falsifier: a redundant
    premise that is not a chain conclusion (which would add a cut), or a
    reduction that changes the closure.

122. **A deeper hierarchy proves the reduction cut; the core roots equal the reduction.**
    The 4-level fixture `alpha->beta->gamma->delta->epsilon` + `alpha->epsilon`
    has no 2-step bridge for the shortcut; the `transitive-reduction` cut removes
    `Alpha is an epsilon` via the 4-step path: **1 removed, roots 4 = reduction
    4**, sound. The class corpus is **146 admitted, 66 entailed, roots 80 =
    reduction 80**, redundant 66, removed 66, sound: the core is exactly the
    smallest distinctions. The combined is 265 admitted / 111 entailed / roots
    154 (121 reduction + 33 non-definition claims) / redundant 86, sound. The
    2-level class/combined redundancies are a second proof (the chain cuts them);
    the 4-level is the new consumer. `entailed_count` is the **unique** entailed
    claims; the small chain gate is 5 chains / 5 entailed (the old 6th was an
    identity duplicate). Tests: `the_reduction_cuts_a_deeper_redundant_premise`,
    `the_claim_chain_corpus_entails_each_admitted_chain`. Falsifier: the cut
    changes the closure or the render is unsound.

123. **The adapters import the engine wrappers.**
    The forwarding-wrapper scan found `reader_seq::{closes_char, flat, fence}`,
    `code_prose::flat`, and `code_ts::fence` as single-call wrappers around
    `rheo_reason::adapter`. They now import `rheo_reason::adapter::{closes_char,
    flatten as flat, fence}` and the wrappers are removed: **4 insertions / 21
    deletions (net -17 lines)**. The `one_adapter_wrapper` test is red before,
    green after. The scanned public crates' single-call bodies were API seams,
    trait impls, or feature gates (`init_log` is a cfg seam); the engine's
    adapters had the real forwarding wrappers. This is a real multi-line cut but
    not a 25-50% feature rewrite; that still needs a product with a genuinely
    redundant feature. Falsifier: a wrapper returns, or the adapter reaches past
    the thin API.

124. **A dense five-level hierarchy reduces by two-thirds.**
    `crates/rheo-read/tests/gold/claim-dense.md` has 15 direct definitions (5
    base edges + 10 shortcuts). Measured: **reduction 5, redundant 10 (66.7%),
    10 removed, roots 6, sound**; the chain cuts the 2-step shortcuts and the
    `transitive-reduction` cuts the longer ones (10 reduction edges). The core is
    the 5 base distinctions. This **demonstrates** the >60% reduction on an
    overcomplex closed hierarchy; it does **not** measure the prevalence on real
    projects (canonical crates 0%; class 45.2%; Undivided 0%). The 25-50% **code**
    cut still needs a product target. Test:
    `a_dense_hierarchy_reduces_by_two_thirds`. Falsifier: the reduction changes
    the closure or the render is unsound.

125. **A logic worksheet's invalid examples are not factual premises.**
    The WPI worksheet's reduction has 4 pairs: `fido -> mammal via dog`, `penguin
    -> animal via bird`, `poodle -> animal via mammal` (valid), and **`poodle ->
    dog via beagle`** (invalid): the `poodle -> beagle` premise is the conclusion
    of the worksheet's **invalid** Example 18. The reduction treats every stated
    claim as a premise; the "Invalid example" label is meta-discourse, not a
    claim. The `poodle -> dog` cut is **unsound** without an assertion context;
    the read-only count (4/22 = 18%) is not a factual core. The closed factual
    corpora (class 80/66, dense 5/10) are the sound reduction sources; the
    natural worksheet is pedagogical. This is the **quoted-speech analogue**
    (rule 51): an example is attributed, not asserted. **Next law:** an
    example/section context (heading or quote) marks the following claims as
    examples, not factual premises. Falsifier: a reduction cut uses an invalid
    example's conclusion as a premise.

126. **A pedagogical example paragraph is a candidate context.**
    A paragraph whose **first sentence** is an example heading (`Example N`,
    `Invalid example`, `Valid example`, `For example:` with a colon) marks its
    claims as **candidate**, not factual premises. Fixture: the invalid
    poodle/beagle example is candidate; the `poodle -> dog` reduction is gone;
    the factual cats chain fires; sound. The **Wikipedia Syllogism** page's "For
    example" paragraph: its **2 kind chains drop to 0** (admitted 135, entailed
    1); the C7.90 "2 natural chains" was an **example**, not a factual chain. The
    **WPI PDF** labels are not paragraph-initial, so its `poodle -> dog via
    beagle` remains a **named layout limitation**. The class/dense corpora are
    unchanged (146/66/80; 16/10/5). Test:
    `an_example_paragraph_is_not_a_factual_premise`. Falsifier: an example claim
    is admitted as a premise, or a factual paragraph is excluded.

127. **One order, two projections: the recent laws have code projections.**
    The whitepaper's shared-IR section states the code projection of each recent
    prose law: definition -> contract; chain/closure -> contract composition;
    transitive reduction -> a wrapper or duplicate operation; cue definition ->
    `type`/`use ... as` naming (0-cell); assertion context -> a doc-comment
    fenced example or test fixture (shown, not the contract); closure answer -> a
    contract question from the callees' contracts. The adapter is a lexer, block
    splitter, and statement table; the mechanism lives in the engine. A **paired
    fixture** is the proof (rule 20): a prose sentence and its adapter body are
    the same operation iff `Body::key()` / `Spec` is equal. A second code
    optimizer is not the design. Next: a paired fixture for the example-context
    law; the C7.101 wrapper cut is the first code reduction. Falsifier: a code
    projection needs a second law, or a paired fixture's `Spec` differs.

128. **A doc-comment example is not the contract.**
    The code projection of C7.104. A Rust function with a `/// # Examples`
    fenced block explains exactly as the bare function; the example is **shown**,
    not the contract. The paired fixture `a_doc_example_is_not_the_contract`
    (disjoint `crates/rheo-rust/tests/one_order_example.rs`) asserts the equality.
    This is the one-order proof: the prose example is a candidate; the code doc
    example is not the contract. Falsifier: a doc example changes the
    explanation/contract, or the bare and doc-example explanations differ.

129. **A dense wrapper chain is the code transitive reduction; the engine lacks the scan.**
    A closed Rust crate `dense-code` has a 7-function private wrapper chain
    `total -> f0 -> f1 -> f2 -> f3 -> f4 -> f5` (35 lines, test green). The
    engine's `simplify` says **already canonical**; `audit --dead-code` reports
    **0 unreferenced** (the wrappers are referenced). The **call-chain
    transitive reduction** is the missing law. A manual cut (replace `total`
    with the identity, delete `f0..f5`) is **11 lines, net -24 (68.6%)**, test
    green. The code capability is 68.6% on the overcomplex fixture; the real
    canonical crates are 0. The one-order table maps the transitive reduction to
    a wrapper; the code projection is the **call-chain scan**, which the engine
    lacks. **Next law:** a call-chain reduction scan: a private wrapper whose
    callers reach the callee via a chain; inline the core; the test is the
    oracle. Falsifier: the cut changes behavior without the test, or the scan
    misses a wrapper.

130. **The call-chain transitive reduction is an engine law.**
    `code_source::{forwarder, identity, reduce_forwarders}` reads a private
    free function whose whole body forwards its own parameters to another
    local function (a **forwarder**) or returns its sole parameter (an
    **identity**), then removes the definitions and substitutes every code
    call. The dense fixture `total -> f0 -> ... -> f5 -> x` is reduced **35 ->
    11 lines (68.6%)** by `simplify <file> and overwrite`, the crate test green;
    the manual C7.107 cut is now the engine's own output. Guards: a public fn, a
    method, a statement body (`f(x);`), a reordered argument list, a doc
    block/attribute, or a forwarder used as a value is refused. `simplify`
    preview names each removed wrapper; a named-function request keeps its
    target. Dogfood: `crates/rheo-host/src/query.rs` is already canonical;
    `code_source.rs`/`ops.rs` propose only the existing line laws, no false
    wrapper. Tests: `crates/rheo-reason/tests/forwarder.rs` (11). Falsifier: the
    cut changes behavior without the test, or the scan misses a wrapper.

131. **A single-use helper is a distinction, not a redundancy.**
    A read-only survey of 253 source files found **117 candidate** private
    single-use one-expression helpers (registry `semver` 1; the regex call
    count is a candidate generator, and `rust-analyzer` references are the
    measurement oracle). The top are lexical predicates: `common_capital` (195
    lines of `matches!`), `term_stopword` (133), `is_intransitive` (46),
    `is_boundary` (46), `expression_shaped` (40), `is_prose_word` (40),
    `stats_for` (34), `is_pronoun` (32). Inlining `is_pronoun(word)` into its one
    call site replaces a name with a 32-line table; the code is longer and less
    legible. The call count is not the criterion; **the body's semantic
    content** is. The forwarder/identity law is the exact boundary: its body
    names nothing new. A single-use helper that states a predicate is kept; the
    shipped law stays parser-only. A method alias (`self.callee(...)`) needs the
    receiver's type; the parser-only law refuses it (an LSP-validated reference
    count is the oracle). Falsifier: a single-use pure alias is not elided, or a
    named predicate is inlined and the result is less legible.

132. **The code core's mechanism is the operation it composes, not its first loop.**
    **Landed (2026-12-04):** `mechanism_summary` returns `composes `a`, `b`, …`
    when a body has two or more distinct bare calls and no declared
    fold/map/argmin/first/guard. The dogfood
    `receipt --assess crates/rheo-reason/src/code_source.rs:reduce_forwarders --core`
    reports `composes `library_function_names`, `forwarder`, `identity`,
    `resolve`, `only_called`, `item_range`, `substitute_calls`, `tidy`` (was
    `sets reduced over &names`). `ops.rs` is **94.1%** (204,388 -> 11,965
    chars) with **21** composition summaries; a pure accumulator keeps `sets`,
    a value chain keeps `a value chain`, and receiver/path/macro calls
    (`x.insert`, `Type::new`, `matches!`, `"#[cfg(test)]"`) are not composed
    operations. A loop
    variable is never the mechanism. Falsifier: a core mechanism names a local
    variable/loop rather than the composed operations, or a receiver/path call
    is listed as a composed operation.

133. **An integer literal on the left of a name is the same addition in the key.**
    The paired table's last gap was `sign + 2` vs `2 + sign`. `Body::clear_spelling`
    now normalizes an integer literal added on the left of a bare name to the
    name-plus-literal form **in the key only**; the emitted body keeps the source
    order, so `round_trip` is unchanged. A float literal, a string, a call, or a
    longer expression is not reordered: a general commutative law is unsound.
    The positive and the float/call negatives are
    `an_integer_literal_added_to_a_name_is_one_key`; `paired_spec` is **11
    equal, 0 named gaps**. Falsifier: a float or call is reordered, or the
    emitted body changes.

134. **A plain sum, product, or count fold is a reduce in the key.**
    The paired table's `accumulator_sum` row is a real `for`-loop sum: the code
    reads `Fold { method: "sum", init: "0" }`, the prose reads `Reduce { Sum }`.
    `Body::clear_spelling` canonicalizes a plain sum/product/count fold (no `acc`,
    no `tail`, no `prefix`) to the reduce in the **key only**; the emitted body
    keeps the loop. The operation identity is the reduce too, not only the key:
    `tmpagent` fold 56 + reduce 40 -> **reduce 96**; a tailed or prefixed fold
    stays `fold`. The table is **12 equal, 0 named gaps**; the positive and the tail negative are
    `a_plain_sum_fold_is_a_reduce_in_the_key` (positive, tail/prefix, count).
    Falsifier: a tailed or prefixed fold is
    merged with a plain reduce, or the emitted body changes.

135. **A guarded accumulation is a filtered reduce.**
    `parse_clause` reads the `, when C,` guard; the `fold` effect carries it in
    `binders`; `fold_body` builds a `Reduce` with `Filter::Expr(C, Some(pattern))`
    and the exact integer identity (`0usize` -> `0`). The same `exact_integer`
    helper feeds the `Fold` key/operation. The real
    `tmpagent/app-dogfood/src/stats.rs:5 pending_count` and a guarded sum are
    one operation in prose and code; the paired table is **15 equal, 0 named
    gaps**. A guarded **mapped** sum is refused by name; a mapped sum
    (`LoopThen` vs `Reduce{Map}`) is the next slice. Falsifier: a guard is
    dropped, a float/multi-accumulator is admitted, or the emitted loop changes.

136. **A mapped accumulation is a map followed by a reduce.**
    A bare `LoopThen { sum/product, tail == seed, value != pattern }` is
    `Reduce { Sum/Product, Transform { map: Some((pattern, value)) } }` in the
    key/operation; the emitted loop is unchanged. The real `total_cents`
    (`items -> item.cents`) row is one operation; the paired table is **16
    equal, 0 named gaps**. A continuation (steps or a transformed tail) stays a
    loop. Falsifier: a mapped accumulation is called a loop, or a continuation
    is folded into a reduce.

137. **The duplicate quotient is per artifact, typed by owner and return.**
    `op_coverage` groups by `(Body::key, declared return, enclosing owner)` and
    reports `R_dist = 1 - keys/operations` and `R_surf`. The quotient is **per
    artifact**: the `tmpagent` **collection** is 127/40, 68.50%/67.55%, but its
    `--dups` are mostly **58 copies of the same `lsp-client-*` app**, not one
    artifact's overcomplexity. `rheo-reason` is 9/9, 0.00%/0.00% (the type-blind
    44.44% falsely merged five `new` constructors of different types). The real
    per-artifact duplicate is `tmpagent/ledger`: `credits`/`positive_total`,
    **4/3, 25.00%/23.76%**; the dead `credits` is cut, the crate tests 2+1 green,
    and the quotient is **3/3, 0.00%/0.00%**. The second is `tmpagent/invoice`:
    `total_amount`/`total`, **4/3, 25.00%/24.18%**; the dead `total_amount` is
    cut, the crate tests 4+1 green, and the quotient is **3/3, 0.00%/0.00%**.
    These probes are authored. **The real Denominator B is measured:** `dzog3d`
    is **1982 accepted, 6 operations (0.30%), 6/6 keys, R_dist 0.00%**, `loop`
    544, `quote` 678. With `rheo-reason` 0.00%, canonical crates 0%, `dzoglang2d`
    ~6%, and the Undivided 0.71%, the D7 falsifier (>=5 real corpora below 25%)
    is **met: the >60% lossless prevalence is falsified**. The 68.6% fixture and
    the 68.5% collection are authored overcomplexity/copies. The next step is the
    **super-compiler** (behavioral re-synthesis from the spec), not another
    compaction. Falsifier: a collection's copies are called one artifact's 60%,
    a type-blind key merges two owners, or a duplicate cut changes behavior
    without its test.

138. **A shared branch is one proof graph with a base, not a second body.**
    `OverlayProofs` (`overlay.rs`) was a near-identical copy of `ProofGraph`
    (`proof.rs`): the same nodes/roots, `add_fact`/`add_rule`/`render_into`/
    `normalize_tiers`/`verify`, with a virtual offset. `ProofGraph` now carries a
    `base` (0 for the main graph); the branch is `ProofGraph::with_base(offset)`.
    Measured: **-203 net lines** (overlay -337, proof +180); the one-definition
    gate `one_proof_graph` is red before (add_fact 2, add_rule 2, render_into 2,
    OverlayProofs 1) and green after (1/1/1/0); `rheo-reason` **650 tests**;
    clippy 0. Semantic note: the old overlay dropped equal-tier alternate
    derivations; the unified `add_rule` keeps them as the base does; the
    `branch_random` differential oracle is green. This is the engine's own real
    duplicate cut (the Gödel-Machine dogfood). Falsifier: a second
    `OverlayProofs` returns, or an equal-tier branch loses a derivation without a
    test.

139. **The super-compiler is a 4-tuple, and a weak oracle refuses.**
    The honest target is (1) an algorithmic resource reduction (strict Pareto on
    passes/comparisons/allocs/space + a measured workload at N=10,000), (2)
    one-order IR identity (`Body::key(before) == Body::key(after)`), (3) a **live
    mutant-kill oracle** (100% of seeded behavioral mutants die, else
    `UnknownWeakOracle`), and (4) an honest corpus denominator. `dzog3d`'s basic
    tests are **vacuous**: `mean_iou`'s only test passes a constant stub;
    `clear_at`/`field_chart_order` have 0 tests. The `mean_side -> Average` is a
    **canonical read** (the same `sum/len`; `check` exact), not a code rewrite.
    The first real law is the engine IR **`SortThenFirst -> Body::ArgMin`** on the
    live `choose_action`/`first` dogfood, with `dzog3d::mean_iou` as the shadow
    oracle. The 544 `dzog3d` loops are a **loser** (0.30% -> ~1.5%, zero
    rewrites); the census excludes `archive` (40 loops; 1982 -> 1865 accepted).
    Falsifier: a rewrite is accepted with a surviving mutant, `Body::key`
    changes, or a collection's order is observed after `.first()`.

140. **An algorithmic reduction is a differential oracle, not a line count.**
    The first real, non-authored reduction is `dzog3d::rheo-metrics::mean_iou`:
    one intersection/union histogram, `O(classes * n) -> O(n + classes)`, the
    exact class-order sum (bit-identical), **6.6x at N=10,000, classes=8**. The
    existing test passed a constant stub; the gate is a differential grid over
    every mask pair up to length 3, classes `0..=4`, and out-of-range labels,
    with **2/2 seeded mutants killed**. A line law's rewrite is **re-read**
    before it is kept: the optimizer's `SortThenFirst -> min_by_key` on
    `choose_action` is behavior-preserving (the covering test is green) but the
    rewritten body does not explain and project, so `simplify` refuses it
    (`the law's body does not read back`); `first` still reads back and is
    proposed. The reference-return ArgMin form is still not a mechanism the
    reader names (only `.copied()` and a simple param are), but the gate is the
    read-back, not the spelling: an unreadable body is refused, never shipped.
    Falsifier: a constant-stub test gates a rewrite, a named mutant survives the
    grid, or a rewrite the engine cannot re-read is kept.

141. **A live self-rewrite is the full loop: propose, read back, apply, test,
    check.** The engine's own `simplify:first` proposed `sort_by_key` + `first`
    -> `min_by_key`; the read-back gate accepted it, the covering test
    `first_keeps_equal_page_events_in_source_order` is green (two events on page
    1 keep source order), and `check:first` is exact. The move is `n log n -> n`
    comparisons. The law removed the only mutation and left `mut events`; a
    rewrite must drop a now-unused `mut` too (the read-back is not a compiler;
    clippy is the separate gate). The 4-tuple identity is the refinement
    certificate's `ArgMin` key, not the raw sequence `Body::key`. Falsifier: a
    self-rewrite with no covering test, a `check` that refuses, or a rewrite that
    leaves a compile warning.

142. **A chain is the whole body, or it is a clause.** `argmin_body` matched
    `.iter().min_by_key(...)` anywhere in the flat body and called the statement
    prefix its collection, so `choose_action` read as a garbage sentence and
    `check` refused. The inverse now requires the chain to be the whole body (no
    `;`, `{`, or `}` in the collection or key); a mid-body `min_by_key` is a
    quoted clause for the sequence reader. With it, `simplify
    repair.rs:choose_action and overwrite` applies (**1 rewritten, 0 refused**),
    `check` is exact, and the covering `chooses_the_shortest_import_fix` is
    green. The predicted "reference-return ArgMin reader" was not the cause; the
    substring match was. The law left `mut candidates`, dropped. Falsifier: a
    mid-body chain is read as the whole body, or a whole-body chain is refused.

143. **The project report is `report <dir>`, an `ask` prompt, not a
    compaction verb.** `ask -p "report ./"` auto-discovers `README.md` and the
    whitepaper (root or `docs/`) and prints the operation basis and the
    duplicate groups; a code root (`./crates`) finds the guide at the nearest
    manifest or `.git`. `optimize ./` keeps the per-file simplify. There is no
    `rheo project` subcommand. **Renamed 2026-12-05:** the report was spelled
    `condense <dir>`, which reads as work and collides with the code verb;
    `report` is the read-only inventory, `optimize`/`compact` is the work, and
    `condense <dir>` refuses with both remedies. Measured (then invoked as
    `condense ./`): `./crates` **4367 accepted, 30 operations, 30 distinct, no
    duplicates**; `./` 5284/155/70 with the local `tmpagent` copies. Falsifier:
    a new top-level verb for a project report, a report that writes, or a guide
    that must be named by hand.

144. **A per-class rescan is one histogram; the engine derives it.**
    `rescan_to_histogram` recognizes the `mean_iou` shape — `sum = 0.0`,
    `used = 0`, `for class in 0..classes`, two `a.iter().zip(b.iter())` scans
    filtered by `== class && == class` / `== class || == class`, and the
    `intersection as f64 / union as f64` mean — and rewrites it to one pass over
    an intersection/union histogram. The guard refuses a different predicate,
    collection, or accumulator. The output is the C7.129 histogram; the dzog3d
    differential grid proves that histogram bit-identical (2/2 mutants).
    End-to-end: `simplify` on the old fixture **1 rewritten, 0 refused**, the
    independent grid green, `check` exact. This is the first **algorithmic**
    reduction the engine derives, not one an author supplied. Falsifier: a
    near-miss predicate is rewritten, or a derived histogram disagrees with the
    grid.

145. **A run of sums is one pass; the engine derives it.** `fused_sums` reads
    consecutive `let x: f64 = pairs.iter().map(|(f, r)| expr).sum();` lines over
    the same collection as one loop with one accumulator per sum. Each
    accumulator sees the elements in source order, so every value is
    bit-identical; six passes become one. The guard: same collection, `f64` and
    `sum()`, consistent tuple field names, and a pure deref/arithmetic
    expression (only `.abs()` as a method, no arbitrary call). Real site:
    `dzog3d/.../combined_gate.rs:main` (preview, 1 rewrite). End-to-end fixture:
    `simplify` **1 rewritten, 0 refused**, the independent one-loop reference
    green, `check` exact. Falsifier: a sum over a different collection or with a
    side-effecting method is fused, or an accumulator disagrees.

146. **One verb; a naked transformation is the local project.** `ask -p
    "simplify"` is `simplify .` when the working directory holds a manifest or a
    code file; `ask -p "report"` is the project inventory for `.`. The proposal
    is a **unified diff** (`--- a/path`, `+++ b/path`, `@@ -n,c +n,c @@`) and is
    read-only; `--write`, `--yes`, `-y`, `and overwrite`, and `and save` apply.
    A service uses its attached files instead. Falsifier: a preview writes, a
    naked verb falls to the document reader, or a diff is not a unified diff.

147. **The project crawl is the guide, the entry points, then src; never a
    third party.** `crawl` reads `README.md` and the whitepaper, the root
    prose, then each member's guide, entry stems (`main`, `lib`, `index`, `app`,
    `__init__`, `mod`, `server`, `cli`), and the rest of its source. A member is
    a directory with a manifest: Cargo `[workspace] members`, npm `workspaces`,
    a flat `crates/`/`packages/`/`apps/`/`modules/` monorepo, or the package
    root. `node_modules`, `vendor`, `third_party`, `build`, `dist`, `out`,
    `target`, `tests`, `examples`, and `benches` are skipped: a vendored library
    may be read for an interface, never rewritten. Measured: `rheo ./` **26
    members / 27 entry points / 218 files**; `dzog3d` **14/15/136**. Falsifier: a
    vendored file is proposed, or the first files are not the guide and an entry
    point.

148. **An attached code document is previewed by its adapter; only a named
    workspace file is written.** `rheo-serve` preserves the upload extension and
    writes a per-language scratch manifest (Cargo, `package.json`,
    `pyproject.toml`) so `preview_file` can read it; the answer is a unified
    diff, read-only. A code file named in the prompt is a workspace file:
    `optimize_file` runs only with `--write`/`--yes`. Test:
    `an_uploaded_code_document_is_a_read_only_diff`. Falsifier: an upload is
    written back, or a code document is compacted as prose.

149. **The project proof is the guide's code anchors against the basis.**
    `condense <dir>` extracts code-shaped backticked anchors (a qualified name,
    a call, or snake_case; not a prose word, a type, a number, or a hash),
    matches them to every body, and reports both sides of the frontier: the
    guide's operation-shaped names with no body, and the operation basis with no
    guide name. The match is a **class** check, not only a name: an anchor that
    reaches an operation body is a checked law; one that reaches a
    quoted/sequence/control body is a **two-citation finding** (guide
    path:line, body file:name/class); one that reaches no body is a missing
    law. Measured: `rheo ./` **212 anchors, 0 checked operations, 74
    named-non-operations, 80 declared-with-no-body**, 24 of 30 operations
    undeclared; `dzog3d` **44/0/6/26**, 4 of 5. The findings are partitioned by
    the reader's class — `rheo` **sequence 27, loop 18, quote 17, control 6,
    restate 6** — and the largest class names the next reader law. The guide
    names functions the reader quotes or classifies; the next law is to read the
    sequence as a composition of operations or map the claims to the operation
    contracts. Falsifier: a prose word in backticks is a declared operation, a
    named non-operation is called a checked law, or an undeclared operation is
    called a proof.

150. **A sequence is a composition, not a distinction.** A guide-named
    non-operation is read through its body's composed prose into the one `Spec`;
    its operation clauses are the distinctions and the sequence is their
    derivation. Measured: `rheo ./` **14 derived compositions, 89 operation
    clauses**, 6 single, 37 glue (300 clauses), 17 unprojectable (16
    quote/empty, 1 slice); `dzog3d` **2 derived, 46 clauses**, 1 single, 1 glue,
    2 unprojectable. The guide's named functions are compositions of the
    operation basis, not new distinctions. Falsifier: a glue procedure is called
    a derived law, or an operation clause is counted from a quote.

151. **A glue procedure is a state contract; a claim must state one.** A
    guide-named sequence with no operation clause is read as its state `Spec`
    (`retif`/`bind`/`match_value`/`stmt`). The claim is the code's first doc
    sentence, then the guide line; it is a **law** only when it is itself a
    state contract (two or more effects) and equals the body, a **finding** only
    when both are state contracts and differ, and otherwise a **named gap**
    (claim does not project, or claim is a description). Measured: `rheo ./`
    **0 laws, 0 findings, 37 gaps (21 no projection, 16 description)**;
    `dzog3d` **0/0/1**. The body states are read (`add_constant_synonym`:
    retif/bind/retif; `orb_plan`: bind/bind/stmt); the claim grammar is the next
    law. Falsifier: a one-effect description is called a finding, or a glue
    state is called an operation.

152. **A silent doc is not a gap when the body states the contract.** A glue
    procedure's body guard is the state contract; `condense` reports it as a
    **body law** when the doc/guide has no state claim, and a **body gap** only
    when the body has no guard. Measured: `rheo ./` **0 claim laws, 1 claim
    finding, 19 body laws, 17 body gaps** (`no claim; body has no guard` 17);
    `dzog3d` **0/0/0/1**. The condition key normalizes `is_none()`/`has no`/
    `no`/`or`/`and`; a domain function (`is_ident`) is not a spelling, so the one
    claim finding stays a named semantic gap. Falsifier: a body with no guard is
    called a law, or a body law is counted as a claim law.

153. **The project ledger joins the guide citation and the body law.**
    `condense <dir>` prints one row per guide anchor: the guide path:line, the
    body file:name, the status (claim law/finding, body law/gap), and the
    claim/guard. The guide claim is the **paragraph** around the anchor; a table
    row, heading, or fence is not a claim. Measured: `rheo ./` **19 body laws,
    17 body gaps, 1 claim finding, 0 claim laws**; the guide is silent on the
    procedures, so the body is the contract. Falsifier: a ledger row has one
    citation, or a table row is called a guide claim.

154. **A rewrite is a value law, not a paired row.** The paired table proves a
    prose sentence and a code body are the same operation; a rewrite preserves
    the value, not the body spelling. The histogram and multi-sum are **named
    differential gaps**: their one-order proof is the differential grid
    (C7.129/C7.135) and the bit-identical fixture (C7.136), not a `Body::key`.
    The body-state row is a real pair: `returns V when C` and
    `if C { return V; }` share the guard after the body `retif` is
    canonicalized to `guard`; the condition key (`x.is_empty()` = `x is empty`)
    is the engine's `state_guards`. Measured: paired **16/0**, state **1/0**,
    rewrite gaps **2**. Falsifier: a rewrite is called a prose/code pair, or a
    state pair without the guard key.

155. **A body with no guard still has a post-state.** A glue procedure whose
    body has binds but no guard is a **post-state law**: the binds are the state
    it builds. `condense` reports it with the bind list and the body citation; a
    body with neither a guard nor a bind is a body gap. The 17 body gaps split
    into **13 post-state laws** and **4 body gaps** on `rheo`; `dzog3d` 1
    post-state, 0 gaps. Falsifier: a value dispatch is called a post-state, or a
    bind is called an operation.

156. **A quote is a named refusal; an empty body is a no-op law.** The
    unprojectable glue splits by cause: a quote is the reader's fallback (a
    named refusal, not an operation); an empty body is a no-op law (it does
    nothing); a read/slice/explain/project failure is `unread`. Measured:
    `rheo ./` **16 quote, 0 no-op, 1 unread, 0 gap**; `dzog3d` 2 quote. A
    quote is never counted as an operation, and a no-op is not a quote.
    Falsifier: a quote is called an operation, or an empty body is called a
    quote.

157. **A run of counts is one pass; the engine derives it.** `two_pass_counts`
    folds adjacent `let n = coll.iter().filter(|x| p).count();` runs over the
    same collection into one loop with one counter per count. Each counter
    increments in source order, so every count is identical, and the collection
    is traversed once instead of once per count. The guard refuses a different
    collection/param, a method-call predicate, and a duplicate name. Real site:
    `crates/rheo-read/src/review.rs:counts` (**3 passes -> 1**), covering test
    `counts(&rows)` green, `check` exact. Falsifier: a different collection or a
    side-effecting predicate is fused, or a count differs.

158. **A noun phrase is a skip, not a predicate.** A determiner-led sentence
    with no finite verb is a noun phrase (`A quiet plan`), not a claim. A finite
    verb is an auxiliary, a third-person/past form, or a base form after a
    plural/pronoun subject; a lone determiner subject makes no clause. The
    document reader records a named `Skip` ("noun phrase, not a clause"), never
    a `predicate` and never a contradiction. Falsifier: a noun phrase is a
    claim, or a real finite clause is skipped.

159. **One algebra, eight primitives; the key is the lowered term.**
    `core_ir.rs` defines `Atom`, `App`, `Let`, `Branch`, `Fold`, `Loop`,
    `Seq`, `Law`. Every `Body` lowers to it with an exhaustive match;
    `Body::key()` is the `CoreIR` key, not a `Debug` of the syntax enum. An op
    name is data in `App`, so a new idiom does not add a primitive. The span is
    provenance: `key()` ignores it. Measured: `paired_spec` **16/16** equal
    through `CoreIR`, `round_trip` **wrong == 0**, census partition unchanged
    (`rheo` 30/4435, `tmpagent` 125/878). Falsifier: a body bypasses the
    lowering, a ninth primitive appears, or a new `Body` variant silently
    merges two operations.

160. **A law is the guard and the return, in both projections.**
    `core_ir::laws_from_spec` lowers a `Spec` to its `Law`s: a
    `retif`/`if_value`, or a `guard`+`return`, is `Law { guard, body,
    modality: must }`; a predicate is `Law { body, modality: must }`. A prose
    claim matches a body only when every law it states is a law the body
    states: the guard alone is not the contract. `condense` reports a mismatch
    as a two-citation finding (`guide:line` vs `file:name`). Measured:
    `condense ./` stays **0 claim laws, 1 claim finding**, now with both
    citations; `returns None when x is empty` and a `retif` body share one
    key, and a wrong return value is a finding. Falsifier: a claim with the
    right guard and a wrong return is a law, or a finding cites one side.

161. **Two projections, one Complex and one pack.**
    `project_complex::ComplexProgram` lowers a prose claim (`claim_law`) and a
    code body (`body_law`) into one `.rhl` program. The contract rule
    `supported(?c,?b,?g,?v) :- claim_law(?c,?g,?v), body_law(?b,?g,?v)` proves
    the claim; the definitional rule `is_a(?x,?z) :- is_a(?x,?y), is_a(?y,?z)`
    proves the chain. Sorts `claim/body/condition/value/entity` keep the
    domains disjoint: an entity cannot enter `supported`. `condense`'s contract
    comparison **is** this pack, not a `BTreeSet`. Measured: the real
    `lib.rs:first` body and `returns None when x is empty` prove `supported`;
    `dog`/`mammal`/`animal` proves the chain; both cross-domain asks are
    `Unknown`; `condense ./` stays 0 claim laws / 1 finding. Falsifier: a
    cross-domain match needs a predicate outside the pack, or the claim's law
    set is not required in full.

162. **The LGG specializes back; a bare variable is a refusal.**
    `anti_unify::generalize` computes the Plotkin LGG over `CoreIR` with shared
    metavariables, and `apply(term, left/right)` returns each original. A term
    with no shared structure is refused, not returned as a variable. Measured:
    two real bodies (`returns the sum of values` and the mapped sum) generalize
    to `fold(lit:"0","source"("?0","?1"),"sum")` with **2 distinctions** and
    specialize back exactly; a sum and a quotient are refused. Falsifier: a
    specialization differs from its input, or an unrelated pair yields a
    variable.

163. **An AST lens is a syntax table; the sentence is a fallback.**
    `rheo_ts::code_ts::core_ir` reads
    `let acc = init; for (const x of xs) { acc = acc + e } return acc` as the
    engine's `Reduce`; the sentence reader still says `loop`. The lens handles
    `for_of` and `for_in ... of`, one assignment or augmented assignment, and
    refuses every other body by name. It also reads the build loop
    (`const out = []; for (const x of xs) { [if (c)] out.push(e) } return out`)
    as the engine's `Transform` (map and/or filter). Measured on the
    26-function TS sample: `subjects`, `unreadEntries`, and `totalScore` lift
    `loop -> operation` (11 -> 14 operations, 5 -> 2 loops), and each `CoreIR`
    key equals its prose key (`wrong == 0`). Falsifier: the lens admits a body
    the sentence would refuse with a different operation, or a non-accumulator
    body.

164. **The Rust AST lens is the same table as the TS one.**
    `rheo_rust::core_ast` reads `let mut sum = 0; for value in values { sum += value } sum`
    as the engine's `Reduce` and
    `let mut out = Vec::new(); for value in values { out.push(e) } out` as
    `Transform`, from `tree-sitter-rust`. The real `accumulator_sum` body pairs
    with `returns the sum of values`; the map is an authored real-shaped
    fixture (the repo's clean build loops are nested filter-maps or wrapped
    tails). A string build (`out.push_str`) refuses. Falsifier: a string build
    is read as a map, or the AST body differs from the prose body for the same
    operation. Measured on the real tree: `op_coverage --ast` is **4472
    accepted, 31 operations (0.69%)**, identical to the sentence path: the
    lens is a second projection, not a coverage lever, because the real
    non-operations are nested sequences/loops, not the simple shapes.

165. **A test binary loads its corpus once, and a missing book is a failure.**
    The 14 MB WordNet artifact and the Undivided book are OnceLocks per test
    binary; the 40 gold docs are parsed once for both corpus-wide tests;
    test_contract::check_many prepares the module tables and code mask once
    per file. A clean gate gets the book through corpora/text; under
    RHEO_REQUIRE_INPUTS=1 its absence is a failure, never a silent skip.
    Measured: compact_render **76.6s (without the five Undivided tests, which
    the worktree silently skipped) -> 62.2s with all 39**; test_contracts
    **41.3s -> 6.4s**; what_if 97s (worktree) -> **76.7s serial**;
    prose_compact 3.3 -> 2.3s. Falsifier: a test reloads the corpus per
    assertion, or the gate skips a corpus test while reporting green.

166. **An e-graph proof is replayed, not trusted.**
    `egraph.rs` hash-conses `CoreIR`, canonicalizes `App` arguments
    (congruence), fires `first(sort_by(xs,k)) = argmin(xs,k)` only under the
    stable-sort, pure-key, and order-unobserved obligations, and records each
    union. `verify` replays the proof against the nodes and shapes without
    re-running saturation; a tampered step fails. Measured: the real
    `candidates.sort_by_key` fixture and its `min_by_key` terms prove one law;
    a failed obligation leaves them distinct; a wrapped `map` carries the
    equality by congruence. Falsifier: a proof step verifies without its shape
    or obligation, or a failed guard still unions.

167. **An e-graph extraction is the Pareto minimum, not the first member.**
    Each e-class member carries a `ResourceProfile`; `extract` returns the
    Pareto-minimal realization (a dominated member never wins), with a
    deterministic profile-rank/id tie-break. `first(sort_by(xs,k))` composes to
    N log N / Linear; `argmin(xs,k)` is Linear / Const, so the extraction of
    the real `candidates.sort_by_key` class is the `argmin`. Measured: a
    worse-added realization never wins, a strictly better one does, and a
    tampered proof still fails. Falsifier: a dominated member is extracted, or
    the extraction depends on insertion order.

168. **A rewrite is live only when a seeded mutant dies.**
    `oracle.rs` runs a deterministic differential grid (every list of length
    0..=4 over three keys: 121 cases) and accepts a candidate only when it
    agrees with the reference `first(sort_by)` on every case. The argmin
    realization is `Live`; four seeded mutants (last tie, max, empty sentinel,
    reverse stable) each produce `UnknownWeakOracle`. A weak candidate that
    agrees on the grid is the oracle's named limit, not a proof. Falsifier: a
    seeded mutant survives the grid, or a candidate is accepted without a case
    comparison.

169. **A second axiom is identity-map elimination, and a rewrite carries its certificate.**
    `map(xs, x, x) = xs` fires under `pure_source`; the map's profile is one
    pass and the source's is none, so the extraction drops the no-op. A real
    map (`x + 1`) is not removed. `egraph::Certificate` records the proof
    steps, the live-oracle grid, and the extracted realization;
    `rust_source_laws` attaches it when the `sort_then_first` text law fires,
    and `simplify` prints `certificate: ...`. Measured: the no-op map is
    removed, a real map is kept, and the certificate is
    `proof>=1, oracle=121, realization=argmin`. Falsifier: an identity map with
    a different value is removed, or a text rewrite is reported without its
    certificate.

170. **The all-targets panic is a positive fact, not a negation cycle.**
    A direct panic site is a fact; a caller's panic is proven only through a
    single known callee. A method, path, or unknown target is `multi_target`,
    and the rule `panics(?f) :- calls(?f,?g), panics(?g), !multi_target(?f)`
    refuses it. Measured: the real `checked`/`half` chain proves `panics(half)`
    in the same Knowledge as the prose `is_a` chain, and it equals
    `contract::check_in_file`'s `Satisfied`; a quiet leaf and a method target
    are `Unknown`. Falsifier: a caller with one quiet target is called
    panicking, or the `.rhl` answer differs from the contract fixpoint.

171. **A nested loop whose body is a guarded push is a nested clause.**
    `loop_then_tail` emits `for each outer [for each inner [then <guarded push>]]`
    for a body that is one nested `for` with a single `if [let] { out.push(v) }`;
    the parser nests the `loop` frames and the `CoreIR` keeps both loops. A
    multi-statement nested body keeps the old quote (its sentence is not yet
    exact). Measured: the real `exclusive::discover` explain→project→body has
    two `loop(` clauses; the workspace `round_trip` stays `wrong == 0` and
    within the `lossy` ratchet. Falsifier: a multi-statement nested body is
    nested (lossy), or the inner loop is still a `Store`.

172. **A filter_map is one Fold, not a filter and a map.**
    `Body::FilterMap { collection, param, value }` lowers to
    `CoreIR::Fold { step: "filter_map" }`; the key is distinct from a
    filter+map `Transform` (which calls `f` twice). The Rust writer emits
    `.iter().filter_map(|x| f(x)).collect::<Vec<_>>()`, TypeScript emits
    `flatMap`, and Python emits the walrus comprehension. Measured: the engine
    key renames the binder and differs from the filter+map pair. Falsifier: a
    filter+map pair shares the `filter_map` key, or the emitted body drops the
    `None` branch.

173. **The AST lens reads the nested filter-map; the census counts one.**
    `core_ast::build_filter_map` reads
    `let mut out = Vec::new(); for page in pages { for sentence in sentences(&page.text) { if let Some(g) = f(&sentence) { out.push(g); } } } out`
    as `Body::FilterMap` over
    `pages.flat_map(|page| sentences(&page.text))`. `op_coverage --ast` on the
    real tree is **32 operations (0.70%)** versus **31 (0.68%)**, loop
    **1112 -> 1111**: the one body is the real `exclusive::discover`. Falsifier:
    the lens admits a guarded push whose binder differs, or the prose pair is
    claimed without the `is present, mapping it to` cue.

174. **The prose filter_map cue pairs with the AST.**
    `project_sentence` reads
    `keeps each BINDER in COLLECTION when VALUE is present, mapping it to VALUE`
    as one `filter_map` effect; the original text is sliced (the lower copy is
    only for cue positions), so mixed-case code survives, and `body_from_spec`
    builds `Body::FilterMap`. Measured: the authored sentence and the real
    `exclusive::discover` AST share one key,
    `fold(-,$"reader::pages(text).flat_map(|page| reader::sentences(&page.text))","filter_map",?"_0",lit:"from_sentence(&_0)")`.
    Falsifier: the prose value is lowercased, or a filter+map pair is read as a
    filter_map.

175. **A cross-file call resolves against the pack's declared functions, not the file.**
    `ComplexProgram` registers each `add_function_facts` name and defers call
    resolution to `program()`: a bare callee in the declared set (or the same
    source) is one call; a method or unknown target is `multi_target` and
    refuses. Measured: the two-file `checked`/`half` chain proves
    `panics(half)` in one `Knowledge` while the single-file contract oracle
    refuses it; a quiet cross-file callee is `Unknown`; a method target stays
    `Unknown`. Falsifier: a cross-file callee is called `multi_target`, or a
    quiet callee propagates.

176. **A signed clause is a Law, and opposite signs contradict.**
    `CoreIR::signed_law` projects a quantifier (all/some/none/the), a modality
    (is/must/may/must-not/is-not), a polarity, and an interval into `Law`;
    `laws_from_spec` uses it for a predicate claim; a noun phrase is skipped
    before it. `ComplexProgram::add_signed_claim` emits
    `signed(claim, subject, predicate, polarity, modality)` and the rule
    `contradicts(?a,?b) :- signed(?a,?s,?p,"positive",?m),
    signed(?b,?s,?p,"negative",?m)`. Measured: All/Some/No and
    must-not/may/is-not are `Law` quantifier/modality; `prose_docs`,
    `prose_half`, and `consistency_gold` (0 false contradictions) stay green;
    two same-predicate opposite claims contradict, a different predicate does
    not. Falsifier: a noun phrase is a law, or a different predicate
    contradicts.

177. **A certificate proves the facts its site observed, not a constant.** The
    `sort_then_first` certificate carried four `Proved` rows regardless of the
    source. `refine::SortFacts` now carries `stable_sort`, `pure_key`,
    `one_later_use`, and `order_unobserved`, and each false fact is a
    `Refused(name)` row, so `accepted()` cannot fire. `optimize::sort_then_first`
    derives the four from the line it reads (`!line.contains("unstable")`,
    `pure_key(&key)`, the later-use count, and the order-sensitive chain) and
    passes them. Measured: the real `candidates.sort_by_key` + `first` still
    rewrites; `sort_unstable_by_key`, a call key, `take(1)`, `windows(2)`, and a
    second use all refuse; `refine` 6 tests. Falsifier: a certificate row is
    `Proved` while the site's fact is false, or a refused fact still rewrites.

178. **A subordinate-led sentence is a condition and a claim, not one.** A
    sentence led by `when/whenever/if/unless/while/whereas/because/although/
    though/since/after/before/until/once` splits at its first comma **outside**
    brackets and backticks: the leading clause is a `guard` effect
    (`relation: "when"`) and the matrix clause is the `predicate` claim, so
    `laws_from_spec` puts the condition in `Law.guard`. `render_prose` is the
    exact inverse; `spec::claim_effect` is the one accessor for the claim (a
    guard is not a claim), and the reader cites the matrix seam. A cue with no
    matrix clause is refused by name (`subordinate_clause`), never admitted as
    a fragment subject (`When x`). Measured on the Undivided Universe: **229
    guarded claims** of 5,060, **4** subordinate refusals; `compact_render`
    39/39, `prose_docs`, `prose_half`, `consistency_gold`, `consistency`, and
    the CLI `prose_claims`/`consistency`/`docs` green; the 40 gold docs keep
    their 5 subordinate sentences as scoped claims. Falsifier: a comma inside
    brackets splits, a guard is counted as a claim, or a guard is dropped so a
    conditional claim reads as unconditional.

179. **A document claim enters the pack with its condition.** `signed_claim`
    normalizes a `Spec` into `(bare subject, value, polarity, modality,
    condition)`: the leading article/quantifier is the quantifier, a negation
    left on the object (`is` + `not off`) moves to the polarity, and the guard
    is the `condition` (`unconditional` when absent). `add_signed_spec` mints
    the citation `source:line:order`; `claim_pack` in the reader projects a
    whole `Document`; `contradictions()` evaluates the pack once and returns
    each proven opposite pair. Measured on the Undivided Universe: **5060
    signed atoms, 229 guarded, 0 false pairs**; `The door is open.` + `The door
    is not open.` proves one pair; a conditional and an unconditional claim do
    not contradict. `prose_docs`, `prose_half`, `consistency_gold`,
    `consistency`, `compact_render` 39, `rheo-reason` 518, clippy 0. Falsifier:
    a conditional claim contradicts an unconditional one, a bare quantifier
    becomes an empty subject, or a negation stays on the value so an opposite
    pair is missed.

180. **A condition scopes the consistency fact.** The consistency reader
    splits a leading `When/If/While C, S` clause with the claim reader's own
    `spec::split_condition`, reads the matrix `S`, and carries `C` as the
    fact's `scope` (`condition <key>`); `same_scope` already refuses a pair of
    different or absent scopes, so a conditional and an unconditional claim
    never pair and a conditional sentence is no longer dropped whole. Measured
    with `check`: the Undivided Universe goes from **9,663 to 9,789 attested
    claims** with **10 to 10** inconsistencies (pre-existing, not from the
    split); the whitepaper **4,283 to 4,299** with **0**; the fixture pairs
    `When the tank is full, ...` with its opposite under the same condition
    and refuses it under a different one. The pack's looser normalizer (article
    stripped) is not imported as a pair source; the detector stays the
    authority. Falsifier: a conditional pairs with an unconditional claim, or
    the reader drops the matrix again.

181. **A leaf idiom is data, not an engine arm.** Ten `Body` variants (`Scan`,
    `LastSegment`, `PathTail`, `GuardedJoin`, `JsonPairs`, `EmptyDefault`,
    `Utf8Slice`, `WriteBackwards`, `QuotientRemainder`, `DigitCount`) collapsed
    into `Body::Leaf(Leaf { op: LeafOp, args: Vec<LeafArg> })`. `LeafOp::name`
    is the census/lowering name, `LeafArg::{Value, Place, Terms}` keeps a value,
    a written place, and a guarded join's pairs typed, and the lowering is one
    `App(name, args)`; each adapter matches `leaf.op` in an exhaustive table,
    so a new leaf idiom adds a row to every table the compiler names. The key
    shape is pinned to the old variants' output (`the_leaf_lowering_is_the_shape
    _the_variants_gave`), including `guarded_join`'s `seq(term(..))` and
    `write_backwards`'s `place(out)`. Measured: `rheo-reason` 92 suites,
    `rheo-rust` 36, `rheo-ts` 13, `rheo-py` 5, all green; round_trip
    **exact 4898, lossy 15, wrong 0**; `op_coverage` **31 operations, 4554
    accepted (0.68%)** — the operation count is unchanged, the denominator grew
    with the helper functions added since C7.173; clippy 0. The same work fixed
    `declares_unit` (a `->` inside a parameter type was read as the return) and
    the writer's value-tail arm, so `HEAD`'s pre-existing `wrong=1` is gone.
    Falsifier: a new leaf needs a new `Body` arm, or a leaf key differs from the
    variant it replaced.

182. **Impurity propagates; purity is the closed refusal.** The one pack
    derives `impure(f)` from a direct write (`=`/`+=`, `push`, `insert`,
    `remove`, `pop`, `sort_by`, ...), from `calls(f, g), impure(g)`, and from an
    unknown or method target (`multi_target`). Purity is the negation over the
    closed derived set: `pure(?f) :- function(?f), !impure(?f)` with
    `closed impure/1`. The direction is conservative: a false write match makes
    a function impure, never pure, and a call the reader cannot resolve refuses
    purity rather than assuming it. Measured: `pure_leaf`/`pure_half` are
    `pure`; a `Vec::new`/`push` writer and its caller are `impure` and not
    `pure`; `rheo-reason` 92 suites, clippy 0. Falsifier: a writing function is
    claimed pure, or a pure callee makes its caller impure.

183. **The Python AST lens is the same two shapes.** `rheo_py::core_ast`
    reads `total = 0; for value in values: total += value; return total` as the
    engine's `Reduce` and `out = []; for value in values: out.append(e);
    return out` as `Transform` from tree-sitter-python. The adapter owns the
    node table (`augmented_assignment`, `for_statement` with `left`/`right`,
    `attribute`/`append`); the mechanism is the engine's. Measured: the prose
    sentence and the AST share one key for both shapes; a non-loop body refuses
    by name; `rheo-py` 6 suites, clippy 0; `op_coverage` 31 operations, 4,569
    accepted (0.67%). Falsifier: the Python body and its prose sentence differ
    in key, or a non-accumulator body is admitted.

184. **A group-by is one fold into buckets.** `Body::GroupBy { collection,
    item, key }` lowers to `Fold { init: App("empty_map"), source: place(collection), step: "group_by", params: [var(item), lit(key)] }`. The prose
    cue is `groups each B in C by K`; `clear_spelling` renames the binder in
    the key, so the sentence and the body share one key. The TypeScript lens
    reads the real `tmpagent/daily-ts2-opt/src/rank.ts:groupBy` (seed `{}`, a
    key call, a bucket subscript, `push` in the then arm, `[item]` in the else
    arm) and refuses any other loop by name. Measured: the target goes from 2
    to **3 operations (6.38%), ast_lifted=1**; the paired prose/AST key is
    equal; `rheo-ts` 15 suites, `rheo-reason` 521, `rheo-rust` 35, `rheo-py` 6,
    round_trip **exact 4912, lossy 15, wrong 0**, clippy 0. Falsifier: a bucket
    loop reads as a sequence, or the prose and the AST differ in key.

185. **A fold's iterable is a place or an iterator, never both.** `fold_loop`
    appended `.iter()` to every iterable, so a real `for axis in
    self.dx.iter().take(self.rank as usize)` became `…take(..).iter()` and a
    real `for axis in 0..3` became `0..3.iter()` (a method on an integer). The
    law now iterates a place path (`xs`, `self.dx`) with `.iter()` and uses any
    other expression as the iterator itself, parenthesized. Witnesses:
    `dzog3d/rheo-dzog/src/field.rs:93` and `gpe.rs:108`. Falsifier: a place is
    used as an iterator without `.iter()`, or an iterator expression receives a
    second one.

186. **An inline refuses a deferred read, a moved collection, and a cross-line
    placeholder.** The call-argument law checked only the first `(` on the line,
    so a closure argument after `iter()` was missed (`times.iter().map(|v| v -
    t0)` recomputed the sum per element); it now checks every argument list. It
    also refuses a value that reads a collection the receiving line consumes
    (`samples.into_iter().step_by(samples.len()…)` is a use after move) and a
    name read by a format placeholder whose `!(` and literal are on different
    lines (`println!(\n "{path}" …)`). The preview diff prints the suffix lines
    adjacent to the change, not the last lines of the body. Witnesses:
    `dzog3d/dzog-play/src/demo3d/mod.rs:9547` (counts), `demo3d/mod.rs:8913`
    (path), `rheo-ingest/src/tsdf.rs:537` (stride), `rheo-cli/src/main.rs:6971`
    (t0). `rheo-reason` 526, `rheo-host` 6, `rheo-cli` 62, clippy 0. Falsifier:
    a deferred or moved read is inlined, or a preview hunk shows context outside
    its own range.

187. **A line law's self-witness is the splice, not the site's test.** The host
    marks any function rewritten by a line law `law_proven`, so a function with
    no covering test is proposed and written as if covered. On the real
    `dzog3d/dzog-play/src/demo3d/mod.rs:9547 run_bot`, `two_pass_counts`
    derives the two filtered counts into one loop (`0usize` counters, since
    `.count()` is `usize`), and the emitted text **compiles** in the crate
    (`cargo check -p dzog-play`, exit 0). No test names `run_bot`, so the
    worktree change was **reverted** and recorded as
    `no covering test names the authoritative side`. The law's live oracle is
    the 0..=6 differential grid (`the_count_fusion_is_a_differential_identity`);
    a *site* application still needs a covering test. Falsifier: a law-proven
    rewrite with no covering test is shipped, or a count fusion changes a
    counter.

188. **A text law is live only when the emitted body compiles and agrees on a
    grid.** `rheo_rust::text_oracle` writes a program with the reference body
    and the candidate body, compiles it with `rustc`, runs every case, and
    returns `Live { cases }` or `UnknownWeakOracle { reason }`. It is the
    oracle for a law whose site has no covering test: the emitted code is
    executed, not described. Measured: the `two_pass_counts` output is `Live`
    over every `4^len` pair vector for `len` 0..=3 (85 cases), and two seeded
    mutants (a doubled counter, the wrong column) each produce
    `UnknownWeakOracle`. A non-unit test compiles each differential, so the
    grid is small by design. Falsifier: a mutant survives the grid, or a
    candidate that does not compile is reported `Live`.

189. **A composition claim is the guide sentence the reader parses, not a
    shared word.** `condense` takes the guide paragraph around a derived
    composition's anchor, projects each sentence that names the anchor with
    `project_prose`, and requires every operation class of the body
    (`body kinds ⊆ guide kinds`). A cue table was the first prototype: it
    passed 5 of 13, but "binds" in a sentence about the *clause grammar* matched
    a `state` body, and "state" is not a mechanism. The reader version is
    **0 laws, 13 gaps** on the real whitepaper: the guide describes these
    compositions in prose or abbreviates the sentence with `…`, so it states no
    mechanism. The code's own doc sentence is the second witness (the same
    claim source the glue path uses); on the 13 it also states no mechanism, so
    the measured rate stays **0/13**. The gap names the class neither source
    states. Falsifier: a cue word admits a claim the reader refuses, or a
    parsed guide sentence is not counted.

190. **A guide example is a claim when it opens with the anchor and the reader
    parses it.** `condense` also reads a backticked example sentence in the
    guide, but only when its first word is the anchor (a list that merely
    mentions the name is not a claim) and an ellipsis is read as the omitted
    arms of one shape and removed before projecting. This is a guide
    convention, not engine grammar: a source sentence is never granted an
    ellipsis. Measured: `kind_rank` [whitepaper:3600] is a composition law
    (`case`, `default`); **1 law, 12 gaps of 13**, the rest named by class. The
    `period` reader also stopped panicking on an out-of-range slice: a bad
    boundary is a refusal. Falsifier: a list line becomes a claim, or an
    ellipsis is accepted in a source sentence.

191. **The e-graph proof drives the rewrite; the certificate is the site's.**
    `egraph::sort_then_first_site(collection, key, guards)` builds the site's
    `first(sort_by(coll, key))` and `argmin(coll, key)` terms, saturates under
    the site's obligations, verifies, and extracts; the law emits only the
    extraction's operation (`argmin` -> `coll.iter().min_by_key(key)`) and
    returns that certificate. `refine::SortFacts`/`sort_first_certificate` and
    `closure_parts` are deleted: there is no second certificate and no
    unconditional splice. The no-bypass test
    (`a_disabled_prover_refuses_the_rewrite`) passes `|_, _, _| None` and gets
    zero rewrites; the production prover gets one and a certificate naming the
    site's collection and key. Measured end-to-end on a real crate:
    `certificate: choose: sort_then_first: proof=1 oracle=121
    realization="argmin"($"candidates", …)`, the crate's covering test green.
    Falsifier: a rewrite survives a disabled prover, or the certificate names
    the fixture rather than the site.

192. **A text law is gated by its oracle, not only tested by it.** The
    differential harness moved to `rheo_reason::text_oracle` (the engine owns
    the proof runner; it shells out to `rustc`, no crate dependency).
    `two_pass_counts_with` runs the law's own emitted body over every pair
    vector (85 cases) and kills two seeded mutants before a single run may
    rewrite; `two_pass_counts` uses that certificate, `|| None` refuses every
    run. Measured: `/tmp/opencode/countcrate` rewrites to one loop,
    `counts_field_and_stale` green; the no-bypass test gets 0 with no
    certificate. Falsifier: a run rewrites without the certificate, or the
    certificate survives a mutated counter/column.

193. **A real site lands only when its covering test names it.** The dzog3d
    `run_bot` count block had no testable unit, so a pure helper
    `provenance_totals(bits: &[[u8; 4]]) -> (usize, usize)` was extracted and
    `provenance_totals_counts_field_and_stale` names it. The oracle-gated
    `two_pass_counts` then fused the two filters into one loop
    (`2` traversals -> `1`, `usize` counters), `cargo check -p dzog-play` is
    exit 0, and the covering test is green. The whole-file **write was
    refused**: a sibling rewrite in `demo3d/mod.rs` produced `E0425` and the
    host reverted the file, so the fusion was applied through the same law on
    the helper. The gate works; the sibling is the next bug. Falsifier: a site
    has no naming test, or the fused body fails the crate's covering test.

194. **A number token ends before `..`, or a later read hides.** The dzog3d
    `run_corner` write was refused with `E0425: cannot find value dims`: the
    line lexer read `0..dims` as one numeric literal (it consumed any run of
    alphanumerics and dots), so `uses_elsewhere` never saw `dims[1]` and the
    call-argument inline removed `let dims = [20usize, 15, 20];`. The lexer's
    numeric rule now takes a `.` only when a digit follows, so a range and a
    method (`1.5.max(2)`) lex apart. Witnesses: the lexer test
    `a_range_does_not_swallow_the_identifier` and the law test
    `a_binding_read_after_a_range_is_not_inlined` use the real shape. After the
    fix the whole-file write applies 6 rewrites (0 refused), `cargo check -p
    dzog-play` is exit 0, and the covering test is green. Falsifier: a range or
    a method swallows the following identifier, or a law removes a binding a
    later line reads.

195. **A fold is gated by its oracle and lands on a tested site.** The numeric
    fold law (`loop { sum += v * v } sum`) is now gated by
    `fold_loops_with`: the emitted chain is compiled and compared with the
    source loop over five `f32` grids and two mutants (a missing square, a
    doubled square); `|| None` refuses the fold (no-bypass test). The real
    consumer is `dzog3d/crates/rheo-algebra/src/cl4.rs:norm_sq`, named by
    `norm_sq_sums_the_squares`; the product write rewrites it to
    `self.blades.iter().copied().map(|v| v * v).sum()` and the crate test is
    green. `fused_sums` and `rescan_to_histogram` have **no tested site**:
    the survey is `TOTALS {}` on `crates` and `tmpagent`; the only sum run is
    `dzog3d/.../examples/combined_gate.rs`, an untested example. Falsifier: a
    fold rewrites without the certificate, or the chain disagrees on one grid
    value.

196. **A hypothetical is not an assertion; modus ponens needs both.** The
    reader's guarded claims (`when C, S`) are real laws with a condition, but a
    natural text rarely asserts `C` as a standalone claim. `spec::modus_ponens`
    derives `S` only when a guard-free predicate claim has the same
    `condition_key` as the guard, and records the rule span and the premise
    span. Fixture: `When the tank is full, the pump is off.` + `The tank is
    full.` derives `the pump is off`. Measured: **0 derivations over 7,894
    specs** (Undivided 5,060, whitepaper 1,687, HTML5 862, Dzogchen 285). The
    conditions are hypotheticals, so the text states no premise to fire. This
    is the prose analogue of the code survey: a real inference corpus must
    assert its conditions (or state a definitional closure). Falsifier: a
    guarded claim and its asserted condition exist in the same document and no
    derivation is reported.

197. **A sum run is gated by its oracle and lands on the real example.**
    `fused_sums_with` compiles the emitted six-sum loop against the separate
    sums over four `f64` grids and kills two mutants (the reference column in
    the mean sum, a missing square); `|| None` refuses the fusion. The real
    site is `dzog3d/crates/rheo-dzog-render/examples/combined_gate.rs`: the six
    sums were extracted into `pair_sums` with a naming example test
    (`pair_sums_are_the_six_totals`), and the product write fused them into one
    loop — **6 traversals -> 1** — with the example test green. Falsifier: a
    sum run rewrites without the certificate, or the fused loop disagrees on a
    grid value.

198. **The rescan is gated too, but it has no tested site.** `rescan_with`
    compiles the emitted histogram against the per-class loop over a label grid
    (4 cases) and kills two mutants (a doubled union slot, the union condition
    inverted); `|| None` refuses. The survey finds no per-class rescan in
    `crates` or `tmpagent`, and `dzog3d::mean_iou` was hand-rewritten before
    this law existed. All five text laws now have an oracle; four have a real
    tested site, the rescan does not. Falsifier: a rescan with a naming test is
    rewritten without the certificate, or the histogram disagrees on a label
    grid.

199. **A natural logic page asserts its premises; `then` is syntax.** The
    public Wikipedia *Modus ponens* extract (11,263 chars) projects **69
    specs, 4 guarded, 2 derivations**: `If today is Tuesday, then John will go
    to work.` + `Today is Tuesday.` -> `John will go to work`; and the
    Shakespeare/Hobbes conditional. The four books remain **0 / 7,894** because
    they never assert an antecedent. The correlative `then` in `If C, then S`
    is stripped from the matrix clause (`then John` is not an entity); the
    subject is `John`. Falsifier: a `then`-led matrix keeps `then` as the
    subject, or a real modus ponens page yields no derivation.

200. **A conclusion marker is provenance, not a premise.** `∴ S` and a leading
    `Therefore,`/`Thus,`/`Hence,`/`Consequently,` state an argument's conclusion,
    not an assertion: `project_claim` strips the marker and sets the claim's
    `form` to `conclusion`; `modus_ponens` never uses a conclusion as a premise,
    and a derivation is `stated` only when its consequent matches a stated
    conclusion. The consistency reader skips a conclusion (an invalid
    argument's conclusion is not a fact). Measured: forallx **6 derivations, 2
    stated** of 8,063 sentences (the rain and anarcho arguments); Wikipedia
    *Modus ponens* **2, 1 stated** of 83 sentences; the WPI slides **2, 0
    stated** (their conclusions are bare lines, not marked); the Undivided
    book **0**. The invalid affirming-the-consequent example (`If the driver
    did it, the maid didn't do it. The maid didn't do it. ∴ The driver did
    it.`) derives nothing, where the old reader used the conclusion as a
    premise. A repeated rule is one derivation with many spans. Falsifier: a
    conclusion is used as a premise, or an invalid argument's conclusion is
    reported as a derivation.

201. **A derivation is local to its argument.** `read_document` records each
    paragraph's line range; `modus_ponens_in` takes a same-block predicate and
    the compact report scopes a derivation to one paragraph. Measured: forallx
    **6 -> 2 derivations, both stated** (the rain and anarcho arguments); the
    four cross-example premises are gone. The WPI slides **2 -> 1**; the
    Wikipedia *Modus ponens* page 2 (both arguments self-contained); the
    Undivided 0. `modus_ponens` stays document-wide for callers without blocks;
    the report uses the scoped form. `stated` is surface-exact, so it is a lower
    bound (Wikipedia's McGee conclusion says `did it` where the premise says
    `did`). Falsifier: a premise from another paragraph derives, or a real
    argument's premise in the same paragraph refuses.

202. **A logic textbook states its syllogism forms; the chain rule fires.**
    forallx (8,063 sentences, 2,142 essential): **19 entailed claims** (10
    definitional-chain, 7 transitive-reduction, 1 dimatis, 1
    negative-inheritance, 92 identity), core **2,121 roots of 2,140 admitted**,
    UDR 0, status `checked`; closure 215 direct / 27 derived / 242 covered,
    reduction 208, redundant 7; condensation **71.2%** and core **98.5%**, the
    lossless witness sound (claims 1,845/1,845, events and numbers 0 diff).
    **0 entailment cuts**: the p220 schematic table states reciprocal forms, so
    a conclusion is also a premise and the cut refuses it — sound. The
    witnesses are largely schematic letters (H/G/F) on p220; the one natural
    chain is `Nothing else is an atomic formula.` + `Every atomic formula is a
    formula.` -> `Nothing else is a formula.` (p246-247). Named boundary: four
    chains join a worked example (p315/p323) to the p220 table across chapters;
    a document-wide theory may span pages, but a schematic form is not a
    factual premise. Falsifier: an entailed claim is cut while its premise is
    itself entailed, or a stated conclusion is not counted.

203. **A chain is a local theory; a universal premise does not entail an
    existence claim.** `chain_precedes` requires the premise and bridge not to
    be conclusion lines, not later than the conclusion, and within one page
    spread; the positive chain's conclusion is a `definition` for a universal
    premise and a `particular_definition` for a particular one;
    `reduction_entailments` refuses a path through the subject or the object (a
    self-loop is not a reduction). The conclusion indicators now include
    `So,`/`So:`/`Accordingly,` (forallx's own list). Measured on forallx: **19
    -> 3 entailed claims** — the p220 Barbara form (`All H are G` + `All G are
    F` -> `All H are F`), the p246-247 atomic-formula chain (`Nothing else is
    an atomic formula` + `Every atomic formula is a formula` -> `Nothing else
    is a formula`), and the p236 conjunction (`domain: people`); roots
    **2,137 / 2,140**, UDR 0, status `checked`, witness sound. The p315/p323
    cross-chapter example joins and the invalid `Some` conclusion from a
    universal premise are gone. **0 entailment cuts** at the time; rule 204
    measured the cause as the class-wide restore, not the premise set.
    Falsifier: a cross-chapter premise or a particular conclusion from a
    universal fires, or a legitimate adjacent-page chain is refused.

204. **A cut is verified per sentence, not per class.** The compact render
    restores a whole class when the rebuilt ledger changes, so one unsafe
    entailed conclusion restored every sound one. After the class restore, each
    entailed sentence is retried alone: cut it, rebuild the render, and keep
    the cut only when `verify_compaction_invariance_with` is sound. Measured on
    forallx: **0 -> 2 entailment cuts** — `So: All H are F.` (p220) and
    `Nothing else is a formula.` (p247); claims 1,845 -> 1,844, events 350 ->
    350, numbers 130 -> 130, diff 0, sound; the third entailed claim (the p236
    conjunction) is retained. `RHEO_DEBUG_CUT=1` prints each retained cut with
    its diff. Falsifier: a sound cut is restored, or an unsafe cut is kept.

205. **A repo fixture proves the per-cut salvage; the unsafe mechanism is a
    page-initial cut.** `compact_render::one_unsafe_entailment_cut_does_not_restore_the_safe_one`
    has two entailed conclusions. Page 2 opens with one; cutting it makes the
    short line below it the page's running head, so the claim changes from
    `short line the sky is blue` to `sky is blue` — the cut is retained. Page
    3's standalone conclusion is cut. The aggregate cut is unsound, so the
    class-wide restore leaves **0** cuts (red); the per-cut salvage keeps the
    safe one and retains the unsafe one (**1**, green). `RHEO_DEBUG_CUT=1`
    prints `SALVAGE-RETAIN` with the diff. Falsifier: the safe cut is restored,
    or the unsafe cut is kept.

206. **A mapped reduction is a fold in the explain, and the code core names
    it.** `explain_body` parsed `.map(...)` only before a `collect`, so
    `xs.iter().map(|x| f).sum()` fell to a quoted chain and
    `mechanism_summary` said `a call`. The `reduce_noun(after)` branch now emits
    `map_reduce_sentence`, the inverse of the mapped fold. Measured on the real
    `tmpagent/ledger/src/lib.rs:balance` (3 tests): the 5-line loop rewrites to
    `entries.iter().map(|entry| entry.amount).sum()` (1 rewritten, 0 refused, 0
    no test, suite green, `check` **2/2 byte-exact**); `receipt --assess --core`
    now says `mechanism: sum of entries` (was `a call`), core 678 -> 262 chars.
    `op_coverage` over tmpagent rises sentence **127 -> 130 / 884 (14.70%)**,
    AST **129 -> 132 (14.93%)**. **The feature-cut audit is empty**: dead-code 0
    across the top apps, and the duplicate groups are cross-app copies, not one
    artifact's redundant feature. Falsifier: a mapped sum with a filter falls
    to the chain, or the explain changes the round trip.

207. **A loop with an early return is the first element; the explain names it
    in both closure spellings.** `find_value` accepted only `.find(|&x|`, but
    the `first` law emits `.find(|x| ...)`, so the core said `a call`. Both
    spellings now read as `first_sentence`. Measured on
    `tmpagent/gen-tool4:first_even`: the 6-line loop rewrites to
    `xs.iter().copied().find(|x| x % 2 == 0)` (1 rewritten, 0 refused, 0 no
    test; the covering `finds_the_first_even` green); the core says
    `mechanism: the first x in xs when x % 2 == 0` (293 -> 197 chars);
    `op_coverage` tmpagent sentence **130 -> 131 / 884 (14.81%)**, AST **132 ->
    133 (15.04%)**. `check` is exact **1/1** but **0 byte-exact**: the prose
    writer canonicalizes the closure to `|&x|` while the law emits `|x|`; the
    operation is identical, the spelling is a stated loss (rule 16). Falsifier:
    a by-value find falls to the chain, or the check becomes wrong.

208. **A no-`.copied()` find is refused; the sentence does not carry the
    reference form.** Admitting `.iter().find(|x| ...)` lifted rheo
    op_coverage **32 -> 36** (quote 1339 -> 1335), but
    `workspace_functions_explain_without_a_wrong` went from **0 to 4 wrong**
    (`scene_for_page`, `discover`, `literal_at`, `get`): the writer emits a
    `.copied()` the source does not have, because the sentence does not state
    the reference form. Reverted: **0 wrong, 32 operations**. The safe
    composition fix is `mechanism_summary` naming the `any`/`all` effect kinds
    (`any_negative`: `whether any token in tokens satisfies ...`, was `none (the
    mechanism is not in the declared table)`); it does not move the operation
    count. The guide composition stays **13 derived / 16 quote / 1 law of 13**.
    Falsifier: a no-copied find is admitted, or a quantifier core says none.

209. **The `first` sentence carries the iterator form, and the round trip is
    exact.** A no-copied `.iter().find(|x| ...)` was admitted and then refused:
    the writer invented a `.copied()` the sentence did not state (rule 208). The
    form now rides in the sentence in words — `returns the first `x` in `xs` by
    reference when ..., or nothing when there is none` — with the source binder
    fenced and the implicit `None` as plain `nothing`. `first_clause` maps
    `nothing` to `None` and marks the item `&x` internally; the writer emits
    `.iter().find(|x| ...)` for `&x` and `.iter().copied().find(|&x| ...)`
    otherwise; `clear_spelling` keeps `&_0` in the key. Measured: the probe
    `first_page` is **3/3 byte-exact**; `workspace_functions_explain_without_a_wrong`
    is **0 wrong** (was 4: `scene_for_page`, `discover`, `literal_at`, `get`);
    rheo `op_coverage` **32 -> 36 / 4604 (0.78%)**, quote 1339 -> 1336, accepted
    4602 -> 4604; the copied `gen-tool4` check is unchanged (1 exact, 0
    byte-exact). Falsifier: a no-copied find is wrong, or a copied find loses
    its chain.

210. **A quoted guide composition is a quote pair, not an operation.** The
    three quoted guide compositions — `contains` (a bitmask comparison),
    `count` (a non-literal match), `inline_returns` (a public forwarder) —
    explain as a single quoted expression: the prose sentence and the body
    share `lit:"<expr>"`, so the paired table is equal, but the expression has
    no operation clause and the composition reader classes it a quote.
    Measured: paired spec **16 -> 19 equal, 0 named gaps**; the composition
    count is unchanged at **13 derived / 16 quote / 1 law of 13**. Reading any
    of them as an operation would be the false lift of C7.215. The next law is
    a non-literal case explain (`count`, the largest quote class at 120 match
    bodies) or a call effect for a returned call; a feature cut still needs a
    product target. Falsifier: a quote pair is counted as an operation, or a
    body with a real operation clause is classed quote.

211. **A non-literal match is a dispatch; a struct pattern is not a block.**
    `match_body` quoted any arm pattern containing `{`, which is exactly an enum
    struct pattern (`Verdict::Count { count, .. }`). The pattern is a dispatch
    arm: the sentence cases on the scrutinee, the parser emits
    `match_value`/`match_default`, and the writer re-emits the match. A literal
    key still takes the `case`/`default` row; a lowercase call (`other(x)`) is
    an expression, not a pattern. Measured: `count` is **byte-exact 39/39** in
    `reply.rs`; the paired spec is **19 equal, 0 gaps**; the workspace explain
    gate is **0 wrong (8111 exact, +6)**; `condense ./` is **13 -> 16 derived**
    (82 operation clauses, was 74), quote 16 -> 15, composition claims **1 law /
    15 gaps of 16**; `op_coverage` is **36 / 4605 (0.78%)** with quote 1336 ->
    1310 and control 193 -> 220. The match is a control, not an operation, so
    the operation count is unchanged; the derived compositions and the quote
    class move. Falsifier: a struct pattern is quoted, a literal dispatch loses
    its `default`, or a call is admitted as a pattern.

212. **A quoted guide composition outside the declared mechanism table is a
    named refusal.** The three remaining quote compositions are not operation
    clauses. `contains` is a bitmask predicate (`self.0 & other.0 == other.0`),
    `inline_returns` is a public forwarder, and `is_code_path` is
    `adapter_for(path).is_some_and(...)`, a call delegation. The declared
    mechanism table lists sum/product/count/max/min of a slice, filter, map,
    filter+map+reduce, `returns a + b`, literal dispatch, and string predicates;
    a bit predicate and a call are not mechanisms. Measured: paired spec **19
    -> 20 equal, 0 named gaps**; composition unchanged at **16 derived / 15
    quote / 1 law of 13**; `op_coverage` **36 / 4606 (0.78%)**. Counting any of
    them as a derived operation would repeat the C7.215 false lift. The next
    real targets are a new mechanism class with a consumer, the guide's
    composition claims (a documentation gap: 1 law / 15 gaps), or a
    user-named product with a redundant feature. Falsifier: a quote pair is
    counted as a derived composition, or a listed mechanism is refused.

213. **The fold operation is a parameter; the near-duplicate scan is the S2.2a
    tool.** `fold_lgg` refused a step difference because `Fold.step` is a
    `String`, so a sum and a count were unrelated. The step is now a
    metavariable bound to an operation literal (`Atom::Lit`), and `apply`
    restores it. Measured: the sum/count pair (`accumulator_sum` /
    `accumulator_count` shapes) generalizes to one `Fold` with the step as a
    distinction, and both specialize back exactly; the `anti_unify` tests stay
    green. `sketch_scan` (S2.2a) groups the 4,606 bodies by the `Spec`
    effect-kind sketch. The top glue clusters are `bind,return` 276,
    `bind,bind,return` 103, `bind,bind,bind,return` 78, `bind,stmt,return` 55,
    `stmt,return` 47, `match_value,match_value` 45, `bind,retif,return` 42. The
    operation groups are `map` 9, `empty_default` 5, `first` 4, `filter` 3 — all
    std-composed. The exact duplicate quotient is 0. A custom reusable function
    is not warranted on the engine's own code; the LGG proof (one generalized
    fold, two specializations) is the S2.2a law, and a product with repeated
    domain work is the next consumer. Falsifier: a fold step difference refuses
    the LGG, or the scan counts a quote as an operation.

214. **A controlled predicate-total triad is one fold, and the reusable
    function lands.** `tmpagent/rule-corpus` has three domain totals
    (`europe_total`, `priority_total`, `big_total`) that differ only in the
    predicate. The LGG of each pair is one `Fold` with `filter_expr(?0)` and the
    specializations restore the originals; the hermetic fixture
    `sketch_scan::a_predicate_total_triad_generalizes_to_one_fold` pins it. The
    reusable `total_where(orders, keep)` replaces the three chains; the three
    site tests stay green; `check` is **4/4 byte-exact**; the corpus
    `op_coverage` goes **4 accepted / 3 operations / 3 distinct** (before) to
    **5 / 1 / 1** (after); the shared work is **3 -> 1** and the caller count is
    **3**. The exact `R_dist` is 0 before and after (the predicates differ); the
    generalized cluster quotient is **2/3**. The corpus is controlled: this
    proves the law, not a product-scale reduction. Falsifier: a pair refuses the
    LGG, a site test fails, or the reusable function has one caller.

215. **A real predicate-count pair is one fold; the covering test is the
    oracle.** The tmpagent survey found the exact S2.2a shape in
    `tmpagent/rate-log`: `error_count` and `warn_count` are the same
    `filter(...).count()` differing only in the level, but neither had a
    covering test. The test `counts_errors_and_warnings` was added; the LGG of
    the pair is one `Fold` with `step: "count"` and `filter_expr(?0)`, and both
    specializations restore the originals. `count_level(lines, level)` replaces
    both sites. Measured: the crate's **2 tests green**; `check` **9/9
    byte-exact**; `op_coverage` **8 accepted / 3 operations / 3 distinct**
    before to **9 / 2 / 2** after; the shared work is **2 -> 1**, the caller
    count **2**; the exact `R_dist` is 0, the generalized pair quotient is
    **1/2**. The app is a demo, not product-scale; the survey found no tested
    product-scale k>=2 cluster in tmpagent. Falsifier: a pair refuses the LGG,
    the site test fails, or the function has one caller.

216. **A generic boolean-predicate class is refused: one real consumer, not
    two.** A `returns whether <expr>` law would either emit the expression
    verbatim (the same `Body::Quote` / `CoreIR::lit(expr)`, so no new
    projection) or need a second body key for the same literal, a spelling
    split (rules 13/137/210). The closed `SpannedTerm` comparison grammar
    (`==`, `<`, ...) is real but has one `crates/` consumer with a test
    (`rheo-read::is_terminal`, `state == TERMINAL`) and one authored `tmpagent`
    consumer (`rate-limit::allowed`); every raw-shape candidate is already a
    quote pair. `contains` is a bitmask (`self.0 & other.0 == other.0`) outside
    the grammar, and the whitepaper states a boolean expression is a quote
    (whitepaper:3572). The three `paired_spec` quote rows pin the boundary.
    Falsifier: a second real tested consumer inside the closed term grammar
    whose distinct body key does not duplicate `lit(expr)`.

217. **The S2.2a scan is a census projection, not a test copy.** The effect-kind
    sketch rides on `BodyFact.kinds`, computed in the census's one explain pass
    (the same `guard_chain_effects` / `project_prose` spec the gate uses);
    `census::sketch_scan` groups it and `op_coverage --sketch` prints the
    clusters. `code_prose::core_of` is the one body-to-`CoreIR` helper, shared
    by the fixtures. Measured: the workspace scan drops **7.3 s -> 2.4 s**, and
    the cluster counts follow the census's authoritative spec (the test's
    separate pass gave 276/103/55; the census gives **279/105/78/58/50/47**), so
    the scan and the gate cannot disagree. A second explain pass, a test-only
    scan copy, or a second body-to-`CoreIR` helper is the regression. Falsifier:
    the scan and the census report different kinds for the same body.

218. **A cataphoric anchor colon is the anchor's own clause example.** The
    guide sentence "A body the shape laws refuse falls to
    `reader_seq::explain_sequence`: one clause per top-level statement —
    ``binds ...; appends `v` to `t`; ...``" states `state` only after the
    anchor's colon, so the paragraph and opening-example readers missed it.
    `cataphoric_kinds` now reads `<anchor>: ... ``<clause sequence>`` ...`,
    requiring the anchor to be the token immediately before the colon, and
    projects the fenced clause through the same clause grammar. Measured:
    `composition law: explain_sequence ... (state)`; composition claims **1 law
    / 15 gaps -> 2 laws / 14 gaps**. The `assemble` colon after `program` does
    not fire. Test:
    `a_cataphoric_anchor_colon_projects_its_fenced_clause_sequence`. Falsifier:
    a colon after another word fires, or a fenced clause sequence is not
    projected.

219. **A 12-site two-parameter total is one function.** `tmpagent/order-corpus`
    has twelve order totals differing in the predicate and the value column,
    with **13 tests green**. The census sketch scan sees one `filter,map,reduce`
    cluster of **12**. The LGG uses **1 variable** for a predicate-only pair,
    **1** for a value-only pair, and **2** for both; every specialization
    restores the originals. `total_by(orders, keep, value)` replaces all twelve;
    per-site tests stay green; `check` is **14/14 exact (13 byte)**; the corpus
    `op_coverage` goes **14 accepted / 12 operations / 12 distinct** to
    **15 / 1 / 1**; the shared work is **12 -> 1**, the caller count **12**, the
    generalized cluster quotient **11/12**; the exact `R_dist`/`R_surf` are 0
    (the predicates and values differ). The corpus is controlled: this proves
    the two-parameter law at scale, not a product reduction. Falsifier: a pair
    refuses the LGG, a site test fails, or the function has one caller.

220. **A blade loop is one operation; the per-blade op is the parameter.** The
    real `rheo-algebra` `Cl4_0` has six sites (`scale`, `add`, `sub`,
    `add_assign`, `mul`, `neg`) over the same 16-blade loop. The LGG of
    `scale`/`add` and `add`/`sub` leaves **1** metavariable (the per-blade
    operation) and both specializations restore the originals.
    `map_blades`/`zip_blades`/`zip_assign` replace the **4** loop bodies; the six
    sites become calls. Measured: the algebra suite **49 + 2 green**; `check`
    **38/38 byte-exact**; the blade loops **4 -> 3**; the callers **6**;
    `op_coverage` accepted **1869 -> 1872** (the three helpers) with the
    operation count unchanged at 6 (a blade loop is a state run, not an
    operation); the exact `R_dist`/`R_surf` are 0. This is a real product-scale
    six-site cut, not the 25-50% crate claim. The `pga` three are the same law
    on the second type (next); the `oriented`/`scene`/`teacher` cluster members
    are different loop shapes or domains, not this law. Falsifier: a pair
    refuses the LGG, the suite fails, or a site has no covering test.

221. **The Pga3 blade loop is the same law; the unary/binary shape is the
    distinction.** `Pga3.add`/`Pga3.sub` share **1** metavariable (the
    per-blade operation) and both specialize back. `Pga3.scale`/`Pga3.add`
    needs **3** variables because the unary `for v` loop and the binary
    `iter_mut().zip` loop are different shapes; both still specialize back, and
    `scale` uses the unary `map_blades` helper. Measured: the algebra suite
    **49 + 2 green**; `check` **70/70 byte-exact**; the pga blade loops **4 ->
    3**; the callers **6**; the census accepted **1869 -> 1875** (the three
    helpers), operations 6 unchanged; exact `R_dist`/`R_surf` 0. With `Cl4_0`,
    the real `rheo-algebra` cut is **12 sites, 8 blade loops -> 6 helpers, 12
    callers**, not the 25-50% crate claim. Falsifier: the add/sub LGG refuses,
    the suite fails, or a site has no covering test.

222. **A guarded mesh count is one function; the 34 cluster is a guard shape
    across crates.** The `dzog-play` scene's four material-mesh counts
    (`wood_pieces`, `brick_triangles`, `ceiling_triangles`, `wood_triangles`)
    share the `if SENTINEL { return EMPTY } MESH` guard; the LGG of
    `wood_pieces`/`brick_triangles` leaves **2** variables and both specialize
    back. The lazy `guarded(absent, empty, value)` replaces all four; the
    `dzog-play` suite is **87 green**; `check` **115/115 byte-exact**; the
    `retif,return` cluster falls **34 -> 30**; the callers are **4**. The
    remaining 30 are the same guard shape in `rheo-algebra`/`rheo-dzog`/
    `dzog-play` (the groupoid/material/brick domains), so a shared cross-crate
    `guarded` is the next slice. The four-site cut is the scene domain, not the
    25-50% claim. Falsifier: a guarded site builds the mesh when the material is
    absent, or a scene test fails.
    *(Reverted 2026-12-05: measured **+57 net lines** — the four sites are
    +12 and the helper crate is +45 — with no operation gained; see rule 224.)*

223. **The guard is one shared crate; the scene's four use it.** The new
    `crates/dzog-util::guarded` (lazy absent/present) is the cross-crate base;
    the scene's four material-mesh counts import it and the local copy is gone.
    The cross-crate LGG `Groupoid.compose` / `BrickField.slot_index` leaves
    **2** variables and both specialize back. Measured: the `dzog-util` test is
    green; the `dzog-play` suite is **87 green**; the scene `check` is
    **114/114 byte-exact**; the `retif,return` cluster falls **34 -> 30** (the
    four scene sites are done). The remaining 30 are the same guard across
    `rheo-algebra`, `rheo-dzog`, `rheo-dzog-render`, and `rheo-ingest`; the
    shared helper and the five dependency edges are in place, so the rollout is
    mechanical. The 34-site guard is the broader control shape, not the 25-50%
    domain claim. Falsifier: the shared helper changes which branch is
    evaluated, or a crate no longer compiles with the dependency.
    *(Reverted 2026-12-05: the 30-site rollout measured **+92 net lines**; see
    rule 224.)*

224. **A guard unification is a win only when the guarded value is resource
    built.** The `dzog-util::guarded` experiment is the measured loser that
    settles the 34-cluster plan: the four scene sites are **+12 lines** and the
    helper crate **+45**, while the 30-site cross-crate rollout is **+92 net
    lines** (267 inserted, 175 deleted). rustfmt expands every
    `guarded(c, || empty, || value)` into five lines, so a scalar guard
    (`average_sweeps`, `verify_*`, `slot_index`) is shorter and clearer as
    `if c { return x } value`; only a resource build (the absent mesh) needs the
    lazy closure, and even there the original early return already avoided the
    build. The scene cut, `dzog-util`, the five dependency edges, and the
    workspace member were **reverted**; the worktree keeps only the blade cut
    (`cl4`+`pga`, 12 sites) and the oracle-gated line laws. The `retif,return`
    shape stays a census **control** cluster, not a domain operation. A guard
    law needs a measured line or runtime win on a resource build before it
    lands. Falsifier: a guard unification that reduces lines, preserves
    laziness, and passes the crate tests.

225. **The reduction receipt is typed, kind-gated, and a closure pair is not
    a win.** `census::sketch_scan` now carries a `ReductionReceipt` per cluster:
    the typed subgroup (declared return **and** owner), the pairwise LGG arity,
    whether every specialization restores, the skeleton kind, and a projected
    line delta (`source - (shared + 3*calls)`). A cluster is a `candidate` only
    when the typed group restores and the skeleton is a domain operation
    (`fold`/`app`); `Seq`/`Let`/`Branch` are glue (rule 224), and a bare
    `map`/`filter`/`first`/`empty_default` is the standard combinator itself.
    The core is captured in the census's one explain pass (rule 217). Measured
    on `crates/`: the 279 `bind,return`, 36 `retif,return`, and 105
    `bind,bind,return` clusters are refused (`skeleton=let/seq`); `map,join`
    (group 2, saved 12) and `filter,map` (group 2, saved 0) are the only
    candidates. The `filter,map` pair (`identifiers_of`/`literals_of` in
    `plugin-lsp`) was landed as `token_texts` and measured **+5 source lines**:
    rustfmt expands the closure argument, so the call site did not shrink,
    though `check` was 34/34 byte-exact and the plugin-lsp suite green. It was
    **reverted**. The `map,join` pair is cross-crate (`plugin-lsp` does not
    depend on `rheo-reason`), so a shared helper needs a new crate for two
    sites: the `dzog-util` trap. The receipt ranks candidates; a landing still
    measures the real source delta and must shrink it. Falsifier: a
    closure-parameter candidate whose real delta is not negative lands, or a
    control/std skeleton is reported as a candidate.

226. **The census is production bodies; a test module is not a body.** `bodies`
    skipped `#[test]`/`tokio::test` attributes but counted helpers inside
    `#[cfg(test)] mod tests`, so three byte-identical `activate_all` bodies in
    `rheo-dzog-render` invented a 3-member cluster and inflated the denominator.
    `in_test_module` now skips any body inside a `#[cfg(test)]` module (rule 99
    excludes tests from the dead-code audit for the same reason). Measured:
    `crates/` **4606 -> 4484** accepted (36 operations, 0.78% -> **0.80%**); the
    dzog HEAD **1875 -> 1725** (5 operations, **0.28%**); the `activate_all`
    cluster is gone. Falsifier: a production body is skipped as a test, or a
    test helper is counted as production.

227. **A projected reduction must shrink, and a landing measures the delta.**
    `ReductionReceipt.candidate` ignored its own documented `saved_lines > 0`
    gate, so a non-shrinking cluster was blessed: the `filter,map` pair
    projected `saved=0` and the landed rewrite measured **+5** lines (rustfmt
    expands the closure). The gate now refuses a zero-or-negative projection;
    the receipt ranks, the landing measures. Measured: the synthetic
    `tmpagent/width-corpus` (five region totals, one `filter,map,reduce` fold,
    `saved=13`) lands as `region_revenue` at **10 insertions / 22 deletions
    (net -12)**, suite green, `check` **6/6 byte-exact**, operations 5 -> 1; the
    real `filter,map` pair stays refused. Falsifier: a zero/negative projection
    is a candidate, or a landed cluster's real delta is not measured.

228. **A proposed rule is scanned, never admitted.** S2.3(ii): a candidate
    `P(?x) :- C(?x)` is read over every attested `C(y)`. A proven `!P(y)` is a
    counterexample and rejects immediately; a lone `!p` is not an
    `Answer::Contradiction` (the positive query is `Unknown`), so the scan asks
    the negative orientation. An unattested `P(y)` is an explicit `Unknown`
    query, never an inference. Only a fully attested rule is `Consistent`, and
    even then it is a proposal, never `Observed` (decision 0029). A join, a
    constant, or a negated head is a named refusal. Measured: `propose_rule`
    **5 tests**, `rheo-reason` lib **537**, clippy 0. Falsifier: a
    counterexample-bearing candidate is proposed, or an unattested case is
    inferred.

229. **A declared set factors into one law and a table; the law re-derives
    it.** S2.3(i): `factor(knowledge, head, value, members)` builds
    `head(?x, value) :- members(?x)` and validates it through
    `Knowledge::propose_rule`, so a counterexample or an unattested member
    refuses the whole law with its citation — there is no partial law. A
    lossless factoring has every declared member re-derived and none refused;
    `rederive` builds a fresh knowledge from the law plus the table and
    re-derives exactly the attested claims (zero ledger diff). The consumer is
    `rheo-propose --base <facts.rhl> --factor head:value:members` (or
    `--rule <candidate.rhl>` for the raw scan). Measured: the synthetic
    `tmpagent/declared-set` corpus factors **6 claims -> 1 law + 6-member
    table, 6/6 re-derived**, and dropping one definition refuses at
    `def(human,mammal)`. `factoring` 3 tests, `propose_rule` 5, lib 537,
    clippy 0. Falsifier: a partial set yields a law, or the re-derived claims
    differ from the attested set.

230. **An unknown query is repaired by one branch premise, never by mutating
    the base.** S2.4: `abduce(knowledge, query, candidates)` returns
    `AlreadyProven`, `Refused` (the query is already a contradiction),
    `Found { missing, consequence, shared }`, or `NoSinglePremise`. Each
    candidate is tried in a `BranchView`: a premise that contradicts the base
    is skipped, and a premise that makes the query proven returns
    `Hypothetical`/`Hypothesized` — never `Observed`. The base
    `state_hash` is unchanged and the assumption is never admitted. Measured:
    the synthetic `tmpagent/abduction` fixture finds `q(a)` for `h(a)` in a
    **shared** overlay, **7.27µs per inquiry** over 1000 runs (gate
    `<5ms`); a contradicted `q(a)` is skipped and reports no single premise.
    `abduction` 5 tests, lib 537, clippy 0. Falsifier: an inquiry mutates the
    base, admits the assumption, or returns a contradicting Δ.

231. **A minimal missing set is smaller first; a numeric probe is deterministic.**
    S2.4: `abduce_set(knowledge, query, candidates, depth)` tries premise sets
    smallest-first in a shared `BranchView`; a one-premise repair never returns
    a pair, a contradicted candidate is excluded, and `Found` carries the
    `Hypothetical` consequence. `probe_associativity(op, samples)` is the
    deterministic numeric probe: `f64` addition and subtraction are falsified
    with a witness, `f64::max` holds over 125 cases. Measured: the synthetic
    `tmpagent/abduction/pair.rhl` finds `[q(a), r(a)]` for a two-body rule;
    `sub` falsifies at `a=0 b=0 c=1`; the single-premise inquiry is ~8µs. The
    base `state_hash` is unchanged. `abduction` 7 tests, lib 537, clippy 0.
    Falsifier: a one-premise repair returns a pair, the probe holds a
    non-associative op, or the base mutates.

232. **A clean prose definition factors; a clause-dense document does not yet.**
    S2.3(i) prose bridge: `factor_document(document)` groups the claim pack's
    positive predicate claims by value and factors each repeated definition
    into one law plus the observed subject table. A clean document
    (`tmpagent/prose-set/definitions.md`, four `X is a mammal` sentences)
    yields **1 law, 4/4 re-derived**. On real long prose the reader is the
    bottleneck: `docs/philosophy.md` yields **0** clean groups and
    `docs/whitepaper.md` yields **5 noisy groups** (`counts is in tasks.md`,
    `rewritten is a wrong`) because a multi-clause sentence is read as one
    predicate claim. The factoring law is not the gap; the clause extraction
    is (S3.2). Falsifier: a clean repeated definition is missed, or a noisy
    group is counted as a factoring.

233. **A claim is a clause; the sentence is its provenance.** S3.2: the prose
    reader's `flush` now calls the one clause splitter
    (`patterns::split_clauses_with`) and projects each clause, so a
    multi-clause sentence no longer reads as one long predicate. Measured on
    `docs/whitepaper.md`: specs **1548 -> 2172**, skips 1250 -> 1245; the
    blockquote gold is updated to the clause law (`Observed never upgrades;
    inference is labelled.` is one event clause + one predicate clause, one
    block). `rheo-read` lib 164 green; the only failing suite is the
    pre-existing `bohm_gold` input loss (9 wrong at both HEAD and this tree).
    Falsifier: a sentence's clauses are merged into one claim, or a clause is
    projected outside its sentence span.

234. **A factoring candidate is a short noun phrase; a fragment is refused.**
    S2.3(i) prose factoring: `factor_document(document, is_verb)` groups the
    claim pack's positive predicate claims by value and gates each group on a
    short noun-phrase subject and a short noun/adjective value (no relative
    pronoun, coordinator, internal verb, fence, or preposition). Measured on
    `docs/whitepaper.md`: **35 raw groups -> 2 clean groups**, both lossless
    (5 and 2 claims re-derived); the survivors are still fragments
    (`the same`, `the subject`), so the next gap is the **matrix-verb /
    noun-phrase selector** (`claim_frame_with`), not the clause boundary. The
    clean control `tmpagent/prose-set` factors 4/4. Falsifier: a fragment is
    accepted as a definition, or a clean repeated definition is dropped.

235. **The matrix verb is a candidate whose object starts with a noun, not the first verb surface.** S3.2: `claim_frame_with` rejects a candidate whose subject ends in a function word or possessive (no noun-phrase head), and a content verb whose object starts with a verb (`sequence replaces it` is about `replaces`, not `sequence`). WordNet stores lemmas and irregular exceptions, not regular inflections, so `is_verb_form` maps `-s/-es/-ed/-d/-ing` (and `-ies`->`-y`) back to the lemma. Measured: the whitepaper frames are corrected (`the composer's projecting clause sequence replaces it` -> subject / `replaces` / `it`), the render stays sound (claims 1225->1225, 0 diffs), `bohm_gold` is unchanged (9 wrong), and `rheo-reason` lib 537 / `rheo-read` / `rheo-cli` are green. The whitepaper itself yields **0 clean definition groups** (its repetitions are pronominal `it`), while the real archive log `docs/archive/tasks-2026-12-04.md` yields **5 lossless groups** (`unchanged` 8 subjects) and the clean control 4/4. Falsifier: a content verb whose object starts with a verb is chosen, or a regular inflection is missed.

236. **The exact quotient is every built body, typed by artifact, owner, and return.** `op_coverage --dups` keyed only `BodyFact.key`, so it reported "0 duplicate operation groups" while hiding every non-operation body. `census::duplicate_groups` now keys every body with a built `CoreIR` by `(artifact, key, ret, owner)`, and `bodies` computes `owner` for every built body (not only operations). Measured on `crates/`: **20 real per-artifact groups** (was 0), led by the `rheo-read` `escape`/`clean` three-copy and the duplicated `graph.rs`/`index.rs` helper set (`tsv`, `parse_hash`, `manifest`, `slug`). The witness cut moves `escape`/`clean` to one `crates/rheo-read/src/tsv.rs`: **18 insertions / 24 deletions (net -6)**, `rheo-read` lib 164 green, the group gone. Falsifier: a non-operation duplicate is invisible, or two different owners merge.

237. **The ledger helpers are one module; the graph/index copies are gone.** `rheo-read`'s `graph.rs` and `index.rs` carried byte-identical `tsv`, `manifest`, `parse_hash`, and `slug` (and `tsv.rs` held `clean`/`escape`). All six moved to `crates/rheo-read/src/ledger.rs`; `graph`/`index`/`review` import them. The one-definition test `one_ledger` is red before (each file defines the four) and green after. Measured: **5 insertions / 103 deletions plus the 62-line module = net -36 source lines** (the 28-line test is the gate, not the reduction); the typed quotient falls **18 -> 14**; `rheo-read` lib 164 and the suite green except the pre-existing `bohm_gold`; clippy 0. Falsifier: a second definition returns, or an artifact's helper diverges.

238. **The identifier predicates have one definition each.** `contract.rs` and `signature.rs` carried byte-identical `is_word`/`is_ident_continue` (`byte.is_ascii_alphanumeric() || byte == b'_'`); `optimize.rs` carried `is_word(ch)`/`is_word_char(ch)` (`ch.is_ascii_alphanumeric() || ch == '_'`). The byte predicate is one `block::is_ident_byte`; the char predicate is one `optimize::is_word`; call sites that passed the predicate as a function pointer are renamed too. `one_ident_byte` is red before and green after. Measured: **19 insertions / 28 deletions = net -9 source lines**; the typed quotient falls **14 -> 12**; `rheo-reason` lib 537; clippy 0. Falsifier: a second byte or char predicate returns.

239. **A net-negative abstraction is refused by its distinction delta.** S2.1b: `ReductionReceipt.delta_r_dist_bps = ((group - 1) - params) * 10_000 / group` — the duplicate bodies a cluster removes minus the LGG parameters it adds. A negative delta is a net-negative abstraction (it introduces at least as many distinctions as it removes), so `candidate` now requires `delta_r_dist_bps >= 0`. Measured: a 2-body/2-param fixture is **-5000** and refused (it was a candidate on lines alone: the red-before); the 2-body/1-param fold pair is **0** and stays a candidate; a 5-body/1-param corpus is **+6000**. Red-before confirmed by removing the gate (`candidate=true` for a -5000 receipt), green after. `sketch_scan` 8, `rheo-rust` lib 116, clippy 0. Falsifier: a net-negative abstraction is a candidate, or a positive one is refused by the delta.

240. **An e-class pair generalizes through its canonical representative.** S2.1b: `anti_unify::generalize_with(left, right, canonicalize)` canonicalizes both terms through the caller's e-class representative, then takes the LGG; `anti_unify` stays dependency-free (the e-graph is the caller's hook). Measured: the identity-map pair `map(xs, ?0, 0)` and `xs` is refused by plain `generalize` (no shared structure) and generalizes to `xs` through an `EGraph` canonicalizer; a non-equivalent pair (`map(xs, ...)` vs `ys`) is still refused. The specializations restore the canonical forms (the e-class representative), not the source spellings. `eclass_generalize` 2 tests, `rheo-reason` lib 537, `sketch_scan` 8, quotient 12, clippy 0. Falsifier: an unproved pair generalizes, or the canonicalizer is bypassed.

241. **A non-App node survives e-class extraction; the StepKind pair is not a duplicate.** (1) `EGraph` stores each non-App term as its origin and `reconstruct` returns it, so a `Seq`/`Fold`/`Let` canonicalizes to itself, not to `Atom::Lit(key)`; `generalize_with` is now wired into `reduction_receipt` with a congruence-only canonicalizer (the axioms need the site's obligations), and the workspace candidate set is unchanged. Red-before: without the origin, a `Seq` extracts as `Atom(Lit("seq(...)"))` and the test fails. (2) The `plugin-api` `StepKind` `is_read_only`/`needs_verification` pair is a **false positive**: two different trait default methods with body `false`, separate extension points, not one operation. The next real duplicate cut is `rheo-math`'s two `fnv1a64` (one `hash.rs`, net -3, quotient 12 -> 11). Falsifier: a non-App node collapses to a literal, or a trait-default pair is cut as one operation.

242. **The site obligations are captured, not guessed; the census CoreIR is not the e-graph site shape.** `optimize::proven_guards(slice)` reuses `sort_then_first_with` (now `FnMut`) to return the four obligations the text law proved, or `None`. But carrying them into `BodyFact` alone is inert: the census lowers `v.sort_by_key(...); v.first()` to `Seq([app("stmt.store",[lit("v.sort_by_key(...)")]), lit("v.first()...")])`, not the `app("first",[app("sort_by",[place,key])])` the e-graph axiom matches (probe). The next fix is a site-term projection in `BodyFact`. Meanwhile the next real duplicate cut is `plugin-lsp` `display_path`/`display`: one definition, **net -6**, quotient **11 -> 10**, `plugin-lsp` green. Falsifier: a guards field is called a wiring, or the site shape is assumed.

243. **A site body projects to the e-graph terms; the quoted statement is not the site.** S2.1b: `optimize::site_term(slice)` returns `first(sort_by(place, key))` plus the obligations `proven_guards` proved, and `BodyFact` carries `site: Option<CoreIR>` and `guards: Guards`. The receipt uses the site term when present, canonicalizes with the intersection of the pair guards, and compares the specializations to the canonical forms. Measured: two `sort_by().first()` bodies (keys `|x| *x` and `|x| *x * 2`) are a **quoted `Seq`** pair with no site (not a candidate) and an **`argmin`** pair with the site projection (`skeleton=app`, `params=1`, `candidate=true`); the witness is `the_site_projection_lets_an_eclass_pair_restore`. Meanwhile the copula pair `patterns::is_copula_token`/`consistency::is_copula` is one definition: **net -6**, quotient **10 -> 9**. Falsifier: a quoted body is called a site, or a site pair is not a candidate.

244. **The site projection is measured on a real green-suite corpus.** The synthetic `tmpagent/site-pair` crate (one test, three functions) has two `sort_by().first()` bodies (`|x| *x`, `|x| *x * 2`) and an `argmin` body. The census groups the two sort bodies (`stmt,retif,return`) and the site projection turns them into an `argmin` pair: `skeleton=app`, `group=2`, `params=1`, `restores=true`, `saved=1`, `dr=0`, **candidate=true**. Without the projection the same pair is a quoted `Seq` (the hermetic red-before) and not a candidate. The corpus is authored; the candidate is real, prevalence is not claimed. Falsifier: the real corpus pair is not a candidate, or the projection is only a fixture.

245. **The plain-identifier predicate has one definition.** `rheo-reason` `spec.rs` carried a private `scalar` and a public `plain_ident` with the same body (`!text.is_empty() && all(alphanumeric | '_')`). `scalar` is gone; its four call sites use `plain_ident`; `one_plain_ident` is red before and green after. Measured: **4 insertions / 11 deletions = net -7 source lines**; the typed quotient falls **9 -> 8**; `rheo-reason` lib 537, clippy 0. Falsifier: `scalar` returns, or an identifier check diverges.

246. **A normative reference states each definition once; the factoring gate is zero groups.** S2.3: the pinned Rust Reference sections (`expressions.md` 18,226 chars; `boolean.md` 4,653 chars) were fetched 2026-12-05 and measured with `factor_document`: expressions **45 specs / 0 groups** (small lexicon), **60 / 0** (WordNet); boolean **8 / 0** and **12 / 0**. The sections define each term once, so the repeated-definition gate has no candidate; `a_normative_reference_states_no_repeated_definition` pins the refusal (a group is a real repetition or a false positive). The S2.3 whitepaper and normative gate remains open; the corpus needs a closed taxonomy that states its closure (rule 86), not a reference. Falsifier: a repeated clean definition in the pinned section yields no group, or a fragment group is accepted.

247. **The canonical-rule accessor has one definition.** `Knowledge` carried a `pub(crate) fn rules` and a `pub fn canonical_rules`, both returning `&self.rules`. `rules` is gone; the internal callers (`rheom`, `overlay`, `reason`) use `canonical_rules`; `one_canonical_rules` is red before and green after. Measured: **11 insertions / 15 deletions = net -4 source lines**; the typed quotient falls **8 -> 7**; `rheo-reason` lib 537, clippy 0. Falsifier: `rules` returns, or a rule-order read changes.

248. **The whole-word check has one definition; a closed taxonomy factors to its stated levels.** `optimize::mentions_word` and `synth_body::word_mentions` were byte-identical (`text.split(non-ident).any(|w| w == name)`); they are one `block::mentions_word`, `one_mentions_word` red-before/green-after, **net -3**, quotient **7 -> 6**. The closed-taxonomy corpus `tmpagent/closed-taxonomy/definitions.md` (six species, two classes, two class-to-animal claims) yields **3 laws** (`a mammal` 3, `a reptile` 3, `an animal` 2), all **lossless** with `covered == rederived` — zero ledger diff on the 8 claims; `a_closed_taxonomy_factors_losslessly` pins it. Falsifier: the check diverges, or a group loses a claim.

249. **The whitespace collapse has one definition.** `contract::canonical` (the free fn) and `reader_cert::normalize` were byte-identical (`split_whitespace().join(" ")`); they are one `block::collapse_whitespace`, `one_collapse_whitespace` red-before/green-after, **net -1**, quotient **6 -> 5**. The `contract` `self.canonical` method is a different law and stays. `rheo-reason` lib 537, clippy 0. Falsifier: the free helper returns, or the method is merged with it.

250. **A natural closed spec factors one group losslessly.** S2.3: the fetched Koragraph `type-hierarchies` page (13,090 chars after tag stripping; saved under `tmpagent/normative/`) yields **86 specs / 1 group** — `a type` over `whole number` and `piece of text` — with `covered == rederived == 2` (zero ledger diff). This is the first **natural** (fetched) corpus that `factor_document` factors cleanly; the group is small and prevalence is not claimed. `a_natural_closed_spec_factors_losslessly` pins it. Falsifier: the natural group is not lossless, or a fragment is counted.

251. **The typed quotient is a live CLI projection, not a library test.** `condense ./` computed its duplicate groups from `BodyFact.key` (operations only) and printed `duplicates: none`, while `census::duplicate_groups` found real per-artifact groups. `project::report` now calls `duplicate_groups` and prints the artifact, return, and owner; on `crates/` it reports **5 groups** (the plugin-api StepKind false positive, rheo-code realized, two bin pairs, rheo-simplify). **net -1 source line**; the `rheo-cli` suite is green, clippy 0. Falsifier: the CLI says none while the quotient is non-empty.

252. **Manifests and normative prose share one Complex; an architectural contradiction cites both spans.** S4.1: `ComplexProgram` now declares `depends_on`, `declares_no_link`, and `arch_contradiction`, with the rule `arch_contradiction(?c,?x,?y) :- declares_no_link(?c,?x,?y), depends_on(?x,?y)`. `manifest_dependencies` reads a Cargo manifest dependency table. The real `crates/rheo-read/Cargo.toml:16` (`plugin-lsp`) and `docs/whitepaper.md:549` ("does not build the LSP or bash clients") prove the contradiction with the two citations; an empty program and a one-sided program (dependency only, or claim only) have no answer, so the proof is `evaluate`, not a scan. `arch_contradiction` 1 test, `rheo-reason` lib 537, clippy 0. Falsifier: the invariant survives with no facts, or a one-sided program proves it.

253. **The architecture pack reads every manifest and a declared no-link table.** S4.1: `rheo-cli::arch::findings(dir)` canonicalizes the workspace root, reads every `crates/*/Cargo.toml` into `depends_on` facts, and admits a `declares_no_link` only when a `NO_LINK` sentence is found in the guide (the span is the found line, not a pinned number). `condense ./crates` prints `architecture: 1 contradiction(s)` — `docs/whitepaper.md:549 vs crates/rheo-read/Cargo.toml:16 (rheo-read -> plugin-lsp)`. The falsifier is `an_empty_root_has_no_findings` and the one-sided `arch_contradiction` cases: no facts or no evaluation, no finding. The `rheo-cli` suite is green, clippy 0. The `NO_LINK` table is declared domain data, not a law; a sentence outside the table is a named gap.

254. **An unknown query derives its premises from the rule that could prove it.** S2.4: `Knowledge::abduce_unknown(query, depth)` grounds each `CanonicalRule` body by unifying the head with the query, collects the ground body atoms as candidates, and calls `abduce_set`. A rule with an unbound body variable is skipped (a named gap, not an invented premise). Measured: `h(?x) :- q(?x), r(?x)` and `h(a)` finds `[q(a), r(a)]` as a `Hypothetical` consequence in <5 ms; the base `state_hash` is unchanged; a predicate with no rule is `NoPremiseSet { tried: 0 }`. Red-before: dropping the candidates leaves `NoPremiseSet`. `abduce_unknown` 2 tests, `rheo-reason` lib 537, clippy 0. Falsifier: an unbound body variable yields a guessed premise, or the base mutates.

255. **A satisfied invariant yields the premise that would break it, from the rule body.**
    S4.1: the architecture pack declares five no-link invariants (LSP/bash
    clients, engine-links-no-plugin, CPU-only wgpu/bevy). Each entry has a
    seeded two-span violation test, and on the real workspace every entry is
    exactly one of a finding or a hypothesis. `ComplexProgram::arch_hypotheses`
    grounds the `arch_contradiction` rule body with `abduce_unknown`: a
    satisfied invariant is not silence but a typed premise
    (`depends_on("rheo-read","plugin-bash")`). Measured: `condense ./crates`
    prints one contradiction and **4** hypotheses; with abduction disabled, 2
    arch tests fail. `rheo-cli` 75, lib 537, clippy 0. Falsifier: a declared
    invariant is neither a finding nor a hypothesis, or a hypothesis names a
    premise the rule does not require. *(Count superseded: the two CPU per-pair
    rows are one closed-set law in rule 261; the real output is 1 finding and 2
    hypotheses.)*

256. **A structural node is an e-class, not a literal leaf.** S1.2: `egraph::ENode`
    now carries `Fold`, `Let`, and `Seq` with child ids. `rebuild` canonicalizes
    every child (not only `App` arguments) and records the node's label and
    children in the congruence step; `verify` checks the label, arity, children,
    and congruence; `reconstruct` rebuilds the node and its key. A fold's step,
    init, and guard are identity; its source is an e-class, so two folds over
    equivalent sources are one class. Measured: `congruence_carries_through_a_fold_source`
    joins folds over `first(sort_by)` and `argmin`; with the opaque-leaf arm, 2
    tests fail. `rheo-reason` 542, `rheo-rust` green, clippy 0. `Branch`/`Loop`/
    `Law` stay opaque (the next slice). Falsifier: a structural node is a leaf, a
    child difference fails to distinguish, or a congruence proof verifies
    without its children.

257. **A ratchet is live only when the suite runs it.** `adapter_ratchet` was red
    at HEAD: `rheo-rust`'s `census.rs` and `code_prose.rs` named
    `rheo_reason::{core_ir, egraph, anti_unify, optimize, spec}` directly, and
    `one_identifier` pinned an import spelling that the `mentions_word` cut had
    changed. The census and the Rust projection now import through
    `rheo_reason::adapter` (the new re-exports `CoreIR`, `CoreNode`, `EGraph`,
    `Guards`, `apply_lgg`, `site_term`), and the predicate test asserts the
    boundary, not one spelling. Measured: `adapter_ratchet` 2, `rheo-rust` green,
    clippy 0. Falsifier: an adapter names an engine module outside the API, or a
    stale spelling assertion passes a duplicate definition.

258. **A pass count is exact, not a cost class.** S1.3: `ResourceProfile.passes`
    was a `Cost` ladder, so `TwoPass` and `FusedOnePass` had **identical**
    profiles and the 2 -> 1 fusion claim was unprovable. `passes` is now an
    exact `u32`: a sequence of effects sums its traversals (two folds cost
    two), a binding's value and body both run, and an application or fold is
    one traversal of its source (an iterator chain's children do not add a
    second). Measured: `TwoPass` 2 vs `FusedOnePass` 1 dominates; a `Seq` of
    two folds profiles 2; `rheo-reason` lib 544, `rheo-host` 78, workspace
    check clean, clippy 0. Falsifier: two realization forms with different
    traversal counts share a profile, or a sequence of two scans profiles one.

259. **A fold fusion is a pair of folds and one traversal.** S1.2:
    `apply_banana_split` joins `pair(fold a, fold b)` with
    `fold2(base, fold a, fold b)` when both folds peel to one base e-class and
    share one step. The pair profiles **2** passes and the fused term **1**, so
    extraction returns `fold2`. `Step::Fusion` replays the shapes, the shared
    base, and the guards (`same_source`, `pure_steps`, `no_mutation`,
    `order_preserved`); a disabled guard leaves the terms distinct. Measured: 4
    tests; red-before with the matcher returning 0; `rheo-reason` 548, clippy 0.
    The equality is over the fold pair, not the whole body: `CoreIR` has no
    tuple/projection, so the writer still emits the loop from the site text and
    the live oracle remains the count/sum differential grid.
    `rescan_to_histogram` is a different law (a loop-nest swap), not this axiom.
    Measured boundary: the census lowers a multi-statement count run to a glue
    `Seq` of quoted `stmt.let`, so a `fold_pair_site` projection is the next
    slice. Falsifier: a pair over different collections, different steps, or
    with a disabled guard fuses; or the extraction returns the pair.

260. **A bin helper is a shared module the bin imports by path.** Three
    one-definition cuts: `rheo-code`'s two nested `realized` hoist to one module
    fn (**-4**); `rheo-reason`'s `read` and `parse_usize` move to
    `src/bin/shared/{read,parse}.rs`, each imported as
    `#[path = "shared/read.rs"] mod file;` (**-6** with the new files; a
    `src/bin/<dir>/` without a `main.rs` is not a bin target); `rheo-simplify`'s
    `rest_flag_value`/`flag_value` become one `args::flag_value` (**-1**).
    Measured: `crates/` typed quotient **5 -> 1** (the remaining group is the
    `plugin-api` `StepKind` false positive), the three crates' suites green,
    clippy 0. Falsifier: a second copy returns, a shared module becomes a bin
    target, or a cut is not net-negative.

261. **A closed forbidden set is the same contradiction law, quantified.** S4.1:
    the CPU-only obligation is one claim and a forbidden set:
    `declares_cpu_only(claim)`, `forbidden_dependency(crate)` (the sort is
    `crate`, not `value`, or a dependency variable cannot bind), and a second
    `arch_contradiction` rule over `depends_on`. The guide parser reads the
    paragraph whose sentence says `does not depend on`, requires the
    project/engine/core/workspace frame and module-like backticked names, and
    cites the cue line. Measured: a seeded `other -> bevy` is a two-span
    finding (red-before with the obligation disabled); the real guide names
    `rheo-dzog`, `wgpu`, `bevy`; `condense ./crates` prints 1 contradiction
    and **2** hypotheses; `rheo-cli` 77, `rheo-reason` 548, clippy 0.
    Falsifier: `serde` is a finding, a technical `does not depend on its order`
    becomes an obligation, or a forbidden name is declared in the `value` sort.

262. **A census body projects to its fold pair; the glue Seq is not the site.**
    S2.1b: `optimize::fold_pair_site` reads two adjacent filtered counts over one
    collection and returns `pair(fold, fold)` plus the fusion guards;
    `BodyFact.fusion` carries it, so the Banana-Split axiom can fire on a real
    body. Measured: the census accepts a two-count body, the axiom fires on the
    projection (extract `fold2`, **1** pass), and it does **not** fire on the
    body's glue `Seq` core (0); red-before with the projection returning None.
    `rheo-reason` lib 550, `rheo-rust` sketch_scan 10, clippy 0. The text
    splicers are not retired: the projection proves the rewrite, the splicer
    still emits it. Falsifier: a non-adjacent run or a different collection
    projects, or the axiom fires on the glue core.

263. **A closed-world test law proves a missing test, not a scan.** S4.1:
    `declares_test_required(claim)`, `public_function(key, cite)`, `tested(key)`
    (closed), and `missing_test(?c,?k,?v) :- declares_test_required(?c),
    public_function(?k,?v), !tested(?k)`. The key is `file:line`; a same-name
    function in another file is a separate key. The CLI reuses
    `plugin_lsp::scan_workspace`; the guide clause may wrap across lines, and the
    scoped "in `crate`" form is refused rather than widened. Measured: the real
    tree has **466** missing public functions (e.g. `whitepaper.md:731` vs
    `plugin-api/src/json.rs:50 render`), each a two-span finding;
    `rheo-cli --bin rheo` 80, `rheo-reason` lib 552, clippy 0. Falsifier: a
    tested function is a finding, a same-name tested twin clears an untested
    key, or a scoped obligation widens to the workspace.

264. **A fusion is proven for a pair; a k-way run is only sampled.** S2.1b:
    `sum_pair_site` projects two adjacent mapped sums, `fusion_site` dispatches
    count/sum, and both text laws now require the e-graph proof
    (`fusion_proved`: the pair fuses and extracts as `fold2`) in addition to
    their differential certificate; `*_with_proof(..., |_| false)` refuses. The
    census reports the live fusion sites. Measured: `rheo-reason` lib 556,
    `rheo-rust` sketch_scan 11, `text_oracle` 1 (85 compiled cases, 2 mutants
    for counts; the sum certificate is 4 cases, 2 mutants); red-before for the
    sum site and for the removed gate. **Boundary:** the proof covers the first
    adjacent pair only; `apply_banana_split` cannot chain a `fold2` into a
    further pair, so a k>2 run rests on the per-accumulator source-order
    argument plus the differential oracle (counts k=3 and the k=6 sum are not
    compiled). Live fusion sites on `crates/` are **0** (the real count site is
    dzog3d's `run_bot`, which has no covering test). Falsifier: a k>2 rewrite
    is called a theorem, or a rewrite fires without the pair proof.
    *(Superseded boundary: rule 265 makes a fused component chain, so a
    run site proves every component, not only the first pair.)* The census over
    `../dzog3d` projects **1** live fusion site:
    `dzog-play/src/demo3d/mod.rs:run_bot` (two counts over `base_bits`). It is
    proven by the axiom and **not applied**: the function has no covering test
    (rule 187). `crates/` remains 0.

265. **A fused component is a component; a run proof chains.** S2.1b: the
    fusion node is the n-ary `fused(base, folds...)`; `base_of`, `fold_step`,
    and `components` accept a fused class member, and `component` searches the
    e-class (an outer pair's argument is the inner pair's root), so
    `pair(fused(a,b), c)` fuses to `fused(a,b,c)`. `count_run_site` and
    `sum_run_site` build the whole run as a left-nested pair chain, so
    `fusion_proved` covers every component. Measured: the k=3 chain test (2
    fusions, extraction 4 args, **1** pass; red-before with the fused base
    disabled), a k=3 census body, and a compiled k=3 count differential (85
    cases, 2 mutants); `rheo-reason` 558, sketch_scan 12, text_oracle 1,
    clippy 0. Boundary: the text splicers still emit; retirement needs a
    `fused` writer. `rescan` is a different law; live sites on `crates/` are 0.
    Falsifier: a fused component is refused in a pair, a k=3 run extracts the
    outer pair, or a chained proof verifies with a different base.

266. **A Horn clause generalizes by position; a repeated pair shares one
    metavariable.** S2.1b: `rule_lgg::generalize(left, right)` requires one head
    predicate, arity, negation, body length, and body predicates. A differing
    term pair becomes one metavariable, memoized by the pair, so
    `parent(?x,?y) :- mother(?x,?y)` and `parent(?a,?b) :- mother(?a,?b)`
    give `parent(?g0,?g1) :- mother(?g0,?g1)` and both specialize back; a
    different predicate, body, or arity refuses. Measured: 3 tests,
    `rheo-reason` lib 561, clippy 0. The pattern is a proposal, never attested.
    Falsifier: a repeated pair gets two metavariables, or a different shape
    generalizes.

267. **An inquiry's premise is typed before it is asked.** S2.4:
    `Action::{Lookup, Probe, Question}`; `typed_action(Abduction)` and
    `Knowledge::abduce_action` classify the missing premise by the algebraic
    probe table (`associative`, `commutative`, `idempotent`, `pure`); a ground
    premise is a lookup, and a premise that still carries a variable is a
    question. The consequence stays `Hypothetical`; an action never admits the
    premise. Measured: 5 tests (ground q/r lookup, `associative(add)` probe,
    variable-bearing question), `rheo-reason` lib 561, clippy 0. The probe is
    the deterministic `probe_associativity`; `SandboxPolicy::Bwrap` is the
    process boundary for an external probe. Falsifier: a lookup is called a
    proof, an algebraic premise is called a question, or an action admits the
    premise.

268. **A normative reference states its rules, not a derivation; its core is
    the admitted ledger.** S3.2: the pinned Rust Reference sections projected
    through `compact_prose` (core + condense) measure expressions **114
    sentences / 51 essential / 55 admitted / 0 entailed**, boolean **30 / 8 / 9 /
    0**, both with **0 contradictions** and `udr = 0`. The unparsed partition is
    structural (`heading` 11, `no_verb` 14, `no_terminal` 14 on expressions;
    `table` 4, `heading` 8 on boolean), not claim misses. The 0.71% book floor
    is **not reached**: a reference states each definition once and no
    conclusion, so there is nothing to drop. The gate stays open; the next move
    is a corpus that states its closure or a conditional/rule-chaining reader.
    Falsifier: a stated conclusion in the section yields 0 entailments, or a
    definition is admitted as a derivation. *(The partition was structural for
    the spans it saw, but a fence-span bug had dropped the prose after fenced
    blocks; rule 270 fixes it and the denominator is now 122 / 31. After the
    navigation and local-conclusion laws the measured pair is expressions
    **1 / 66** and boolean **0 / 17**, aggregate 1.20%, 0 contradictions.)*

269. **A domain pack is a hashed theory over the one DSL; a witness is a span
    or a probe.** S3.1: `DomainPack::compile` sorts aliases and laws, declares
    the entity sorts, refuses an empty witness and a property outside
    `associative|commutative|idempotent`, and hashes the canonical body;
    `parse` refuses a body/header mismatch, so a tampered pack is one refusal.
    The prose bootstrap lives in `rheo_read::domain` and compiles the admitted
    `definition` claims of any document. Measured: 5 engine tests and two prose
    domains with zero engine edits — taxonomy **14** aliases, cue **57** — each
    pack round-trips and proves its first alias. Sorts/keys and pack-fed reading
    remain open. Falsifier: a pack without a witness compiles, a tampered body
    parses, or the bootstrap names a domain.

270. **A fence is a boundary, not a dropped span.** The prose after a fenced
    block vanished because a sentence span that began at the opening fence line
    was dropped whole, taking the lead-in and the following prose with it. The
    Rust Reference lost 8 sentences, including the only two conclusion-cue
    sentences. `sentence_spans` now scans prose regions around each fence: no
    span begins inside one, the lead-in survives, and the post-fence prose is
    its own span. Measured: expressions **114 -> 122** spans, admitted **55 ->
    60**; boolean **30 -> 31**; still 0 entailed, 0 contradictions, so the S3.2
    refusal stands with the fuller denominator. The regression test
    `prose_before_and_after_a_fence_survives` pins the lead-in, the post-fence
    prose, and the excluded code. Falsifier: a post-fence prose sentence is
    absent, or a fenced code line is read as prose.

271. **A sentence's "therefore" is a local derivation.** S3.2: the clause
    splitter splits `X <predicate> and are/is therefore Y` into the premise
    clause and a conclusion clause with the inherited subject; the marker makes
    the second clause provenance (rule 200), not a premise. `entailments_with`
    adds `sentence-conclusion` only inside one sentence, with the same subject
    and the conclusion's object after the marker; the compact report marks it
    entailed. Measured: expressions **1 entailed / 66 admitted (151.5 bps)**,
    boolean **0 / 17**, aggregate **1.20% > the 0.71% floor**, 0
    contradictions; the hermetic test pins one positive and the cross-sentence
    negative. Falsifier: a "therefore" across two sentences, a different
    subject, or an object before the marker yields an edge.

272. **Navigation is a boundary, not a subject.** A section anchor
    (`r[expr.super-macros]`) or a link definition (`[label]: url`) is its own
    line and navigation, not prose; the reader now skips it as a boundary
    instead of gluing it to the next sentence. Measured: the Rust Reference
    subject `r expr.super macros...` is gone, the 60-line reference-definition
    block is no longer a candidate, and boolean admissions rise **9 -> 17**;
    the local `sentence-conclusion` law then reaches the floor in aggregate.
    Falsifier: a label becomes a claim's subject, or a link definition becomes a
    claim.

273. **A stated equivalence is a probed rule schema, not a claim.** S3.2:
    `rheo_read::schemas::equivalences` reads `… is the same as …` lines with two
    backticked expressions; `probe` evaluates both over the four boolean
    assignments, so a parse failure is `Unknown` and a mismatch is `Refuted`
    with its witness. Measured: boolean.md **4 schemas, 4 Live**; `a < b` vs
    `a >= b` is Refuted at `a=true b=true`. The schemas are rules, so the
    boolean **core stays 0 / 17**: extracting a rule is not deriving a claim.
    `conditionals` reads `If C, then S` (expressions.md **2**); the antecedent
    is unmodeled, so they are extracted and refused by name, never probed.
    Falsifier: a malformed expression passes, a refuted equivalence is Live, or
    a conditional is called evaluated.

274. **A frozen holdout is a digest commitment.** S3.3: `frozen_holdout.rs`
    pins a never-tuned prose text by its FNV digest, its admitted/entailed/
    contradiction/candidate counts, and the claim-ledger digest; a drift fails
    until it is deliberately recorded. Measured: text `295153ca1271d509`,
    admitted 4, entailed 0, contradictions 1 (the valve pair), candidate 0,
    ledger `21be1a8c50c1fd43`. Cross-domain and multi-language holdouts remain
    open. Falsifier: a holdout is edited to fit a reader change, or a drift
    passes. *(Cross-domain witness: text `8ddc97f993a22b02`, admitted 8,
    entailed 2, contradictions 1, candidate 0, ledger `af91c32310ba28d3`; the
    definitional chain, the sentence conclusion, and the transitive reduction
    all fire. Multi-language witness: 9 frozen tests — Rust's iterator chains
    refuse by the AST lens's named boundary and the prose carries them; the
    TypeScript and Python AST keys equal their prose keys.)*

275. **A pack declares the terms the reader may use; the reader never
    invents one.** S3.1: `DomainPack::compile_parts` compiles terms
    (`kind(term, kind)`), functional keys (`key(relation)`), and partitions
    (`partition(name, member)`) beside aliases and laws; `resolve` maps a
    prose name (case-insensitive, backticks stripped) to a declared term or
    `None`. `schemas::conditionals` carries the resolved terms: the two
    expressions.md antecedents resolve to `copy`/`sized` with the type pack
    and stay empty without it. Measured: pack 5 tests; boolean_schema 1 (4 Live
    + 2 resolved); `rheo-reason` 566, clippy 0. Keys and partitions are
    declared, not yet enforced by a validator — a named gap. Falsifier: an
    undeclared term resolves, or a reader invents a key or a partition.

276. **A pack rule is domain data; the engine derives over the model.** S3.1:
    `compile_parts` compiles declared relations (`pred name(entity, ...)`),
    model facts, and rules beside the terms/keys/partitions; `derives` evaluates
    the one program and answers a ground query. The two expressions.md
    conditionals carry terms `copy`/`sized`, and the type pack's rules
    `copied(?v) :- type_of(?v,?t), implements(?t,copy)` and
    `movable(?v) :- type_of(?v,?t), implements(?t,sized)` derive
    `copied(handle)` and `movable(buf)`, and refuse `copied(buf)`. Measured:
    pack 6 tests; boolean_schema 1; `rheo-reason` 567, clippy 0. **The
    sentence-to-rule binding is authored in the pack, not parsed from English**
    — a named boundary. Falsifier: an undeclared relation is used, a rule fires
    without its facts, or the reader claims it translated the sentence itself.

277. **A pack alias is a premise in the one graph.** S3.1:
    `compact_prose_with_pack` injects the pack's `is_a` aliases (cited at page
    0) before entailment, so a document `A widget is a gadget.` plus the pack's
    `gadget is device` derives `widget is device` (`definitional-chain`); the
    same document without the pack derives nothing. Measured: pack_reading 1;
    `rheo-read` lib 169; the normative core is unchanged (expressions 1/66,
    boolean 0/17); clippy 0. Pack *rules* are not injected: the graph's entailment
    laws are the engine's, so a rule is evaluated by `derives`, not by a document
    chain — a named boundary. Falsifier: a pack alias is not a premise, or a
    derivation uses the pack without citing it.

278. **A pack validates its own key and partition.** A functional key (the last
    argument is the value) with two values for one subject refuses compilation;
    a partition member declared in two partitions refuses. Measured:
    `rheo-reason` domain_pack 8 tests, clippy 0. Falsifier: a key violation
    compiles, or a member is in two partitions.

279. **Two unseen domains bootstrap through one pack law; a guide's alias
    must still be a clean noun.** S3.1: `bootstrap_aliases` over the Hiley
    Clifford paper (external, local cache) yields **38** aliases, including
    `point -> … idempotent`; over the dzog3d README **25**, including
    `camera -> observer idempotent`. Both packs check, round-trip, and derive
    their first alias with zero engine edits. The guide's camera alias does not
    bridge a document chain: its head `idempotent` is an adjective, so the
    definitional chain refuses; the bridge is proven on a clean alias in
    `pack_reading`. Finance/accounting has no clean prose+code pair here
    (measured refusal, not a passing pair). Falsifier: a domain needs engine
    edits, a qualified definition becomes a clean alias, or a guide's phrase is
    used as a noun.

280. **A pack rule is a cited law in the document graph.** S3.1: a
    `RuleDecl` carries its graph projection `(premise, conclusion)`, compiled
    as `inherits(P,C)`; `compact_prose_with_pack` marks a stated `X C` as
    entailed by a stated `X P` with the pack's witness, and refuses a different
    subject or class. Measured: pack 8 tests, pack_reading 1,
    pack_rule_reading 2 (one positive, two mismatches); the normative core is
    unchanged (expressions **1/66**, boolean **0/17**, 0 contradictions); all
    three frozen holdouts green; `rheo-reason` 569, `rheo-read`169, clippy 0.
    Falsifier: the law fires across a subject or class mismatch, or a pack rule
    is used without a citation.

281. **A binding names a code symbol; it does not spell it.** S3.1:
    `Binding { prose, symbol }` compiles as `binds(prose, symbol)`;
    `resolve_symbol` maps case-insensitively; one prose term may not name two
    symbols, and a symbol is an identifier or a `::` path. Measured:
    `identifier -> is_ident` resolves and the engine's real predicate accepts
    `x` and refuses `x-y`; pack 9 tests, pack_symbols 1; the three frozen
    holdouts stay green and the normative partition is unchanged (expressions
    **1/66**, boolean **0/17**); clippy 0. Falsifier: an unbound term resolves, a
    prose term names two symbols, or the symbol is not an identifier.

282. **An aggregate floor closes a two-corpus gate only with each corpus
    named.** S3.2: the pinned Rust Reference pair measures expressions **1/66**
    (151.52 bps) and boolean **0/17**, aggregate **1/83 = 1.20%** over the
    0.71% flat-book floor, with **0 contradictions**. The decision closes the
    gate on the aggregate and records the boolean 0 as a corpus property
    (schemas, no ground claims), the fresh-wording recall as **unmeasured and
    withdrawn**, and the cross-sentence substitution as **refused** (the
    `:324` bridge's class is *place expression*, `:267`'s is *place
    expression contexts*). Falsifier: a corpus's zero is hidden in an aggregate,
    or an unmeasured recall is claimed.

283. **A contract finding is a locator pair, not a second checker.** S4.1:
    `rheo_read::contracts::report(dir)` locates each public function's doc block
    and body, calls the contract checker, and projects a `Violated` verdict into
    the one two-span receipt; a `Refused` check is a named refusal, not a
    finding, and a plain return description is out of scope. Measured: the
    threshold fixture (doc 1.8, body 1.75) is one finding with law `guard` and
    two citations; the 1.80 pair is silent; `condense ./crates` reports
    **0 findings, 7 refusals**; `rheo-read` lib 171, clippy 0. The declarative
    `.rhl` query and the real `fracture.rs` citation remain open. Falsifier: a
    refusal is reported as a finding, a finding cites one side, or the locator
    re-implements the contract law.

284. **A duplicate predicate names one definition.** S2.2a:
    `domain_pack::identifier` was byte-identical to `optimize::identifier`;
    the pack now calls the engine's `block::identifier` (stricter: a leading
    alphanumeric is not an identifier), so a relation name is checked by the one
    predicate. Measured: the typed quotient falls **2 -> 1** (the remaining
    group is the `plugin-api` `StepKind` false positive); pack 9 tests;
    `crates/` 4596 accepted. Falsifier: a second plain identifier predicate
    returns, or a relation name is accepted with a leading digit.

285. **A contract pair is a rule over cited guards, not a second comparison.**
    S4.1: `ComplexProgram::add_contract_pair` asserts `doc_guard`,
    `body_guard`, and the contract oracle's `weaker` fact; the rule
    `contract_pair(?d,?b) :- doc_guard(?d,?g), body_guard(?b,?h), weaker(?g,?h)`
    emits both spans. `add_unproved_contract` records a pair without the oracle
    and the rule refuses it; a different body guard is refused too. Measured:
    the fracture fixture (doc 1.8, body 1.75) is one pair and the 1.80 body none;
    `rheo-reason` 571, `condense ./crates` prints 0 pairs / 7 refusals,
    clippy 0. The numeric comparison is the oracle's fact, not the rule's
    arithmetic — a named boundary. Falsifier: a guard pair without `weaker`
    proves, or the pair cites one span.

286. **A crate the workspace does not include is an orphan.** S4.1:
    `crate_manifest(crate)`, `closed workspace_member/1`, and
    `workspace_orphan(?c) :- crate_manifest(?c), !workspace_member(?c)`. The
    root `members` list is matched by directory (a trailing `/*` is a
    directory's children); a seeded root with `members=["crates/a"]` and a
    crate `b` is a two-span finding (the members line vs `crates/b/Cargo.toml`),
    and `["crates/*"]` silences it. Measured: arch 11 tests; the real root has
    **0** orphans; the five law shapes are no-link, CPU closed set, missing
    test, contract pair, and workspace membership. Falsifier: an included crate
    is an orphan, or a glob member is excluded.

287. **The count fusion emits from its term, not its text.** S2.1b/S1.2:
    `count_fold` carries the binding name in its first param, so the fused term
    is writable; `count_run_site` builds the run, the axiom fuses it, and
    `emit_fused_counts` renders the counters and the loop from the extracted
    `fused` term. `two_pass_counts` now keeps only the recognizer and the
    differential certificate; the text no longer spells the loop. Measured: the
    2-count output is byte-identical, the 85-case compiled differential and its
    2 mutants pass, `rheo-reason` lib 573, clippy 0; the dzog3d `run_bot` term
    now names its counters (`field`, `stale`). Falsifier: the emitter invents a
    name, the differential disagrees, or a rewrite fires without the proof.

288. **A fused sum emits its merged tuple from the term.** S1.2: `sum_fold`
    carries its binding name, and `emit_fused_sums` merges each component's
    tuple pattern slot-wise (`_` is filled by a live field; two different names
    refuse) and renders the counters, the merged binder, and the adds from the
    extracted `fused` term. `fused_sums` keeps only the recognizer, the
    differential certificate, and the e-graph proof. Measured: the six-sum
    fixture is byte-identical, the certificate is now **k=6** (4 cases, 2
    mutants), `rheo-reason` lib 573, `text_oracle` 1, clippy 0; the three
    holdouts stay green and the census still projects **1** site (dzog3d
    `run_bot`), 0 on `crates/`. Falsifier: a conflicting tuple field merges,
    the k=6 differential disagrees, or a sum rewrites without the proof.

289. **A fusion is applied to a site with a covering test.** S1.2: a
    run_bot-shaped helper (two filtered counts over one slice, with
    `counts_field_and_stale`) is rewritten by `two_pass_counts` from its
    e-graph term (**1** rewrite), compiles with `rustc --test`, and the
    covering test is green; the seeded doubled-counter mutant fails the same
    test, so the green run is not vacuous. Measured: `fusion_apply` 1 test.
    The real dzog3d `run_bot` remains unapplied: no covering test and the
    tree is read-only. Falsifier: the fused site fails its own test, or the
    mutant survives.

290. **A rescan is not a fold pair; no live site, so the emitter refuses.**
    S1.2: `rescan_to_histogram` is a loop-nest swap (class loop around two
    zipped counts plus two accumulators), not `pair(fold,fold)`, so the
    Banana-Split axiom does not apply and its text law stays oracle-gated
    (4 cases, 2 mutants). The survey finds **no live rescan site** in
    `crates/` or `tmpagent`; dzog3d's `mean_iou` is already the histogram.
    A term emitter needs a nested-loop IR the census does not build; the
    refusal is named, not hidden. Falsifier: a rescan is called a fold pair, or
    an emitted rescan is claimed without a tested site.

291. **A synthetic witness substitutes only when it reproduces the exact
    values and has a covering test.** S4.1: the real
    `dzoglang2d/fracture.rs` is inaccessible and has no covering test naming
    the guard (rule 44), so it is withdrawn, not failed.
    `tmpagent/fracture-site` reproduces doc `energy >= 1.8` vs body `1.75`
    with `cleave_threshold_is_the_documented_one`: red is **1** two-span pair
    (`src/lib.rs:7 vs :8`, law `guard`) and a failing test; green (body 1.8) is
    **0** pairs and a passing test. The self-run on `crates/` gives one no-link
    finding (`whitepaper.md:549` vs `rheo-read/Cargo.toml:16`), **474** missing
    tests, 0 pairs / 7 refusals, 0 orphans. Falsifier: the synthetic site's
    values differ from the real ones, or its green state still pairs.

292. **A count ignores its map.** S1.2: `count(map(xs, x, v)) = count(xs)` is
    an e-graph axiom (`apply_count_map`, `Step::CountMap`, pure map only) and a
    text law gated by the differential certificate (4 cases, 1 mutant) and the
    proof; the emitter is one line, and the host's law chain calls it. Measured:
    egraph 25 tests, `rheo-reason` lib 575, `rheo-host` 78, `text_oracle` 1,
    `map_count_apply` 1 — the tested site `count_after_map` compiles and its
    covering test is green, while a skipped-count mutant fails it. A call in the
    map refuses. Falsifier: an impure map counts, a skipped mutant survives, or
    the rewrite fires without the proof.

293. **A doctor check is a named policy, not a guess.** P2 8.2: `doctor::run`
    checks the lexicon (required), `cargo`/`rustc` (required), and
    `bwrap`/`zimdump`/`kiwix-serve`/`obsidian` (optional warn), prints the
    resolved policy and the gate command, and gives every failure a concrete
    `next`; a required failure exits 1. Measured: 3 unit tests and 1 integration
    test; the real run reports lexicon/cargo/rustc/bwrap/obsidian **ok** and
    zimdump/kiwix **warn with next**, exit 0. Falsifier: a required failure with
    no next step, or a missing required check that exits 0.

294. **A refusal has a next step by construction.** P2 8.2(i): `Next` has
    `command`/`question`/`many` and **no empty constructor**;
    `Envelope::refused(..., next: Next)` and `refuse`/`unknown` carry it. The
    audited envelope producers (profile proof/support, pre-profile refusal,
    code check, agent, rheo-read query/what-if/multidoc) and the raw answer
    surfaces (open query, fix, plugin_host, simplify) now name a command or
    question. Measured: `rheo-effect` 15, CLI bin 84, rheo-read bin 6, simplify
    14, clippy 0; the test asserts `Next::many(&[])` is `None` and a refusal's
    `next` is non-empty. Boundary: `Envelope.status` is still public, so a
    direct flip can bypass the constructor — a named gap. Falsifier: an empty
    refusal is constructible, or a refusal renders `next: []`.

295. **An external phase is bounded, and its timeout falls back.** P2 8.2(iii):
    `--timeout SECS` bounds one external phase (LSP index, one LSP request,
    `cargo check`, a repair reproduction), not the whole run; a blunt global cap
    remains `timeout rheo …`. `Budget` sets the LSP index/request limits,
    `run_bounded` kills a child on the deadline and names `phase`/`elapsed`,
    `compact_workspace_with` turns a timed-out cargo or LSP into a note and
    continues the structural scan, and `compact_file` never starts an LSP.
    Measured: a hung fake server under a 300 ms budget falls back in 0.39 s with
    the source unchanged; a 200 ms cargo budget with a 3 s `build.rs` names
    `phase=cargo-check` and still scans, `plugin-lsp` 50 + 4 + 1. Falsifier: a
    timeout fails the audit, a timed-out phase writes a file, or a single-file
    compact starts an LSP.

296. **`@path` is one target, and a stale reader is named.** P2 8.1:
    `@path` lives inside the prompt quotes (`rheo ask '@docs/a.md what is x?'`),
    never as a separate CLI argument. `route::strip_at_paths` runs before
    every parser, so `@docs/a.md`, `@crates/foo`, `./`, and `../` reach the
    code, document, and scope routes;
    an email (`a@b.com`) and an unresolved `@word` stay prose, and a trailing
    sentence period is kept. `condense <dir>` is the project report;
    `compact`/`optimize` on the same directory is the code route — the verb
    decides, not `AskIntent::Compact`. The reader handshake
    (`rheo-effect::ENVELOPE_CONTRACT`, `--contract-version`) makes a sibling
    older than the host a `stale_reader` refusal with `next` instead of a
    silent old-shape envelope. Envelope parity is one end-to-end test, not two
    coincidences: `the_cli_and_the_service_return_the_same_envelope` starts
    `rheo serve` with a fake reader, posts to `/v1/chat/completions`, and
    compares the parsed CLI envelope to the service content (same
    `rheo-effect::ENVELOPE_KEYS`, same `rows[0].detail = three deaths`); the
    fixture `crates/rheo-effect/tests/fixtures/parity-envelope.json` pins the
    contract. The serve profile half (8-A4) has no handler yet, so the proof is
    the document-reader half. Measured: `@README.md` → target
    `README.md`; `'@crates/plugin-calc compact dead code'` → `code_workspace`
    (9 functions); a fake reader exiting 3 with `unknown option` yields
    `{status: refused, reason_code: stale_reader, next: [cargo build -p
    rheo-read]}`. Falsifier: an `@` email is a target, an unresolved mention is
    a path, a stale reader's output is served, or the CLI/service key sets
    differ.

297. **A finite boolean cascade is its own decision table.** S4.2:
    `synthesis::synthesize_cascade` reads an ordered `CoreIR::Branch` chain whose
    guards are `Atom::Var` and whose arms are `Atom::Lit`, builds the cascade's
    truth table (2^n classes), runs the proof-carrying `table::optimize`, and
    emits the minimum decision back as `CoreIR`. The certificate is exhaustive
    over the cascade's conditions, so a tampered core fails; source and optimized
    unit-check counts are reported. The Rust adapter reads
    `if c { "Y" } else if a { "X" } else { "X" }` as that chain. Measured: the
    three-condition fixture (c→Y, a→X, b→X, else X) builds 8 classes,
    **14 -> 8 checks**, and emits `c?Y:X`; the adapter test synthesizes the same
    from Rust source; engine 6 + adapter 3 tests, `rheo-reason` 581,
    `rheo-rust` 119, clippy 0. Boundary: the census does not yet survey
    cascades and no real site is measured; a nested arm, a non-variable guard,
    a repeated condition, and >8 conditions refuse by name. Falsifier: a
    tampered core verifies, a cascade with a dropped class verifies, or a real
    Rust cascade reads as anything but `Branch`.

298. **One synthesis law, four theories; the driver owns the verdict.** S4.2:
    `cegis` defines `Theory`, `Measure` (distinctions and resource),
    `Evidence` (exhaustive/compiled/replayed), `Verdict`
    (`Live`/`Unknown`/`Refused`), `Proposal`, `Certificate`, and `Synthesis`.
    The table bridge is the first theory: `cegis::table` wraps
    `synthesis::synthesize_cascade` and reports the distinction basis
    (3 -> 1), checks (14 -> 8), and `Exhaustive { 8 }`. A compiled verdict is
    `Live` only when every seeded mutant dies; a bare constant is not a
    cascade and refuses. Measured: `rheo-reason` 584, clippy 0; the plan is
    `docs/decisions/0190-s4.2-plan.md`. The `let`-cascade reader now reads the
    dominant real shape (const/path arms; 2 -> 1 guards, 6 -> 4 checks on the
    glove fixture). Boundary: the contract is the first slice; the Neon-refined
    target (one certificate enum, `CostDelta`, obligations, adapter-boundary
    oracle) and the egraph/join/math theories are open. The compiled oracle
    still spawns `rustc` inside `rheo-reason`; moving it behind the adapter
    trait is S4.2.0. Falsifier: a theory bypasses the driver, a `Live` verdict
    has no evidence, or a surviving mutant is called `Live`.

299. **The compiled oracle is an adapter boundary; the engine is process-free.**
    S4.2.0: `text_oracle` keeps `Differential`/`Verdict` and a
    `DifferentialOracle` trait; the `rustc` harness moved to
    `rheo-rust::oracle` (`RustOracle`, `install`), and `judge` refuses with
    `NoOracle` until the host installs it. `rheo-reason` has no `Command` and
    no `rheo-rust` dependency; the host installs once at `rust_source_laws`.
    The engine's integration tests that exercise a compiled law
    (`fusion_apply`, `map_count_apply`) install the Rust oracle through a
    dev-dependency; without it the law refuses, so a green suite proves the
    install path.
    The engine's compiled-law tests use fixture certificates; the compiled proof
    and mutant kill live in `rheo-rust/tests/text_oracle.rs`. Measured: engine
    583, rust 122 + text_oracle 1, CLI 86; a real `optimize` on a two-count
    probe fuses the two passes through the installed oracle; clippy 0.
    Falsifier: a `rustc` spawn returns to the engine, a law fires with no
    oracle installed, or a TypeScript candidate is judged by the Rust harness.

300. **The driver's certificate is one enum; the e-graph is its second theory.**
    S4.2.0: `cegis::Certificate` is `Table(TableWitness) | EGraph(EGraphWitness)`
    with a `CostDelta` and `Obligation` list on the `Proposal`; the table's
    `DecisionChecks` and the e-graph's `Asymptotic` (NLogN -> Linear, Linear ->
    Const space) are explicit. `cegis::egraph_site(collection, key, guards)`
    wraps `egraph::sort_then_first_site`: the proof replays, the pure 121-case
    argmin grid checks, and the four seeded mutants are the oracle's
    `every_seeded_mutant_dies`. Measured: table 3 -> 1 distinctions, 14 -> 8
    checks; e-graph 2 -> 1 distinctions, proof steps, grid 121; a failed
    stable-sort obligation refuses; engine 585, rust 122 + text_oracle 2, CLI
    86, clippy 0. The compiled differential covers the argmin realization
    (`stable sort + first` vs `min_by_key`, 121 cases, tie/max mutants dead);
    the engine's `ProofGrid` is the pure proof + 121-case grid, and the
    adapter's compiled test is the second layer. Boundary: the emitted source's
    own body is not parsed back into the differential; the join/math variants,
    `CostDelta::SpaceForTime` on a real join, and the TS oracle are open.
    Falsifier: a theory returns a certificate outside the enum, a `Live` has no
    evidence, or a failed obligation is `Live`.

301. **A nested equi-join is one build-probe plan; the site mints the
    obligations.** S4.2: `cegis::join_site(shape, guards)` turns two loops with
    one equality key and a count body into a `Let` index / probe plan with six
    obligations (`independent_inner`, `pure_keys`, `total_key_eq`,
    `no_aliasing_mutation`, `no_control_escape`, `order_preserving_probe`),
    `CostDelta::Asymptotic` (Quad -> Linear comparisons, Const -> Linear space),
    and `Evidence::Obligations`; a failed obligation is a refusal, not `Live`.
    The real witness is `count_orphaned_holds` from
    `dzogchen_composition.rs:146-153`, extracted into a pure helper with a
    covering test; the compiled gate is 225 cases (every pair of lists of length
    0..=3 over two keys) with five mutants dead (overwrite bucket, off-by-one,
    drop a match, constant key, skip the first probe). Measured: engine 587,
    join_theory 1, text_oracle 3, clippy 0. Boundary: the engine shape is a
    count with no residual; the real helper's `scopes.contains` residual, the
    AST loop reader, and the source applier are open. Falsifier: a duplicate key
    loses or duplicates a match, an order-sensitive body reorders, a side effect
    is hoisted, or a failed obligation is `Live`.

302. **A nested join is readable from source, and a redundant guard is an
    exact rational.** S4.2: `rheo_rust::core_ast::join_shape` reads
    `let mut acc = 0; for (..) in left { for (..) in right { if a == b [&& R] {
    acc += 1; } } } acc` into `JoinShape { left, right, left_key, right_key,
    residual }` and mints the six `JoinGuards` from the syntax; the real
    `count_orphaned_holds` reads with its `scopes.contains` residual and routes
    through `cegis::join_site` (`Live`, 6/6). `cegis::math_site` parses two
    guard bounds with `rheo-math`'s exact rationals (`default-features =
    false`, so `good_lp` never links) and removes the implied guard:
    `energy >= 1.8` keeps `>= 1.8`, drops `>= 1.75`, `DeadGuardRemoved 1`; a
    non-implying pair refuses. Measured: engine 590, rust 124 + text_oracle 3,
    join_theory 1, plugin-lp 49, clippy 0. Boundary: the join applier and the
    emitted source are open; the math theory handles two same-subject guards,
    not a MILP system; the TS oracle is open. Falsifier: a correlated inner
    reads as independent, an impure residual is `Live`, or a float guard bound
    is claimed exact.

303. **The join applier emits the plan and re-reads it behind a covering
    test.** S4.2: `rheo_rust::join_apply::apply_join` reads the `JoinSite`
    span, asks `cegis::join_site` for the certified plan, emits
    `HashMap<&str, Vec<&str>>` index + probe with the residual, replaces
    `let mut acc = 0;` through the outer loop, and re-reads the emitted
    function with `explain_function`; a failed re-read refuses. The receipt
    names the cost, the line delta, and a red-before FNV digest of the moved
    region. Measured on the real `count_orphaned_holds`: the temp crate's
    covering test is green before and after; the receipt is `join: 2 -> 1
    distinctions; ... comparisons Quad -> Linear, space Const -> Linear;
    obligations 6/6; lines 8 -> 15; red-before 47be918e0fef0679; re-read ok`.
    The line count rises and the comparison class falls; the claim is
    asymptotic, not a line reduction (rule 140). Boundary: the applier is a
    library function, not yet wired into `optimize`/`ask`; the emitted body's
    covering test is the oracle, not a synthesized proof. Falsifier: a rewrite
    with no covering test, an emitted body that does not compile, or a re-read
    that is skipped.

304. **The certified join is wired into `optimize`/`simplify`.** S4.2:
    `rheo-host::update::optimize_file_with` runs
    `rheo_rust::join_apply::apply_join_first` before the line laws, skips the
    rewritten function in the sentence pass, and includes the join edit in the
    preview/write report; a preview writes nothing and `and overwrite`/
    `--write` writes and runs the crate suite. The receipt appears as a
    certificate: `join: 2 -> 1 distinctions; ... comparisons Quad -> Linear,
    space Const -> Linear; obligations 6/6; lines 8 -> 15; red-before ...;
    re-read ok`. Measured: `join_optimize` previews 1 rewrite and does not
    write, then writes and the temp crate's covering test is green; CLI bin 86
    + join_optimize 1, rust 124 + join_apply 1, engine 590, clippy 0.
    Boundary: a reader scan over `crates/`, `../dzog3d/crates`, and
    `tmpagent` found **0 production matches** for the count shape; the push
    shape is now read (`let mut out = Vec::new(); … out.push(expr)`) but the
    second scan also found **0 production sites**, and a push site is `Unknown`
    until its compiled gate and applier land. The heuristic near-misses
    (`probe_coupling`, `sparse::rank`, `teacher::validate`) are
    kernels/validators, not equi-joins. `dzog3d` is read-only; a product target
    with a covering test must be named. Falsifier: a preview writes, a write
    without a covering test, or a join receipt with no red-before digest.

305. **The TypeScript oracle is the same trait, a different runtime.** S4.2:
    `rheo_ts::oracle::NodeOracle` implements `DifferentialOracle`; `install()`
    registers it, and `differential` writes a `.mjs` program (`reference`,
    `candidate`, the case array), runs `node`, and refuses on one disagreement.
    `rheo-reason` stays process-free; the adapter API re-exports the oracle
    types (`OracleDifferential`, `OracleVerdict`, `DifferentialOracle`,
    `install_oracle`, `judge_oracle`), and the ratchet scans adapters for
    engine names. Measured: the two-column TS candidate is `Live` over 5 cases
    and the wrong-column and doubled mutants die; `install` + `judge_oracle` is
    live; `rheo-ts` 141 + node_oracle 2, rust 125 + text_oracle 3, engine 591,
    ratchet 2, clippy 0. Boundary: no TS text law calls the oracle yet; the host
    installs only the Rust oracle; a process installs one oracle (first wins).
    Falsifier: a TS candidate is judged by `rustc`, a surviving mutant is
    `Live`, or the engine names `rheo-ts`.

306. **The implied guard is exact in the engine and compiled at the adapter.**
    S4.2: `cegis::math_site` proves `x >= 1.8` implies `x >= 1.75` with
    `rheo-math`'s `BigRational`, removes the weaker guard, and reports
    `DeadGuardRemoved 1`; the adapter's
    `the_implied_guard_is_live_on_compiled_code` compiles the pair over
    `{1.74, 1.75, 1.76, 1.799, 1.8, 1.801, 1.81, 2.0}` and kills the weaker,
    strict, and shifted mutants. Measured: `text_oracle` 4, engine 591,
    clippy 0. Boundary: the guard pair is two same-subject affine guards, not a
    MILP system; no source site is rewritten yet. Falsifier: a float-only bound
    is called exact, or a surviving mutant is `Live`.

307. **The oracle registry is per language; a TS sum loop is one reduce.**
    S4.2: `text_oracle::OracleKind { Rust, Ts }` gives each language its own
    `OnceLock`; `rheo-host::install_oracles` installs both, so one process can
    optimize Rust and TS. `rheo_ts::fold::sum_loop_with` reads
    `let acc = 0; for (const item of coll) { acc = acc + expr; } return acc;`
    and emits `coll.reduce(...)`, gated by the Node differential; a shape whose
    cases cannot be generated refuses before the oracle. Measured:
    `inbox.ts:totalScore` previews one rewrite
    (`return entries.reduce((total, entry) => total + entry.score, 0);`); the
    covering node test is green and a doubled-score mutant fails it;
    `rheo-ts` 141 + fold 2 + node_oracle 2, engine 591, ratchet 2, clippy 0.
    A controlled package (`tmpagent/ts-sum-package`, `package.json` +
    `node --test`) is **written** by `optimize … and overwrite`: `inbox.ts`
    becomes the reduce, `node --test` is green, and a doubled-score mutant
    fails. The package is gitignored, not a product. The first **real repo
    file** rewrite is `crates/rheo-reason/tests/dzogchen_composition.rs:
    count_orphaned_holds` (extracted from the inline test body): the wired
    applier writes the plan, `cargo test --test dzogchen_composition` is green,
    and the receipt is 2 -> 1 distinctions, Quad -> Linear, 6/6, lines 8 -> 15.
    The site is a test, not production. Falsifier: a non-sum expression
    rewrites, a surviving mutant passes, a preview writes, or a process can
    hold only one language's oracle.

308. **A TS filter build is one filter; the package write proves both laws.**
    S4.2: `rheo_ts::fold::filter_loop_with` reads
    `const out = []; for (const item of coll) { if (item.field) {
    out.push(item); } } return out;` and emits
    `coll.filter((item) => item.field)`, gated by the Node differential; a
    non-filter loop refuses before the oracle. A controlled package
    (`tmpagent/ts-filter-package`) with both `unreadEntries` and `totalScore`
    is written by `optimize … and overwrite`: **2 rewritten**, the node suite
    is green (2 pass), and a negated-predicate mutant fails (1 fail). Measured:
    `fold` 4, `rheo-ts` 141 + node_oracle 2, engine 591, clippy 0. Boundary:
    the package is gitignored, not a product; the filter law handles a
    field-truthiness predicate and a self-push only. Falsifier: a non-filter
    loop rewrites, a surviving mutant passes, or a package write skips the
    node suite.

309. **A 45% prose condensation is lossy; the lossless witness is 0.33%.**
    S5.2: `rheo-read --compact --condense` on the whitepaper is
    312,384 -> 171,637 chars (**45.06%**, `lossy: true`), kept 1,110, dropped
    candidate 456 / unparsed 416 / scaffolding 39 / duplicate 5; the Undivided
    book is 921,801 -> 366,906 (**60.2%**), kept 2,425. The lossless
    `compacted_text` is 311,367 chars (0.33% on the reader's text, 0.76% on the
    file bytes) and `invariance.sound = true` with **0 claim/event/number
    diffs** (whitepaper 1238/72/122; book 2442). The 40% target is met only by
    the lossy projection; a 40% lossless render is not. Applied copies and the
    ledger are at `tmpagent/prose-condensation/`. Falsifier: a condensation is
    called lossless, a claim/event/number diff is hidden, or a copy is written
    to the source.

310. **The seeded drift set is seven law shapes; the real report finds two
    drifts.** S5.2: the S4.1 laws have seven seeded two-span violations — three
    `NO_LINK` (`rheo-read -> plugin-lsp`, `rheo-read -> plugin-bash`,
    `rheo-reason -> plugin-api`), one CPU closed set, one missing test, one
    workspace orphan, one doc/body contract pair — and all seven are detected
    (`rheo-cli` arch 11 tests, `rheo-read` contracts 2 tests). The real
    `report ./crates` finds **1 architecture contradiction**
    (`whitepaper.md:549` vs `rheo-read/Cargo.toml:16`), **490 missing public
    tests**, 2 hypotheses, **0 contract pairs / 7 refusals**, 0 orphans, 0 CPU;
    census **37 / 4,721 (0.78%)**. Named misses: the real `fracture.rs`
    (inaccessible), the 7 contract refusals, and any prose claim outside the
    five law shapes. Falsifier: a seeded violation is missed, or a refusal is
    called a finding.

311. **A 45% condensation is not admitted-lossless; the re-read loses 8 events
    and 17 numbers.** S5.2: re-reading the applied whitepaper condensation
    (1,138 sentences) gives claims **1238 -> 1242**, events **72 -> 64**,
    numbers **122 -> 105**; the lossless `compacted_text` remains 0.33% with 0
    diffs. The dropped classes (candidate 456, unparsed 416, scaffolding 39,
    duplicate 5) are not admitted claims, but their sentences carry
    events/numbers (tables/code) and the reading render's reflow changes the
    parse. A >=40% **lossless** gate is refused: the >40% projection is lossy
    at the event/number ledger. The next law is a span-cut (source bytes)
    condensation with per-cut ledger verification, not a class whitelist.
    Falsifier: a condensation is called lossless while its re-read loses an
    event or number.

312. **The 40% lossless gate is unreachable while the candidate class is kept.**
    S5.2: of 312,384 whitepaper chars, **candidate 83,539 (26.74%)**,
    **unparsed 53,246 (17.04%)**, scaffolding 762 (0.24%), duplicate 266
    (0.09%). Rule 29 keeps every candidate (*visible, not admitted; counted,
    kept*), so the only large legally cuttable class is unparsed, and its
    event/number-bearing sentences must be retained (the re-read loses 8 events
    and 17 numbers). The **lossless ceiling is ~17.37%** before those
    retentions; the 45.06% condensation is candidate 26.74 + unparsed 17.04 +
    0.33 + render. A >=40% lossless gate is refused **by design**, not by a
    missing cut: it needs the candidate class admitted as a distinction (a
    reading-law change) or a reworded gate (a lower lossless bound plus the
    labelled lossy condensation). Falsifier: a lossless cut of the candidate
    class is claimed without changing rule 29.

313. **A span cut is sound by construction; its ceiling is the layout class.**
    S5.2: `rheo-read --compact --span-cut` redacts exact source spans and never
    reflows. It cuts only layout causes (code, page furniture, no_verb,
    no_terminal, not_declarative, other), keeps a layout boundary (a table,
    heading, or candidate neighbour), repairs a residual diff by key-guided
    restore, then by a largest-first restore fallback. The all-kept render is
    the verified base, so the emitted text is sound by construction; an
    unsound trial is a refusal, never a lossy render. Measured on the 40-doc
    gold: **40/40 sound, mean 8.18%, max 26.18%, min 0.00%**; the whitepaper
    **3.56%** (45 retained), doc-036 12.47%, doc-010 8.73%. The >=40% lossless
    gate stays refused: the whitepaper's safe causes total **27,800 / 312,384
    = 8.90%**, the aggressive all-unparsed ceiling is 17.37%, and the 26.74%
    candidate class is kept by rule 29. Falsifier: a span cut emits a text
    whose claim/event/number ledger differs, or a table/heading boundary cut
    reclassifies its neighbour.

314. **A condensation gate is a derivation, not a ratio.** S5.2's ">=40%
    lossless" is withdrawn (decision 0191): it treats the shortest text as the
    goal, but the dream is the smallest set of distinctions from which the rest
    is derived. A cut is legal only when the sentence is **layout** (no
    admitted claim/event/number and the rebuilt ledger is unchanged) or
    **entailed** (a checked derivation whose premises are retained, UDR = 0,
    two-citation receipt). The reduction is reported; the 40% ambition is a
    **core-coverage** target, not a pass/fail. The 45.06%/60.2% render is the
    labelled lossy reading condensation and never the core. Cutting the
    candidate class requires admitting it first (a precision change with its
    own corpus), not a gate tweak. Falsifier: a pass with UDR > 0, a cut of a
    non-entailed admitted claim, or a lossy render reported as the core.

315. **A filter closure's reference pattern is syntax; the fused loop binds
    the item.** A count law's `|&&m|` closure sees `&Item`, while the fused
    `for` binds `Item`; one leading `&` belongs to the closure. `count_scan`
    accepts `|m|`, `|&m|`, and `|&&m|`, and `loop_binder` strips exactly one
    reference before emitting the loop. The first production site is the
    authorized Clifford `clifford-codegen::Algebra::signature` (3 filtered
    count passes -> 1 loop, covering tests 9/9, `check` exact, branch
    `rheo/signature-count-fusion`). The claim is passes, not lines: rustfmt
    expands the loop. Falsifier: a pattern prefix is treated as a new law, a
    fused loop binds the wrong reference level, or the emitted body disagrees
    with the site's covering test.

316. **A generated tree is a projection, not a source; a crate context is
    built once.** A project scan never proposes a rewrite for a generated or
    vendored file: the file is the output of its generator, so the generator is
    the target. `rheo_code::code_reader::skipped_dir` is the one list (target,
    node_modules, tests, examples, benches, generated, vendor, ...), shared by
    the crawl, the optimizer, and the crate context. The declared classes and
    the covering-test text are crate-wide, so a directory pass builds one
    `CrateContext` per crate; rebuilding them per file was O(files x functions
    x crate). Measured on the Clifford core crate: **120 files / >600 s ->
    59 files / 11 s**, 29 proposals, 480 unchanged, 3 refused; the 202k-line
    generated `traits.rs` is skipped, and the generator is the rewrite target.
    Falsifier: a generated file is proposed, or a directory scan rescans the
    crate per file or per function.

317. **A preview's "no test" is a text match; the oracle is a test that can
    fail.** The Clifford audit found 14 of 29 preview rewrites with no test
    that names the function while the preview printed `0 no test`, and three
    "covering" tests were compile-only conversions (`let _t: T = x.into();`)
    that cannot detect a sign regression. A peephole that saves no essential
    operation does not land: rustfmt reduced the 29 de-bindings to **~-11
    lines**, and three sites grew. The 22 duplicate groups were trait/API
    seams (`as_inner`/`as_ref`, `norm`/`norm_squared`, cross-dim `distance`),
    not redundant operations. Falsifier: a compile-only test is accepted as a
    covering oracle, or a peephole is counted as an essential reduction.

318. **A per-key count rescan is one histogram pass.** `key_count_histogram`
    reads `for &k in keys { let n = coll.iter().filter(|x| f(x) == k).count();
    ... }` and emits one `BTreeMap` pass over `coll` plus a lookup per key. The
    guard is a path collection, a plain binder, a pure key expression of the
    binder, the loop variable as the key, and no histogram-name collision; a
    different predicate, a mutated collection, a range, or a reference pattern
    refuses. The certificate is a compiled differential (4 cases, 2 mutants
    dead) and `|| None` refuses (no bypass). The first production site is the
    authorized Clifford `discovery/products.rs:spans_all_grades`:
    **O(grades * blades) -> one pass over blades plus one lookup per grade**
    (BTreeMap `O(log blades)`; a direct-index map is `O(1)`), 5 insertions / 4
    deletions, `check` exact, 50/50 discovery tests and the two
    `entity_blade_set` tests green, branch `rheo/histogram` (`44d37f6`). The
    claim is the rescan removed, not a line count. Falsifier: a non-pure key is
    admitted, a mutated collection is hoisted, or the histogram disagrees with
    the rescan on a compiled case.

319. **A law must preserve the contract around the body, not only its
    lines.** `grade_start_index` is a `pub const fn`; a `for` loop and any
    iterator chain cannot be `const` on the pinned toolchain, so the `while`
    induction sum is already canonical and the fold is a **named refusal**.
    Rewriting it would mean dropping `const` to fit the law, which is an
    API-contract change, not an optimization. A read-only preview that says
    `already canonical` is the correct outcome. The same rule covers `async`,
    `unsafe`, visibility, and a signature: a law may not change the contract to
    make its output compile. Falsifier: a rewrite that changes `const`/`async`/
    `unsafe`/visibility/signature, or a const body is claimed foldable.

320. **An identity duplicate is not a derived claim.** The Undivided's recorded
    **18 / 2,533 (0.7%)** "core" is **18 `identity` pairs** (the same claim at
    two pages): `core.entailed = 0`, `core.status = unknown`,
    `closure.derived = 0`, `entails.count = 0`. A deductive core is a checked
    rule with distinct premises; an identity pair is a duplicate, not a
    derivation. The natural book's **real derived core is 0%**; the authored
    closed corpus `claim-combined.md` is **111 / 265 = 41.9%** chains, UDR 0,
    `checked`. The next prose law is a **natural-prose derivation reader**, or
    a corpus that states its closure; another duplicate count is not a core.
    Falsifier: an identity pair is counted as an entailment, or a natural text
    with a stated chain still derives 0.

321. **The peephole line-law class is retired; the next major capability is a
    relation, then a measured prose ceiling.** Decision 0192, corrected by the
    C1 source audit: **(c) `analyze_constraints` is NOT an equi-join.** Its
    inner `&grades[i..]` is correlated with the outer `i`
    (`independent_inner = false`), `ga == gb` selects the diagonal rather than
    joining two collections, and the cost is in `same_grade_satisfies` /
    `cross_grades_cancel` (full blade products). A multi-arm `JoinBody` is
    ~410-610 LOC and still O(G²); the claimed O(N·M) -> O(N+M) is false. The
    correct outcome is a **named refusal**; the code-side target is a true
    equi-join (two distinct collections, an equality key) or a per-grade
    memoization pair-fold. (d) is the live step: audit 100 stratified
    sentences; at >= 5% add `def_eq` spiders and structural clause projection,
    else record the natural-prose floor (**0% real; the 18 are identity
    pairs**). (a) generator, (b) LGG, and new text splicers are deferred with
    triggers. Falsifier: a true equi-join site is refused for a spelling
    reason; the audit finds >= 5% derivable but only ad-hoc English rules can
    reach it; a const fn gets an iterator proposal.

322. **Natural expository prose states facts once, not their closure.** The D1
    audit (50 whitepaper + 50 Undivided sentences) found **0/100 derivable**
    under the six-rule closed set; 12 close-misses, the strongest modus tollens
    (adding it gives 1%). The natural-book core is **frozen at 0%** (the
    recorded 18 are identity pairs), and `def_eq`/clause projection for natural
    prose is deferred. The derivation that does fire is the **one-order join**:
    prose ↔ code/manifest specs, where the closure is stated, with two
    citations; `claim-combined.md` **41.9%, UDR 0** is the positive control.
    Falsifier: a natural text with a stated two-premise chain derives 0, or a
    prose↔code/manifest pair with a stated contract fails the two-citation
    check.

323. **A satisfied contract is a two-span proof, not silence.** The contract
    locator exposes `ContractProof { name, doc, body, law }` for
    `Verdict::Satisfied`; a proof is not a finding and a refusal is not a
    proof. The locator skips attributes (`#[inline]`, `#[must_use]`) between
    the doc block and the `fn`: Clifford's `#[inline]` hid every contract and
    the scan was 0/0/0. Measured after the fix: `crates/clifford` **5 proven,
    7 pairs, 8 refusals**, `clifford-codegen` **2 proven, 0, 0**. First product
    proof: `Multivector::basis_vector`, doc `# Panics Panics if i >= S::DIM` at
    `algebra/multivector.rs:221` vs `assert!(i < S::DIM, ...)` at `:247`, law
    `guard`; covering test `test_basis_vector` green. The 7 pairs are real
    `# Safety`-on-safe-fn findings (`wrappers.rs` `new_unchecked` family), not
    proofs. Falsifier: a satisfied pair cites one side, a refusal is called a
    proof, an attribute hides a contract, or silence is reported as a proof.

324. **A per-grade memoization of a pair dispatch is a measured loser; the
    blade product is the cost.** `analyze_constraints` recomputes
    `blades_of_grades` per pair; memoizing each grade's blade set (the
    differential is green) is slower at every common dim: memo vs per-pair
    **44/19, 245/225, 2,578/2,312, 16,970/9,621, 104,907/97,806 us** at dim
    4/6/8/10/12. The repeated blade set is not the dominant term; the
    O(4^dim) product scan is the lower bound. The site is a pair dispatch, not
    a join. The next code target is a **true equi-join** (two distinct
    collections, an equality key) or a math characterization; a memo is not a
    win. Falsifier: a measured site where the memo wins, or a pair dispatch
    called O(N+M).

325. **A cancellation is not grade-only; the blade sign carries the metric and
    the overlap.** A grade-only closed form for `analyze_constraints` is false:
    in Euclidean 3D, `e12*e13 = -e23` while `e13*e12 = +e23`, so the sign
    relation is not `(-1)^{ab}`; the `ProductTable` is the authority, and a real
    closed form needs the signature. The per-grade memo is a measured loser
    (rule 324). The product cross-projection scan covers the whole Clifford
    workspace: **1,479 bodies, 4 operations (0.27%), 1 fusion site; 7 proven,
    7 pairs, 8 refusals**, the refusals all named `unresolved callee`; the
    pairs are `# Safety` on safe functions. Falsifier: a grade-only formula
    matches the table on every blade pair, or a proof cites one side.

326. **A fusion site disappears from the census when its rewrite lands.** The
    Clifford workspace census reported exactly **1** fusion site:
    `signature.rs:signature`, the 3-count run (the `pair` chain with the `&m`
    binders). It is consolidated with the `spans_all_grades` histogram on branch
    `rheo/product-rewrites` (`c8c2f19`, `4578d40`): signature tests **9/9**,
    discovery **50/50**, `check` **exact**, both files **already canonical**,
    and the census is now **0 fusion sites** (1,479 bodies, 4 operations
    0.27%). A site is a projection, not an applied rewrite. The branch is
    **fast-forwarded into Clifford local `main` (`4578d40`)**, not pushed; the
    component branches remain. A signature-aware per-pair formula is not a
    speed win (the table lookup is O(1), the formula is O(popcount), the loop
    is O(4^dim) blade pairs); a real win needs a grade-level classification
    theorem, unproven. Falsifier: the census still reports a site after its
    rewrite, or the covering test fails.

327. **A cancellation is an overlap-parity law; the non-null overlap is the
    bound.** For any signature, the achievable non-null overlap of two grade-g
    blades is `max(0, 2g-n)..=min(g-1, m)` (cross:
    `max(0, ga+gb-n)..=min(ga, gb, m)`), where `m` is the nondegenerate
    dimension; a null shared index zeroes the pair. The pair cancels iff the
    overlap parity matches the reverse/koszul parity; a range with both
    parities contains a conflict. `analyze_constraints` uses the formula for
    every signature; `ProductTable` is the differential oracle. It agrees for
    Euclidean/Minkowski dims 2..=6 and for PGA(3)/CGA(3)/a custom null metric;
    **2.1us vs 138.9us at dim 6**. The table's swap loop stops at bit 6
    (`e7*e8` signs are wrong); the formula extends. The PRs are merged into
    `main` (`4567c7d`) after a clean-clone audit and pushed to
    `jadbox/clifford`. Falsifier: a grade pair or signature where the formula
    and the table disagree, or a conflict built from the table's high-dim bug.

328. **A generated projection is deduplicated by the generator, not the
    output.** The 20-function `sandwich` audit found **4,366 terms / 2,665
    unique = 1,701 duplicate monomials (39%)**, zero cancelling. The generator
    keyed `v_i * x_j * v_k` by the ordered pair, so the commuted
    `v_k * x_j * v_i` was a second term; one normalized key combines them. The
    gate `no_sandwich_field_repeats_a_commuted_monomial` is red-before (the old
    key repeats `("rx","rx","rz")`) and green-after. All 15 projections
    regenerate: `traits.rs` **415,309 -> 349,705 lines (-15.8%), 21.94 -> 18.32
    MB (-16.5%)**; `conformal3` 202,260 -> 154,282 (-23.7%); the `clifford` lib
    is **1,630 passed**, fmt clean, and a clean clone agrees. The `minkowski2`
    drift is closed: the spec declared the physics convention while the runtime
    `Minkowski2 = Cl1_1_0` is the math order; the spec is aligned to the
    runtime, regenerated, and **minkowski2 53 passed**; the physics convention
    is deferred. The generated code, not the human source, is the projection;
    the generator is the target. Falsifier: a commuted duplicate returns, or a
    regenerated projection fails its suite.

329. **A noun/verb homograph is a noun in a class clause; a plural
    noun/adjective object is a class.** The negative/particular parsers used the
    raw verb set, so `No trees are animals`, `All cats are felines`, and
    `Some plants ...` were refused as event clauses. A token that is also a
    noun is the noun; a real verb still refuses. A plural noun+adjective object
    after `are` is a definition (`All cats are felines`), while a singular bare
    adjective stays a property (`Variables are local`). Measured on the closed
    syllogism corpus (29 triples, `claim-syllogism.md`): **10 -> 32 chains**,
    87 admitted, **36.8% core**, 28 removed, sound. The class/property control
    is 41.9%, the natural book 0/100. The 40-doc gold (43) and the lib (173)
    stay green; the bohm 9 wrong is pre-existing. Falsifier: a noun homograph
    refuses a class clause, a real verb is admitted, or a singular bare
    adjective becomes a definition.

330. **Modus tollens is the dual law, and the auxiliary is not identity.** A
    guarded claim (`When C, S` / `If C, then S`) and an asserted `not S`
    derive `not C`. The proposition's identity is its subject and predicate
    object; a copula/modal's tense is not identity, so `will bark` and
    `did not bark` share `the dog barks`. A negated subject, a content-verb
    negation (`cannot crack`), a negated consequent, or a conclusion line is a
    named refusal. Measured: the Wikipedia *Modus tollens* dog argument is
    **1 derivation**; the Undivided book and the whitepaper are **0**
    (their arguments are modal paraphrases, not `If C, S` + `not S`), so the
    natural-book floor stays 0. Test `modus_tollens_receipt` (7). Falsifier:
    a denying-the-antecedent or affirming-the-consequent argument derives, or
    a content-verb negation is admitted as the premise.

331. **A deontic modal is a requirement, not a hedge.** The claim gate's
    candidates are epistemic/reported (`would`, `could`, `might`, `perhaps`,
    `think`, `plan`), not deontic: `must`/`shall`/`should` assert a
    requirement, so they are admitted. The event gate keeps the full modal set
    (a modal event is hypothetical). Measured: the Undivided book **candidate
    1702 -> 1488, essential 2540 -> 2731**; the whitepaper **455 -> 417,
    1111 -> 1153**. The span cut on doc-036 falls **12.47% -> 9.43%** because
    the ledger is more complete — the correct trade, since a requirement is a
    distinction and the layout cut is a projection. Frozen holdouts unchanged.
    Test `a_deontic_modal_is_a_requirement_not_a_hedge`. Falsifier: a hedged
    claim is admitted, or a requirement is called a candidate.

332. **A product variant is a grade law over one pair enumeration.** `Mul`,
    `exterior`, `left_contract`, and `right_contract` in
    `clifford/src/algebra/multivector.rs` were the same double loop over blade
    pairs with a different result-grade predicate (and, for the contractions,
    a pre-skip). `product_filtered(pre, keep)` states the enumeration once;
    `Mul` passes `|_,_| true`/`|_,_,_| true`, and the three variants pass their
    grade law. Measured: **37 insertions / 90 deletions = net -53 lines**;
    `clifford` **1,630 lib + 236 doctest/proptest** green; clippy 0, fmt
    clean; landed on `main` `4de84b3` (pushed to `jadbox`). This is a
    higher-fold code reduction, not a 25-50% crate claim, and the pre-skip is
    preserved so a contraction still skips `product` for a disallowed pair.
    Falsifier: a variant's pair enumeration returns, or a product differs on
    the algebra suite.

333. **A purpose-conditional and a factive frame are premises.** `in order to
    C ... would require that S` is `C -> S` (a necessary condition), and
    `it is clear/evident/obvious that S` asserts `S` (the frame is
    meta-discourse). A parenthetical adverb inside a negation (`not, in
    general, X`) and a reference adjunct on the subject (`X as given in
    (11.2)`) are provenance, not identity. Measured on the Undivided Universe's
    B29 argument (p244): the book's first natural-prose derivation,
    **0 -> 1 modus tollens** (`be consistent` denied); the whitepaper stays 0.
    The page's conclusion is a paraphrase (`cannot be made consistent`), so
    `stated = false`: the derivation is surface-exact. `rheo-reason` 594,
    `compact_render` 44, frozen holdouts unchanged, clippy 0. Falsifier: a
    `possible that` frame asserts its complement, or the purpose form is read
    as the matrix clause.

334. **`This implies that S` is the nearest claim plus a stated implication.** A
    demonstrative implication takes the nearest preceding complete declarative
    claim as its antecedent (the render's nearest-sentence rule); a
    relative-clause fragment or an imperative is not an antecedent. The matrix
    selector now reads a content verb directly before `that` as the clause's
    verb (`This implies that the particle can ...` is about `implies`, not the
    complement's `can`), and a bare demonstrative is a valid subject. Measured
    on nine books / 30,154 specs: **45 derivations** (book 20, implicate 19,
    bash 4, rust 2; whitepaper/html5/dzogchen 0), up from 3. The B29 modus
    tollens survives. `compact_render` 44, `rheo-reason` 594, frozen holdouts
    unchanged, clippy 0. The antecedent is a heuristic (the nearest sentence),
    not a resolved referent; `stated` is surface-exact. Falsifier: a fragment
    or an imperative is an antecedent, or the matrix is the complement's
    auxiliary.

335. **A non-specializing wrapper delegates; it does not re-emit.** A wrapper
    impl (`Unit`/`Bulk`/`Unitized`/`Ideal`/`Proper` over a type) is a
    constraint-specialized product. When the constraint removes no term, the
    body is the inner product with `as_inner()` access, so the generator
    delegates (`self.as_inner().method(rhs)`); when it removes a term, the
    specialized body stays. A per-function monomial scan over the 15 generated
    `traits.rs` finds **0 duplicate products** beyond the sandwich, so the
    wrapper was the remaining duplicated body. Measured: **3,883 insertions /
    24,464 deletions = net -20,581 lines**, **18.32 -> 17.33 MB (-5.4%)**;
    `clifford` **1,630 + 236** green, clippy 0, fmt clean; `main` `be59ec5`,
    pushed to `jadbox`. **Sandwich/Antisandwich** (a 3-factor product) is the
    same law: a non-specializing versor wrapper delegates, **net -169 lines**
    across the four versor algebras, `main` `f835486`, suite green. The
    `Transform` wrapper is required impl scaffolding (a one-line delegation),
    not waste. Falsifier: a term-removing wrapper is delegated, or a
    delegated product differs on the algebra suite.

336. **A generated-code reduction is a first-class win.** The generator is the
    super-compiler's projection; the emitted tree is the shipped code, so a
    generator-level dedup that shrinks it or lowers its work/allocations is a
    real optimization and a **default** target (`compact`/`simplify`/
    `optimize`), not a lesser category. A reduction is discounted only when it
    does not shrink or does not pass the suite, never because its source is
    generated. The sandwich dedup (-15.8% lines) and the wrapper delegation
    (-20,581 lines, -5.4% bytes) are wins of the same kind as a human cut.
    Falsifier: a generated-code cut is discounted for being generated, or a
    generated file is edited by hand instead of its generator.

337. **A logic corpus states its premises; the conditional's comma is not
    required.** The forallx Calgary arguments (CC BY 4.0, pinned at
    `tests/gold/logic-forallx-arguments.md`) assert premises and a conclusion.
    `If C then S` without a comma is the same conditional as `If C, then S`
    (`then` is the boundary), and a negative consequent is modus tollens too
    (`C -> not S`, asserted `S`, give `not C`). Measured: the valid forms
    derive **3** (1 modus ponens, 2 modus tollens); denying the antecedent and
    affirming the consequent derive nothing; the five remaining need a named
    law (disjunction, definition, a class syllogism, an unconnected
    conclusion). The natural books gain 0 (they do not assert conditionals).
    `rheo-reason` 594, `modus_tollens_receipt` 8, `compact_render` 44, frozen
    holdouts unchanged, clippy 0. Falsifier: a comma-less conditional refuses,
    or an invalid form derives.

338. **A full-clause disjunction is a syllogism; an elliptical one is a named
    boundary.** `Either A or B` where both A and B carry a verb is a
    disjunction fact; an asserted `not A` gives `B`, and `not B` gives `A`
    (both orders). An elliptical disjunct (`Either the butler or the gardener
    did it`, `Either Elizabeth is in Massachusetts or in DC`) shares a subject
    or predicate, and the reader refuses it by name rather than reconstructing
    the ellipsis. Measured: the clean form derives both orders; the forallx
    corpus's two elliptical disjunctions derive 0 (the boundary), and its
    valid modus ponens/tollens stay 3. `rheo-reason` 594, `logic_corpus` 3,
    frozen holdouts unchanged, clippy 0. Falsifier: an elliptical disjunct is
    reconstructed, or a full-clause disjunction refuses.

339. **A push join is a probe plus an append; the order is the obligation.** The
    same join theory certifies both bodies: a count plan probes and increments,
    a push plan probes and appends the projection. The output order is the
    nested loop's order (outer, then inner), so the `order_preserving_probe`
    obligation and a compiled differential (169 pair lists; a reversed inner
    probe and a wrong value die) are the proof, not a line count. Measured: the
    push applier emits the `HashMap<_, Vec<_>>` build + probe (**lines 8 -> 14**,
    `Quad -> Linear`, `obligations 6/6`, re-read ok), the fixture's covering
    test is green, and the differential is `Live` with both mutants dead.
    `rheo-reason` 594, `join_theory` 1, `join_apply` 2, clippy 0. Falsifier: a
    push plan is accepted without the order obligation, or a reversed probe
    survives the differential.

340. **A `let` in a loop body is a binding, not a `sets`.** The loop-statement
    reader took any `=` for an accumulator update, so `for x in xs { let y =
    *x; }` read as `sets `let y`` and `synth` refused (an assignment needs a
    place). The binding is refused there and the composed reader owns it. A
    terminated call is a step (`g(xs);`); an unterminated call is the body's
    value (`g(xs)`); both round-trip. Measured: `terminator` 3 (braced binding,
    loop binding, call step/value); the workspace round-trip is **exact 5298,
    wrong 0** (was 5297); the sentence-loss ratchet is recorded at **16**
    (`rheo-serve/src/lib.rs:1119 intent`, a pre-existing new body), not 15.
    Falsifier: a loop binding is a `sets`, or the re-emitted value gains a `;`.

341. **A class-inclusion cue is a definition.** `X is a kind/type/sort/form/
    species/class/category/instance/subset/variety/genre/branch/family of Y`
    states `X is Y`. The cue consumes the sentence, so the generic copula never
    keeps `type of Y` as the object; `member`/`part`/`example` are not subclass
    relations. A particular or pronoun subject refuses. Measured: the natural
    intellspot page goes **0 -> 1** entailment (`A robin is a type of bird` +
    `All birds have feathers` -> `A robin has feathers`), essential 133,
    unparsed **67 -> 66**, render sound; the chain fixture derives
    `robin -> animal`; `rheo-read` lib 176; clippy 0. Falsifier: a cue keeps
    `type of` as the object, a particular/pronoun subject is admitted as a
    class premise, or a `member`/`part` sentence is read as a class.

342. **A property clause's trailing parenthetical is an aside.** `four right
    angles (90 degrees)` states the property `four right angles`; the aside is
    dropped before tokenization **only in a `has`/`have`/`had` clause** (a
    unit/measure qualifier), so the rest of the ledger keeps its text. A
    mid-sentence parenthetical stays. Measured: the natural square/rectangle
    property chain fires (`A square is a type of rectangle` + `All rectangles
    have four right angles` -> `A square has four right angles`), intellspot
    **1 -> 2** entailments; Undivided essential **2844 -> 2842**, claims
    **4058 -> 4054** (cleaned property objects, not lost), whitepaper unchanged,
    doc-036 span cut **9.18%** unchanged, render sound; `rheo-read` lib 177,
    `compact_render` 44. A broad strip (every clause) was a measured loser:
    Undivided essential **2844 -> 2810**, claims **4058 -> 4010**; reverted.
    Falsifier: the strip drops a clause that carries a verb or object, or a
    mid-sentence parenthetical is dropped.

343. **A multi-word cataphoric label splits its claim.** `Example of a Sound
    Argument: Premise 1: All squares have four equal sides` is two labels and a
    claim, not one `rule`. The label cue may sit in a label of up to 6 words
    (rule 101's cap was 4), and the count is apostrophe-aware (`Let’s` is one
    word). Measured: the sound-argument square chain fires (`Premise 1: All
    squares have four equal sides` + `Premise 2: The shape in front of me is a
    square` -> `... has four equal sides`), intellspot **2 -> 3** entailments;
    whitepaper essential **1175 -> 1176**, claims **1646 -> 1648**, Undivided
    unchanged; Go ch2 **P=39/52 (75%), R=85%, F1=80%** once the gate counts
    distinct clauses (a clause parsed by two patterns was double-counted; rule
    35). A line-broken colon (`:\n`) was tried and **reverted**: it split
    line-broken labels into duplicate rows and dropped Go ch2 precision to
    39/57 (68%). `rheo-read` lib 178, `compact_render` 44. Falsifier: a
    dialogue/thought frame splits, or a label is glued into the subject.

344. **A universal deontic instantiates over its class.** `All employees working
    in the lab must wear safety goggles` + `Dr. Evans is an employee working in
    the lab` -> `Dr. Evans must wear safety goggles`. The class matches by
    head-noun lemma (`employees` = `employee`) plus the modifier phrase; the
    conclusion must be a **stated** `rule` on the same page, so the law marks an
    attested claim and never invents one. Measured: the natural intellspot
    employees/goggles chain fires (**rule-inheritance=1**; page law coverage 3
    property + 1 rule); a mismatched class (`Evans is a manager`) derives
    nothing; Undivided/whitepaper entailments are unchanged (18/7);
    `rheo-read` lib 178, `kind_of_chain` 4. Falsifier: a mismatched class
    inherits the rule, or a conclusion is marked without being stated.

345. **A pronoun instance is not a class; a label line and a parenthetical title
    are passages.** The human/oxygen argument (`All humans need oxygen to live`
    + `I am a human` -> `I need oxygen to live`) needed four small laws: a
    numbered title ending in a parenthetical (`7. The Classic Syllogism
    (Mortality)`) is still a heading; a cataphoric label line ending with `:`
    (`Example of a Sound Argument:`) is its own passage; `am` is a copula; and a
    pronoun + determiner noun (`I am a human`) is an **instance** claim, which
    joins property/rule inheritance but never the class closure (the closure
    indexes definitions only). Measured on the block-preserving intellspot
    extraction: **3 property + 2 rule** edges (sound argument, square/rectangle,
    robin; humans/oxygen, employees/goggles), render sound; Undivided essential
    **2842 -> 2863**, claims **4054 -> 4079**; whitepaper essential **1176 ->
    1184**, claims **1648 -> 1665**; `rheo-read` lib 179, `kind_of_chain` 5. A
    mismatched instance (`I am a robot`) inherits nothing. Falsifier: an instance
    seeds the class closure, or a label/heading is glued to its claim.

346. **A guard arm is not a flag row.** The arm recognizer read
    `value if value.starts_with('-')` as a flag arm and emitted it as a row,
    producing an unclosed `parse_common`; `read_arm` now requires a quoted-flag
    pattern (`"--x"`, `"-x" | "--x"`). Measured on the pre-fold `route.rs`
    (923 lines, `510ba162^`) in a HEAD worktree (live verb present): `find` -> 6
    rows, `emit_at` **923 -> 891**, the emitted body re-reads, and
    `cargo test -p rheo-cli` is green (53 `--test ask`, 4 `--test code_apply`,
    94 lib); the cursor mutant (`*index += 2` -> `+= 1`) is killed by
    `the_flag_table_parses_repair_and_defers_ask_flags`. 3-tuple: applied/known
    **1/1**, dead/seeded **1/1**, function **170 -> 128 (-42, 24.7%)**, file
    **923 -> 891 (-32, 3.5%)**. The live batch `simplify . and overwrite` on the
    reconstructed file reverted on a `--test ask` failure; the emission in
    isolation passes, so the batch failure is a separate harness issue, named
    not hidden. Falsifier: a guard arm is read as a flag row, or an emitted body
    fails the re-read.

347. **The write gate runs the covering scope, not the whole crate.** A
    rewrite's oracle is the test that names the rewritten function. The
    `CrateContext` records whether the covering text is a unit region (`--lib`,
    or `--bins` for a bin crate without `src/lib.rs`) or an integration binary
    (`--test <stem>`); the batch gate runs only those scopes, serially. A
    written function with no covering scope falls back to the whole suite (the
    existing refusal path). Measured: the pre-fold `route.rs` (923 lines,
    `510ba162^`) now **folds live** (`simplify ... and overwrite`, 923 -> 891)
    instead of reverting; the cursor mutant (`*index += 2` -> `+= 1`) is killed
    by `the_flag_table_parses_repair_and_defers_ask_flags` (93 passed / 1
    failed; restore 94 green). The whole-crate gate had selected 8 unrelated
    flaky `ask` discovery tests. Falsifier: the gate runs a scope that does not
    name the function, or a rewrite is accepted with no covering test.

348. **An intransitive modal is a rule; the discourse marker is not the
    subject.** `All cats can fly` has no object, so the modal branch refused it;
    the modal + verb is the whole predicate (`rule(cats, can fly, "")`), and the
    modal subject uses `subject_phrase`, so `Therefore, Fluffy can fly` is about
    `fluffy`. Measured: Undivided essential **2863 -> 2867**, claims **4079 ->
    4087**; whitepaper essential **1184 -> 1191**, claims **1665 -> 1682**;
    doc-036 span cut **9.18% -> 8.53%** (the fuller ledger retains layout; the
    recorded trade under decision 0191), render sound; `rheo-read` lib 180,
    `compact_render` 44, `prompts_holdout` green. Falsifier: an intransitive
    modal is refused, or a discourse marker stays in a modal subject. **Named
    boundary:** the cat/Fluffy chain still needs a parenthetical-aside
    normalization; that normalization regressed the frozen `prompts_holdout`
    and the doc-036 floor, so it was reverted.

349. **A clause aside after a terminal is its own sentence.** `Premise 1: All
    cats can fly. (We know this is false) Premise 2: Fluffy is a cat.` — the
    parenthetical is a clause aside, not the next label's opening. It is its
    **own sentence** (its clause is kept as a claim where it parses), and the
    next sentence starts after it. The guard is a whole parenthetical containing
    an auxiliary, followed by a capital: a citation (`(Bohm, 1980)`) or a label
    (`(FALSE Premise)`) is not a clause aside. Measured: the cat/Fluffy chain
    fires (`Fluffy is a cat` + `All cats can fly` -> `Fluffy can fly`), the
    frozen `prompts_holdout` stays green, and the Undivided is **2867 / 4085**
    (the aside is kept; a skip lost 21 essential and was rejected); whitepaper
    **1191 / 1682**; doc-036 span cut 8.53% (floor 840); intellspot **3
    property + 3 rule** edges. Falsifier: a citation is read as a clause aside,
    or the aside's next label is glued.

350. **A conditional identity is not an assertion; a disjunction is a claim; a
    signed atom is a predicate claim.** Three long-red `rheo-read` gates were
    stale tests, not engine bugs. Absorption derives `A -> (A and B)`, so its
    `consequent` is a conditional, not an asserted conclusion; the invalid-form
    guard checks only the asserting rules (modus ponens/tollens).
    `project_claim` normalises a disjunction to `Either A or B.`, and
    `render_prose` now renders it (the half-doc round-trip closes). `signed_claim`
    signs predicate claims only, so the Undivided denominator is **5379
    predicate / 5534 specs** (155 event/disjunction specs are not claims), all
    signed. `logic_corpus`, `prose_half`, `signed_claims` are green; `bohm_gold`
    remains the documented input loss (OCR calibration). Falsifier: a
    conditional is counted as an assertion, a disjunction spec does not render,
    or a predicate claim is unsigned.

351. **An irregular plural that is also a noun lemma is the singular in a class
    chain.** `men` is a WordNet noun lemma, so `noun_lemma("men")` returns
    `men`, and `Socrates is a man` + `All men are carrots` did not chain. A
    closed irregular-plural table (`men`->`man`, `women`->`woman`,
    `children`->`child`, `people`->`person`, ...) is applied in the class lemma
    (the derivation and the class closure), never the general `noun_lemma`, so
    `rose` stays a flower. Measured: the forallx `Socrates -> man -> carrot`
    chain fires (`definitional-chain`); `logic_corpus` and `kind_of_chain`
    receipts are green; the books are unchanged (Undivided 2867/4085,
    whitepaper 1191/1682); `rheo-read` fails only `bohm_gold` (input loss).
    Falsifier: an irregular plural is kept in a class bridge, or a noun lemma
    that is not an irregular plural is singularized.

352. **A synonym definition is a labelled derivation, not a new fact.** `Priya
    is an ophthalmologist` and the stated `Priya is an eye doctor` name one
    distinction; the derivation (`synonym`) cites both claims, and the WordNet
    synonym is the lexicon witness. Only a **stated** conclusion is marked, so
    the law never invents a claim; a non-synonym name (`carpenter`) derives
    nothing. Measured: the forallx `Priya -> eye doctor` edge fires (`synonym`);
    the books are unchanged (Undivided 2867/4085, whitepaper 1191/1682,
    `synonym=0` on them); `kind_of_chain` 8, `logic_corpus` 3, `prompts_holdout`
    green; `rheo-read` fails only `bohm_gold` (input loss). Falsifier: a
    non-synonym is derived, or a synonym claim is admitted without the stated
    conclusion.

353. **A missing answer is not a missing input; name the OCR.** `bohm_gold`'s
    nine "missing quote" failures are **answer selection**, not input loss. The
    OCR at `/mnt/storage/opencode/rheo-llm/undivided/implicate.txt` contains each
    expected excerpt at the gold's page (`unsatisfactory features` p352,
    `paradoxical features of the EPR experiment` p351, `particle and field
    beables` p352); the scanned `~/Downloads/books/The_Undivided_universe.pdf`
    has no text layer (`pdftotext` yields 407 bytes). The reader answers
    `what is X?` with a **definition** on another page, so the gold's specific
    passage is not in the reply. The gate is a named answer-selection gap, not a
    lost corpus. Falsifier: a gold excerpt is absent from the OCR, or the PDF
    yields a text layer.

354. **A definition keeps its passages; the passage list is wide enough to cite
    the term's discussion.** `what is X?` keeps the term's passages as evidence
    beside the definition (the old law cleared them), and `rank_passages` caps at
    **30** (was 10). Measured: `bohm_gold` **12 -> 16 / 21** with **0 false
    citations**; a cap of 50 reaches 17/21 but produces **31 false citations**,
    so 30 is the widest sound width. The remaining 5 (wave function, EPR,
    Gell-Mann/Hartle, Bell, and one) are the gold's pages below the rank or the
    12-mention entity cap, a named retrieval gap. `prompts_holdout` green, the
    `reply` policy tests green; only `bohm_gold` still fails. Falsifier: a wider
    cap introduces a false citation, or a definition drops its passages.

## Working method

> Tip: If you get stuck, stop and consider the hardest cases. Critique your
> assumptions. Then self-validate critically and update the docs. Confirmed
> design belongs in `docs/whitepaper.md`; status and new work belong in
> `tasks.md`.

> Tip: Work with elegance and clear-mindedness. Write code like a zen master:
> minimal conditionals, no magic numbers. If stuck, hold a brainstorming
> session between John Carmack (smallest thing that ships and can be measured)
> and Prof. Basil Hiley (the whole is prior to its parts). Record the losers.

> Tip: Reflect on the current state, then design the next step with zen clarity.
> Avoid Cartesian atomism; seek one law with many lawful projections. Use
> counterfactuals to test the design, then continue.

> Side note: for a second opinion on difficult math, ask Hydrogen (see
> `skills.md`). It is expensive and fallible. Give it the whitepaper,
> `docs/philosophy.md`, and the relevant note. Be critical of its answers.

> **Stuck on a hard bug or no ready solution?** Ask Neon (`skills.md`):
> `agy -p "..." --model gemini-4-neon --mode plan`. Only after a genuine
> attempt. It is advisory; verify against the source or a measured gate.

> **Iteration hygiene.** Commit a green baseline before a risky refactor, so one
> `git checkout -- <paths>` restores a known state. Keep the core dependency-free
> enough to test in seconds. Reserve the full corpus runs for a gate.
>
> **The root is a virtual workspace.** `members = ["crates/*"]` covers every
> crate, so a bare `cargo build` and `cargo test` at the root include every
> member. The engine (`rheo-reason`) and its tests live in
> `crates/rheo-reason`. Add a crate by creating `crates/<name>/Cargo.toml`;
> there is no member list to edit and no `default-members` to drift.
>
> **A gate run is strict.** Gold tests skip when a corpus or lexicon is absent,
> so a green `cargo test` can mean nothing ran. Run
> `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` to turn a missing input into a
> failure.
>
> **Do not run `cargo fmt --all` here.** It follows the `rheo-algebra` path
> dependency into `../dzog3d` and tries to parse that workspace's in-progress
> files. Format this workspace by name:
> `cargo fmt -p rheo-reason -p rheo-effect -p rheo-py -p rheo-host -p rheo-serve -p rheo-build -p rheo-cli -p rheo-read -p plugin-api -p plugin-formalities -p plugin-bash -p plugin-calc -p plugin-lp -p plugin-lsp -p personality-plugin -p world-plugin -p rheo-math -p rheo-library -p rheo-repair -p rheo-probability`.

## Documentation: the whitepaper is the source of truth

`docs/whitepaper.md` is the single authoritative statement of the design. Any
high-level change — a new fragment rule, a proof/retraction law, a provenance
tier, a geometric bridge, or a measured constraint — must land in the
whitepaper in the same work. If code and the whitepaper disagree, fix the
whitepaper first (or label the code an unconfirmed experiment). Never let the
whitepaper lag the code.

**The whitepaper states laws; `tasks.md` records progress.** Do not put current
progress numbers in the whitepaper — no live recall/precision, pair counts, or
miss-class breakdowns. Those belong in `tasks.md`, which is the measurement log.
The whitepaper may state a design boundary in words (what the law covers, what
it refuses) and cite the log for the current figure.

## Test targets

- `implicatemodel` is a failed project: do **not** use it as a test target. A
  one-off receipt may live on its own branch (`rheo/hud-rows`, `3e0b5d54`);
  never edit its main tree.
- `../dzog3d` is the active external target: test a rewrite in a separate
  worktree/branch, never its main tree, and merge only with authorization.
- Dogfood **rheo on itself** first. A self-reduction with an identical ledger
  and a green covering scope is the default receipt (the compact invariance
  cache is the first: 108.9s -> 88.5s, 20/20 output keys identical).

## Storage

Heavy corpora live under `/mnt/storage/opencode/rheo-llm` or another local data
directory, never under `/tmp/opencode`. `/tmp` is tmpfs and has wedged the
machine before.

- The Kiwix `wikipedia_en_top_nopic` ZIM is about **2.75 GB**; keep it out of
  the repository.
- Extracted book text and OCR output live under `corpora/text/` (git-ignored).
- Keep `/mnt/storage/opencode` under **10 GB**; prune failed windows whose
  verdict is already recorded. A clean-gate worktree's `target/` is heavy
  too: point `CARGO_TARGET_DIR` at storage or prune it; `/tmp` is tmpfs.
- A single dense run may exceed the budget transiently; prune it before the
  next window.

## Delegation

**Always run subagents in the background.** Do not stop work to wait for one;
continue on non-overlapping files and integrate their reports when they arrive.
Launch independent read-only investigations freely; keep edit subagents on
disjoint files. Foreground only when a subagent's result genuinely gates the
next edit.

Delegate in small chunks. Include the context and the limits of what to touch.
Review the work and connect it to the active task.

## Standing guidance

- **Reason, do not hard-code.** A prompt is answered from laws and attested
  facts. A per-phrase or per-language table is a last resort with a named
  falsifier, never a hidden branch.
- **One law, many projections.** Prefer an adapter-driven dispatch (extension →
  language, contract → effect class) over parallel lists that drift.
- **Dogfood as a Gödel machine.** Run rheo on its own prose and code; adopt a
  self-rewrite only when a measured gate proves it better. Read the answer
  before acting; rheo never writes project files directly.
- **Parallel by isolation.** Independent read-only research goes to background
  subagents; edits stay on disjoint files. Give each a scope and a boundary.
- **Docs by altitude.** Laws and design go to `docs/whitepaper.md`; measurements,
  losers and status to `tasks.md` and `log.md`. Never progress numbers in the
  whitepaper.
- **Stuck ≠ guess.** Consult `docs/brainstorming.md`, then Neon (`skills.md`).
  Prefer a named refusal or `Unknown` over a plausible answer.
- **Observability before archaeology.** When a bug resists, add a verbose trace
  that follows the logic, then fix the law it exposes.
- **Elegance is robustness.** The foundation is long-lived: remove duplication,
  name the invariant, keep the smallest exact fragment green.
