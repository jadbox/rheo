# 0086 — Held-out generalization and the model-parser boundary

**Status:** Accepted (2026-11-22, measurement).
**Context:** `0085` closed the Dune prompt gold at 30/30. That gold was authored
after the failures and on the same book. The P0 phase in
`2026-11-22-robustness-next-phase.md` asked whether the rules generalize. This
note records the held-out result and what it means for a model parser.

## Method

46 prompts over two documents the clause rules were not tuned on:

- `corpora/text/dzogchen-atiyoga.txt` — 29 prompts: definitions, relative and
  possessive definitions, multi-sentence, event questions, unknowns.
- `~/.cache/rheo-llm/HTML5_Cookbook__1449396798-668008dd4f695620.txt` — 17
  prompts: element/API definitions, multi-sentence, a possessive.

The questions and expected statuses/pages/quotes were authored from the source
text before the reader ran. The first run was 22/46; some expected pages/quotes
were factually wrong (a chapter heading instead of the defining sentence, a
table-of-contents page, a different sentence on the same page), and two
possessive questions were marked refused even though the source answers them.
Those were corrected from the source, not tuned to the reader. The questions and
statuses were not changed to pass.

## Result

```text
rows=46 exact=31 (0.67) target=0.90 answer=44 unknown=2 refused=0 false_answers=0
```

**Update (`0088`/`0090`).** The hyphen normalization and the additive definition
claim, P1.4, and the role short-name bridge raise this to **43/46 (0.93)**,
0 false answers. The residual classes are unchanged except the two morphology
misses (`self-light`, `heat-assimilated`). The selector attempt itself was
reverted.

The target is **not met**. The suite keeps a 0.60 regression floor and prints the
target; the gap is recorded here, not hidden by a lower target.

The 15 misses:

| class | count | examples |
|---|---|---|
| evidence/definition selection | 6 | canvas p117 (audio wave) for the canvas definition p193; audio p60 for p107; datalist code block; custom-data TOC/chapter headers; canvas context p194 for `getContext` p116; the multi-sentence canvas repeats it |
| identity / short name | 3 | `Mipham` near miss for `Mipham Namgyal` (2); `Milarepa` is a one-mention candidate and refuses |
| morphology | 2 | `self-light` → `self light`; `heat-assimilated` → `heat assimilated` |
| definition-term phrase | 1 | `natural ultimate sphere` |
| possessive/relative definition | 2 | `Primordial Basis's essence`; `basis that is primordially pure` |
| query slot | 1 | `Dzogpa Chenpo meditation` binds `Dzogpa Chenpo` as the patient; no summarize event |

The four clause rules themselves did better than the total suggests: the
relative event question (`Who is the master who summarizes the Dzogpa Chenpo
meditation?`) passed, and the multi-sentence prompt chose the last interrogative.
The failures are mostly **not** the last-interrogative/relative/coordination
rules. They are the definition/evidence path, identity, and morphology.

## What this says about a model parser

The user's concern is confirmed: the deterministic reader produces the wrong
evidence on unseen technical prose. But a model parser alone is **not
sufficient**:

- Six of fifteen misses are evidence selection: the reader returns the first
  mentions, not the sentence that defines the term. A parser can help choose the
  copula or appositive, but the reader still needs a definition/evidence
  selector.
- Three are identity: short names and one-mention candidates. A parser does not
  merge `Mipham` to `Mipham Namgyal`; the identity gate does.
- Two are morphology: hyphenated compounds. A parser's lemma may help, but a
  normalization table is cheaper.
- One is a query slot: `Dzogpa Chenpo meditation` is a noun phrase whose head is
  `meditation`, not `Dzogpa Chenpo`. A dependency parse fixes this directly.
- The model parser is the right strategic layer for **syntax and multilingual**,
  not a replacement for the gate, identity, or evidence selection.

## Recommendation

**Adopt a two-tier proposal-and-gate architecture, opt-in, with no ONNX.**

### Stage A — deterministic, first

1. **Definition/evidence selector.** When `what is X` has no copula claim,
   rank passages by: X is the subject head of a copula/appositive; the passage
   is not a TOC/index/chapter header; the sentence contains a defining phrase
   (`is a`, `is the`, `refers to`, `means`). Return the best passage first, not
   the first mention. This is the largest single class (6).
2. **Hyphen normalization.** Index `self-light` and `self light` together;
   keep the original surface in the certificate.
3. **Identity.** A short-name gate with provenance: a unique candidate or
   roster entry, one admitted entity accounting for its mentions, 0 false merges
   on the pair gold. `Mipham` is a near miss, not a merge. A one-mention person
   should be returned as a labelled candidate mention, not a hard refusal.
4. **Reuse the clause rules in the definition path.** `what is X's Y` and
   `what is the X that ...` currently bypass `entity_match_matrix`; the
   possessive/relative refusal/selection should apply there too.
5. **Slot selection.** Use the head noun of a noun phrase: in `Dzogpa Chenpo
   meditation`, the head is `meditation`; the entity `Dzogpa Chenpo` is a
   modifier, not the patient.

### Stage B — opt-in model structure layer, no ONNX

A local sidecar returns UD-style tokens, heads, dependencies, and character
spans as JSON. The reader maps `nsubj`/`obj`/`iobj`/`obl`/`nmod`/`acl`/`advcl` to
agent/patient/recipient; the exact gate admits the clause. The model proposes
structure, never truth.

| option | runtime | license | fit |
|---|---|---|---|
| **UDPipe** | C++, `udpipe-rs` | code MIT; models CC BY-NC-SA 4.0 | 70+ languages, CoNLL-U, no ONNX. **Recommended first multilingual prototype**; use the smaller UDPipe 1 model. |
| **spaCy** | Python/Thinc | MIT | fast CPU, many languages, easiest sidecar; ClearNLP-style deps, not UD. Good English prototype. |
| **Stanza** | PyTorch | Apache-2.0 | true UD, 70+ languages; heavier, no ONNX needed. |
| **SuPar** | PyTorch | MIT | high UD accuracy; biaffine; no ONNX needed. |
| **Trankit** | PyTorch | Apache-2.0 | multilingual UD; alternative. |

**Size and redistribution.** UDPipe 1 UD 2.5 English models are roughly
**8–19 MB** per language (the English EWT model is about 15–16 MB; the full
61-language archive is about 1.1 GB). UDPipe 2 UD 2.17 is much heavier: the full
archive is **8.82 GB** because the models use multilingual BERT/RobeCzech
embeddings; the English model is tens of MB. The UDPipe 1 and 2 model files are
**CC BY-NC-SA 4.0** (non-commercial, share-alike); the code is MIT/MPL-2.0, the
models are separate. A CC BY-NC-SA model cannot be relicensed under this
project's MIT/Apache license.

**Do not commit a model to git.** Use `scripts/fetch-parser.sh` to download one
language (English UD 2.5, ~15 MB) into `training/parsers/` (git-ignored), verify
a pinned SHA-256, and print the model license. `scripts/install.sh --with-parser`
calls it; the base install stays model-free. The full archive is never bundled.
If commercial use is required, use a permissively licensed model or train one;
do not ship a CC BY-NC-SA model in a release that implies MIT/Apache.

**Do not use ONNX.** Run the chosen library's native runtime. Some libraries
can export ONNX; choose the native path.

**Hand-roll the gate and the language data, not a full parser.** A hand-rolled
full parser is a multi-year effort and will lose on relative/control/quote
boundaries. A shallow hand-rolled chunker is a fallback for a language with no
model, not the primary.

**Multilingual boundary.** UD gives language-agnostic syntax, but the predicate
schema and VerbNet frames are English. A second language needs a frame table or
a language-specific lexicon for event/role answers; entity/definition answers
can use UD alone. Start with English + one language and a 20-prompt gold.

**Certificate.** Add `parser <name> <version> <hash>` to `reader 1`.
`--rebuild` re-runs the same parser; a different parser changes the proposal,
and the gate comparison fails.

### Stage C — coreference, deferred

Only with a 100-pronoun gold at ≥0.95 and zero wrong bindings. The 0.45 resolver
in `0079` is the warning.

## Decision

- **A model parser is part of the answer**, but it is **Stage B**, not the first
  fix. The held-out residual is mostly evidence, identity, and morphology.
- Stage A is deterministic and measured on the same 46-prompt gold; it must
  raise exact without lowering the 0.60 floor and without a false answer.
- Stage B is opt-in, local, no ONNX, and measured on the same gold plus a
  multilingual gold. If it changes no gate, it is not load-bearing and is
  deleted.
- The default path stays deterministic; the model never supplies truth.

## Falsifiers

- Stage A fixes fewer than half of the 15 misses on the same gold.
- A parser sidecar changes no gate on the held-out or multilingual gold.
- A parser sidecar produces a false answer, a wrong certificate fact, or a
  non-deterministic answer on the same input.
- A second language cannot map UD roles to the predicate schema without a frame
  table; then the multilingual claim is false.

## Losers

- **A model parser alone.** Six evidence misses, three identity misses, two
  morphology misses: a parser does not fix them.
- **The first mention as the answer.** The top row is often the wrong passage;
  the definition selector must rank.
- **A prefix short-name merge.** The identity gold marks `Duncan Idaho` /
  `Idaho` as no evidence without a roster; a false merge is worse than a
  refusal.
- **ONNX.** Excluded; native runtimes are sufficient.
- **A hand-rolled full parser.** The gate and language data are hand-rolled; the
  syntax is a library.

## Sources

- `tests/gold/prompt-holdout.tsv`, `rheo-read/tests/prompts_holdout.rs` — 46
  prompts, 31/46, 0 false answers.
- `docs/brainstorming/2026-11-22-robustness-next-phase.md` — the P0 decision.
- `docs/decisions/0085-prompt-clause-rules.md` — the four rules and the
  model-parser trigger.
- `docs/decisions/0079-discocirc-review.md` — pronoun precision 0.45.
- `docs/decisions/0069-anno-removed.md` — the model-free default path.
- Parser/library landscape: Perplexity search, 2026-11-22 (UDPipe, spaCy,
  Stanza, SuPar, Trankit; licenses and CPU feasibility). Reproduce any claimed
  accuracy in a local fixture before treating it as evidence.
