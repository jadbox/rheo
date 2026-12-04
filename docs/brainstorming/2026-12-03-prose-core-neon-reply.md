### 1. What is honestly a "core" vs. `Unknown`?

**Verdict:** For a claim-derivation core (*"the smallest set of distinctions from which the rest is derived"*), **`Unknown` (or the trivial `F \ Entailed` plus an explicit `Unparsed` frontier) is the only sound answer** until `∂` carries a real derivation relation `R` over claims and can read the source's law-bearing spans. A top-K term-coverage graph is **not** defensible as a core.

Why a term-coverage graph fails on the project's own laws ([whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L15-L65), [philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L139-L206)):

1. **Magnitude over form:** Selecting "top terms" by count ([ops.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/ops.rs#L2831)) ranks by repetition. A once-stated postulate loses to repeated framing nouns (`phenomenon`, `abstraction`, `case`).
2. **0-cell coverage ≠ 1-cell derivation:** In `C = (T, F, R, ∂)` ([whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L119-L144)), definitions live on terms `T` (0-cells), while derivations live on rule applications `∂ : premises → conclusion` over facts `F` (1-cells). Defining `wave function` derives zero non-definitional claims about wave functions.
3. **Silent omission of `Unknown` mass:** Nearly half the book (3,858 `unparsed` sentences, including OCR-broken equations) holds the actual laws. Returning a 36-sentence sheet without surfacing that unparsed frontier turns missing evidence into confidence ([philosophy.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/philosophy.md#L204)).

**Split the concept into two distinct, honest objects by what each actually guarantees:**

| Object | Layer | Definition | Honest output today on *Undivided Universe* |
|---|---|---|---|
| **Deductive Core** (`Core_R(F)`) | `F, R, ∂` | Minimal generating set (roots / quotiented SCCs of the checked proof DAG `∂_R`) such that `Cl_R(Core) = F`, **paired with** the `Unparsed` frontier. | **`Unknown` (refused for reduction beyond `F \ Entailed`)**, reporting denominator `(admitted=2546, entailed≈0, unparsed=3858, ocr_equation_unparsed=N)`. Only this object may be called `core`. |
| **Definitional Term Basis** (`TermBasis`) | `T` only | Directed DAG `G_def` over strictly gated **term-fixing acts** (`is defined as`, `means`, `we call`, `refers to`, `denotes` — the `DefinitionalGate` family in [whitepaper.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/whitepaper.md#L489-L516), **not** general `X is a Y` copulars). Edge `t₁ → t₂` iff `t₁`'s attested defining span uses `t₂`. **No top-K count cutoff:** emit either all of `G_def` or a **query-rooted backward closure** (`--basis-for <term>`), plus an explicit `undefined_frontier`. | Computable today, **explicitly labelled** `kind: "term_basis"`, `derives_claims: false`, `lossy: true`. Witnesses vocabulary lineage only, never claim entailment. |

---

### 2. How to measure it so a 36-sentence candidate sheet is never mistaken for a core

Keep the **two error budgets** separate ([testing.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/testing.md#L9-L24)): extraction quality (`TermBasis`) vs. derivation legality (`Core_R`). Character reduction % is descriptive metadata, never a gate metric.

#### Gold-sample design

1. **Tier A — Synthetic Proof-Closure Fixture (~25–30 sentences, zero reader noise):**
   Hand-authored sentences partitioned into ground-truth classes:
   - `axiom` (5–6 primitive definitions/rules),
   - `derived(by: R)` (8–10 claims provably derivable under declared `R`),
   - `independent` (4–5 admitted claims **not** derivable from `axiom` — must stay in `Core_R`),
   - `decoy` (5–6 high-frequency copular classifications, framing sentences, and equation fragments like `"Each phenomenon is an abstraction"`, `"is given by (7.20a)"`),
   - `unparsed_law` (2–3 OCR-corrupted equation lines).

2. **Tier B — Stratified Real-Chapter Gold (1 chapter of *Undivided Universe* + 1 held-out chapter/second book, checked against PDF image):**
   - **Exhaustive chapter recall anchor (~30–50 items):** every genuine `term_def` and every `law` (tagged `law_prose` vs. `law_ocr_equation`) in one bounded chapter.
   - **Stratified 100-sentence precision & abstention probe:**
     - 30 sampled from current `pattern=definition` (separates real `term_def` from copular classifications and parse artifacts like `nor`, `important`, `first`, `2.5`),
     - 30 sampled from high-frequency non-definitions (tests resistance to magnitude/frequency decoys),
     - 20 sampled from `unparsed` equation spans containing `=` or `(N.M)` refs (tests `Unknown` exposure),
     - 20 sampled from independent admitted non-definitional claims (tests closure reconstruction).

#### Metrics (all with explicit denominators)

- **For `Core_R` (deductive legality):**
  - **Unwitnessed Drop Rate (UDR):** `|Dropped ∩ Admitted \ Cl_R(Core)| / |Admitted|`. **Gate: `UDR == 0.0`.** Any non-zero UDR forbids the label `core` and forces `lossy: true, kind: "candidate"`.
  - **Closure Coverage:** `|Cl_R(Core) ∩ Admitted| / |Admitted|`. On a 36-sentence sheet with sparse `R`, this scores `~36 / 2546 (1.4%)`, exposing immediately that it does not generate the ledger.
  - **Core Minimality:** fraction of `c ∈ Core` where `c ∉ Cl_R(Core \ {c})`. **Gate: `1.00`** on Tier A.
  - **Unparsed Law Exposure:** recall of gold `law_ocr_equation` spans explicitly surfaced in `unknown_frontier` (not silently dropped). **Gate: `1.00`**.
- **For `TermBasis` (separate budget):**
  - **Definition Precision (`P_def`) and Recall (`R_def`)** on gold `term_def` vs. copular/framing decoys.
  - **Artifact Rate:** fraction of emitted definitions with a non-term subject (`nor`, `first`, `2.5`) or truncated equation object (`given by (7.20a)`). **Gate: `0.00`**.
  - **Support Completeness:** fraction of terms referenced inside kept definitions that are either defined in `G_def` or explicitly listed in `undefined_frontier`. **Gate: `1.00`**.

#### Falsifiers (any one fails the gate)

1. **Unwitnessed-drop falsifier (kills any 36-sentence candidate sheet):** An output labelled `core` has `UDR > 0`, or `Cl_R(Core) ≠ Admitted`, or emits a reduced core when `|Entailed_R| == 0` instead of returning `Unknown`.
2. **Repetition-invariance falsifier (*form, not magnitude*):** Append 50 duplicate copies of a non-axiom `decoy` paragraph to the input. If the emitted `Core` or `TermBasis` changes (beyond span lists), the selector is ranking by frequency and fails.
3. **Silent-OCR-omission falsifier:** A gold `law_ocr_equation` span disappears without appearing in `unknown_frontier`, or an equation fragment (`given by (7.20a)`) is admitted into `TermBasis`.
4. **Decoy/artifact falsifier:** Any parse-fragment or copular decoy (`nor`, `important`, `first`, `2.5`, `"Each phenomenon is an abstraction"`) survives into `TermBasis` (`artifact_rate > 0`).
neon-exit=0
