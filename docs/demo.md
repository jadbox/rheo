# Demo: counterfactual compliance audit of `<a>`

**Question.** *Can an `<a>` element contain another `<a>`?*

**Source.** HTML5 Pocket Reference, pages 14–16. The relevant sentence is on
page 15:

> HTML5 permits flow content (block elements) within `a` elements. There must be
> no interactive content (`a`, `audio` with controls, `button`, `details`,
> `embed`, `iframe`, `img` with `usemap`, `input`, `keygen`, `label`, `object`
> with `usemap`, `select`, `textarea`, and `video` with controls) contained in
> an `a` element.

The entry also says `a` is **interactive content**. So the answer is no: nesting
`<a>` inside `<a>` would put interactive content inside an `<a>`.

## Oracle fragment

The reasoner is **not trained**. The demo uses a hand-authored `.rhl` fragment
with page spans, so the engine is tested independently of any translator.

```prolog
sort element.
sort value.

pred element(element).
pred category(element, value).
pred content(element, value).
pred interactive_element(element).
pred contains(element, element).
pred violates(element, element).

fact @src("html5:p14") element(a).
fact @src("html5:p15") category(a, flow_content).
fact @src("html5:p15") category(a, phrasing_content).
fact @src("html5:p15") category(a, interactive_content).
fact @src("html5:p15") content(a, transparent).

rule @src("html5:p15") interactive_element(?e) :- element(?e), category(?e, interactive_content).
rule @src("html5:p15") violates(?parent, ?child) :- element(?parent), element(?child), interactive_element(?child), contains(?parent, ?child).

query interactive_element(a).       % Proven, Observed/Inferred
query violates(a, a).      % Unknown: nesting is not asserted
```

The oracle `content(a, transparent)` is a hand-authored abstraction. The full
book line is “Transparent, but may not contain other interactive elements”; the
R6 translator refuses that line rather than dropping the qualifier. The oracle
fixture exists to test the engine independently of the translator.

A branch asserts the hypothetical nesting:

```text
assume @src("branch") contains(a, a).
```

Then `violates(a, a)` is **Hypothetical** with the branch proof, while the base
model remains `Unknown` for `violates(a, a)`. `interactive_element(a)` stays `Inferred`
in the base and `Hypothetical`/`Inferred` in the branch according to its support.

**Executable check:** `tests/branch.rs::html5_anchor_cannot_contain_itself`,
using `tests/gold/html5-a.rhl`.

**End-to-end CLI check (2026-11-21).** `scripts/demo-audit.sh` and
`tests/demo_audit.rs` run the full sequence through the CLI: base queries,
branch, span retraction with audit, certificate save/check, tamper rejection,
and citation checks. The retraction state hash equals a from-scratch rebuild
without the p15 facts.

```text
link_element(a)         inferred, html5:p15
interactive_element(a)  inferred, html5:p15
violates(a,a)           unknown
branch violates(a,a)    hypothetical, @src("branch") + html5:p15
retract p15             retracted 7, proof verify ok, contradictions 0
audit                   proof verify ok, contradictions 0
check                   certificate ok; tampered state hash exits 3
```

**Certificate check.** Save and independently verify the closed model:

```bash
rheo-llm rheom tests/gold/html5-a.rhl -o /tmp/html5-a.rheom
rheo-llm check /tmp/html5-a.rheom
```

## Why this is the pragmatic demo

- Real technical prose with exact page citations.
- Multi-hop: element → category → interactive → containment → violation.
- Branch: assume the nesting; derive the violation without mutating the source.
- Retract: remove a misparsed attribute/category by span; rederive; audit.
- Audit: every proof checks; every citation resolves; contradictions are explicit.
- It is the inverse of an LLM/RAG answer: the prose is not memorized; the proof
  is the product.

## What if the book doesn't say “contain”?

The answer is conditional on the **book's definition**, not on the English word.
The engine is English-blind; `contains` is a schema predicate with a definition
and a span. See
[`decisions/0002-schema-and-lexicon.md`](./decisions/0002-schema-and-lexicon.md).

- If the book says “no interactive content ... contained in an `a` element”,
  map that to `contains(parent, child)` as **direct content-model nesting** and
  apply the `violates` rule.
- If it says “an `<a>` may not contain another `<a>`” directly, the translator
  can emit `violates(a, a)` as a fact with the same span; the rule is redundant
  but the answer is the same.
- If it uses “contain” for a transitive descendant relation, add a separate
  `descendant_contains` predicate and a transitive rule. Do not reuse the direct
  containment rule.
- If the book never defines the relation, the translator refuses; the engine
  returns `Unknown` with the missing predicate. It never maps by string
  similarity or embeddings.

So the demo's answer is: **No, under the book's content-model definition of
containment**, because `<a>` is interactive content. Without that definition,
the honest answer is `Unknown`.

## Translator material (separate stage)

The reasoner has no weights. If a translator is used, it is a **separate,
measured stage**:

1. **Base model:** a small local 1B–3B instruct model via `llama.cpp`/Ollama,
   already pretrained on general English. It is not asked to answer questions
   or store the book.
2. **Translation target:** a constrained `.rhl` schema (sorts, predicates,
   facts, rules, `assume`, `@src`). Grammar-constrained decoding or a strict
   JSON schema.
3. **Training/evaluation material:** a sentence-level gold set built from the
   HTML5 reference (and later the other technical books): each sentence paired
   with its intended clauses and span. Start with 100–300 sentences; measure
   precision, recall, span accuracy, and refusal rate.
4. **No ZIM yet.** The Kiwix `wikipedia_en_top_nopic` corpus is for scale and
   translator robustness after the book gates. It is not training data for this
   demo.
5. **Scanned books wait.** *The Practice of Dzogchen* and *The Undivided
   Universe* are image scans; OCR them before using them as gold corpora.

**Error budget.** End-to-end accuracy = translator precision/recall × engine
accuracy on oracle clauses. Report both. A refusal is a valid result; a silent
guess is not.

**R6 baseline (2026-11-20).** The committed gold has **300 records** (267 book
fields, 20 paraphrases, 3 holdouts, 10 undefined terms). The closed-lexicon
translator scores **P = R = F1 = 1.0000** with **203/203** exact positives,
**97/97** correct refusals, and **308/308** spans. The engine proves **285/285**
unique oracle clauses as `Observed`, derives `interactive_element(a)` as
`Inferred`, and returns `Unknown` for an imaginary category. This measures the
contract, not open-domain English. See
[`decisions/0005-translator-gold.md`](./decisions/0005-translator-gold.md).

## Gate

- Base answers unchanged after the branch.
- Branch `violates(a, a)` is `Hypothetical`, never `Observed`.
- Retraction by span rederives and matches a from-scratch rebuild.
- `audit` reports zero unresolved spans and explicit contradictions only.
- `check` accepts the saved `.rheom`; a tampered step or hash fails.
- The proof cites `html5:p15` for the interactive-content rule.
