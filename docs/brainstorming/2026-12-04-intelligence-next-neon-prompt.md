# Neon second opinion — 2026-12-04 — the next intelligence step

## Dream (the criterion)

One order, two projections. Rheo is not a compiler or prose summarizer. The core
is not "the shortest text" when rheo optimizes — it is the smallest set of
distinctions from which the rest is derived. Rheo must be a general purpose
reasoner across all domains that adapt to different domains. Rheo is the
ultimate general purpose reasoning agent and super compiler over both prose docs
and code, using powerful unification reasoning. As you make progress with prose,
also consider how these improvements can translate to rheo condensing code to its
purest optimal form for the program's intended goal, possibly able to reason over
code and the code's documentation or whitepaper to find the purest laws to
express the most optimal code for its purpose to achieve being a super-intelligent
reasoned agent. Rheo is not a linter or a compiler; it is a distinction reasoning
agent like Commander Data from Star Trek who acts as a super-compiler. The dream
is that rheo can rewrite the essential code operations, optimize algorithms, and
boil to essential prose statements in docs, while trimming out bugs/illogical
superfluous content. A perfect core of most projects in code or prose is likely
well over 60% reduction, because humans and LLMs are notorious for overcomplicating
solutions as they "divide and conquer" rather than find higher laws to unite at
the highest folds.

## Where rheo is (measured, 2026-12-04)

- **One order, two projections**: the paired spec table is **12 equal, 0 named
  gaps**. The last gap was a real `for`-loop sum (`2 + sign` and the integer
  literal are also closed). The key canonicalizes a plain sum/product/count
  `Fold` to the `Reduce` operation **in the key only**; the emitted loop is
  unchanged. A fold with an `acc`, `tail`, or `prefix` is a different body.
- **Raw operation coverage**: **29/4284 (0.68%)** on rheo, but it is
  accessor/infrastructure-dominated: `quote` 1258, `restate` 504; 317 loop
  bodies are builders/validators/benchmarks (`from_aliases`, `validate`, `run`).
  The operation-bearing witness is `tmpagent` **124/880 (14.09%; 56 fold, 40
  reduce)**. Counting a field accessor or a benchmark loop as an operation is a
  linter metric, not the dream.
- **Code cuts**: an authored dense wrapper fixture is **68.6%** (35 -> 11 lines);
  a real `dzoglang2d` line-law preview is **~6%**; canonical crates are **0%**.
  The only real cuts are a 96-line repair binary and an 80-line JSON writer. The
  25–50% claim on rheo itself is a **named refusal**: no redundant feature.
- **Prose**: Undivided core **18/2533 (0.71%)** because the book states no
  closure; the term basis is **52/535** with `derives_claims=false`; the lossy
  condensation is **61.7%**, sound.
- **Doc/body**: a real contract finding exists in
  `../dzoglang2d/crates/dzog-core/src/fracture.rs` (doc `energy >= 1.8`, body
  `1.75`) but has no covering test in this workspace; rheo itself has **0**
  function-level `# Safety`/`# Panics`/`# Errors` sections.
- **Landed cuts**: wrapper/identity 35 -> 11 (68.6%, authored); repair bin -96;
  JSON writer -80 (three duplicate renderers + two normalizers -> one).

## The two questions

1. **What is the correct measurable definition of "the smallest set of
   distinctions"?** The dream says the core is not the shortest text, and that a
   perfect core is >60% reduction. Our measured line-law cut is ~6% on a real
   product and 0% on canonical crates, while an authored dense hierarchy is
   68.6%. What is the right measure (a transitive reduction of an entailment/call
   graph, an MDL over `Spec`/`Body`, a category of derivations, a quotient by
   proven equivalences, something else), **and on what corpus/denominator should
   a >60% claim be measured** so it is not a synthetic artifact? Name the
   measure, the denominator, and the falsifier. If the 60% claim is not
   supportable, say so and name the boundary.

2. **Which single next law gives the highest fold across prose and code?**
   Given the 12/0 table and the fold/reduce/count key identity, rank these and
   name the first to ship:
   (a) a `for`-loop accumulator **reader** beyond the key identity (the body is
   still `Sequence`/`Fold` in the emitted IR);
   (b) a **doc/contract invariant -> body guard** on a real file (the
   `fracture.rs` finding, oracle needed);
   (c) a **duplicate operation -> one definition** (the JSON writer is the landed
   example; the next is `overlay`/`proof` or the parallel registries);
   (d) a **prose definitional/contract chain** (definitions compose; the book
   states no closure).
   Which has the largest measured core for the smallest proof, which generalizes
   across domains, and which is a Rust-only spelling? Give the first fixture,
   the gate, and the falsifier.

## Constraints

- One order, two projections; no second execution path or second ledger.
- Form, not magnitude; a confidence never overrides an observed contradiction.
- Soundness before features; a named refusal or `Unknown` beats a guess.
- The adapter is a lexer, block splitter, and statement table; the mechanism
  lives in the engine.
- The 60% claim must be measured, not asserted.
- Please read the repository's `docs/whitepaper.md`, `docs/philosophy.md`,
  `docs/testing.md`, and `tasks.md` before answering.

## What to return

A decision with: the measure and denominator, the corpus that makes the 60%
claim testable, the first law to ship with its paired fixture and gate, the
falsifier, and the loser. Be critical of the 60% premise; if the honest answer is
a smaller core on operation-bearing code, say so.
