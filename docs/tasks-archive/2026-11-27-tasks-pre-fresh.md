# Tasks — contract/body projection ladder

**Status:** active, 2026-11-27. The prior 907-line list is archived at
[`docs/archive/tasks-2026-11-27.md`](./archive/tasks-2026-11-27.md).
**Design:** [`docs/brainstorming/2026-11-27-contract-body-projection.md`](./brainstorming/2026-11-27-contract-body-projection.md).
**Law:** one complex, one ledger. A contract is an observed claim; a body is an
effect sequence; a proof is the shadow. Refuse when the shadow has no edge.

## Carried baseline (measured, do not regress)

- Prose consistency: **95/200** external REFUTES (0.475), 0 false positives;
  HTML5 book 0 conflicts; 40-pair gold exact.
- Contract gate (`# Safety`/`# Panics`): 335 pairs, 262 satisfied, **0
  violated**, 73 refused. Zero positives makes precision vacuous; the mutation
  set is the missing falsifier.
- Body kind: 10/10 classifiable bodies agree; 317 of 327 stated kinds unknown.
- Signature: 266 matches, 3 mismatches (one true doc/code contradiction), 58
  refusals.
- Value postconditions: **not checked**. The 14-pair prose-gate run (3/14) is a
  wrong-path lesson, not the contract gate.

## Stage 0 — falsifier, corpus, notation

- [x] **0a Mutation harness for the existing gate.** `tests/contract_mutants.rs`
      has 21 mutants (drop `unsafe`, drop the panic site, quiet/panicking/
      ambiguous/unknown callee, recursion, comment/string masking, `unwrap_or`,
      index, both sections). **21/21 exact, 0 false accepts, 0 false rejects.**
      A companion unit test pins `unwrap_or` as not a failing unwrap.
- [x] **0b Value-contract corpus.** `tests/value_contract_scan.rs` scans 160
      Rust files: 12 doc value candidates, 411 `assert_eq!` value candidates,
      **90 with a local free-function callee**. Domains of the 90:
      **51 string-arg, 18 path/method, 21 other, 0 int-args/int-expected.**
      The corpus exists, but **not** for the i32/bool arithmetic slice.
- [x] **0c Contract notation.** Tests are the observed claims (411 vs 12 doc
      candidates); 90 resolve to a local free function. A declared contract
      line is the loser for now. **Re-scope finding:** the first value domain
      must come from the 90 (mapping/string), not integer arithmetic.
- [x] **0d Domain selection.** Body shapes of the 90: **string-transform 38
      (20 functions), other 33, arithmetic 12, literal-map 7**. Under a strict
      v0 string-operation list only **16 pairs / 9 functions** are coverable,
      and two of those compare a returned field or method, not the call's
      value. **The ≥30 gate fails.** Stage 1 is deferred: the value projection
      is blocked on a contract source, not on the prover.

- [x] **0e Error contract (`# Errors` → `Result`).** A zero-labor std convention:
      a `# Errors` section that states a return obligation requires a bare
      `Result` return, directly, through a `type` alias, or through a closed
      table of std result paths (`io::Result`, `fmt::Result`,
      `thread::Result`). Measured on the repository and toolchain: **437 pairs,
      360 satisfied, 0 violated, 77 refused** (recall 0.824). Path resolution
      converted 50 refusals into checked returns; an unknown path refuses.
      Two false-positive rounds were removed: `LockResult` aliases (resolved)
      and sections that describe a later `open()` call or an iterator's items
      (require `return` + `error` in the section). 27 mutants, 0 false
      accepts/rejects.

> **Direction (2026-11-27): language and prose neutrality.** The laws are the
> same in every surface; Rust is the first code adapter, not the subject. No
> new Rust-only rule without a second surface or an explicit bounded claim. A
> failure is reported as a counter-fold: the missing or contradicting support,
> named, never folded into an aggregate. The next capital is a second surface
> (a prose held-out set or another code adapter), not more Rust syntax rules.

## Stage 1 — translator into the existing prover (active)

**Rule amendment (recorded).** An abstraction needs a consumer **or** a
falsifier and a bounded claim. The 0d gate found no ≥30 coverable slice, so the
claim is bounded: the translator is measured on the 90 local test assertions
and the 313 toolchain pairs, with no generality claim. See
`docs/brainstorming/2026-11-27-prover-consumer-and-contract-source.md`.

**The prover already exists.** Datalog's closure derives with a proof DAG;
`check` verifies it. The missing layer is the **translator** and the
**semantic rules**, not a second engine.

- [x] **1a Translator (scalar subset, measured).** `src/code_eval.rs` compiles
      a body to an effect trace: `Str`, `Char`, `List`, `Int`, `Bool`;
      `let`/`if`/`return`/tail; `match` arms; chains
      (`split`/`split_whitespace`/`chars`/`collect`/`join`/`count`/`max`/
      `take`/`trim`/`trim_matches`/`to_lowercase`/`is_empty`/`len`/`starts_with`);
      closures in `map`/`filter`; `matches!`; `format!`. The corpus harness
      evaluates every local test assert with literal arguments:
      **90 pairs, 14 exact, 0 mismatches, 76 named refusals.** Local-call
      inlining, `vec!`, `while`, indexing, mutation (`+=`, `push`), and
      `Option`/`is_none_or` added `split_words`, `tokenize`, and
      `normalize_numbers` to the set (`kind_name`, `pages_of`,
      `compact_quote`, `sanitize_name`). Remaining refusals: fields/methods on
      the return, tuple expectations, non-literal arguments, `if let`
      (`strip_in_book_cue`). **40-mutant gate not met** (11 curated body
      mutants; 14 real corpus pairs at 0 mismatch). Ledger-fact emission and
      OxiZ differential checks still to wire.

> **Fast loop.** `scripts/dev-test.sh` runs only `code_eval`,
> `value_contract_scan`, and `contract_mutants` (sub-second after a build).
> Use the full workspace gate for commits, not for every edit.
- [x] **1a Refusal classification (90 of 104 pairs):** **46** non-literal
      argument (variables, `&x` borrows, enum variants, constructors, floats),
      **25** not a free call (result `.field`/`.len()`/`.unwrap()` chains),
      **11** non-literal expected (Option/Exact/enum/tuple), **8** body parse
      (`if let`, `?`, closures over arrays). The method-chain class is not a
      closed result-access shape in practice: only one of the 25 has literal
      args (`forget_entry("shelf").unwrap()`); the rest need variables or
      constructors. `?`, integer ranges, and `Some(...)` expected values were
      tried: `number_word`/`extract_year` then stopped at `if let` and iterator
      closures, adding **0** exact pairs. Reverted. Plateau: **14/104 exact, 0
      mismatches**.
- [x] **Scoped evaluator decision (`if let`, arrays, `.position`):** the scope
      cannot reach the falsifiers. `number_word` additionally needs
      `rsplit_once` (tuple), `as` casts, `?`, range `contains`, and
      `then_some`; `extract_year` needs `BTreeSet`, a `tokenize` inline,
      `into_iter`/`filter_map`, `collect`, and `parse`. Both stop later in the
      body, so the scope cannot clear the >=17 bar. The features were not added
      (no consumer). Re-confirmed on the current tree: **14/104 exact, 0
      mismatches**. Shift: the next capital is the spec-loop **transform
      effect** (`turns X into Y`, falsifier: the strict-gate row synthesizing,
      compiling, testing, and round-tripping exactly); the external entity class
      is blocked by the no-string-similarity rule.
- [x] **Closed-world `# Panics` (kept):** a `# Panics` claim is proven only
      within its crate root; a callee in another crate refuses. With the full
      opt-in corpus (`RHEO_CONTRACT_PANICS=1`) the 4 bitvec rows now refuse and
      the measurement is **774 pairs, 641 satisfied, 9 violated, 124 refused**
      — all 9 audited true (8 `# Safety`, 1 `# Errors`), 0 false positives. The
      default corpus is unchanged (**0 violated**, 360 satisfied). The default
      opt-in mode still excludes `# Panics`-only pairs; `RHEO_CONTRACT_PANICS=1`
      includes them and is the boundary's falsifier.
- [x] **Crate-scoped call identity (attempted, reverted):** keying a method by
      the crate root flips the 4 bitvec `# Panics` false positives to refusals,
      but introduces **4 new std `# Panics` false positives** (`HashMap::reserve`,
      `HashSet::reserve`, `RwLock::write`, `Once::wait`): their documented panic
      comes from allocation/overflow machinery outside the fragment, so the
      closed-world chain resolves to a quiet path. Precision regresses, so the
      change was reverted under the keep rule. Baseline restored: **0 violated**
      on the default corpus; the extra corpus stays at 13 (9 true, 4 bitvec
      false). Next: a closed-world boundary for `# Panics` (refuse when the
      chain touches allocation/ffi), or restrict the natural corpus to
      `# Safety`/`# Errors`, whose 9 positives are audit-clean.
- [x] **Natural-positive contract corpus (crates registry):** the gate now
      accepts an opt-in corpus list (`RHEO_CONTRACT_EXTRA`). On 200 registry
      files: **774 pairs, 641 satisfied, 13 violated, 120 refused** (precision
      0.9801, recall 0.8282). Audited: **8 true `# Safety` positives** (bytes
      `as_mut_ptr`; clifford `new_unchecked` x7 — safe fns with caller
      contracts), **1 true `# Errors` positive** (wgpu `create_pipeline_cache`
      documents returned errors but returns `PipelineCache`). The 4 `# Panics`
      rows (bitvec `windows`/`chunks`/`chunks_mut`/`rchunks`) are a gate
      **false positive**: the body calls `Windows::new`/`Chunks::new`, whose
      `assert!` does panic, but name-only callee resolution follows a quiet
      `new`. The next fix is path-qualified call resolution; the 4 rows are
      the falsifier.
- [ ] **1b Projection.** The contract is a query; the closure derives or
      refuses. No rule → a named refusal.
- [ ] **1c Contract source.** Test asserts first
      (`assert_eq!(f(literals), literal)`); `# Safety`/`# Panics` already;
      Rust contract attributes when present. No authored notation.
- [ ] **1d Oracle.** Probe done (2026-11-27): `cargo install oxiz-cli`
      (0.3.4, pure Rust, 56 s) gives an `oxiz` binary; a valid linear VC returns
      `unsat`, a violated one returns `sat` with a model. **No crate or
      dependency is added**: the oracle has no consumer until 1a emits VCs.
      When it does, run the binary from an ignored test (skip if absent) on the
      same obligations and report agreement, disagreement, and oracle refusals.
      Never the answer path.
- [ ] **1e Gate.** 40 mutants, 0 false accepts; the 313 toolchain pairs as
      coverage/refusal; book 0; prose gold exact.

- [x] **Prose entity admission (kept):** a named term the document
      capitalizes is admitted as a **mention** with its cited span and the
      label `named mention, not a definition`; an absent name is the explicit
      refusal. Measured: docs Q&A **7 exact, 0 false, 0 refused** (the
      `Hydrogen` row cites `ask the Hydrogen AI model`). Prose gold exact,
      HTML5 book 0 contradictions.
- [x] **Rust web server goal (kept, reported gap):** `code a rust web server
      that returns a static hello world page` is now a declared construction
      target. It renders a complete `src/main.rs` (`std::net`, static HTML, a
      `response()` test, and a live `GET /` test on `127.0.0.1:0`); the service
      returns the artifact. Measured: generated project **cargo test 2/2**, live
      `curl` returns `<h1>Hello, world!</h1>`, 0 wrong. Routes, state, or a
      non-page target refuse by name.
- [x] **Code request routing (kept, reported gap):** `Code a rust web server
      that returns a static hello world page` was read as prose and refused
      `no attested event kind for page`. The typed construction grammar has a
      closed goal set, so the prompt now refuses by name: outside HTML/Markdown
      lists, a Rust function, or text; a web server is a multi-file artifact.
      No template was added: that would fit this one prompt, not a law. The
      service verifies the refusal end to end.
- [x] **Code → prose projection (seed, kept):** a single `if`/`else`, an
      **early return** (`if <cond> { return <A>; } <B>`), a **guard chain**, simple **`let` bindings**, a **match** over literal patterns, or a **block followed by a tail** explains from balanced-brace scans; a guard, a block arm, a
      nested block, or trailing steps refuses. Measured on the workspace's own
      functions (held-out for the projection): **805 exact, 0 wrong**, 4,119
      refused by shape; the corpus grows with the workspace, so the count is a
      scan, not a fixed set. Examples: `gcd`, `detect_sense`, `attach_hint`,
      `float`, and the literal `match` functions.
- [x] **Causal-report frame (kept):** `if X finds no Y, it reports E` /
      `if X wasn't found, it reports E` projects a negative-existence guard, a
      report action, and a pronominal agent (`it` → X). Synth emits a
      conditional string (`if !y { "E" } else { "" }`); the body projection
      scans balanced braces and parses the conditional back to the same
      guard/action. Measured on the two held-out Go rows: **2/2 exact, 0
      wrong** through the request→insert→`cargo test` path, generated tests
      passing and the claim printed.
- [x] **Feature request → LSP insert (kept):** `add a function <name> that
      <mechanism> to <file>` is rewritten to the quoted-source clause the
      guarded LSP `add a function` mutation accepts; the agent prints the
      `render_prose` claim. Measured in fresh crates on three requests
      (count/stop/skip): **3/3 exact, 0 wrong**; the function and its generated
      test are inserted, `cargo check` passes, `cargo test` runs the generated
      test. A numeric threshold is a literal (`pressure < 10`), not a
      parameter; a named threshold stays a parameter. A duplicate top-level
      name refuses. **Held-out Go transfer:** the eight Go mechanism sentences
      wrapped as requests measure **8/8 exact, 0 wrong** after the quoted-source
      parser learned backslash escapes and `lsp_request` escaped `\`/`"`; the
      two data-report functions (string literals) now insert and their
      generated tests pass.
- [x] **Feature request → code loop (kept):** `add a function [named X] that
      <prose mechanism>` projects the wrapper to the same mechanism law;
      `request_loop` returns a named function, its generated test, and the
      `render_prose` explanation. Measured on three requests (state guard
      skip, numeric-guard count/stop): **3/3 compile and pass, 0 wrong**, and
      each explanation reparses to the same spec. A request outside the
      mechanism law refuses. The LSP file insert is the next join, not yet
      measured.
- [x] **Dogfood fixes (kept):** asking the repo's own whitepaper,
      `is the engine CPU-only?` exposed two defects: the refusal printed
      `note: yes: …` (notes were not cleared when `retry_support` emptied a
      passage), and a coordinated `and executes no process` negated the whole
      sentence. Support now reads the leading clause of a coordination (both
      sides at least three words) and a refused passage clears its claim note.
      Re-ask: the engine sentence is cited with `yes`; docs 15/15, book 11/11,
      Go comparison 4/4, Bohm gold pass.
- [x] **File/function consistency prompts (kept):** `does this file have
      contradictions?`, `is this file illogical?`, and `is this function
      consistent?` now route to the consistency fold; the document-level test
      covers file/function and any `contradiction` wording. Verified on the
      whitepaper (1,633 claims, no explicit contradiction).
- [x] **Fold recomposition (kept, authored):** the accumulating loop
      (`binds sum to 0; for each x in xs, adds x to sum; returns sum`) parses as
      a `fold` effect and `synth` emits `xs.iter().copied().sum()` for an
      integer slice — a derived body, not a copy. The evaluator gained
      `iter`/`copied`/`sum` and integer-list samples. The production funnel is
      unchanged (`exact=0, restated=48, refused_spec=172, refused_synth=210`)
      because the corpus has no exact sum-loop shape, so the fold is authored.
- [ ] **Semantic round trip (boundary, measured):** the gate samples `i64`,
      `&str`/`String`, `bool`, and slices, inlines calls from the same file, and
      now separates **restated** bodies (the synthesizer copies the original)
      from **exact** (derived and agreed on samples). Funnel:
      **exact=0, restated=48, refused_spec=172, refused_synth=210,
      unchecked=36, wrong=0**. The 48 restatements are the binding shape: real
      syntax, no understanding. The remaining bodies use methods outside the
      evaluator (`unwrap_or`, `?`, `Path`), so the semantic oracle is the limit;
      the next oracle is the compiler (LSP / `cargo check`), and any recomposed
      shape must reach exact with `wrong=0`.
- [x] **Binding and tail with a declared signature (kept, seed):**
      `binds `x` to `E` and returns `F`` is a spec (expressions verbatim) and
      `synth_with` emits `let x = E; F` under the function's declared header;
      without a header it refuses. Production funnel moved:
      `refused_spec` 260 → 172, `unchecked` 21 → 84, `refused_synth`
      185 → 209, `exact` 0, **`wrong` 0**. The loop now closes syntactically
      for bindings; the evaluator cannot yet sample `&str`/slice parameters, so
      the rows are unchecked, not exact.
- [x] **Typed return values (kept, seed):** the return conditional now admits
      `i64` and `bool` branch values and emits the matching return type; a mixed
      pair refuses. Measured: `is_positive` (bool) synthesizes with correct
      test inputs; the production funnel moves `refused_synth` 185 → 184,
      `exact` stays 0 because the corpus's bool functions take `&str`/slices,
      which the evaluator cannot sample yet. Strings refuse until a raw parser.
- [x] **Round-trip gate (measured, production corpus):** the scan excludes
      `#[test]` functions, `#[cfg(test)]` helpers, trait signatures, and
      duplicates, then runs every body through `explain_function` →
      `project_prose` → `synth`, comparing original and synthesized bodies with
      the evaluator on `x ∈ {-10, -1, 0, 1, 10}`. Result: **exact=0,
      refused_explain=3202, refused_spec=260, refused_synth=185, unchecked=21,
      wrong=0**. Production code does not close the loop: the 260 spec refusals
      are dominated by `binds X to E and returns F` and sequences whose
      expressions call functions the spec cannot type or synthesize
      (`file_name(file)`, `merge(...)`). The next capability is **callee
      contracts**, not more sentence shapes; the gate asserts `wrong=0`.
- [x] **Counter page template (kept, declared):** the exact prompt
      `a page with "hello cats! You are visitor [[total page views]]" with a
      form submit button … increments` now produces a **stateful** server:
      `AtomicUsize` state, GET renders the count, POST increments and 303s, and
      a form is added. Generated project `cargo test`: **2/2**, including a real
      GET→POST→GET that sees `0` then `1`. This is a declared template, not
      synthesis; one counter/one form/one page, and anything else refuses.
- [x] **Dynamic page refuses (kept, soundness):** `returns a dynamic page with a
      counter and a form with a button to increment counter on submit` rendered
      a **static** page whose `<h1>` was the request text — a wrong artifact.
      `parse_rust_server` now refuses a dynamic/state/route cue by name:
      `construction: `dynamic` needs state or a route; the declared template is
      one static page`. Live endpoint verified: dynamic → refusal; static →
      fenced rust with `Hello Cats On The Page`.
- [x] **Service artifact blocks (kept):** the OpenAI service returned raw
      `rheo-build` artifacts, so a client showed code as prose, and the running
      service predated the page-marker fix. Construction artifacts are now
      fenced by kind (`rust`/`html`/`markdown`) and the live endpoint was
      restarted. Verified end to end:
      `Code a rust web server that returns a static hello cats on the page` →
      a ` ```rust ` block whose `PAGE` is
      `<h1>Hello Cats On The Page</h1>`; service unit test added. The fence uses
      the artifact's language id, not a Rust-only match:
      `Artifact::Code { language, source }` is the LSP-neutral code variant, so
      Go/Python/TypeScript fence correctly when those artifacts exist.
- [x] **Return-conditional round trip (kept, seed):** `explain_function`
      emits `` `sign` returns `-1` when `x < 0`; otherwise `1` ``; the spec law
      did not parse it (`no declared mechanism cue`). Added a `return` effect:
      `project_prose` parses the form, `synth` emits the conditional with a
      test, and `render_prose` inverts it. Measured: the `sign` body round-trips
      (explain → spec → synth) and the prose request
      `add a function named sign that returns 1 when x > 0, otherwise -1`
      synthesizes with correct test inputs. A guard chain refuses; the
      generated test was caught asserting the wrong branch before the fix.
- [ ] **Typed callee contracts (proposed, decision 0142):** the production
      round trip is exact=0 because 260 explanations bind calls the spec cannot
      type. The next capability is a bounded `Ty` + `FnSig` model extracted from
      declared source signatures, a callee table, and a `binds X to E and
      returns F` shape; an unknown callee refuses. Falsifier: exact must rise
      above 0 on the 260 with `wrong=0`, or the boundary is recorded and the
      shape list stops growing.
- [ ] **Geometric constraints (boundary, decision 0141):** a Neon audit, with
      the algebra checked locally, rejects a "Clifford geometry of logics" at
      four steps (no canonical metric; group actions are invertible while
      entailment is directed; conjunction is idempotent while the geometric
      product and outer product are not; blades cannot express inequalities or
      joins). The only sound use is an **exact rational** domain adapter for 3D
      affine flat constraints, where conjunction is span/rank, not naive `∧`.
      Even there PGA is a representation change over exact homogeneous linear
      algebra, admissible only on a measured Pareto win; `Pga3` is `f32` with
      `PLUCKER_EPS = 1e-5` and cannot carry a certificate. Measurement (40
      fixtures, three-way exact + f32 control, tamper gate, p50/p95/p99, peak
      RSS) is specified in `docs/decisions/0141-geometric-constraints-adapter.md`
      and **not run**.
- [ ] **Prose → code update verb (gap, dogfooded):** `update function
      primeOf(i) with an optimal solution …` → `not a function request`;
      `add a function named is_prime that returns whether n is prime` parses the
      name but `request_loop` refuses `a predicate is a claim, not a program`;
      `returns 1 when x > 0, otherwise -1` → `no declared mechanism cue`. The
      engine refuses an algorithm it cannot declare. A bounded `update` verb
      must take a declared mechanism (guard / action / transform), synthesize
      the body, add a test, and replace through the guarded mutation — not
      invent "optimal primes".
- [ ] **Logical improvement request (gap):** `can this file be improved
      logically and how?` is not a consistency question and not a compaction
      prompt; it currently refuses twice (`unknown` from the self-reference
      guard, then a discovery refusal). It needs one named intent — improvement
      by a declared rule — or a clean single refusal.
- [x] **Consistency phrasing (kept):** dogfooding found
      `does the document contradict itself?` unrecognized while
      `does this document contain a contradiction?` worked. Added the
      `contradict itself` shapes; the whitepaper reports 1,633 attested claims
      with no explicit contradiction. Dogfooding also caught the question
      autocorrect rewriting `contradict` to `contradicts` after `does`; a polar
      question is now left as asked (`does the document contradict itself?` is
      grammatical), while typo correction stays for other shapes.
- [x] **Coordinated pronoun (kept, bounded):** `X …, but it must not <verb>`
      binds `it` to X. Dogfood: `does the reasoner branch on entity names?` on
      `AGENTS.md` now answers **no** from `The reasoner may carry ids …, but it
      must not branch on entity names`. The note inflects the third person
      (`branch` → `branches`). Cross-sentence anaphora stays unresolved.
- [x] **Contrast, line break, and split boundary (kept):** dogfooding
      `AGENTS.md` found three more reader defects. `Unification is syntactic. …
      constraints,\n not for rule matching` was refused because the newline
      before `not` defeated the `, not ` cue; `main_clause` now normalizes
      whitespace before scanning. A definitional contrast is an appendage, so
      the main clause ends at `, not `. A copula subject split cannot end in a
      function word (`is the table the query path?` used to note
      `the table the is query path`). Re-ask: unification `yes`, table `yes`
      with the right split, provenance `contrast`.
- [x] **Coordinated verb and lexical negation (kept, semantic):** a verb in a
      coordinated phrase shares the leading clause's subject (`The engine is
      CPU-only and executes no process`), and `<verb> no <object>` is a denial.
      Dogfood: `does the engine execute a process?` → **no** from the
      whitepaper's own sentence; `does undo require …` and `can a borrowed
      binding move?` stay **no**. Unit tests cover both.
- [x] **Modal polar questions (kept, semantic):** the polar fold accepts the
      modals (`can|cannot|must|should|shall|will|would|may|might`) and a
      `cannot` auxiliary is its own negation. Dogfooded on the repo's prose:
      `does undo require a clean repository?` → **no** from
      `… but undo must not require a clean repository`, and
      `can a borrowed binding move?` → **no** from
      `a borrowed binding cannot move`. Unit tests cover both.
- [ ] **Two answer paths in the CLI (latent, corrected):** the earlier
      `plan-undo.md` split was **stale subprocess binary skew**, not the profile
      plan: `corpora/profiles` holds only `dune`, and after a workspace build the
      `.md` answers from the reader. The profile/reader divergence is latent for
      profiled documents and `--profile`. Neon's audit: call the reader
      in-process (removes skew), let reader-owned folds yield on `Unknown` so
      curated `dune` rows are not shadowed, and never run them under `--as-of` /
      `--through-page` / `--through-scope`. Decision paper
      `docs/decisions/0140-one-answer-path.md` (Proposed) is amended; migration
      not started.
- [x] **A denial is self-supported (kept, soundness):** the support gate read a
      denial's own `not`/`cannot` as a hedge and wiped a standalone denial
      (`A borrowed binding cannot move.` → `no supported passage`). A polar
      verdict now carries `polar`, and the gate keeps its row; a non-polar
      passage still drops on an unsupported marker. Found by the Neon audit,
      reproduced with the CLI before the fix.
- [x] **Evaluator coverage extension (kept, bounded):** the harness now applies
      a method chain to a free call's result and evaluates a closed argument
      expression; `repeat` and `unwrap` are value-model methods. Workspace scan
      **16/106 exact, 0 mismatch, 90 refused** (was 15/106/91). The +1 is small
      because the remaining refusals are setup-dependent arguments (locals,
      temp dirs): `non-literal-argument` 62 and other 28. Raising the count
      needs interpreting test setup, not another method.
- [x] **Struct and Option in the value model (kept, semantic):** `Value` gains
      a self-describing `Struct`; the evaluator parses field access and struct
      literals (expression position only; a condition keeps `Name {` as a
      block), `if let Some(x) = e`, `match` on `Some`/`None`, and multiplicative
      arithmetic. Measured on a declared held-out fixture corpus
      (`crates/rheo-reason/tests/code_eval_data.rs`): **5/5 exact, 0 wrong**, a
      missing field names itself (`no field `z``). The workspace scan is
      unchanged at **15/106 exact, 0 mismatch, 91 refused** at the time; rows
      are setup-dependent arguments and method chains, not free calls over
      literals — so the model is measured on fixtures, not fitted to the corpus.
- [x] **Polar verb question (kept, semantic):** `does X <verb> …?` folds the
      prose on `subject (does|do|did) [not|never] <verb>`: subject adjacent, the
      negation read from the support lexicon, the verb by the closed inflection
      set, the object required to occur, and a conditional (`if … does not …`)
      skipped because it is not an assertion. Held-out book:
      `does the law of motion involve the superposition?` answers **no** from
      `the law of motion does not involve the superposition of projection
      operators` (it was `unknown: no attested involve event`). Book set
      **11/11 exact, 0 wrong**; unit tests cover yes, no, and the conditional.
- [ ] **Claimed-ledger polarity (boundary, not built):** `Requirement.polarity`
      stays unused because `ClaimRow` carries no sign, `canonical_claim_key`
      collides a positive and a negative triple, and `.rhem` has no sign
      column. Admitting denials needs the sign in the claim, the key, and every
      consumer — one change, measured by a from-scratch state hash, not a
      shortcut. Denials are answered at sentence scope by the copula and verb
      folds until then.
- [x] **Copula boundary by attestation (kept, semantic):** the old split took
      "the last word is the predicate", so `is the implicate order general and
      necessary?` read the subject as `the implicate order general and`. The
      boundary is now resolved by the document: try every split, longest
      subject first, admit only a subject placed before a copula, and require
      the predicate's content words to be a prefix of the post-copula clause.
      Held-out book: **10/10 exact, 0 wrong** (compound-predicate row added).
- [x] **Copula polarity (kept, semantic):** `is X Y?` now answers **yes** or
      **no** when the predicate's content words occupy the copula's own slot
      (`X is [not] [a|an|the] Y`), with the negation marker read from the
      support lexicon. A predicate mentioned elsewhere is not a denial: the
      book's `the particle movement is not understood fully as self-determined`
      does not deny `the particle movement is self-determined`. Held-out book:
      `is the implicate order general?` cites `… the implicate order is general
      and necessary …` and answers yes; `is the implicate order explicate?`
      stays a contrast. Book set **9/9 exact, 0 wrong**; unit tests cover the
      denial and the mention-elsewhere trap.
- [x] **Block-then-tail code→prose (kept):** a guarded or iterated block
      followed by a tail now explains (`if <c> { <steps> } [else { <steps> }]
      <tail>`, `for <p> in <xs> { <steps> } <tail>`) with every step quoted
      verbatim and the last tail statement returned. A nested block, binding,
      or `else if` refuses. Held-out workspace scan: **805 exact, 0 wrong**
      (was 784); the workspace gained bodies with this change, so the figure is
      a scan, not a fixed corpus.
- [x] **Page marker is content when it closes the phrase (kept):** `code a rust
      web server that returns a static hello cats on the page` rendered
      `<h1>Hello Cats On The</h1>` because the parser stripped the trailing
      `page` as the target noun. A suffix is a type marker only when the
      remainder can head it; a phrase ending in a determiner keeps `page`.
      Now `<h1>Hello Cats On The Page</h1>`, tested on the exact prompt.
- [x] **Copula counter-question (kept):** `is the implicate order explicate?`
      refused as `no attested explicate event`. A copula question now consults
      the contrast claims: the subject's content words must be adjacent and
      followed by a copula, so a page header is not a claim; the answer cites
      the book's `the implicate order is general and necessary, while explicate
      orders are particular and contingent` and says the document does not
      assert `the implicate order is explicate`. Held-out book set: **8/8
      exact, 0 wrong**.
- [x] **Held-out book set + definition-verb fix (kept):** the undivided chapter
      now has an eight-row Q&A set (comparison, explicate order, holomovement,
      quantum potential, beables refusal, wave function, absent fact, copula
      counter-question) measured with the real support profile: **8/8 exact,
      0 wrong**. `this wave function defines the projection operator` was
      labelled `wave function = defines …`; a definition verb is a copula or a
      naming, never a transitive action. Removed `define*` from the definition
      verbs; the sentence is cited as a passage. Bohm gold and docs Q&A stay
      green.
- [x] **Language-neutral prose folds (kept):** a comparison matches the terms'
      **content words** (plural/lemma/coordination), so `the implicate order`
      unifies with `implicate and explicate orders`; a line-break hyphen is a
      word continuation (`holo-\nmovement`); a **naming clause** defines its
      object (`we call this ground the holomovement`). Measured on the held-out
      `undivided/implicate2.txt`: comparison + explicate-order + holomovement
      **3/3 exact, 0 wrong**; docs Q&A 15/15; Go comparison 4/4; Bohm gold pass.
- [x] **Comparison question (kept, reported gap):** `how is distinction
      different to flux?` was refused as `no attested event kind`. The question
      now routes to a comparison shape and cites the clauses carrying both
      terms: `A fact is a distinction; a rule is its flux`. A document with no
      both-term sentence refuses by name. Docs Q&A is **15 rows** (the new row
      is exact).
- [x] **Spec → prose renderer (kept):** `render_prose` inverts `project_prose`
      for the declared effects (numeric and state guards, actions, transforms,
      periods); a relation with no cue refuses. Measured round trip
      `project_prose -> render_prose -> project_prose -> compare`: dogfood
      **5/5, 0 wrong**; spec gold **8/8, 0 wrong**; the unit set includes the
      pump, strict gate, courtesy, repair, numeric guard, state guard, and
      period; an unknown action `hover` refuses. This is the code→prose half of
      the shared IR, driven by the effect tuple, not a corpus row.
- [x] **Unit enum value (kept):** a unit variant (`Formality::Thanks`) is a
      value and a match pattern by path, so `formality_reply(Formality::Thanks)`
      evaluates. Measured: evaluator exact 14 -> **15**, mismatch 0;
      non-literal-argument 46 -> 45. The remaining 45 are locals/borrows
      (`&solution`, `&root`) that need declared fixtures, and 25 method
      postconditions that need a struct/`Option` model. No fixtures added:
      that would be corpus-fitting.
- [x] **Evaluator boundary (measured, stop):** 104 pairs, **exact 14,
      mismatch 0, refused 90**. Refusal classes: **non-literal-argument 46**,
      **not-a-free-call 25**, other 19. The largest class needs fixtures or
      context (`&solution`, enum variants), not a new expression; the
      method-postcondition class needs a value model for structs and `Option`.
      A straight-line evaluator over literal arguments is at its sound ceiling.
      Recorded, not papered over.
- [x] **Boolean state-guard frame (kept):** `Tests skip when these resources
      are absent.` projects to guard `(resources, absent)` + action
      `(tests, skip)`. `synth` emits `tests_skip(resources: bool) -> bool {
      !resources }` with both truth values tested; `project_code_source` maps
      the negated or bare bool body back to the same state guard. Measured:
      dogfood 4/5 -> **5/5, 0 wrong**; Go transfer **8/41, 0 wrong** (unchanged);
      spec gold 8/8; contracts 6. The first projection swallowed the constant
      body `true` as a present guard and refused the disk-floor row; literals
      are now excluded.
- [x] **Definition quality (kept):** `what is rheo` now cites `Rheo performs
      one act …`, not the package table. Three laws: (1) a passage is its
      **prose part** — a term that occurs only in a table row or fenced block is
      a mention of the table, not of the text; (2) **support evaluates the main
      clause** (before `: ` or `; `), so a hedge in a subordinate clause does
      not disqualify a citation while a main-clause negation still does; (3) a
      single-word term is matched case-insensitively and cited where it is the
      subject. A defining sentence carries **one continuation** when the next
      sentence resolves its count or definite description (`three kinds of
      artifact` -> `The artifact is logic, code, or prose`). Measured: `what is
      rheo` -> `Rheo performs one act … The artifact is logic, code, or prose`;
      `what is the strict gate?` still cites `turns absence into a failure`; docs Q&A
      14/14; Bohm gold pass; `a_passage_without_supported_evidence_abstains`
      pass. No `Rheo`-specific row, no lowered support tier, no string
      similarity.
- [x] **Conversation attachment memory (kept, reported bug):** a later turn
      that omits the previously uploaded whitepaper fell back to the 18-book
      library. The service now keeps the last explicit attachments in memory
      and reuses them when a request carries none; a new attachment replaces
      the set. The set is persisted in the state cache, so it survives a
      service restart. Verified end to end: turn 1 with the whitepaper, a
      restart, then turn 2 `What is Rheo?` with no attachment both answer from
      the whitepaper. A round-trip unit test pins the store.
- [x] **System context is not a document (kept, reported bug):** the inline
      document detector ran on every message, so the session's system prompt
      (environment preamble + `AGENTS.md`) became `attached.md` and answered
      `What is Rheo?` with `Never modify ../dzog3d …`. Inline detection is now
      user-message-only; explicit file parts and the `Attached document(s):`
      marker still apply to any message. Verified with a system context plus the
      whitepaper: the answer cites the whitepaper.
- [x] **Definition citation by subject (measured, reverted):** leading a
      table-only term answer with its subject sentence (`Rheo performs one act
      …`) looked better, but the support profile rejects that sentence for its
      hedge (`may lose`). Relaxing the quoted-passage check for definition
      questions broke `a_passage_without_supported_evidence_abstains`. Reverted;
      the supported passage (the package table) stays. The law is not weakened
      for a prettier quote.
- [x] **Service restart keeps its flags (kept, reported bug):** `rheo serve
      restart` with no arguments started from defaults and silently dropped
      `--reader books`, so a rebuilt service lost the prose reader. `restart`
      now reads the live service's `run` command line, inherits its flags, and
      lets an explicit flag override. Verified: the restarted pid still carries
      `--reader books`; the inlined-whitepaper request answers from the
      document.
- [x] **External prose boundary (measured, stop):** `vitaminc: found=95,
      false_positives=0` on the committed tree. The 105 misses are not one
      missing law: entity mismatch 29 (aliases/typos; string similarity
      forbidden), numeric-no-shared-key 57 (entity/property binding, including
      4 rows whose bounds are compatible), non-numeric 26 (subjective or
      compatible), property mismatch 2. The approximate-bound candidate is one
      REFUTES and one SUPPORTS pair; keeping it needs an arbitrary tolerance to
      reject `more than 14,000` vs `about 15,000` while accepting `less than
      14,000`, so it is a label fit, not a law. Precision 1.0 is the guarantee;
      recall is bounded by pairs that are document-internal contradictions.
      No new admission rule kept.
- [x] **Service inline attachment (kept, reported bug):** an OpenAI-service
      prompt with the whitepaper inlined (no `Attached document(s):` marker)
      fell back to the configured 18-book library and answered `no cited
      passage`. The adapter now recognizes an inlined document (headed block,
      >=400 chars) with a leading or trailing question line, so the attachment
      wins; soft facts are extracted from the prompt only. Measured end to end:
      the same request answers `question: what is rheo` with a whitepaper
      passage. Unit tests pin the split and the soft-fact pass.
- [x] **Fronted-participle adjunct (measured, reverted):** a sentence-initial
      `-ed`/`-ing` participle followed by a preposition and a comma is an
      adjunct, not the subject (`Headquartered in Melville, …`). The first
      version rejected pronoun subjects, lost 2 true pairs and the
      topic-binding gold; after admitting pronouns it measured **VitaminC
      95/200, 0 false positives** — exactly the plateau. Reverted. The 105
      misses need entity resolution and approximate-bound comparison, not
      subject binding.
- [x] **Compound-head definition fallback (kept, reported bug):** `what is
      rheo philosophy?` over the whitepaper refused with `no cited passage`
      although the document defines the philosophy under its head. The passage
      fallback now tries the full phrase, the name constrained by the
      category, then the bare head, and labels a degraded citation. Docs Q&A
      is **14 exact, 0 false, 0 refused** (the new row is `what is rheo
      philosophy?` -> `The partitions are the whole philosophy`); a scope over
      `docs/*.md` answers `philosophy — passages (3 cited, coverage 9/9)`.
      The reported old reply was `unknown: no cited passage in any of 18
      documents`.
- [x] **Backticked command subject (kept):** a clause whose subject is
      backticked in the source and determinerless may be admitted alongside
      other active clauses in one sentence. Docs Q&A is now **13 exact, 0 false,
      0 refused** (the `serve stop sends SIGTERM` row is exact); the Go Ch.2
      extractor precision gold and the what-if retraction gold both pass; gold
      and book unchanged; gate 1065/0.
- [x] **Library row re-pinned; semicolon-clause grammar tried and reverted.**
      The library-directory row is a correct refusal (the document says
      `stays pure content`; the `plain files` subject is the path). Docs Q&A is
      now **12 exact, 0 false, 1 refused**. Admitting independent semicolon
      clauses by distinct subjects did not close the `serve stop sends
      SIGTERM` row and **failed the Go Ch.2 extractor precision gate**;
      reverted. The remaining refusal is pattern-grammar scope: a command with
      a space as its subject, guarded by the extractor gold.
- [x] **Diagnosis of the two refusals (no code change):** the document asserts
      `The library directory **stays** pure content`, not `holds`; the
      `plain files` sentence has a **path** as its subject. So the refusal is
      correct: the document does not assert the asked predicate of that subject,
      and the expected answer is an inference across two sentences (a
      coreference step). For `serve stop sends SIGTERM`, the pattern grammar
      produces no parse for the backticked command subject, and the predicate
      handler is not reached for the question shape. Both blockers are at the
      pattern-grammar/admission layer with a **precision gate**, not a reader
      fallback.
- [x] **Graph predicate admission (blanket, measured, reverted):** admitting a
      `predicate` claim for every sentence with a finite verb and a short
      subject did **not** close the two docs rows (the predicate path still did
      not answer them) and **regressed the Go Ch.2 extractor gold** (precision
      gate). Reverted. Admission must be pattern-grammar-scoped or gated on an
      admitted entity, not a blanket clause fallback.
- [x] **Predicate occurrence fallback (measured, reverted):** citing a raw
      sentence for an unadmitted predicate closes both decision-note rows
      (docs Q&A **13/13**) but **breaks the retraction law**: the what-if gold
      answers `Mipham summarizes` after its event is retracted, because a raw
      sentence cannot be retracted. Reverted. The two refusals require **graph
      admission** (the clause parser admitting `send`/`hold` claims), not a
      query-side fallback; the predicate path stays admitted-claim-only.
- [x] **Second prose family (decision notes), measured:** six fresh rows from
      `docs/decisions` added before measuring. **Docs Q&A now 13 rows: 11 exact,
      0 false, 2 refused.** The decisions family is **4/6 exact**: materialized
      closure, ground queries, matrix verb, and the absent-fact refusal; two
      refusals (`what does serve stop send?`, `what does the library directory
      hold?`) name the boundary: the predicate path answers only **admitted**
      claims, and those verbs have no admitted claim in the graph. 0 false
      answers.
- [x] **Descriptive predicate frame (claim, not program):** `X is/are Y` and
      `X has Y` project to `kind: predicate`; the passive transform takes
      precedence, and `synth` refuses a predicate-only spec by name
      (`a predicate is a claim, not a program`). Measured: Go transfer keeps
      **8 audited exact, 0 false, 0 wrong** (the descriptive rows now refuse by
      name); dogfood 4/5; gold 8/8; contracts 6; gate 1065/0.
- [x] **Canonical identifiers + fragment/NP rules (kept, fourth retry):** a
      sentence beginning with a code fragment refuses; a transform takes the
      NP head (`all goroutines …` -> `goroutines`); the IR stores canonical
      identifiers (spaces -> underscores) for subjects/objects. Measured: Go
      transfer **8/41 audited exact, 0 false, 0 wrong** (the 2 original rows
      kept); HTML5 1/3 (the passive subordinate row now refuses, a recall
      trade); dogfood 4/5; gold 8/8; contracts 6; gate 1064/0.
- [x] **Role guard, second slice (kept):** `is on`/`is off` followed by a
      determiner is a copula + PP, not the state predicate; coordination is
      rejected two tokens back (`and finally closes`); an `-ly` adverb or a
      listed adverb before the cue means the subject is not adjacent; a
      quantifier is skipped when reading a transform's input head; a hyphen in
      an object-carrying relation is normalized. Go transfer stays **2/41
      audited, 0 false, 0 wrong**; dogfood 4/5; gold 8/8; contracts 6; gate
      1064/0.
- [x] **Role guard: PP and coordination (kept):** a cue inside a
      prepositional phrase (`of bug reports`) or across a coordination
      (`the value, and reports`) is not the clause verb. Go transfer stays
      **2/41 audited, 0 false, 0 wrong**; dogfood 4/5; gold 8/8; contracts 6;
      gate 1064/0.
- [x] **Pinned defects fixed (kept):** the `reports`/`evicts` list guard (a
      cue followed by a comma is a noun in a list) and the object-carrying
      relation through synthesis: when the body is a guard, a spaced relation is
      encoded as `target__relation` and the projection reverses it. Go transfer
      stays **2/41 audited, 0 false, 0 wrong**; dogfood 4/5; gold 8/8;
      contracts 6; gate 1064/0.
- [x] **Role inventory attempt: canonical IR identifiers (measured, reverted).**
      The `compare` refusals were an identifier mismatch (prose subject
      `initialization statement` vs code `initialization_statement`), not
      nearest-noun binding. Canonicalizing the prose effects to `ident` turned
      many refusals into exact rows — but the transfer then contained **false
      mechanisms** (noun compounds such as `bug reports, milestones`) and one
      **wrong** round trip (`reports` loses its object in synthesis). The
      0-false rule fails; reverted. Residual: (a) identifier canonicalization
      is right but needs the noun-compound guard completed; (b) the
      `reports`/`evicts` relation must carry its object through synthesis.
      **Retry after both fixes:** canonicalization again surfaced false
      mechanisms (`of_bug_report`, `value_and_report`, `r_but_report`,
      `is_executed_running`, `range_loop_running`, `responses_but_report`,
      `normal_execution_stopped`) and one punctuation wrong
      (`non-zero`/`non zero`); reverted. The residual is the role inventory
      itself: a cue inside a PP (`of bug reports`), across a coordination
      (`and reports`), or in a subordinate clause (`before the loop starts`).
      **Retry with the PP/coordination guard:** 11 exact, but 7 false
      mechanisms (`is on` + PP complement, `shown below` appositive,
      `and finally closes`, a long-NP transform, a relative `which happens …`,
      a subordinate `until the channel is closed`, `before the loop starts`)
      and one hyphen wrong (`non-zero`/`non zero`); reverted. The remaining
      binder: copula+PP, coordination beyond the immediate word, relative and
      subordinate clauses, appositives, and hyphen normalization.
      **Retry with the second guard slice:** 9 exact, 0 wrong, but still false
      mechanisms (a long-NP transform name, a `func` fragment with a comment,
      and coordination/appositive edges); reverted again. The identifier
      canonicalization stays blocked on the fragment and long-NP role rules.
- [x] **Clause-level frame inventory (kept):** `cue_is_finite` — a cue is a
      finite verb, not a code fragment, not a particle predicate (`starts
      with`), not a noun in a compound (`the bug reports start`), not an
      unbound pronoun subject; a temporal clause supplies the antecedent
      (`a repair before it starts`), and a comma breaks the subordination.
      Measured on the Go book: **2 exact (both audited), 38 refused, 0 false
      mechanisms** (was 1 genuine + 5 false). Dogfood 4/5, spec gold 8/8, 6
      contracts, full gate 1064/0.
- [x] **Fresh held-out transfer: the Go book (negative, audited).** Extracted
      **92** cue-bearing sentences from *The Go Programming Language* before
      measuring; sampled 41. Pipeline: **6 exact, 34 refused, 0 wrong** — but
      audit reduces the exact rows to **1 genuine** (`Create opens a file`) and
      **5 false mechanisms**: a comment fragment (`// It reports …`), a pronoun
      subject (`it starts`), a noun cue (`bug reports start`), `starts with`
      (not the mechanism `starts`), and a wrong subject (`loop_closed` for a
      goroutine closing a channel). Residual class: **cue collision (noun vs
      verb) and unbound subjects** — the translator is lexical, not a clause
      frame inventory. Also found: the `reports`/`evicts` action drops its
      object in synthesis, so the round trip refuses (`the mechanisms do not
      share a subject`). Next capital is the clause-level frame inventory
      (verb/voice/role), which needs a POS/verb source inside `rheo-reason` or
      a declared verb table.
- [x] **Transfer to a new document family (measured, not a gate):** the
      transform/guard law on the HTML5 Pocket Reference (not used to author the
      frames), `spec_transfer`. **9 candidates, 2 exact, 7 refused, 0 false
      mechanisms**; audited exact: `turns the borders off` and the passive
      `are inserted`. The transfer exposed two defects: cue matching was a
      substring (`is on` matched `is one`; `turns` would match `returns`), and
      markup fragments were read as sentences. Cues are now word-bounded, and
      fragments are filtered. Residual class: descriptive prose is not
      mechanism prose; the frames are lexical, so 7/9 refuse.
- [x] **Passive transform (kept):** `X is <past participle>` is the same
      transform with the agent suppressed (patient = input, participle = state).
      Measured: dogfood **4 exact, 1 refused, 0 wrong** (`A leading courtesy is
      stripped` → `courtesy_to_stripped`); spec gold 8/8; 6 contracts. The last
      refusal is lexical: `Tests skip when these resources are absent` (a
      conditional action whose verb and condition are outside the closed
      mechanism lexicon).
- [x] **Spec transform effect (kept):** the IR gains `transform` (a mapping,
      not a state). `X turns A into B` projects to `{kind: transform, subject:
      A, object: B}`; `synth` emits `A_to_B(bool) -> bool { A }` with its test;
      `project_code_source` parses it back; `compare` round-trips. Measured:
      dogfood **3 exact, 2 refused, 0 wrong** (the strict-gate row is exact:
      `absence_to_failure`); spec gold 8/8; 6 contracts compile/test/prove.
- [x] **Definition projection through the fold (kept):** `fold_claims` carries
      a **pattern** dimension; `what_is` uses it for the forward and reverse
      definition claims (the head/reverse filters stay in the projection).
      Definition gold **20/20**, 0 false answers; HTML5 book 0 contradictions.
- [x] **Consumer-rule row settled:** the heading copula defines
      (`The consumer rule is relaxed for this goal`); the following sentence
      elaborates and is support, not the definition. Docs Q&A **6 exact, 0
      false, 1 refusal** — the refusal is entity admission (`Hydrogen`).
- [x] **Answer fold, first step (kept):** `query/requirement.rs` defines
      `Requirement { subject, predicate, interval, polarity }` and `fold`, which
      returns only admitted claims/events. The predicate path now goes through
      the fold: the subject binds by a role or by the admitted event's own
      sentence (`rheo` in backticks has only `patient: pdf`). Measured: docs
      Q&A **5 exact, 1 false, 1 refusal**; the what-if retraction still removes
      the row (gold exact). The one false is the **elaboration-vs-definition**
      pin (`what is the consumer rule?`): the heading's copula is a definition,
      the pinned sentence elaborates it. Definition/reverse rerouting through
      the fold is the next step, guarded by the 20/20 definition gold.
- [x] **Predicate-subject binding (kept):** `what does <subject> <verb>?` binds
      the question's subject and cites only a **retained** row where the
      predicate holds; a retraction removes the row and the answer returns to
      unknown. Measured: docs Q&A **5 exact, 1 false, 1 refusal** (`what does
      rheo read?` is now exact). The what-if gold stays exact (`Mipham
      summarizes` answers; its retraction makes the status unknown).
- [x] **Reverse-definition frame (kept):** for `what is X?` where the
      document asserts `Y is the X`, the answer is the definite subject `Y`
      with its cited span. An indefinite object (`The film is a comedy`) stays
      an example, not a definition. Measured: docs Q&A **4 exact, 2 false, 1
      refusal** (the `query path` row is exact; false answers 3 -> 2). Prose
      gold exact, HTML5 book 0 contradictions, definition holdout 20/20 with 0
      false answers.
- [x] **Second prose surface: docs Q&A (measured, not kept):** a pinned
      seven-row set over this repository's technical prose (`docs_qa`, ignored).
      **exact=3, false=3, refused=1**. The zero-false rule fails, so it is a
      measurement, not a gate. Residual classes: **reverse definition** (`The
      table is the query path`: the term is the copular object, and the reader
      cites another passage), **unbound subject** (`what does rheo read?`
      answers about the PDF entity), **line-wrap truncation** (the consumer-rule
      quote stops at the physical line), and **entity admission** (`Hydrogen`
      refuses). The absent-fact row refuses exactly.
- [x] **`turns … into` lexicon row: not added.** The spec loop has no
      transform frame; `state_name` would fall back to `turn` and synthesize a
      constant (`gate_turn() -> true`), a wrong synthesis. The row stays
      refused at the translator, which is the honest boundary.
- [x] **Dogfood: the spec loop on the repository's own prose** (`spec_dogfood`):
      five rows — four real obligations plus one declared control.
      **exact=2, refused=3, wrong=0**. The disk-floor obligation now
      synthesizes, compiles, passes its test, and round-trips exactly
      (`repair_running`): a temporal clause's pronoun binds to the main-clause
      head (`a repair before it starts` names the repair), the same
      coreference law the prose engine uses. Residual class: **lexicon only**
      (`turns … into`, `skip`/`absent`, `stripped` are outside the closed
      mechanism vocabulary). The control (`the pump stops when the pressure
      exceeds the limit`) round-trips exact, and the 8-pair gold stays 8/8.
- [x] **Second surface: Python `Raises:`.** `contract_py.rs` reuses
      `Verdict`/`check`; a `Raises:` entry needs a raise site, and a callee,
      re-raise, stub, or implicit raise (subscript/call/division) refuses.
      Measured on 134 stdlib/site-packages files: **227 pairs, 122 satisfied,
      0 violated, 105 refused, 0 false positives**. Two audited refusals:
      `FindMethodByName` (implicit dict `KeyError`) and a `.pyi` stub. The
      pinned unit test proves the violating direction (a quiet body). This is
      the neutrality proof: one law, two surfaces.

> **Next architecture: one answer fold.** Definition, reverse-definition,
> predicate, and passage questions should route through one
> `Requirement { subject, predicate, interval, polarity }` folded over admitted
> claims/events; a passage is a projection only when no admitted row exists,
> and a definition prefers the sentence that defines the term's content over a
> heading that merely mentions it. The first bounded step is the
> `Requirement` type plus the definition/predicate paths; the falsifier is
> docs Q&A 0 false answers, prose gold exact, HTML5 book 0 contradictions.
> The current one false row (`what is the consumer rule?`) is the
> **elaboration-vs-definition** class: the expected sentence elaborates the
> rule, while the engine answers the heading's copula. It is not a fold bug;
> it is a definition-selection rule.

## Stage 2 — effects compose

- [ ] **2a Callee contracts.** A declared callee contract is inlined or
      summarized; an undeclared call refuses.
- [ ] **2b Effect contracts.** `unsafe` and panic become effects in the same
      sequence as value facts, not a parallel check.

## Stage 3 — loops

- [ ] **3a Declared invariants.** A loop with an invariant is checked by
      induction over the effect sequence; a loop without one refuses.

## Stage 4 — prose mechanisms

- [ ] **4a Mechanism states.** `opens`/`closes`, `above`/`below` as the existing
      state/interval law; measure the 8 prose pairs from the 14-pair set.

## North star (2026-11-27)

Generalized intelligence over Rust, code in general, and prose: **write code
from a prose specification**, and **analyze prose with code-like reasoning**.
The shared substrate is one effect/contract IR. The directions are projections
of it, not separate engines:

```text
prose specification ──translate──▶ IR ──synthesize──▶ code
code body ───────────translate──▶ IR ──check───────▶ prose contract
mechanism prose ─────translate──▶ IR ──check───────▶ code/mechanism
```

Generation is deterministic from the IR (templates and rewrites). An LLM may
propose outside the answer path; it is never the authority, and every clause
carries a span. A generated artifact is accepted only when it compiles, its
tests pass, and the contract prover proves it or refuses by name.

## Stage 5 — specification and synthesis

- [x] **5a Shared spec IR (seed).** `crates/rheo-reason/src/spec.rs` defines
      `Span`/`Effect`/`Spec`; a code body projects its evaluated trace as
      `assign` effects and a prose mechanism projects `guard`/`action`/`period`
      effects, all with spans. Measured: **8/8 prose mechanism pairs** decide
      satisfies/violates as expected; the **14 code pairs** project through the
      same `Spec` (evaluator corpus 14/100, 0 mismatch). The prose lexicon is
      closed (`turns`/`switches`/`is switched`/`opens`/`closes`/`stops`/
      `starts`/`evicts`/`reports`/`is open`/`is closed`; `below`/`above`/
      `exceeds`/`equals`; `every second`) and refuses outside it.
- [x] **5b held-out mechanisms (10):** the declared state cues were extended
      (`runs`, `is running`, `is stopped`, `is on`, `is off`), then ten new
      sentences were measured once through the 5d round trip: **9/10 exact, 0
      wrong, 1 refused**. The refusal (`the lamp is off when the switch is
      closed`) exposed `is closed` inside the condition shadowing the action.
      The action search now excludes the `when|if` clause; the post-fix run is
      **10/10, 0 wrong, 0 refused**. The set is now dev-tuned; a fresh held-out
      is required for a clean estimate.
- [x] **5b Prose → spec (corpus-driven).** The translator runs over the 8
      prose rows in `crates/rheo-reason/tests/gold/contract-body-holdout.tsv`:
      **8/8 exact, 0 wrong, 0 refused**; every effect carries a span. A 5-case
      dev set for the newly declared cues (`on low/high`, `turns off`,
      `every N seconds`, `starts/stops`) is **5/5**. A sentence outside the
      lexicon refuses.
- [x] **5c Spec → code (seed).** `synth` turns a mechanism `Spec` into a Rust
      function and its test: a guard relation (`lt`/`gt`/`eq`) becomes an `i64`
      comparison; an action becomes the function/state name (`on`/`off`,
      `open`/`closed`, `running`/`stopped`); a period becomes a seconds
      function; a no-guard action becomes a constant/data function. **6 unique
      contracts compile with `rustc --test`, pass their generated tests, and
      project to the expected code claim; the 8 pairs compare on their
      synthesized sources: 8/8.** Anything outside the vocabulary refuses.
- [x] **5d Code → spec round trip.** `project_code_source` parses the
      synthesized function back into a `Spec` (name → target/state; body
      comparison → guard; string/period → data/period effects), then `compare`
      judges it against the prose body. **8/8 exact, 0 wrong, 0 refused** on
      the mechanism pairs. The judgment runs prose → spec → code and
      code → spec → prose in one representation. The round trip caught a real
      bug: the code spec dropped the period because the parser split on an
      empty first segment.

## Stage 6 — external prose (measured plateau)

- [x] **VitaminC re-run on the current tree:** **95/200 REFUTES (0.475), 0
      false positives** after measurement coreference. The 105 misses: **26
      non-numeric**, **57 no-shared-key** (26 no-measurement, 29 entity
      mismatch, 2 property), **18 no-topic**, **4 shared-key-refused**, 12
      multi-sentence.
- [x] **Measurement coreference (bounded):** a fronted adjunct ends at its
      comma, so the topic is the main-clause subject; a unique sentence-initial
      capitalized subject (`Blended was rated …`) is the discourse title a
      later pronoun binds to. Function words and numbers are not titles.
      Measured: 91 -> **95** with 0 false positives. The four new pairs:
      `Blended` 14 %/127 vs 128 and 126 critics, and `The Night Before` 73 %
      vs 71 %/74 % with 23/24 reviews. The first version also accepted `Based`,
      `Less`, and number words as titles and reached **102/200** through a
      nonsense topic (`based`); excluding function words and numbers removed
      those spurious matches, leaving the four sound pairs. The Paranoia
      `3.75/10` row still does not measure: the claim's slash score has no
      property head.
- [x] **Compound definition (`Rust language`):** a two-word name + category
      question searches the name and requires the category word in the
      defining sentence; the object drops the copula, a purpose clause is not a
      definition, and the displayed answer leads with definition claims while
      counting other mentions. `what is Rust language?` on the real Rust book
      now leads with `Rust is an ahead-of-time compiled language …` (p15) and
      says `5 passages also mention it`, instead of two indefinite mentions.
      Unit test `definition_compound`.
- [x] **Fronted-participle subject attempt:** `Averaged over 100 critics, the
      film Paranoia rated under 3.75/10`. The subject pattern is already
      handled (`fronted_marker` includes `averaged`; `subject_bounds` ends at
      the comma). The two rows still produce no measurement: the claim's
      `3.75/10` has no property head (no frame; the slash is not a property),
      and the evidence's `3.8/10` binds to `rotten tomatoes` (its clause
      subject), not the film. Making the topic pass comma-aware regressed the
      topic to `the` and added no pair; reverted. Plateau unchanged at **91**.
- [x] **Capitalization-aware verb selector:** a noun between two capitalized
      name tokens (or a name and its possessive) is not the clause verb when a
      finite verb follows. Measured: 88 -> **91** with 0 false positives and no
      losses. The three new pairs are `Chuchu TV` 43rd/25M vs 42nd/26M (both
      sides now resolve to `chuchu tv`) and two `The Night Before` review
      bounds (28 reviews vs 30 and vs 26), all audited true. The HTML5 book
      still has 0 contradictions; its claim count rose 1906 -> 1921 because
      more subjects parse.
- [x] **Possessive attribute and audience frame:** `X 's biggest attendance`
      skips the modifier (`attendance`); `The <attr> was N fans` takes the
      attribute, not the unit; a verb candidate after a copula and a number is
      a predicate noun, so the copula ends the subject; a description is
      normalized before binding to the topic. Measured: 87 -> **88** with 0
      false positives. Both audited attendance pairs are found (70,000 vs
      62,241 and vs 84,115). One previously found pair was lost (`Chuchu TV`
      43rd/25M vs 42nd/26M): it matched only because both sides resolved to
      the wrong entity `youtube`; the evidence now resolves to `chuchu tv`.
      Net +1.
- [x] **Score-unit attempt (`N/100`, `N out of 100`):** the denominator in
      the property key (`score/100`), as `average rating/10` already is.
      Measured **87/200, 0 false positives** — no gain. Every `/100` REFUTES
      pair is already found through its review count; the two `Seven critics
      gave` pairs need indirect-object binding, not the unit. Reverted under
      the keep rule (recall must rise).
- [x] **Review-count role (bounded):** `<bound> N critics|reviews|people
      reviewed X` binds the count to the work as `review`; `X was reviewed by
      <bound> N people` uses the clause subject; `based on N critics` already
      binds; a critic's review and a review are one count at comparison. Only
      an explicit bound is a total; a bare `N critics gave` is existential and
      refuses. Measured: 81 -> **87** with 0 false positives. The six new
      pairs are review-count bounds (24/24, 23/23, 47/52, 52/47, 76/76 and
      the 77-person pair), audited true. The first attempt renamed `critic` to
      `review` on the evidence side and lost six existing pairs (75/200); the
      merge was moved to the comparison, which is symmetric.
- [x] **Number-word table (closed):** `one`..`nineteen`, the tens, and a
      hyphenated `twenty-three` are the same number as their digits; an
      unlisted spelling is not a number. Measured: 79 -> **81** with 0 false
      positives. The two new pairs are `nine critics`/`9 critics` and
      `eight critics`/`8 critics` on Metacritic scores, both audited true.
- [x] **Entity-mismatch attempt (number + plural verb filter):** a
      `<number> <plural noun>` (`23 reviews`) is a count, not the clause verb.
      Measured: **72/200** — entity mismatch fell 35 -> 31, but no-measurement
      rose 38 -> 46 and five net pairs were lost. Reverted. The 35 are mostly
      property-frame and binding, not identity; the appositive rule touched
      **0 of the 35** (it found the Thundercat date pairs instead).
- [x] **Average-rating frame and possessive topic:** `average rating of
      6.3/10` is a property keyed with its denominator; `The Night Before 's
      average rating` takes the possessor `night before`. Measured: 77 -> **79**
      with 0 false positives; the two `The Night Before` average pairs are
      audited true.
- [x] **Appositive alias, ordinal day, date bound:** `Stephen Bruner, better
      known as Thundercat` maps the alias to the full name; `18th` is read as
      day 18; `after`/`before` are date bounds. The two alias pairs are found
      (75 -> 77, precision 1.0). The 35 entity mismatches have no appositive
      cue and are unchanged; typo aliases remain refused by design.
- [x] **Rule attempt (copula subject for passive bodies):** a passive
      `Blended was rated 14 %` names its subject through the copula. Measured:
      **72/200**, precision 1.0 — it lost three previously found pairs and
      gained none. Reverted under the keep rule (recall must rise).
- The no-measurement class is heterogeneous: number words and `/100` scores,
  passive bodies, attendance, ordinals, release dates, schedules, `about`
  hedges, and entity/lexical gaps. No single sound rule covers it; the 29
  entity mismatches are typos and aliases, and string similarity is forbidden.
  The plateau at 0.475 is recorded, not papered over.

## Current priority — code generation and prose (2026-11-27)

Closed this round, each with one example:

- [x] **Typed return conditional.** Example: `add a function named sign that
      returns 1 when x > 0, otherwise -1` → `pub fn sign(x: i64) -> i64 { if x > 0 { 1 } else { -1 } }`.
- [x] **Binding and tail with the declared signature.** Example:
      `file_stem` → `let name = file_name(file); name.split('.')…`.
- [x] **Fold recomposes as a sum.** Example: `total` → `xs.iter().copied().sum()`.
- [x] **Restatement is not recomposition.** Example: the 48 binding rows are
      copies; they are counted as `restated`, never `exact`.
- [x] **Static server page marker.** Example: `hello cats on the page` →
      `<h1>Hello Cats On The Page</h1>`.
- [x] **Counter page template.** Example: `[[total page views]]` + submit →
      `AtomicUsize`, GET count, POST 303; generated `cargo test` 2/2.
- [x] **Dynamic page refusal.** Example: `dynamic page with a counter` →
      `construction: dynamic needs state or a route; … one static page`.
- [x] **Fence by LSP language.** Example: a `Code { language: "go" }` artifact
      fences as ` ```go `.
- [x] **File/function consistency.** Example: `does this file have
      contradictions?` → the claim ledger, 0 explicit contradictions.
- [x] **Polar/copula/pronoun folds.** Examples: `does undo require a clean
      repository?` → no; `is the table the query path?` → yes;
      `does the reasoner branch on entity names?` → no.

Open, in priority order:

1. [x] **Reduction mechanisms** (`product`, `max`, `min`, `count`) from a prose
       request, each typed. Example:
       `add a function named product that returns the product of xs` →
       `pub fn product(xs: &[i64]) -> i64 { xs.iter().copied().product() }`;
       `tally` → `xs.iter().count()` (`usize`); `max`/`min` use
       `unwrap_or(0)` for an empty slice. The evaluator gained `product` and
       `unwrap_or`; integer-list samples are the proof.
2. [ ] **Filter and map mechanisms** with a declared predicate/transform.
3. [ ] **`update` verb**: prose edits an existing body through the same law.
4. [ ] **Compiler oracle** (LSP / `cargo check`) for derived bodies the
       evaluator cannot run.
5. [ ] **One answer path** (0140): reader first in-process, profile as refinement.
6. [ ] **Evaluator setup** for the 62 non-literal arguments.
7. [ ] **Cross-sentence anaphora** (recorded boundary).
8. [ ] **Geometric constraints** (0141, closed as domain-only; trigger only).

## Standing gates

Every accepted move runs `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
`cargo clippy --workspace --all-targets`, and commits a green baseline. A gate
that cannot fail is not a gate.
