# Tasks — mission priorities

**Status:** active, 2026-11-27. The 1,048-line prior list is archived at
[`docs/tasks-archive/2026-11-27-tasks-pre-fresh.md`](./tasks-archive/2026-11-27-tasks-pre-fresh.md).
**North star:** generalized intelligence over Rust, code in general, and prose:
write code from a prose specification, explain code in prose, and analyze prose
with code-like reasoning. One effect/contract IR; a fact is a distinction, a
rule is its flux, a proof is the shadow. Refuse when the shadow has no edge.

> One complex, two projections, one order, one ledger. Form, not magnitude.
> Observed never upgrades; inference is labelled; unknown abstains.

## Standing gates

Every accepted move runs `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
`cargo clippy --workspace --all-targets`, and commits a green baseline. A gate
that cannot fail is not a gate. **Fast iteration:** `scripts/gate-fast.sh` runs
the engine and the non-LSP CLI tests; the LSP/rust-analyzer suites take minutes
and remain in the commit gate.

## Measured baseline (do not regress)

| Surface | Current | Note |
| --- | --- | --- |
| Prose consistency | 133/200 REFUTES (0.665), 0 false positives | name layer 125->129, coordinated clauses 129->131, location adjunct 131->132, total property 132->133 |
| Evaluator (workspace asserts) | 18/116 exact, 0 mismatch, 98 refused | string fragment: `for`, list literals, tuples and tuple patterns, ranges, `find`, `trim_*`; call-built locals remain refused |
| Go spec transfer | 8/41 exact, 0 wrong | **no in-repo harness**: the figure is from an earlier run, not reproducible by `cargo test`; treat it as historical |
| Code → prose | 1,002 exact, 0 wrong, 3,803 refused | one explainer; term-backed predicate; function-item scan |
| Held-out book (`undivided`) | 11/11 exact, 0 wrong | authored rows |
| Struct/`Option` fixtures | 5/5 exact, 0 wrong | declared fixture corpus |
| Round trip (production) | exact 13 (idempotent 8, derived 5), compiled 6, wrong 0 | `match` ↔ early-return chain, arm-derived witness grid; derived list: `kind_name`, `total`, `kind_rank`, `copula`, `claim_term` |
| Code→prose via `ask` | 2,111 exact, 2,829 refused, 0 wrong | filter/map named semantically; comments are not code; propositions only at the top level; sequence statements compose; nested control branches and backtick bodies refuse |
| Code→prose (TypeScript) | 5/6 sample functions, 1 named refusal, 0 wrong | adapter `code_ts`: same sentences as Rust (`sumOf` loop, `filter`, `map`, guard); name case preserved |
| Prose→code (TypeScript) | 7/7 `node:test` oracle, 0 wrong; update splice + revert proven | same `Spec` as Rust; `reduce`/`filter`/`map`/filter+map/arithmetic; `rheo update <file.ts>` requires a naming test, runs `node --test`, restores on failure |
| Update oracle gate | untested refactor refuses; covered refactor runs the tests | Rust scans `#[cfg(test)]` + `tests/`; TypeScript `*.test.ts`/`*.spec.ts`; Python `test_*.py`/`*_test.py` |
| Code→prose (Python) | 5/6 sample functions, 1 named refusal, 0 wrong | adapter `code_py`: loop, comprehension (filter/map/filter+map), guard, sum; same sentences |
| Prose→code (Python) | 7/7 `unittest` oracle, 0 wrong; update splice/revert proven | `synth_body` shared body; `sum`, product loop, comprehensions, `a + b`; `rheo update <file.py>` runs `python3 -m unittest` |
| Code→prose (real Rust) | 8 exact / 8 refused / 0 wrong (`itoa` 1.0.19) | registry crate, 11 tests; `examples/ext_scan.rs` |
| Code→prose (real TS) | 3/6 explained, 3 named refusals, 0 wrong (`syntaxHighlighter.ts`) | ternary = conditional law; binding + guarded pushes; map+join render; double-backtick fence. Remaining: index `for` + nested control, object return, array spread |
| Rust synthesis on `synth_body` | spec suite 20/20; compiler oracle 3/3; update/undo intact | one mechanism selector for Rust, TypeScript, Python |
| Real-code synthesis | 0, named refusals (`itoa` macros; VSCode TS no package/test) | the authored oracles prove mechanisms, not repository coverage |
| Rheo-built game | `tmpagent/rust-snake`: 9/14 explained; `score_for` synthesized to `10 * eaten`, tests 4/4 | else-if chains and literal arithmetic earned by the build; stateful/IO bodies refuse |
| Audit inventory | `rheo ask "audit <file|dir>"`: real TS 3/6, itoa 4/10, Python 5/6; `rheo-read/src` 381/858 | every function with the explainer's verdict and reason; directory = per-file summary + total; test functions counted (library-only view pending) |
| Code→prose (external) | 375 exact / 282 refused / 0 wrong (4 crates, library only) | first external measure (`examples/ext_scan.rs`); coverage, not derivation; `#[cfg(test)]` ranges skipped heuristically |
| Static server | `<h1>Hello Cats On The Page</h1>` | declared template |
| Counter server | generated `cargo test` 2/2 | declared stateful template |

## Priority (mission order)

- [x] **Three-stage composition (21/21, 0 wrong):** `keeps … and maps … and
      returns the …` synthesizes one pass (`filter(...).map(...).sum()`); the
      held-out corpus is 21/21 with the compiler oracle. Falsifier arm met.
- [x] **String-predicate term (`StrPred`, Rust + Go emitters):** the surface
      parses into a closed term; the `Spec` carries the Rust projection; the Go
      emitter proves the term is syntax-free. Redundant parentheses are
      canonicalised; `wrong=0`, `derived=4`.
- [x] **Closed string predicate (derived 4, 0 wrong):** a returned string under
      `ends_with`/`starts_with`/`contains`/`is_empty` on the own `&str`
      parameter, with literals and `!`/`&&`/`||`; `copula` lowers to an
      early-return chain. The witness grid hits the predicate literals; a
      negation-dropping mutant must fail; a closure refuses.
- [x] **Total literal dispatch (derived 3, 0 wrong):** `match` over ground
      literals and an early-return `if ==` chain are one implicate form. Three
      real functions lower (`kind_rank`, `kind_name`, `claim_term`); the funnel
      exercises every key plus a miss, and a dropped-arm mutant must fail.
      Quoted literals keep their case. Non-literal dispatch explanations refuse
      by name (`refused_spec` 186 → 213, `refused_synth` 488 → 461; `exact`
      stays 11, `wrong` 0), instead of becoming a bogus `predicate`
      (`subject = "when"`).
- [x] **Composition (filter/map → reduce), 19/19, 0 wrong:** a filter or a map
      and a reduction compose in one pass from one sentence
      (`keeps the xs when x > 0 and returns the sum of them` →
      `filter(...).sum()`; `maps each x in xs to x * 2 and returns the sum of
      them` → `map(...).sum()`); the anaphor `them` is the intermediate set.
      Six held-out rows: sum, product, largest, count, doubled sum, shifted
      largest.
- [x] **Held-out prose→code corpus (17/17, 0 wrong):** seventeen requests the
      mechanisms did not author — new names, thresholds, and operators
      (`classify`, `below`, `total_positive`, `product_positive`, `biggest`,
      `smallest`, `count_all`, `positives`, `tripled`) — each synthesize,
      compile, and pass their derived test in a real crate:
      **requests=19 exact=19 refused=0 wrong=0**.
- [x] **Binary arithmetic mechanism (`compute`):** `returns a + b` synthesizes
      a two-parameter `i64` body and a derived test; `+ - * /` (symbol and
      `plus`/`minus`/`times`/`divided by`). A declared signature binds the two
      slots **positionally** and must declare two `i64` parameters. Literal
      operands, a repeated slot (`a + a`), and a one-parameter signature
      refuse. This is the declared-mechanism boundary: multi-operand English
      expressions (`the total of a + b`) refuse rather than guess which words
      are parameters; arbitrary algorithms still refuse.
1. [x] **Filter and map mechanisms.** Declared predicate/transform, typed,
       derived, evaluator-proved. Examples:
       `add a function named positives that keeps the xs when x > 0` →
       `xs.iter().copied().filter(|x| *x > 0).collect::<Vec<i64>>()`;
       `add a function named doubled that maps each x in xs to x * 2` →
       `xs.iter().copied().map(|x| x * 2).collect::<Vec<i64>>()`.
       Evaluated: `[-1, 2, 3]` → `[2, 3]`; `[1, 2, 3]` → `[2, 4, 6]`.
2. [x] **`update` verb (refactor mode).** `update_request(text, source)` parses
       `update function <name> in <file> to <mechanism>`, finds the declared
       signature, binds the prose parameter to it (`xs` → `values`), synthesizes
       the body, and returns the new function plus the old byte range for a
       guarded splice; the original test is the oracle. Example:
       `update function total in src/lib.rs to return the product of xs` →
       `pub fn total(values: &[i64]) -> i64 { values.iter().copied().product() }`.
       A missing function and an undeclared algorithm (`optimal prime`) refuse.
       Service/LSP wiring is the remaining step; the engine does no file I/O.
       **Change mode is built at the harness level:** the derived synth emits
       its own test; the change splice writes function + new test, runs
       `cargo test`, requires the new test to pass, and reports the old test as
       **superseded** (preserved, not deleted). Example: `total` (sum, old test
       `[2,3,4] == 9`) → product; `total_tests` passes (`[2,3,4] == 24`) and
       `old_tests` fails, which is the reported change. Compiler oracle
       **3/3**. The service now returns the proposal (function + derived test +
       byte range) for a named file under its root and **does not write**; the
       service test asserts the file is unchanged. The guarded write/test/revert
       is the client step and is built: `rheo update <file> "<prompt>"
       [--change <test>]` backs up the file, splices, runs `cargo test`, and
       restores on failure. Example:
       `rheo update src/lib.rs "update function total … to return the sum of xs"`
       rewrites `total` to `values.iter().copied().sum()` and keeps a numbered
       `src/lib.rheo-backup` / `.1` … (an earlier undo point is not
       overwritten); a failed refactor restores that step's backup
       (brainstorm
       [`2026-11-27-update-oracle-and-templates`](./brainstorming/2026-11-27-update-oracle-and-templates.md)).
3. [x] **Compiler oracle.** `crates/rheo-reason/tests/compiler_oracle.rs`
       writes seven derived functions (return conditional, product, sum, count,
       filter, map, fold) and an **update splice** into a real crate and runs
       `cargo test`: **2/2 gates, 0 wrong**. It is the semantic oracle for
       bodies the evaluator cannot run and the future gate for `change` updates.
       `synth_with` also now honors the declared signature for
       return/filter/map (the update was emitting `filtered`/`mapped` or the
       prose name; caught before the compiler could hide it). The template set
       stays frozen (static / counter / render counter).
4. [~] **One answer path (0140).** **Consistency is in-process:** the CLI calls
       the reader directly for a document-level consistency question — no
       discovery subprocess, no stale-binary trap, no second document load. A
       fixture pair asserts the same verdict and citation for the same text as
       `.txt` and `.md`, and that no "using discovery" banner appears.
       **All reader-owned shapes are in-process:** consistency, copula, polar,
       comparison, and definition; the support profile is applied and a
       non-consistency shape **yields on Unknown** so the profile plan owns it;
       a matched profile skips the branch; `--json` keeps discovery. The
       `.txt`/`.md` pair covers all four shapes with identical verdicts.
5. [~] **Evaluator setup: boundary measured, not met.** A `let` environment
       (closed bindings merged into `consts`, function-body depth only) was
       measured: exact stayed **16/106**, non-literal 62 → 61, mismatch 0 —
       **reverted**; the remaining arguments are values the program under test
       produces (`&solution`, `&root`, `&build.artifact`, `flow`, `&mut
       canonical`) and expected sides are `Option`, tuple, enum, or float
       values, all outside the evaluator's `Int/Bool/Str/List` domain. A
       fixture schema may not fake them. The scanner now **fails the gate on
       any mismatch** (16/106, 0), so a wrong evaluation can no longer pass as
       a measurement. Raising this needs a wider `Value` domain (Option,
       tuple, enum payload), not a setup guess.
6. [~] **Cross-sentence anaphora: measured, no recall gain, reverted.**
       Category anchors were implemented — `the album `` The Heist ''` →
       `album → heist`, `the music video for `` Thrift Shop ''` → `video →
       thrift shop`, from the document's own apposition (no similarity), with
       conflicting assignments dropped. Entity-mismatch fell **23 → 22**, but
       recall stayed **102/200, 0 false**. The one newly unified row is
       correctly **refused**: `under 1.4 million copies as of March 2014` vs
       `1,735,880 copies as of June 2015` is a state change, not a
       contradiction (rule 7). `Thrift Shop` / `the video` was already unified
       by the topic binding (`>670M` vs `<670M` is found). Reverted: no
       measured answer change. A pronoun binding still needs a provenance
       law; the remaining rows are role/time, not reference.
7. [~] **Code consistency: first slice.** `rheo ask <file> "is fn X
       illogical?"` judges a `///` contract against the body over the shared
       effect IR (name erased; sum fold normalises to sum reduction).
       Authored 5/5: satisfies, violates, contract outside the mechanisms,
       missing function, unnamed function; a `for` loop satisfies `returns the
       sum of xs`. Real doc comments are descriptive, not mechanism sentences.
       Measured: **496 of 1,035** documented functions *parse* as mechanisms but
       are prose descriptions; with the leading-predicate gate only **2 of
       1,035** are mechanism-shaped, both authored fixtures. The checker refuses
       **Test-derived fallback:** when the doc is not a mechanism, the
       function's own literal-argument `assert_eq!` pairs are the contract; the
       body is evaluated and compared with the assertion; a positive
       `assert!(f(<literal>))` counts, a relation `assert!(f(..) < g(..))`
       or `assert_ne!` compares two evaluated values, a method on a call is
       evaluated, and same-file helpers are evaluated. Assertions are read
       from code only (fixture strings and comments are blanked).
       Workspace: **9 satisfied, 0 violations, 182 refused** (8 before the
       string fragment; the earlier 8 included a fixture that is now excluded).
       The test's assertion is the witness, so a violation is structural. The
       dogfood found and fixed a checker defect (string escapes were not
       unescaped: 2 false violations, then 0).
8. [ ] **External prose plateau.** **97/200 (0.485), 0 false positives**
       (was 95). A token-subsequence alias (same head, ≥2 tokens:
       `Sky Mexico` / `Sky Sports Mexico`) unified two rows. **Property-head
       binding was tested and reverted:** same head noun + token subsequence
       (`employees` / `number of employees`) left recall at **97/200, 0 false**
       — the 55 numeric-no-shared-key rows are not property naming; the claim
       and evidence do not share a **syntax key**. **Suffix alias** (same tail,
       short name is a contiguous suffix: `YouTube channel` / `T-Series YouTube
       channel`) was tested: **97/200, 0 false** again, reverted. The examples
       are semantic coreference (`Thrift Shop` / `the video`), a typo
       (`Orlovsky` / `Orlovskly`), or a single-token evidence name. Residual:
       55 numeric-no-shared-key, 27 entity-mismatch, 26 no-measurement, 26
       non-numeric, 18 numeric-no-topic. The next broad capability is
       **quantity-to-subject binding** in the measurement view, not another
       naming rule. **Implemented:** a phrase with a digit or more than four
       words is a clause, not an entity; the measurement binds to the document
       topic instead. Recall **101/200 (0.505), 0 false positives** (97 → 101).
       **Head-noun selection** then binds a quantity to the last plural of its
       noun phrase (`UEFA Champions League seasons` → `season`; a singular
       noun still refuses, so `1-1 draw` binds nothing): recall **102/200
       (0.510), 0 false positives** (101 → 102). **Three role/law fixes**
       then reach **108/200 (0.540), 0 false positives**: a fronted
       participial phrase ends at its comma (`Averaged over 100 critics , the
       film Paranoia rated …`); `N/10` is a rating however worded, with the
       denominator in the key and a named frame (`score of 60/100`) owning the
       number; and `<Source> reports that <clause>` binds the name in **object
       position** (`given Paranoia …`), not the source. `averaged over N` is a
       phrasal verb, not a bound. Residual: 43 numeric-no-shared-key (19
       entity, 22 no-measurement, 2 property), 26 non-numeric, 19
       numeric-no-topic, 4 numeric-shared-key.
       Residual: 51 numeric-no-shared-key, 26 no-measurement, 26 non-numeric,
       23 entity-mismatch, 18 numeric-no-topic. Two follow-ups were measured and
       **rejected**: per-clause splitting (101 → 65; it loses the sentence
       topic/pronoun), a topic fallback for a subjectless sentence (103 with
       **2 false positives**), and **per-clause subject inheritance** (95/200,
       0 false) — the sentence-level subject is better. The remaining 49
       numeric rows need semantic coreference (a work title vs `the video`) or
       typo tolerance, both outside the allowed laws; the boundary is recorded,
       not fitted. A **clause-subject fallback** (use the number's clause subject
       only when the sentence names none) was measured at **101/200, 0 false**
       — no gain, reverted: the sentence already has a subject, just not the
       number's. A later rule must prefer the number's clause subject when it
       is a name, without losing the sentence context elsewhere.
       **The plateau is now classified from both sides of each miss** (the
       harness records `claim || evidence`; the old `get_mut` silently dropped
       sub-class examples). Three families, none a naming rule: (a) **head-noun
       selection** — `15,000 people` does not bind (`property_after` admits a
       plural, so `people`/`staff`/`revenue` refuse) and `UEFA Champions
       League seasons` binds to `UEFA`, because the head is the *last* noun of
       the NP; (b) **semantic role/coreference** — `the film made $ 3.6
       million` names the work only as `the film`, and `Rotten Tomatoes …,
       reports that … Paranoia` makes the *source* the sentence subject, so the
       measured entity is the object, not the subject; (c) **arithmetic
       derivation** — `9 seconds` follows from `2m 25s − 2m 14s`, a computed
       quantity, not a stated one. (a) is a closed-paradigm syntax fix with a
       false-positive risk; (b) is cross-sentence anaphora; (c) is the value
       evaluator. None is admitted on the current evidence.
9. [~] **One expression algebra (`SpannedTerm`) — the generalizing move.**
       **The term exists and is used by the string predicate; the falsifier
       passes on the three-stage composition.** `Term` is `Lit | Var |
       App { op, args }` over a closed table (arithmetic, comparison, boolean,
       string methods), fixed arity, depth ≤ 4, byte span per node, Rust and
       Go emitters. `compute` emits its body from the term, so a commutative
       body canonicalises (`b * a` -> `a * b`) and is equal on samples;
       `map`, `filter`, `guard`, `return` still carry strings. The funnel's
       `derived` stays 4 because no workspace body is a commutative pair; the
       property is pinned by a unit test.
       `Lit | Var | App { op, args }`; a closed op table (arithmetic,
       comparison, boolean, string/sequence), fixed arity, depth ≤ 4, and a
       span per node. `project_prose` and `code_prose` produce terms; `synth`
       and a Go emitter consume terms; `compare` compares terms. No closures,
       free calls, paths, `?`, or blocks. This is the only change that
       compounds across all four surfaces: prose→code compositions become
       terms, code→prose refusals fall, the round trip derives bodies, and
       code consistency compares terms.
       **Falsifier (held-out, authored after the op table):** 20 requests or
       bodies with unseen compositions (filter+map+reduce, min/max, string
       pipelines). Pass = `wrong = 0` **and** (`derived > 4` **or** code→prose
       exact > 985 **or** a three-stage composition synthesizes). Fail = any
       wrong, or the adapter needs a closure/free call/block to clear the bar;
       revert and record the loser.
10. [ ] **Geometric constraints (0141, parked).** Domain adapter only; trigger
       is a real 3D/kinematic corpus or a measured symbolic failure.

## Request corpus (future test cases)

Each case is a user prompt, the declared behavior, and the current status. A
template is not intelligence; a wrong artifact is worse than a refusal.

- [x] `Code a rust web server that returns a hello cats on the page with a
      number that is the number of times the page is rendered.`
      Declared render counter: GET increments and the page shows
      `Page rendered N times`; no form. Generated project `cargo test` 2/2
      (two GETs see 1 then 2). Was previously answered by the static template,
      which was wrong.
- [x] `… the number of times the page is rendered multiplied by two.`
      The render counter carries a declared `MULTIPLIER`; the page shows
      `2, 4` across two GETs; generated `cargo test` 2/2. An undeclared
      arithmetic modifier (`plus`, `minus`, `divided by`) refuses. The first
      answer ignored the multiplier, which was wrong.
- [ ] `update function total in src/lib.rs to return the sum of xs` — the
      update verb and the original test as oracle; service/LSP wiring pending.
- [ ] `can this file be improved logically and how?` — one named intent or one
      clean refusal (currently two refusals).

## Carried open tasks (from the archive)

The contract/body ladder is unchanged and detailed in the archive:

- [ ] **1b Projection.** The contract is a query; the closure derives or
      refuses. No rule → a named refusal.
- [ ] **1c Contract source.** Test asserts first
      (`assert_eq!(f(literals), literal)`); `# Safety`/`# Panics` already;
      Rust contract attributes when present. No authored notation.
- [ ] **1d Oracle.** `oxiz` binary probe done (0.3.4); run it from an ignored
      test when 1a emits VCs. Never the answer path.
- [ ] **1e Gate.** 40 mutants, 0 false accepts; the 313 toolchain pairs as
      coverage/refusal; book 0; prose gold exact.
- [ ] **2a Callee contracts.** A declared callee contract is inlined or
      summarized; an undeclared call refuses.
- [ ] **2b Effect contracts.** `unsafe` and panic become effects in the same
      sequence as value facts.
- [ ] **3a Declared invariants.** A loop with an invariant is checked by
      induction; a loop without one refuses.
- [ ] **4a Mechanism states.** `opens`/`closes`, `above`/`below` as the
      existing state/interval law; measure the 8 prose pairs.
- [ ] **Claimed-ledger polarity.** `ClaimRow` has no sign, `canonical_claim_key`
      collides positive/negative triples, `.rhem` has no sign column. One
      change, verified by a from-scratch state hash.
- [ ] **Logical improvement request.** `can this file be improved logically?`
      needs one named intent (improvement by a declared rule) or one clean
      refusal; it currently refuses twice.
- [ ] **Path-qualified callee resolution.** The 4 `# Panics` false positives
      (`bitvec windows`/`chunks`) follow a quiet `new`; the rows are the
      falsifier.

## Recently closed, one example each

- [x] Typed return conditional — `sign` → `if x > 0 { 1 } else { -1 }`.
- [x] Binding and tail — a **restatement**, now refused; the compiler caught a
      lost `mut` in the copied body.
- [x] Fold → sum — `total` → `xs.iter().copied().sum()`.
- [x] Reductions — `product` → `xs.iter().copied().product()`; `tally` →
      `xs.iter().count()` (`usize`).
- [x] Restatement is not recomposition — 48 copies counted separately.
- [x] Counter page template — `[[total page views]]` → `AtomicUsize`,
      GET/POST, generated `cargo test` 2/2.
- [x] Static server page marker — `hello cats on the page` →
      `<h1>Hello Cats On The Page</h1>`.
- [x] Dynamic page refusal — `dynamic page with a counter` →
      `construction: dynamic needs state or a route; … one static page`.
- [x] Fence by LSP language — a `Code { language: "go" }` artifact → ` ```go `.
- [x] File/function consistency — `does this file have contradictions?`.
- [x] `contradict itself` restored — `does this document contradict itself?`
      finds the Blended `quantity_range` conflict (128 vs <127 critics); the
      rule accepts `contradict`, not only `contradiction`.
- [x] Polar/copula/pronoun folds — `does undo require a clean repository?` →
      no; `is the table the query path?` → yes; `does the reasoner branch on
      entity names?` → no.
