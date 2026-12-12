# Neon review — three feature big wins for Rheo's ultimate capability

You are a senior systems architect reviewing **Rheo**, a Language Derivation
Engine (LDE). Read the workspace files first, in this order:

1. `README.md` — the one-breath purpose, the first run, what it refuses.
2. `docs/whitepaper.md` — the authoritative design: one complex, the six acts,
   the laws, the IR.
3. `docs/philosophy.md` — the ontology (implicate/explicate order).
4. `docs/testing.md` — the corpus and gate plan.
5. `tasks.md` — the measured status and losers.
6. `docs/decisions/0211-lde.md`, `0212-proposal-contract.md`,
   `0213-prose-write-gate.md`, `0214-pre-launch.md`.
7. Skim `crates/rheo-reason` (the engine), `crates/rheo-read` (the prose
   reader), `crates/rheo-rust` (the code adapter), `crates/rheo-cli` (the
   surfaces).

Do not edit anything. Plan mode only.

## The ultimate capability

Rheo is meant to be a **domain master over prose and code**: Commander-Data
reasoning to the essential function, not a pattern matcher.

- **Prose → code:** a feature request in prose becomes a cited spec, and the
  spec becomes code with a contract proof or a named refusal.
- **Code → prose:** a body projects to its contract and to an explanation of
  what it does, requires, and refuses.
- **Prose analysis with code-like reasoning:** claims are clauses with spans;
  a contradiction is a two-citation proof, or `Unknown`.
- Prose and code share **one** effect/contract representation (`Spec`/`Effect`/
  `Span`), so the judgment runs both ways.
- The engine is **deterministic** from the IR; an LLM may propose outside the
  answer path but is never the authority.
- **No LLM, embedding store, or second execution model in the answer path.**
  A fact is attested or oracle-proved; a missing link is `Unknown` or a named
  refusal.

## The measured state (do not overclaim past it)

- Six acts: observe, verify, compact, summarize, heal, generate. They are one
  law projected, not a pipeline.
- **Natural prose does not state its closure.** The derived core over *The
  Undivided Universe* is **0%** (0/2,579; the D1 audit 0/100, modus tollens the
  best near-miss at 1%). The book now yields 542 argument forms, 18 stated
  demonstrative conclusions, and one **hypothetical** property
  (`explicate order is universal via general order`), with the candidate
  premise named. No stated class chain.
- **Authored closed corpora are the positive control:** `claim-combined.md`
  41.9% (111 chains), class 45.2% (66), property 44.6% (25/56), cue 32.8%
  (20/61). They state their closure; natural prose does not.
- **The code core is a 93.7% contract/mechanism summary, not a 25–50%
  rewrite.** Canonical public crates have no redundant feature; the real cuts
  are duplicate helpers (net -44, net -115) and oracle-gated algorithmic
  rewrites (one-histogram rescan, fused sums, a true equi-join), not feature
  deletion.
- The **write gate is one law, three projections:** code (`heal FILE:FN --goal`
  runs the crate suite, restores on red), prose (`heal FILE --claim` re-reads
  the claim pack, refuses a new contradiction with two citations), structured
  (`heal FILE.json|FILE.yaml --content` parses, reports the shape change, and
  re-reads). `rheo_write` is the one mutation.
- **MCP:** `rheo mcp serve` exposes four `rheo_*` tools; a hung child is a
  named timeout; a request frame is bounded.
- **Gates:** clippy 0; `rheo-reason` 752; `rheo-read` 268; `compact_render` 55;
  the bundled demo 6/6; `report ./` exits 0.

## The constraints (a proposal that crosses one needs a named gate)

- **One law, many projections.** An adapter owns syntax (lexer, block splitter,
  statement table), never a mechanism. A new law in the engine must measurably
  hold across surfaces.
- **Soundness before features.** A smaller exact fragment beats a larger guessy
  one. A claim without a gate is a hypothesis.
- **No Cartesian atomism.** No Prolog engine bolted onto an embedding store; no
  manual sync hook between subsystems. Facts, rules, proofs, time, and
  provenance share one law.
- **Form, not magnitude.** Repetition is not truth. Observed never upgrades;
  inference is labelled.
- **The answer path is attested or proved.** An LLM planner, a vector store, a
  fine-tune, a JSON-schema validator, or a second algebra is not a gate.
- **The engine is CPU-only and dependency-light.** One Datalog-shaped fragment
  with an 8-primitive `CoreIR`; no second execution model.
- **The adversarial facts:** natural prose states facts once, not their
  closure; canonical code has no redundant feature; a 40% lossless
  condensation is refused by design; a 25–50% code core needs a *product*
  target with a green suite, not a canonical crate or a peephole.

## Your task

Propose **exactly three feature big wins** that would most advance the ultimate
capability. Not polish, not docs, not UI, not a framework. A big win is a
capability that changes what Rheo can do, and that can be proved.

For each win, give:

1. **The capability** in one sentence (what a user can do that they cannot do
   today).
2. **The smallest measurable gate**: the corpus, fixture, oracle, and metric
   that proves it; the **refusal/failure mode** that keeps it sound. If the
   gate is a new corpus, say how it is closed and why it is not another
   single-book result.
3. **The first 1–2 week slice**: the smallest shippable step, with the files/
   laws it touches.
4. **Why it is a big win** (what it unlocks) and **the main risk/loser** (the
   measured fact that could kill it).

Then:

- **Rank the three** by expected value, and name **the one to start** with one
  reason.
- For each, cite the README/whitepaper section or decision that supports it.
- If a proposal is a hypothesis rather than a measured capability, label it
  `hypothesis` and give the falsifier.

Do not propose: an LLM answer path, an embedding/vector DB, a schema validator,
a second algebra/execution model, a 25–50% code cut on a canonical crate, or a
natural-prose derivation claim that the 0% floor contradicts without a new
closed corpus. Do not repeat the existing six acts as the win; the win is the
next capability.
