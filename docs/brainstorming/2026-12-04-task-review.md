# 2026-12-04 — What is the single critical path from the semantic frontier to a checkable super-compiler output, and which polish/missing items move, defer, or die?

## Question

Should the next move be the read-only project cut (P1.6), the project claim ledger (P1.9), or the post-state/quote-empty reader laws (P1.3/P1.4) — and which of the 8.x ergonomics, D2/D3, P1.5, and 4.20 should move, defer, or die to get there?

## Evidence

- `condense ./` (gate 696): **0 checked operations, 14 derived compositions (89 operation clauses), 19 body laws, 17 body gaps, 1 claim finding, 16 quote/empty.**
- Operation basis: **30 / 4394 (0.68%)**, Rust-only. Paired table: **16 equal, 0 named gaps**.
- `rheo` itself has **0.00%** typed duplicate quotient; the cut on `rheo` is **empty**. The authored `tmpagent`/dense fixture is 68.6%; the real `dzoglang2d` preview is ~6%.
- Prose core: **18 / 2,533 (0.71%)**; term basis **52 / 535**, `derives_claims=false`.
- The 19 body laws are **body-only** (the doc is silent); the 1 claim finding is a **domain function** (`is_ident` vs "identifier"), not a spelling. The 16 quote/empty are the reader's fallback.
- `docs/whitepaper.md` claims are extracted as **code-shaped anchors**, and the claim is the **line** (a table row or a wrapped fragment), not the sentence.
- Landed: human crawl (C7.139), service code attachment (C7.140), unified diff / `--write` (C7.137), two derived algorithms (C7.135/C7.136), state-claim grammar (C7.147), body-law (C7.148).

## Constraints

- One order, two projections, one ledger; every claim has a span; every cut has a witness and a covering test; `wrong = 0`.
- The smallest set of distinctions, not the shortest text.
- Rust-only is a named limit, not a fake generality.
- Gate from a clean checkout; no new abstraction without a consumer or a falsifier.

## Voices

### Carmack

The only user-visible output is the **cut**. But the current target, `rheo`, is canonical: **0 duplicates**, so the cut is empty. Pick a **real bloated project with a green suite** and cut one duplicate or forwarder with its witness. The semantic frontier is a measurement, not a product; the project ledger is a beautiful table until it changes a file. The 8.x is a distraction: prune it to the three real gaps and archive the rest. The TS/Python basis is a cost without a consumer; defer it until a real TS/Python project is the denominator. The next algorithm law, `two_pass_same_collection` (67 upper-bound sites), is a small, real, measured win; take it. The scorecard is D7, not a line count.

### Hiley

The whole is the project as **one complex**: the operation basis is the distinctions, the guide and the code are projections. The current report is **two tables** — a lexical guide map and a semantic body map — and that is the split the dream forbids. The missing whole is the **project claim ledger**: the guide's sentence and the code's body law in the same `Spec`, each with its span. The cut is the projection of that whole, not a separate tool. The prose corpus (10.115) is the other projection; 0.71% is a real boundary, not a failure. The 8.x is surface, not the whole.

### Data

The evidence does not support a claim law: **19 body laws are body-only**, the doc is silent; the **1 claim finding** is a domain function, not a spelling; the **16 quote/empty** are unprojectable. The guide claim is a **table row** (P1.8); the document ledger needs a **sentence span**, not a line. A cut without a witness and a covering test is a guess. The `two_pass` site must have a covering test and a real body, not a shape count. The `rheo` cut is empty and must be reported as a **named refusal**, not a 0% win.

## Dialectic

**Agreement.** The semantic frontier is the direction; the cut is the output; the 8.x is later; the TS/Python basis is deferred; the new laws (histogram, multi-sum, state) are not in the paired table.

**Disagreement.** Carmack says cut now; Hiley says the ledger first. The evidence settles it: a **code-code** duplicate/forwarder cut needs no guide ledger; a **claim↔contract** law does. Run the code cut and the guide ledger as two projections of the same operation basis — P1.6 and P1.9 in parallel, both citing the same `Body::key`.

**The missing whole.** P1.9 (the project claim ledger) and P1.10 (the new laws in the paired table). Without P1.10, the two derived algorithms are code-only; the one-order table is stale.

## Critique

- The "cut `rheo` itself" is the wrong denominator: it is canonical, so the cut is empty. D3 and P1.6 are the same task; merge them.
- The 8.x section is not polish; it is a stale backlog, including landed items (write-safe, diff, crawl, service code) and overlaps (`@path`, pronouns, multi-doc). Archive it; keep three later items.
- D2 is the 10.115 corpus, not a separate task; merge.
- The guide claim is a line, not a sentence; P1.8 is the evidence fix, not a nicety.
- The domain function (`is_ident`) is a small lexicon or a named refusal; it must not be faked by string similarity.

## Decision

**Accept (now):**

1. **P1.6 the read-only project cut**, on a **real bloated project with a green suite**, with a duplicate/forwarder witness and a covering test. `rheo` itself is a named empty-cut refusal.
2. **P1.9 the project claim ledger**: the guide sentence (P1.8) and the code's body law in one table, two spans, one `Spec`.
3. **P1.10 the new laws in the paired table**: histogram, multi-sum, and state rows, each a prose sentence and a code body equal in `Spec`.
4. **P1.3/P1.4** complete the body-state side (post-state, quote/empty).
5. **4.20** becomes the next algorithm law: `two_pass_same_collection -> one pass`, with a real site and a covering test.

**Defer:**

- **P1.5 TS/Python basis** until a real TS/Python project is the denominator (trigger: a green suite and a duplicate/forwarder site).
- **P1.7 domain lexicon** is a small, bounded task; keep it after the ledger.
- **8.x**: three later items only (source attribution, extraction progress, multi-document comparison); archive the rest.

**Merge/falsify:**

- D2 → 10.115 (the closed factual corpus).
- D3 → P1.6 (the real-product cut).
- The 8.x backlog → archive; landed items → live contracts.

**Loser:** the broad 8.x backlog, the TS/Python basis now, and the "cut `rheo` itself" target (canonical, empty).

## Tasks

- [ ] P1.6 the read-only cut on a real bloated corpus (witness + covering test).
- [ ] P1.9 the project claim ledger (guide sentence + body law, two spans).
- [ ] P1.10 the new laws in the paired table.
- [ ] P1.3 the post-state law; P1.4 the quote/empty admission.
- [ ] 4.20 the two-pass same-collection law.
- [x] D2 merged into 10.115; D3 merged into P1.6.
- [x] Archive the 8.x backlog; keep three later items.
- [ ] P1.5 trigger: a real TS/Python project with a green suite.

## Falsifier

A cut with no witness or covering test; a claim ledger entry with one span; a new law absent from the paired table; a TS/Python claim without its adapter; a landed 8.x item left open; the guide line called a sentence.

## Sources

- `tasks.md` (183 lines, 57 open) and `docs/archive/tasks-2026-12-04.md`.
- Gate 696 (`05b5043e`, 283 binaries, exit 0).
- `condense ./` output; `op_coverage` 30/4394; the semantic frontier counts; the paired table 16/0.
- `docs/philosophy.md`, `docs/whitepaper.md`, `AGENTS.md` rules 135–152.
