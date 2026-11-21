# rheo-llm — interface to the rheo-reason engine

Exact, provenance-native reasoning over a discourse complex.

`rheo-reason` is the engine crate: facts, rules, closure, intervals,
retraction, branches, and proof certificates. `rheo-llm` is the interface
binary and translator layer: it turns a book or manual into clauses, admits
only gated candidates, and answers queries against the engine. The engine has
no learned weights; the translator is measured separately.

**Status:** v0.1 baseline. The flat reasoner, intervals, retraction, branches,
scale join, `.rheom` certificates, `check`, JSON/proof output, retrieval controls,
and the closed-lexicon translator gold are measured. The materialized table is
the only query path; R4.1 lazy/BM25/BFS were measured and the lazy path deleted.
R4.2 is complete: 10k peak RSS is **46.9–47.4 MB** memory-only and **47.7–48.1 MB**
with the broad query/truth harness. R6.1 held-out translation is measured:
**P=R=F1=1.0000** on 70 covered atoms, **57/57** refusals, **70/70** spans, and
**55/55** engine oracle clauses. R2 unit propagation is measured: **132** guards,
join nodes **19,283 → 2,117 (9.11×)**, pointwise/state equal, **67/67** proof
steps. R3.2's lazy `BranchView` drops 100 held branches from **1.84 GiB to 4 KB** at
identical state/proof hashes. R3.2b shared assumption pages cut 100 affected
branches from **1.946 GB / 90.41 ms** per branch to **0–16 KB / 0.109 µs**
creation, with peak RSS **40.4×** lower and state/pointwise/proof hashes equal
to a full rebuild; retraction and negation stay on the snapshot. Proof roots are canonical: all rule supports are kept, and rule order does not change the root signature. R6.2's
deterministic gate and local Qwen3VL-8B proposer each cover the **12/12**
previously uncovered records with **5/5** undefined refusals and gate P/R
**1.0000**. Predicate-local retraction is
measured: 100 retractions on 10k **p95 23–27 ms across runs**, with state/pointwise/proof
hashes equal to a full rebuild. Sort-aware aliases refuse disjoint-sort merges
at parse time. The real-text HTML5 paraphrase corpus preserves state/pointwise
under compaction (rule 2.67×, body 2.75×, clause 2.16×). Stratified
negation-as-failure is implemented with an explicit `closed predicate/arity.` declaration; negative dependency cycles are rejected and branch assumptions are labelled `Hypothesized` with `Hypothetical` consequences, leaving `Predicted` for actual forecasts;
the `.rheom` checker re-checks absence. Declared-sort validation refuses
undeclared predicate sorts and cross-sort constants/variables. Quoted constants
with escapes round-trip through canonical keys and `.rheom`. Schema errors cite
their physical source lines. The 20-program R0 gold corpus checks 28 query
answers and tiers, and 51 parser-refusal cases cover all 47 `ParseError` sites.
Translator admission is explicit: candidate clauses are `Hypothesized` with a
`Lexicon` or `Definitional` basis; the definitional gate is the proof obligation,
unsupported proposals refuse with `GateRefused`, and only admitted clauses become
`Observed`. Direct `translate`/`translate_open` still return admitted clauses.
The argument corpus is measured on the engine and the translator: **32 facts +
3 rules + 21 queries**, and a **37-record** translator gold (32 positive, 5
refusals) at P=R=F1=1.0000 with **32/32** spans. Dev/held-out section split is
19/19 and 13/13; the end-to-end engine recovers **21/21** answers. Provisional
and definitive scope do not collide, and both `empty(room)` and `!empty(room)`
are `Unknown`. The Dzogchen Introduction slice is measured over PDF pages
14–17: **46 facts + 3 rules + 21 queries**, and a **51-record** translator gold
(46 positive, 5 refusals) at P=R=F1=1.0000 with **46/46** spans; page split
31/31 and 15/15, end-to-end **21/21**. The next Introduction slice, tantra as
continuum and the two stages (pages 17–19), is **47 facts + 3 rules + 22
queries** with a **52-record** translator gold at P=R=F1=1.0000, **47/47**
spans and basis, page split 35/35 and 12/12, end-to-end **22/22**. The
outer/inner tantras slice (pages 19–23) is **44 facts + 3 rules + 22 queries**
with a **49-record** translator gold at P=R=F1=1.0000, **44/44** spans and
basis, page split 10/10 and 34/34, end-to-end **22/22**. The three-inner-tantras
slice (pages 23–26) is **45 facts + 3 rules + 22 queries** with a **50-record**
translator gold at P=R=F1=1.0000, **45/45** spans and basis, page split 42/42
and 3/3, end-to-end **22/22**. The Mengagde trainings slice (pages 45–46) is
**39 facts + 3 rules + 22 queries** with a **44-record** translator gold at
P=R=F1=1.0000, **39/39** spans and basis, page split 27/27 and 12/12,
end-to-end **22/22**. The five-paths slice (pages 50–51) is **39 facts + 3 rules
+ 22 queries** with a **52-record** translator gold at P=R=F1=1.0000, **47/47**
spans and basis, page split 39/39 and 8/8, end-to-end **22/22**. The
composition gate merges the argument seed and six Dzogchen slices into **300
declared facts, 21 raw rules, 3 canonical rules, 0 contradictions**; the strict
`asserts ∧ scopes ∧ holds` projection removes **70** false scope projections
(509 → 439 facts, 209 → 139 inferred), with zero orphaned holds and **2/80**
framing claims left unscoped. A lexicon-ablation safety gate removes five
values: 11 affected records refuse, 33 unaffected stay exact, and the restored
baseline is **49/49**; no false accepts. A withheld-vocabulary
gate then recovers **5/5** source-only values through a source-attested gate,
refuses **4/4** unattested probes, and has zero false accepts. The
counterfactual audit demo is end-to-end:
`scripts/demo-audit.sh` and `tests/demo_audit.rs`. See [`tasks.md`](./tasks.md).

## Quick start

```bash
cd ~/github/jadbox/implicate_order/rheo-llm
cargo test

# Guided tour: HTML and Dzogchen questions, branch, retraction, certificate.
./demo.sh

# Agent: cited plan, confirmation, sandboxed execution, validation.
cargo run -p rheo-agent -- ask "run a rust project called demo" --root /tmp/rheo-agent-demo

# R7: write a certificate, then verify it independently.
cargo run -- rheom examples/sign.rhl -o /tmp/sign.rheom
cargo run -- check /tmp/sign.rheom --json

# Counterfactual audit: base proofs, branch, retraction, certificate.
scripts/demo-audit.sh

# Predicate-local retraction: 100 retractions on 10k, proof hash equality.
cargo test --test retraction -- --nocapture

# R6 translator: 300-record gold, P/R/F1 plus refusals and spans.
cargo test --test translator -- --nocapture

# Translator admission: candidate tiers/basis, gate refusal, admitted clauses.
cargo test --test translator_admission

# Argument seed: scope, omission, and prasanga refutation on the engine.
cargo test --test argument -- --nocapture

# Argument translator gold: 37 records, section split, end-to-end 21/21.
cargo test --test argument_translator -- --nocapture

# Dzogchen Introduction: engine oracle and 51-record translator gold.
cargo test --test dzogchen_introduction -- --nocapture
cargo test --test dzogchen_translator -- --nocapture

# Dzogchen continuum / two stages: engine oracle and 52-record translator gold.
cargo test --test dzogchen_continuum -- --nocapture
cargo test --test dzogchen_continuum_translator -- --nocapture

# Dzogchen outer/inner tantras: engine oracle and 49-record translator gold.
cargo test --test dzogchen_outer_inner -- --nocapture
cargo test --test dzogchen_outer_inner_translator -- --nocapture

# Dzogchen three inner tantras: engine oracle and 50-record translator gold.
cargo test --test dzogchen_inner -- --nocapture
cargo test --test dzogchen_inner_translator -- --nocapture

# Dzogchen Mengagde trainings: engine oracle and 44-record translator gold.
cargo test --test dzogchen_mengagde -- --nocapture
cargo test --test dzogchen_mengagde_translator -- --nocapture

# Dzogchen five paths: engine oracle and 52-record translator gold.
cargo test --test dzogchen_paths -- --nocapture
cargo test --test dzogchen_paths_translator -- --nocapture

# Composition: one complex, no cross-scope leaks.
cargo test --test dzogchen_composition -- --nocapture

# P1 gold: death and attainment, 63 facts, 20 queries.
cargo test --test dzogchen_death -- --nocapture

# P1 deterministic control: 53/63 atoms, recall 0.8413.
cargo test --test p1_control -- --nocapture

# P1 frozen model gate: 15/63 atoms, 4/4 probes refused.
cargo test --test p1_model_gate -- --nocapture

# Proof-to-text: cited sentences from proven atoms.
cargo test --test realize -- --nocapture

# Death boundary: state change is an interval, not a contradiction.
cargo test --test dzogchen_death_temporal -- --nocapture

# Rust ownership probe: 13/13 rustc agreement, cited rejections.
cargo test --test rust_ownership -- --nocapture

# Two domains: Rust + Dzogchen, no cross-derivations.
cargo test --test two_domain_composition -- --nocapture

# Rust boundary: adversarial combinations, 7/7 rustc agreement.
cargo test --test rust_ownership_boundary -- --nocapture

# Voice coverage: 95/95 proven answers speak, 36/36 unknown silent.
cargo test --test voice_coverage -- --nocapture

# Rust voice: 20/20 public verdicts speak.
cargo test --test rust_voice_coverage -- --nocapture

# FizzBuzz: dead naive branch, correct nested version, 30 vs 47 checks.
cargo test --test fizzbuzz -- --nocapture

# Table optimizer: FizzBuzz 30 checks with proof; access 4 conditions.
cargo test --test table_optimizer -- --nocapture

# Fold/unfold: rule schemas, cuts, 10k instances.
cargo test --test fold_view -- --nocapture

# Agent: cited plan, sandbox execution, trace learning.
cargo test --test project_setup -- --nocapture
cargo test --test trace_learn -- --nocapture
cargo test -p rheo-agent --test harness -- --nocapture

# Lexicon ablation: missing values refuse; unaffected records stay exact.
cargo test --test dzogchen_ablation -- --nocapture

# Withheld vocabulary: recover only through the source-attested gate.
cargo test --test dzogchen_withheld -- --nocapture

# Reproducible scale report: machine, command, hashes, percentiles.
scripts/bench.sh --facts 10000 --samples 1000

# R4.1 controls: table vs BM25/BFS, recall and peak RSS.
scripts/retrieval-bench.sh 10000 50 256

cargo run -- examples/sign.rhl
cargo run -- examples/sign.rhl -p "sign(bob, treaty)"
cargo run -- examples/sign.rhl -p "sign(alice, treaty)"   # exit 1
cargo run -- examples/contradiction.rhl                   # exit 2
cargo run -- examples/sign.rhl --stats

# State change is an interval boundary, not a contradiction.
cargo run -- examples/temporal.rhl -p "unsigned(treaty)" --as-of ch1:p14
cargo run -- examples/temporal.rhl -p "unsigned(treaty)" --as-of ch4:p21

# Verify every proof node and scan interval-overlap contradictions.
cargo run -- audit examples/temporal.rhl

# Term aliases: bob and robert are one term; bob is the representative.
cargo run -- examples/aliases.rhl --stats

# Rule subsumption: the specific rule is dropped; pointwise truth is unchanged.
cargo run -- examples/subsumption.rhl --stats

# Retract the sentence at span "a"; rederive and report the affected slice.
cargo run -- retract examples/subsumption.rhl --span a

# Hypothesized seeds: assume q(bob); the rule-derived h(bob) is Hypothetical.
cargo run -- examples/branch.rhl --stats
```

Example output:

```text
sign(bob,treaty)  [inferred by rule #0 @src("ch2:p08")]
  possess(bob,seal)  [observed @src("ch2:p03")]
  unsigned(treaty)  [observed @src("ch1:p14")]
```

## CLI

`rheo-llm` is the static, proof-carrying surface: books, manuals, policy,
certificates. `rheo-agent` is the impure harness: cited action plans, sandbox
execution, observed effects, trace learning.

### rheo-llm

The root wrapper runs the CLI from this checkout:

```bash
./rheo-llm --help
./rheo-llm --version

# One ground query, with the proof root.
./rheo-llm examples/sign.rhl -p "sign(bob, treaty)"

# Repeatable queries; exit codes: 0 proven, 1 unknown, 2 contradiction, 3 error.
./rheo-llm examples/sign.rhl -p "sign(bob, treaty)" -p "sign(alice, treaty)"

# Machine-readable results with rendered proofs.
./rheo-llm tests/gold/dzogchen-inner.rhl \
    -p "holds(s_inner, c_ati_quintessence)" --json --proof

# Cited sentence from a lexicon.
./rheo-llm tests/gold/dzogchen-inner.rhl \
    -p "holds(s_inner, c_ati_quintessence)" \
    --say --lexicon corpora/lexicon/dzogchen-inner.lex

# Certificate and independent check.
./rheo-llm rheom examples/sign.rhl -o /tmp/sign.rheom
./rheo-llm check /tmp/sign.rheom --json

# Hypothesis, retraction, and audit.
./rheo-llm branch examples/branch.rhl --assume "q(bob)" -p "h(bob)"
./rheo-llm retract examples/subsumption.rhl --span a
./rheo-llm audit examples/temporal.rhl

# PDF text extraction: page-marked text, not yet .rhl.
./rheo-llm pdf /path/to/book.pdf --first 14 --last 26 --out /tmp/book.txt
./rheo-llm pdf /path/to/book.pdf --first 1 --last 1 --out -   # stdout

# Ask a cited narrative question (Dune pilot).
./rheo-llm ask ~/Downloads/books/Frank\ Herbert.-.Children\ of\ Dune.pdf \
    "who are the main characters and who died by the end?"
./rheo-llm ask ~/Downloads/books/Frank\ Herbert.-.Children\ of\ Dune.pdf \
    "who was possessed in the story?"
./rheo-llm ask ~/Downloads/books/Frank\ Herbert.-.Children\ of\ Dune.pdf \
    "who possessed Alia?"

# The answer is rows plus caveats, not a free-form paragraph:
#   main characters (mentions proxy): Leto II, Alia, Lady Jessica, ...
#   explicit deaths (source-attested): Namri p151, Duncan Idaho p167,
#     Javid p167, Agarves p180, Paul Atreides p183, Alia p185
#   in both: Duncan Idaho, Paul Atreides, Alia
#   possession events: Alia p79, agent Baron Harkonnen
#   caveats: "main" is a proxy; absence is not evidence of absence.
#   validation: ok (narrative.rhl)

# Claims pilot: exact facts + lexicon phrases + spans.
./rheo-llm ask tests/gold/hiley-claims.rhl \
    "what are the main claims?" --lexicon corpora/lexicon/hiley.lex
./rheo-llm ask tests/gold/hiley-claims.rhl \
    "what does it say about process?" --lexicon corpora/lexicon/hiley.lex

# Environment overrides.
RHEO_LLM_RELEASE=1 ./rheo-llm --version
RHEO_LLM_BIN=/path/to/rheo-llm ./rheo-llm --version
RHEO_PDF_SCRIPT=/path/to/pdf-to-text.sh ./rheo-llm pdf book.pdf
```

`pdf` delegates to [`scripts/pdf-to-text.sh`](./scripts/pdf-to-text.sh):
poppler for a text layer, Tesseract for an image-only scan. The page markers
are the citation basis for later encoding; the command does not guess a
lexicon or schema.

`ask` is the pilot end-user surface. A document profile defines entities,
scopes, labels, relations, cues, roles, and salience; the CLI does not hard-code
`--characters`, `--deaths`, `--top`, or a possession flag. The Dune profile is
`corpora/profiles/dune/profile.tsv`; `--profile` selects another. Questions
compile from the declared relations: who was possessed, who possessed Alia, who
was possessed by Baron Harkonnen, and possessed ∧ died. Claims mode supports
“main claims” and “what does it say about <term>?” over `.rhl`. Every row has a
page or source span; unsupported questions refuse. The role-aware
`narrative.rhl` corpus validates the cited rows automatically. Cue expansion is
sense-indexed and reviewed (`cue_lexicon cues.tsv`); broad ownership/death
synonyms are rejected. The K1 reader proposes candidates for the exact gate;
K3 adds pattern parses; K5 adds the review/profile compiler. K2 frame mapping
and K4 model/parser are deferred with triggers.

### rheo-agent

```bash
cargo run -p rheo-agent -- --help

# Cited plan.
cargo run -p rheo-agent -- plan tests/gold/project-setup.rhl \
    --goal init_rust_project

# Plan, confirm, execute in a read-only-host workspace, observe.
cargo run -p rheo-agent -- run tests/gold/project-setup.rhl \
    --goal run_rust_project --root /tmp/rheo-hello --yes --trace /tmp/hello.trace

# Natural-language request from the fixed intent set.
cargo run -p rheo-agent -- ask "run a rust project called demo" \
    --root /tmp/rheo-demo --yes

# Learn an action law from traces, check admission, and plan with it.
# Generate the three traces first with `run --trace`.
cargo run -p rheo-agent -- learn /tmp/one.trace /tmp/two.trace \
    --heldout /tmp/held.trace \
    --admit tests/gold/python-base.rhl --out /tmp/python-learned.rhl \
    --action venv_py --name py_demo --goal init_python_venv
```

### rheo-read (K1/K3/K5)

The offline candidate reader uses local WordNet 3.1 and VerbNet 3.3:

```bash
cargo test -p rheo-read --test hiley -- --nocapture
cargo test -p rheo-read --test patterns -- --nocapture
cargo test -p rheo-read --test review -- --nocapture

cargo run -p rheo-read --bin rheo-read -- \
    --text /tmp/hiley-pages-6-10.txt \
    --gold tests/gold/hiley-heldout.tsv \
    --wordnet training/lexicons/wordnet-3.1/dict \
    --verbnet training/lexicons/verbnet-3.3/verbnet3.3

# Sense-indexed cue expansion and pattern parses.
cargo run -p rheo-read --bin rheo-read -- --patterns --text book.txt \
    --out /tmp/patterns.tsv

# Review a proposal slice into profile/events/roles/narrative fragments.
cargo run -p rheo-read --bin rheo-read -- --review --text book.txt \
    --roster characters.tsv --decisions decisions.tsv --out /tmp/review \
    --wordnet training/lexicons/wordnet-3.1/dict
```

K1 generates noun-phrase candidates with WordNet/VerbNet cue expansion and sends
them through `rheo_reason::candidates::gate`. Hiley pages 6–10 are held out:
11/11 recall, admission precision 1.0000, spans 12/12. Candidate precision is
0.0094 by design: high recall, exact gate. K3 pattern gold is 20/20 parses at
per-pattern precision/recall 1.0. K5 review turns an accepted proposal into a
profile relation, event, roles, and narrative facts; `ask` answers the new
question. See
[`docs/decisions/0060-wordnet-verbnet-reader.md`](./docs/decisions/0060-wordnet-verbnet-reader.md)
and [`docs/decisions/0063-dynamic-reader.md`](./docs/decisions/0063-dynamic-reader.md).

See [`docs/decisions/0058-cli.md`](./docs/decisions/0058-cli.md) for the CLI
boundary.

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

Rules are range-restricted; variables are `?name`; strong negation is allowed
in facts; facts and rules require `@src("...")`. Aliases merge ground terms only
— predicates, arities, variables, and negated atoms are refused. The scaffold
rejects negated body literals, nested terms, equality, and aggregates.

The fragment is **Datalog-shaped**, not Prolog: function-free, bottom-up closure,
span-tagged, with a proof DAG. Prolog is an oracle, `egg` is a lab experiment for
canonicalization, and `rheo-algebra` is the one geometric algebra. The reasoning
is in [`docs/decisions/0001-logic-and-tooling.md`](./docs/decisions/0001-logic-and-tooling.md).

## Design

One complex, two projections, one order, one ledger:

- **One complex:** terms, facts, rule applications, and a proof DAG.
- **Two projections in principle:** `Q = 0` symbolic incidence is the engine;
  the `Q = g` geometric bridge was measured and deleted (R5).
- **One order:** the discourse span, with validity intervals.
- **One ledger:** tier, support set, and a checkable `.rheom` certificate.

Read [`docs/whitepaper.md`](./docs/whitepaper.md) for the full design,
[`docs/philosophy.md`](./docs/philosophy.md) for the inherited ontology, and
[`docs/demo.md`](./docs/demo.md) for the counterfactual compliance demo.

## Layout

```text
src/syntax.rs      parser and AST for .rhl
src/canonical.rs   ground atoms, canonical keys, stable hashes
src/complex.rs     fact set, tiers, spans, term graph
src/proof.rs       proof DAG, renderer, verifier
src/reason.rs      closure and answers
src/rheom.rs       deterministic .rheom certificate writer/parser/verifier
src/retrieval.rs   BM25 and term-graph BFS lab controls (R4.1)
src/json.rs        dependency-free JSON writer for --json
src/translator.rs  lexicon/schema translator (R6; separate from the engine)
src/bin/rheo-llm.rs
src/bin/rheo-bench.rs  reproducible benchmark
src/bin/rheo-retrieval.rs  retrieval measurement harness
rheo-agent/        thin sandboxed harness over the planner
rheo-read/         offline reader: cues, patterns, review ledger
rheo-llm          root wrapper for the CLI
examples/          small .rhl programs
tests/             integration tests and gold/held-out fixtures
docs/              whitepaper, testing plan, philosophy, demo, decisions
training/          downloaded lexical resources (git-ignored; see README)
scripts/           PDF OCR, corpus preparation, gold/held-out generation, benchmark wrappers
corpora/lexicon/   committed translator lexicon (R6)
corpora/profiles/  document profiles: entities, events, relations, roles, scopes
corpora/text/      local, git-ignored source text
```

## Relationship to dzog3d

The project consumes the shared algebra by path:

```toml
rheo-algebra = { path = "../dzog3d/crates/rheo-algebra", default-features = false }
```

It does not depend on `rheo-dzog`, the renderer, `wgpu`, or `bevy`. The graphics
workspace is read-only from here; see [`AGENTS.md`](./AGENTS.md).

## Testing

Start with the synthetic and book gold sets in [`docs/testing.md`](./docs/testing.md).
The Kiwix `wikipedia_en_top_nopic` ZIM is about **2.75 GB** and is for scale and
translator robustness, not truth gold. It is never committed.

## License

MIT OR Apache-2.0.
