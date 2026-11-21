> **Editorial note (2026-11-21).** This is the advisory reply as returned. The
> composition was re-run after the four missing scope declarations were added
> and the orphaned holds corrected: the leak is **109** false projections on
> **261** declared facts, and the gate now records `orphaned_holds=0`. The
> recommendation stands: `asserts ∧ scopes ∧ holds` is an interim guard; a
> ternary `asserts_in/3` is the target law if shared claim constants appear.

I'm reading the core design docs, test fixtures, and recent architectural decisions to ground the analysis in the exact current semantics and codebase.
I've gone through the core docs and the outer/inner fixture. Next, I'll read the rest of the whitepaper, the relevant decision records on admission and withheld vocabulary, and the remaining fixtures to see how partial scoping shows up across the slices.
I'm reading the remaining three Dzogchen fixtures plus the brainstorming review and testing notes to get the full picture of partial scoping and how the translator and proof engine are currently built.
I'm checking recent git history and inspecting the translator implementation and one of the translator gold files to verify how clauses and surfaces are currently structured.
### 1. Compositional law for scope

**Verdict:** Keep scope in the relational Datalog fragment (not an engine-level modal dimension), and treat `asserts ∧ scopes ∧ holds` as an **interim guard, not the final compositional law**. The right compositional law in v0.1 is **atom-level ternary qualification of scoped assertions** (`asserts_in(argument, claim, scope)`), with `asserts(argument, claim)` retained for genuinely unscoped claims and `scopes`/`holds` derived as projections when needed.

#### A. Relational decomposition: `asserts(?a, ?c) ∧ scopes(?a, ?s) ∧ holds(?s, ?c)`
This fixes the intra-argument Cartesian product (removing the 62 leaks measured in [0041-scope-composition.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0041-scope-composition.md#L35-L62)), but decomposing a ternary relation `(argument, claim, scope)` into three binary shadows is **lossy**:

- **Cross-argument scope contamination (lossy triangle join):** Because `holds(scope, claim)` is unattributed to an argument, composing two arguments that share a claim constant `c` leaks scopes across arguments. If `a1` asserts `c` under `s1` and also ranges over `s2` for another claim `c'`, while a second argument `a2` asserts `holds(s2, c)`, then `a1` spuriously derives `scoped_claim(a1, c, s2)`. [dzogchen_composition.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/dzogchen_composition.rs#L18-L26) currently hides this only because the seven slices use disjoint `c_*` constants. Once two chapters share a claim constant (or disagree on whether it is provisional vs. definitive), composing them changes `a1`'s local closure without a new fact about `a1` (violating [0041-scope-composition.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0041-scope-composition.md#L104)).
- **Orphaned-`holds` dropout (already live in two fixtures):** Requiring redundant `scopes(a, s)` drops claims that *do* have explicit `holds` facts:
  - [dzogchen-introduction.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-introduction.rhl#L62-L68) declares only `scopes(a, s_sutra_tantra)`, so `holds(s_relative, c_appearance_difference)` and `holds(s_absolute, c_emptiness_same)` never derive `scoped_claim`.
  - [dzogchen-continuum.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-continuum.rhl#L62-L69) declares only `scopes(a, s_tantra)`, so `holds(s_outer, c_lower_lack_perfection)`, `holds(s_outer, c_lower_lack_union)`, and `holds(s_inner, c_two_stages_essential)` fail to derive `scoped_claim` (and `c_lower_lack_perfection`/`c_lower_lack_union` also fail `supported_claim` despite [lines 54–55](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-continuum.rhl#L54-L55)).
- **Scope-blind `entails`:** `entails(claim, claim)` carries no scope; any future transitive closure over `entails` cannot tell whether an entailment holds inside one scope or across scopes.

#### B. Scope qualifies the atom (explicit argument slot in `.rhl`)
Two sub-forms:
1. **Ternary scoped assertion (`asserts_in(argument, claim, scope)`):** Matches Hiley's principle ("the whole is prior to its parts"): the speech act is one ternary fact, and `asserts`/`scopes`/`holds` are projections. Zero engine changes, zero cross-argument leak, zero orphaned-`holds` dropout.
2. **Pervasive scope parameter on object predicates (`p(scope, ...)`):** Standard Kripke-world reification in Datalog.

**Failure modes:**
- **Viral `?s` threading & silent mismatch:** On object-level rules (`p(?s, ?x) :- q(?s, ?x), r(?s, ?x)`), forgetting to unify `?s` across two body literals (`?s1`, `?s2`) silently reintroduces cross-scope leaks; declared sorts ([whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L272-L277)) cannot catch two distinct variables of sort `scope`.
- **Sentinel-scope temptation:** Forcing a scope slot on every predicate coerces a fake `s_global` / `s_unscoped` constant when the text states no scope, violating abstention. (Using `asserts_in/3` alongside `asserts/2` avoids this at the cost of two predicates.)
- **Translator arity friction:** [translator.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/src/translator.rs#L226-L242) currently assumes binary `{subject}` / `{value}` frames. Emitting ternary `asserts_in(a, c, s)` requires either ternary frames or explicit scope-context attachment in the translator.

#### C. Scope as a modal / engine-level dimension (like `Interval` or `Tier`)
**Failure modes:**
- **No single universal scope algebra:** Discourse intervals are a single total order (`[start, end)`, intersection on conjunction, overlap for contradiction). Doctrinal scopes are not: `s_outer` vs. `s_inner` are **disjoint** ([dzogchen-outer-inner.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-outer-inner.rhl#L63-L73)), `s_mengagde ⊆ s_inner ⊆ s_tantra` is **hierarchical**, and `s_relative`/`s_absolute` or `s_provisional`/`s_definitive` are **orthogonal axes**.
  - Baking **flat equality/intersection** into the join prevents hierarchical rules and breaks cross-scope comparative rules (e.g., contrasting outer vs. inner or provisional vs. definitive in one rule).
  - Baking a **lattice or presheaf** into `Complex`, `ProofNode`, `pointwise_hash`, `BranchView`, and `.rheom` v4 violates [whitepaper.md §12](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L1101-L1110) and AGENTS.md Rule 10 ("one logic, one algebra").
- **Loss of first-class quantification over scopes:** Doctrinal arguments reason *about* scopes (`scopes(a, ?s)`, `holds(?s, c)`). Moving scope into hidden fact metadata prevents quantifying `?s` or declaring inter-scope relations unless you add reflective modal operators.
- **Unscoped default trap:** For facts without `@scope(...)` (the 41 unscoped claims, or all of HTML5), defaulting to universal scope `⊤` silently projects unscoped facts into every scope (recreating the leak), while defaulting to `⊥` prevents unscoped facts from joining with scoped ones.

---

### 2. Is partial scoping legitimate, and what is the minimal gate?

**Verdict:** **Yes — partial scoping is legitimate and epistemically required.** Requiring every `asserts(a, c)` to have a `holds(s, c)` fact would violate the project's core discipline ("unknown abstains"; [philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L204-L206)).

Looking at the 41 unscoped claims across the seven fixtures, they split into two distinct kinds:
1. **Genuinely unscoped / framing / unstated-scope claims** (e.g., `c_three_outer` in [dzogchen-outer-inner.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-outer-inner.rhl#L36), `c_slander`/`c_texts_teach` in [dzogchen-paths.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-paths.rhl#L44-L45), `c_fluent_hides` in [argument.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/argument.rhl#L46)). Requiring `holds` on these would coerce the author or translator to **fabricate a scope** with no source span.
2. **Accidental omissions and schema conflation:**
   - Unscoped peers of scoped claims (e.g., [dzogchen-introduction.rhl](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-introduction.rhl#L37-L40) scopes `c_view_free` under `s_sutra_tantra` but leaves the other three of the four distinctions unscoped).
   - The 5 orphaned `holds` facts in `dzogchen-introduction.rhl` and `dzogchen-continuum.rhl` noted above.
   - `supported_claim(?a, ?c) :- supports(?a, ?c), scopes(?a, ?s), holds(?s, ?c)` silently drops every supported-but-unscoped claim (e.g., `c_fluent_hides`, `c_cause_result_indivisible`, `c_thregchod_path`). Either decouple `supported_claim` from `holds` or rename it `scoped_supported_claim(?a, ?c, ?s)`.

#### Minimal gate (no new engine syntax; do NOT use NAF on open `holds/2`)
Do **not** declare `closed holds/2` to derive `unscoped_claim` by NAF — `holds/2` is an open predicate ("scope not stated in source" ≠ "holds in no scope", per [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L899-L903)). Instead, add a **four-check structural invariant** in [dzogchen_composition.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/dzogchen_composition.rs):

1. **Zero scope leaks (existing):** Every derived `scoped_claim(a, c, s)` has an observed `holds(s, c)` (or is directly `asserts_in(a, c, s)`).
2. **Zero orphaned `holds`:** For every slice, every `(a, s, c)` with observed `asserts(a, c)` and `holds(s, c)` must also satisfy `scoped_claim(a, c, s)` (immediately catches the missing `scopes` declarations in `introduction` and `continuum`, or becomes automatic under `asserts_in/3`).
3. **Exact partition & explicit abstention:** Partition every slice's `asserts(a, c)` into `scoped` (≥1 derived `scoped_claim(a, c, ?s)`) and `unscoped` (0 `holds(_, c)` facts). Assert:
   - `scoped + unscoped == |asserts|` (zero orphaned-only claims),
   - every `unscoped` claim returns `Unknown` for `scoped_claim(a, c, ?s)` (explicit abstention, never projected),
   - report `supported_without_scope` separately so `supports` gaps stay visible.
4. **Per-slice coverage floor:** Pin each slice's `(scoped, unscoped)` counts (currently `39 scoped / 41 unscoped` across 80 claims, once orphaned `holds` are resolved) so scope coverage cannot silently regress without a recorded decision ([0041-scope-composition.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0041-scope-composition.md#L106)).

---

### 3. Next grounded-LLM gate: realizer vs. model-proposed clause admission

**Choice:** **Model-proposed clause admission on a new OCR page with a source-attested gate.**

#### Why not a deterministic proof-to-text realizer first?
- **It cannot falsify the thesis.** A deterministic realizer over a closed predicate schema is a template formatter over `ProofGraph::render` — it is grounded by construction, just like a closed lexicon written by the same hand. Passing it proves formatting, not grounding.
- **It leaves the real existential risk untouched.** As [2026-11-21-layer-plan.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/brainstorming/2026-11-21-layer-plan.md#L138-L140) already diagnosed, the product risk is no longer *"can it reason or display a proof?"* — it is *"where does its evidence come from?"*
  - On HTML5 R6.2 ([0013-model-proposer.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0013-model-proposer.md#L51-L58)), Qwen3VL-8B added **0** coverage over deterministic spelling normalization.
  - Across all six Dzogchen slices, the translator golds (e.g., [dzogchen-outer-inner-translator.gold](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/tests/gold/dzogchen-outer-inner-translator.gold#L1-L47)) still feed pre-structured `Claims: ...` cards into a per-slice exact lexicon, not raw OCR prose.
  - Prose generation is also an explicit v0.1 non-goal ([whitepaper.md §12](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L1101-L1110)).

#### Why new-page model-proposed clause admission tests the thesis sharply
It puts the actual grounded-LLM architecture — **untrusted neural proposer → `Tier::Hypothesized` candidate → source-attested gate → `Tier::Observed` → exact closure + `.rheom` certificate** ([0030-translator-admission.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0030-translator-admission.md#L19-L36)) — into contact with unseen real prose for the first time, directly fulfilling [0013-model-proposer.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0013-model-proposer.md#L56-L58) (*"must show a proposal-recall gain over the deterministic control on a harder split, with gate precision unchanged"*). Crucially, it exposes the real stress line of the thesis: a verbatim-quote span gate catches fabricated quotes and wrong pages, **but** doctrinal prose has polarity flips (prasaṅga `refutes` vs. `asserts`) and scope swaps that share the exact same page quote.

#### The falsifier
Select **one unseen contiguous OCR slice** (2–4 pages of *The Practice of Dzogchen* not in the six existing slices) with an independently authored gold `.rhl` oracle and query set (never shown to the proposer or gate). Run both (a) the deterministic closed-lexicon + normalizer control and (b) a frozen local model run (recorded model SHA-256, temp 0, seed, prompt version) on the **raw OCR text** through the **same mechanical source-attested gate** (checking schema/sorts, verbatim quote resolution on the cited OCR page, and scope-composition laws — **without** a hand-authored per-page constant TSV). Include an **adversarial probe set** on the same pages: unattested claims, wrong-page citations, scope-swapped claims, and polarity-flipped prasaṅga refutations.

The gate is **falsified** if any of the following holds:
1. **No recall gain over control:** Admitted model-proposed clause recall on the unseen OCR pages does not strictly beat the deterministic control (repeating R6.2's 0-gain tie).
2. **Gate leakage / false admission:** Any unattested claim, wrong-page citation, or **scope-swapped / polarity-flipped** adversarial probe is admitted as `Observed` (`false_accepts > 0` on probes), or gate precision drops below the bar because a valid page quote masks a misparsed relation without an explicit refusal/abstention path.
3. **Circularity or proof break:** Passing requires a hand-authored per-page gate TSV (relocating the closed lexicon into the gate), or the admitted clauses fail to recover the gold engine queries / fail `rheo-llm check` on the resulting `.rheom` certificate.
