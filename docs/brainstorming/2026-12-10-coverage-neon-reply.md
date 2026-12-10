### 1. Code coverage: publish the silent-doc boundary, and if you add one primitive, make it a three-valued interprocedural effect-and-anchor summary

**Plain verdict first:** Over *existing, unconstrained doc comments*, **this fragment is at its boundary.** Of the 1,191 silent rows in [`tasks.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tasks.md#L49-L88), 1,066 carry no return cue at all; they are purpose labels (`"Parse a feasibility prompt"`), not propositions. No sound engine primitive can turn an unconstrained job summary into a checkable proof without guessing noun→symbol bindings.

- **Reject body-derived contracts as a coverage primitive.** Generating a doc sentence from the body and checking it against the same body has only **one** independent witness (`body == project(body)`). Even behind `check == Satisfied`, it is a *drift-pin* for future edits, not a judgment of the current body — it cannot produce a present contradiction, and [`0206-silent-value-contract.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L286-L309) + [`0206-silent-value-contract.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L465-L500) already measured its ceiling (1 boolean sentence; 7 non-`len` value sentences).
- **Why naive positive effect matching also fails on `./crates`:** Sampling the 219 effect-worded docs shows two fatal traps: (a) `"Read ..."` in this repo overwhelmingly means *parse an AST/string* (pure), not disk I/O; and (b) only ~12 effect docs name a parameter/field in backticks — the rest name domain nouns (`"the sidecar"`, `"the report"`, `"the ledger"`) with 0 declared `DomainPack` bindings.

**The single sound engine primitive worth adding:** **Three-valued interprocedural effect + anchor closure in Datalog** (`fn_effect(fn, kind, anchor)` and `effect_complete(fn)`), reusing `rheo-reason`'s bottom-up closure and the `Class::Unknown`-absorbs discipline already in [`effect.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/effect.rs#L43-L83).

- **Smallest sound law (two clauses over one closed primitive-sink table `{FsWrite, FsRead, Mutate, Panic}`):**
  1. **Universal absence (needs no noun binding):** Doc states an absence (`read-only`, `does not write`, `does not touch the filesystem`, `does not mutate`, `never panics`).
     - **Proves** iff `effect_complete(f)` holds (every transitive callee resolves in the workspace or in the closed primitive table; any trait object, closure, or unmodeled external callee sets `effect_complete = false`) **and** `¬∃a. fn_effect(f, K, a)`.
     - **Contradicts (two citations)** iff `∃a. fn_effect(f, K, a)` — citing the doc span and the transitive call chain to the concrete sink span (even if other callees are opaque).
     - **Refuses (`Unknown(opaque_callee)`)** iff `!effect_complete(f)` and no `K`-sink is reached.
  2. **Signature-anchored positive effect (target identity required):** Doc states effect `K` on an explicit anchor `a` — strictly a backticked parameter (`Param(i)`), `self.<field>`, or a `DomainPack`-declared noun→anchor binding (never an unanchored English noun, and `"Read"` requires an explicit file/disk/path cue so parsers stay disengaged).
     - **Proves** iff `fn_effect(f, K, a)` is derived (proof DAG = call/argument flow chain from `a` to sink).
     - **Contradicts (two citations)** iff `effect_complete(f)` holds **and** `¬fn_effect(f, K, a)` (either `f` never performs `K`, or performs `K` only on `b != a`).
     - **Refuses (`Unknown`)** iff `!effect_complete(f)` and `¬fn_effect(f, K, a)`, **or** the doc's object is an unbound English noun (`refused: unanchored_effect_target`).

- **Exact thing it proves (and honest reach):** It breaks the `0 refutable leaves` / `189 delegated calls` wall in [`0206-silent-value-contract.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0206-silent-value-contract.md#L441-L463) and unifies doc checking with architectural invariants (e.g., `rheo-reason` never executes a process or touches disk). On `./crates` today, expect a **modest honest lift (~20–30 rows**, mostly the ~20 negative/read-only docs plus anchored I/O/mutation helpers), not a dent in the 1,000+ plain job labels. Moving past that ceiling requires either **anchored doc/pack authoring** or shifting the second witness from free-form docstrings to **caller/test/spec-table contracts**.

- **Falsifier:**
  1. A `"read-only"` doc whose callee chain reaches `fs::write` (two hops down) must emit a two-citation **contradiction**, not silent or proved;
  2. A `"read-only"` doc calling an unmodeled external/trait-object function must return **`Unknown(opaque_callee)`**, never a proof;
  3. A doc `"Writes to dst"` on `fn copy(src: &Path, dst: &Path)` whose body writes `src` must emit a **contradiction** (wrong anchor);
  4. A doc `"Writes the report"` with no `DomainPack` binding must **refuse (`unanchored_effect_target`)**, never prove;
  5. A parser documented `"Read one arm"` must stay **disengaged** (0 false contradictions on pure parsers).

---

### 2. Prose: publish the expository-book floor, reject bare sentence-local `"therefore"` cuts, and step into normative/argument prose via polarity-tense normalization

**Plain verdict first:** **Publish the natural expository-book floor as a measured boundary.** As already recorded in [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md#L6-L35), the 0.7% (`18 / 2,533`) on *The Undivided Universe* is 18 `identity` duplicates — **0% derived core** (0/100 on the stratified whitepaper + book audit). Expository books obey Gricean economy: they state each claim once and omit intermediate bridges. A sound, LLM-free reasoner *should* find near-zero redundancy there.

**Why sentence-local derivation (`same subject, one connective`) is NOT the right fragment:**
1. **Already tried and measured at 0%:** `sentence-conclusion` (`"the sentence says therefore"`, same subject) already exists in [`ops.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs#L2816-L2858) and was inside the 6-rule set that scored **0/100** in [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md#L8-L13).
2. **Unsound as a compaction cut without a bridge:** `"X is A, therefore X is B"` only attests that the *author claimed* an inference; without a stated bridge `A → B`, removing `X is B` violates invariance because `X is B` cannot be re-derived from `X is A`. Only syntactic eliminations (`and-elimination` and intersective `definitional-subsumption`, already in [`ops.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs#L2875-L2928)) are sound sentence-local cuts. Bare `"P, therefore Q"` belongs in **abduction** (`Unknown(missing_bridge: P -> Q)`), never in cut-eligible entailment.

**The smallest sound step from authored taxonomies (41%) toward real prose (LLM-free):**
Target **natural argument and normative/specification prose** (where rules and conclusions *are* stated — e.g., `forallx`, RFCs, compliance specs, HTML5 reference rules, or spec-prose joined against code/manifests), and close the exact gap already measured in [`0193-prose-floor.md`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0193-prose-floor.md#L66-L108):

- **Smallest sound law — Closed Tense/Auxiliary Polarity Normalization for Stated Rules:**
  Normalize finite non-modal verbal clauses into one canonical signed atom `(subject, verb_lemma, object, polarity ∈ {+, -})` using the existing WordNet verb lemmatizer plus a **closed non-modal auxiliary table** (`do/does/did/will/has/have/had` + optional `not`/`n't`), while **refusing** epistemic/deontic modals (`may`, `might`, `could`, `should`, `must`) from collapsing into plain indicative polarity. Feed that canonical signed atom into existing **stated-rule** eliminations (modus ponens, modus tollens, universal property/normative instantiation) where both the rule span and premise span are explicitly attested.

- **Exact thing it proves:** When a natural argument or spec states a rule (`If the world ends today, ...` / `Every X must not Y`) and a premise or negated consequent differing only in tense/auxiliary inflection (`the world will not end today`), the stated conclusion is derived with **two citations** (rule span + premise span) and `UDR = 0`. Everything outside the closed indicative auxiliary table (hedges, modals, unstated bridges) refuses by name.

- **Falsifier:**
  1. `"If the world ends today, ..."` + `"The world will not end today"` derives the modus-tollens conclusion as `stated` (moving `forallx` above its current 2/11 `stated` floor) with two citations and `UDR = 0`;
  2. An epistemic or deontic modal (`"The world might not end today"`, `"The world should not end today"`) **must refuse** polarity collapse (`modal_mismatch`), never firing modus tollens;
  3. A bare `"X is A, therefore X is B"` with no stated bridge rule **must not cut** `X is B` (emits a missing-bridge refusal/obligation instead);
  4. `claim-combined.md` stays at **41.9% with `UDR = 0`**, and expository books (*The Undivided Universe*, `whitepaper.md`) remain published as a **non-redundant boundary (~0% derived)** rather than fitted.
