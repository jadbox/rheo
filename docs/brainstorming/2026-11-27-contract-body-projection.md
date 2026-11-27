# 2026-11-27 — Contract/body projection: extend the gate, or install the falsifier first?

## Question

Do we build a value-postcondition projection (straight-line bodies compiled to
ledger facts) now, or defer it until a value-contract corpus and a mutation
falsifier exist?

## Evidence

- **The structural gate exists.** [`src/contract.rs`](../src/contract.rs)
  checks `# Safety` (must be `unsafe fn`) and `# Panics` (a panic site, or a
  callee that reaches one) against the body, with a lexical body scan, call
  reachability, field/alias resolution, and a refusal when a callee is opaque.
  [`src/signature.rs`](../src/signature.rs) compares prose name/arity/return
  kind with the declaration and reads the value a body constructs.
- **Corpus measurement, contract gate.** `cargo test --test contract_auto`:
  335 pairs, **262 satisfied, 0 violated, 73 refused**, precision 1.0000,
  recall 0.7821, refusal 0.2179. Zero violations makes precision **vacuous**:
  the corpus is clean or the gate is blind. Crafted unit tests do produce
  `Violated`, but the real corpus never does.
- **Body-kind projection.** `profile=2659 stated=327 body_definite=10 agree=10
  disagree=0 body_unknown=317`, held-out 4/4, recall 0.0306. The scan refuses
  fields, calls, and control flow; 317 of 327 stated kinds have no checkable
  body.
- **Signature projection.** 327 stated, 266 matches, **3 mismatches** (one
  true doc/code contradiction), 58 refusals, held-out 160/160 matches.
- **Wrong path, recorded.** A 14-pair contract/body set run through the prose
  consistency gate gave 3/14 exact, 5 wrong, 6 refused. That gate reads code as
  prose; it is not the contract gate. The lesson is a loser, below.
- **The fragment.** Function-free Datalog with spans, intervals, a proof DAG,
  stratified negation, and exact arithmetic outside the rule engine
  (whitepaper §4–§5). A value postcondition is not expressible in the current
  fragment without arithmetic and assignment facts.
- **The corpus distribution.** Of 327 documents that state a return kind, the
  body scan can classify 10. Real docs state *essential shape* and *effects*,
  not algebraic equalities. Value postconditions are more likely to live in
  tests and `debug_assert!` than in `///`.

## Constraints

- One logic, one ledger; no second execution model (no SMT solver as the answer
  path; an oracle only for measurement).
- No string similarity, stemming, or embeddings.
- Refusal before guess; every clause carries a span.
- A certificate must verify without re-running the closure.
- The HTML5 book stays at 0 conflicts; the prose gold stays exact.
- Memory and cold-build budgets unchanged; no new heavy dependency.

## Voices

### Carmack

Ship the smallest thing that can be measured: straight-line functions over
`i32`/`bool`, one SSA fact per assignment, one interval per guard, the
postcondition proved by substitution and exact arithmetic, and a hard refusal
on calls, loops, aliasing, floats, and `unsafe`. That is a few hundred lines in
the translator plus a handful of rules on the existing ledger.

But do the mutant harness *first*. A detector with 0 violations on 335 real
pairs has not been shown to detect anything. Twenty mutants (change `+` to `-`,
invert a guard, off-by-one, swap the returned variable, drop `unsafe`) with
zero false accepts is a day's work and tells us whether the gate is load
bearing. Then the corpus scan. If there are fewer than 30 value contracts, the
translator has no consumer and we stop.

### Hiley

The whole is the judgment `body ⊨ contract`. The contract is the observed side;
the body is the inferred mechanism; the proof is the shadow the judgment casts.
Do not let SSA become a second semantics with its own evaluator and its own
trace. Every assignment is a fact, every guard an interval, the postcondition a
query; the derivation is the same DAG the rest of the engine already checks.

The danger is a `rheo-code` crate that parses and evaluates beside the ledger,
then needs a sync hook. If two subsystems must be kept in step by hand, the
design is split. The lawful projection is: contract = claim, body = rule set,
proof = certificate; the refusal is the boundary of the shadow, and it must be
named.

### Data

A precision of 1.0000 with zero positives is not evidence. The gate has been
tested only on crafted cases. For the extension, I need:

1. a mutant set where every semantic break is caught or refused;
2. a per-function refusal that names the missing rule (`callee contract not
   declared`, `loop invariant missing`, `field mutation`);
3. a citation for every satisfied step — the assignment or guard that proves
   it.

The 3/14 prose result must be recorded as a wrong-path measurement, not as the
contract gate. And the doc corpus cannot supply value contracts; tests are the
honest observed claims.

## Dialectic

They agree on one ledger, on refusal, and on the mutant gate. They disagree on
order: Carmack wants the straight-line slice now; Data demands the falsifier
and corpus before any semantic claim; Hiley warns that the slice must not
become a second engine.

Settled by evidence: the corpus distribution (10 classifiable bodies of 327)
says the *contract source* is the bottleneck, not the prover. So the order is:
mutation harness → value-contract corpus/notation → straight-line prover. The
last step is small once the first two exist.

## Critique

Both missed that the existing gate already checks two **effects**
(`unsafe`, panic). The value projection should reuse that machinery rather
than start a separate arithmetic engine: an assignment is an effect on a
variable, a guard is an interval effect, a call is an effect with a declared
contract. The whole is an effect sequence with spans; the value postcondition
is a query over it.

They also missed the contract-source problem. `///` states kinds; tests state
values. A contract notation is therefore part of the design, not an
afterthought: either

- a declared line `// contract: pre x > 0; post result == x + 1`, or
- a test as the observed claim: `assert_eq!(add(2, 3), 5)` with its span.

The first adds a language; the second reuses an existing, honest artifact. The
second is smaller and harder to fake, but it observes points, not the function.

## Decision

**Defer the value prover one step; build stage 0 first.** The value projection
is accepted in principle, but only behind a mutation gate and a corpus count.
If stage 0 yields ≥30 value contracts and 0 false accepts on mutants, build the
straight-line slice; otherwise record the plateau.

### Map

```text
observed claim        mechanism                 proof
-------------         ---------                 -----
contract (span)  ⊑    effect sequence (spans)   derivation DAG
  // contract: ...      assign x = e  -> fact      each node cites
  assert_eq!(...)       guard  g      -> interval  an effect span
  # Safety/# Panics     call   f      -> contract  and a rule id
                        return e      -> query
```

1. **Contract layer.** A pre/post proposition over parameters and `result`,
   with a span. Source: a declared line, or a test assert. No value contract →
   no claim.
2. **Mechanism layer.** The body scan emits ordered effects: assignment,
   guard, call, return, with spans. Straight-line first; a branch is two
   guarded paths; a loop refuses without a declared invariant.
3. **Projection law.** Prove `pre ∧ body ⊢ post` by substitution on the
   straight-line path, with exact arithmetic; a call is opaque unless its
   contract is declared; a mutant that breaks the postcondition must violate.
4. **Certificate.** Each step cites the effect span and rule; `check` verifies
   without re-scanning the body.
5. **Refusal boundary.** Calls without contracts, loops without invariants,
   aliasing/`&mut`, floats, traits/macros, and non-terminating paths refuse
   with a named reason.

## Tasks

- [ ] **Stage 0a — mutant harness for the existing gate.** 20 mutants of
      `# Safety`/`# Panics` (drop `unsafe`, drop `panic!`, add a quiet callee);
      gate: 0 false accepts, 0 false rejects. This is the missing falsifier.
- [ ] **Stage 0b — value-contract corpus.** Scan docs, tests, and
      `debug_assert!` for value postconditions; count with spans. Gate: ≥30
      pairs or stop.
- [ ] **Stage 0c — contract notation.** Choose the declared line or the test
      assert; record the loser. Gate: 10 hand-checked pairs parse both ways.
- [ ] **Stage 1 — SSA effects.** Straight-line `i32`/`bool`; facts and
      intervals with spans; refuse calls/loops/aliasing.
- [ ] **Stage 1 gate — falsifier.** 40 mutants, 0 false accepts; 20 real
      functions from `rheo-math`/`plugin-calc`; exactness and refusals; the
      HTML5 book at 0; prose gold exact.
- [ ] **Stage 2 — effects compose.** `unsafe`/panic as effects; a declared
      callee contract composes (inline or summary); refuse an undeclared call.
- [ ] **Stage 3 — loops.** A declared invariant only; otherwise refuse.
- [ ] **Stage 4 — prose mechanisms.** `opens`/`closes`, `above`/`below` as
      the same state/interval law; measure the 8 prose pairs from the 14-pair
      set.

## Losers

- **A separate verifier crate or SMT answer path.** A second execution model;
  the existing ledger already carries facts, rules, intervals, and a proof DAG.
- **LLM-inferred contracts.** Unverifiable, and the project forbids an LLM in
  the answer path.
- **The prose consistency gate as a code gate.** Measured 3/14 exact; it reads
  code as prose. Recorded, not repeated.
- **Full Rust semantics in v1.** Loops, aliasing, traits, macros: refuse.
- **Doc-only value contracts.** The corpus states kinds (10 classifiable of
  327); the contract source must include tests.

## Falsifier

Any mutant reported `Satisfied`; any real function `Satisfied` without a
checkable step; the HTML5 book gaining a conflict; the prose gold moving; or
stage 0b finding fewer than 30 value contracts (then the plateau is the
decision, not the prover).

## Sources

- `src/contract.rs`, `src/signature.rs`; `tests/contract_auto.rs`,
  `tests/signature_auto.rs`.
- `cargo test --test contract_auto`: pairs=335 satisfied=262 violated=0
  refused=73 precision=1.0000 recall=0.7821.
- `cargo test --test signature_auto`: body pairs=2659 stated=327
  body_definite=10 agree=10 disagree=0 body_unknown=317; signature 266
  matches, 3 mismatches, 58 refusals.
- `tests/gold/contract-body-holdout.tsv` and
  `crates/rheo-read/tests/contract_body_holdout.rs`: 3/14 exact, 6 refused
  (prose gate, wrong path).
- Whitepaper §4 (fragment), §5 (Datalog), §8 (translator), §9 (reader
  signatures/contracts).
