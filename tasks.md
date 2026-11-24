# Tasks — live plan (2026-11-24)

**Archived ledger:** [`docs/archive/tasks-2026-11-24.md`](./docs/archive/tasks-2026-11-24.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0125-typed-construction.md`](./docs/decisions/0125-typed-construction.md),
[`docs/decisions/0126-construction-source-scope.md`](./docs/decisions/0126-construction-source-scope.md),
[`docs/decisions/0127-query-scope.md`](./docs/decisions/0127-query-scope.md),
[`docs/decisions/0128-scope-certificate.md`](./docs/decisions/0128-scope-certificate.md).

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state.** Construction is **frozen** at `0126`: HTML, Markdown, and Rust
targets; page and section sources; exact surface rewrites; overwrite diff
preview; explicit-or-one-scoped-document source binding. Measured: **gold 56
exact cases**, phrasing **24/30 resolved, 3/30 scope, 3/30 refused**, LSP move
live and CLI-tested. **134 workspace suites**, strict gate exit 0, clippy clean.
P1.35–P1.38 are complete and measured: multi-document scope, the branch bridge
with a branch-report projection, the fourth unseen-document gold (21/21 status,
0 false, answer target not met), and the scope certificate with its scale gate
(1,000 synthetic + 10 local library documents). The active plan is empty; the
deferred triggers are below.

## P1.35 Query scope (`0127`)

**Question:** can a query span several documents without an ambient or fuzzy
scope? “Does any of the Dune books talk about gold?” and “Do all algebra source
books mention multiplication?” are **queries over a scope set**, not
constructions.

**Law to record:**

1. Exactly one scope binds. A scope is `Document(path)` or `Set(selector)`,
   where the selector is deterministic: an explicit list, a path glob, or a
   library tag. No recency, no similarity.
2. Membership is recorded; the answer names the scope and its coverage
   (`n of m indexed`).
3. A quantifier is a result shape, not a verb. `any` → `Exists { witnesses }`;
   `all` → `Forall { counterexamples }`. Every witness carries document id,
   span, and tier.
4. Empty scope is `Unknown`: not `false` for `any`, not vacuous `true` for
   `all`.
5. Missing coverage is `Unknown`, not `no`. A negative is a fact about the
   searched scope, not the world.
6. The fold is host-level over typed per-document results. The Datalog fragment
   stays function-free and aggregate-free.

- [x] Record `docs/decisions/0127-query-scope.md` with the six clauses.
- [x] Add `QueryScope` (singleton or named set) and `Exists`/`Forall` result
      shapes in the reader/query path, not in `rheo-build`.
- [x] Resolve a scope from an explicit list, a path glob, or a library tag;
      record membership and coverage; never rank or guess.
- [x] Empty scope and unindexed members return `Unknown` with the reason.
- [x] Fold per-document typed answers in the host; add no aggregate to the
      logic.
- [x] Gold: three documents; `any` with a witness; `all` with a counterexample;
      empty scope; one unindexed member.
- [x] Counterfactual branch over the set: composed in P1.36 (`ask_scope_branch`, `Hypothetical` witnesses, assumption named).
- [x] CLI: `ask` over a folder, a path glob, and a library tag (`--scope-tag`).
- [x] Keep construction on singleton sources; a set construction (comparison
      table) is a later, explicit fold goal.

**Gate:** `any`/`all` are exact on the scope gold; an empty or incompletely
indexed scope returns `Unknown`; no false `no`; every witness/counterexample has
a span; the fragment gains no aggregate.

**Falsifier:** a scope member is chosen by recency or similarity; `all` over an
empty set returns `true`; an unindexed member turns into `no`; a witness has no
span; the fold changes a singleton answer.

**Losers:** implicit library-wide search, a logical aggregate, a confidence
score, a topic-similarity proxy for “talk about”.

## P1.36 Reader → reasoner branch bridge (`P1.6`)

The row-level what-if (`0095`) is the measured first slice. The bridge maps the
document ledger to `BranchDelta` for arbitrary ground-atom retraction and a
`.rheom` branch certificate.

- [x] Map the ledger to `BranchDelta`; retract a ground atom, not only a row.
- [x] Emit and verify a `.rheom` branch certificate; `check` re-verifies without
      re-running the closure.
- [x] Compose the branch with a query scope: scope set × branch; every derived
      answer is `Hypothetical`, and the assumption is named.
- [x] Construction over a branch is a projection: `rheo_build::project_branch`
      renders a Markdown report with the assumption, before/after, and witnesses;
      `rheo-llm branch-report <doc> --retract <atom> --query-atom <atom> --out
      <file> --yes` previews and writes it, names the assumption, and labels it
      `constructed, not observed`. A path outside the current directory refuses.

**Gate:** a retracted ground atom changes the answer; the branch certificate
checks independently; a tampered step fails even after a header reseal; a
from-scratch rebuild agrees where the branch is empty.

**Falsifier:** a counterfactual changes a fact without a branch certificate; a
multi-book branch answers `Observed`; the branch writes without naming the
assumption.

**Losers:** a second branch store, a manual ledger sync, a per-query special
case.

## P1.37 Fourth unseen-document gold

The 46/46 and 20/20 are three golds, not general prose coverage. Author the next
gold from the source before running it.

- [x] A fourth unseen document, 21 prompts, status plus cited page/quote
      (`tests/gold/bohm-questions.tsv`, the Bohm/Hiley pages 350–354 slice).
- [x] Include at least one multi-document scope query once P1.35 lands.
- [x] Measured **17 answers, 4 correct `Unknown`, 0 wrong, 0 false citations**.
      Residual: four out-of-pattern questions (Bell entity, free will definition,
      branch definition, `employ` event) and a shape residual — definitions are
      returned as source-attested passages/mentions, not definition claims.
      The residual is classified before any parser work.

**Gate:** **0 false answers met.** Status match is **21/21** (17 answered + 4
correct `Unknown`). The held-out 46/46 is 1.00 exact *answers*; this document
answers 17/21 (0.81), so the exact-answer target is **not met** on this unseen
document. The four `Unknown` rows are out-of-pattern questions, not wrong
answers; the residual is classified.

**Falsifier:** the gold is authored after seeing the output; a false answer is
accepted as a near miss; the residual is not classified.

## P1.38 Scope certificate and library scale

A multi-document answer is only auditable if its scope and coverage can be
checked, and only useful if it stays bounded on a real library.

- [x] Emit a `ScopeCertificate`: query, selector, member list, per-member
      coverage (indexed/extracted/spans searched/excluded), witnesses or
      counterexamples, fold result, and a state hash (`0128`).
- [x] `check-scope` verifies the certificate without trusting it: a missing
      member, an unindexed member behind a `no`, or a tampered witness fails.
- [x] Measure at 100 and 1,000 synthetic documents: `any`, cold and warm
      p50/p95, peak RSS, and cache hit rate. Warm p95 **1.46 s**, **30.8 MB**,
      cache **1,000/1,000** hits at 1,000 documents.
- [x] Measure the largest available local library: **10 readable documents**
      (the library reports 11; one has no text mirror), warm p50/p95 **842 ms**,
      peak RSS **143 MB**, cache **10/10** hits. The 100/1,000 set is synthetic
      because the local library has no 100/1,000-document set.
- [x] Hard bounds: 10,000 members and 512 MiB; above either the scope refuses
      rather than truncating. The measured budget is warm p95 ≤ 2 s and RSS
      ≤ 256 MB at 1,000 documents.
- [x] A truncated or partial scope is labelled by coverage, never answered as
      complete; an unindexed member makes the fold `Unknown`.

**Gate:** the certificate checks independently; `no` never passes with an
unindexed member; p95 and peak RSS stay under the recorded budget; a truncated
scope is labelled.

**Falsifier:** a certificate passes with a missing member; a negative answer
hides an unindexed member; the scope silently truncates; a 1,000-document query
blows the latency or RSS budget.

**Losers:** a scope answer without a coverage record; a recency or similarity
shortcut; unbounded fan-out; a second ledger.

## Frozen and deferred

These are not active tasks. Each has an explicit trigger; none is waiting on
work in this plan.

- [x] Construction surface frozen (`0126`). A new frame needs an exact gold case
      and an adversarial refusal.
- [ ] Model proposer: deferred. Trigger: a measured refusal cost on real prompts
      and a proposal gate that proves zero false accepts.
- [ ] P2 parser: deferred. Trigger: a measured syntax residual after P1.5.
- [ ] Set construction (comparison table over several documents): deferred until
      P1.35 and a real prompt.
- [ ] JSON target: deferred; it is a profile row, not an insight.
- [ ] P3 multilingual and P4 coreference: deferred behind their existing golds.

## Guardrails

- One scope per query; one ledger. A scope may be a set, but it is named and
  recorded.
- Construction stays singleton-sourced. Multi-document work is a query fold.
- Every answer keeps rows, spans, and the proof obligation.
- No model in the default path; no summary, no paraphrase.
- A caveat is derivable from the ledger, not a mood.
- No per-kind code branch outside the declared schema.
- Unknown abstains: empty scope, missing coverage, and ambiguity are `Unknown`,
  not `false` or `true`.

## Falsifier

A multi-book answer claims world-completeness when coverage is partial; a scope
member is chosen by similarity; an empty `all` returns `true`; a counterfactual
answer is labelled `Observed`; a construction is silently multi-source.

## Definition of done

A user asks an `any`/`all` question over a named set of documents and gets a
typed answer with witnesses or counterexamples, each with a document id and a
span, and a coverage line — or `Unknown` with the missing link. A counterfactual
version of the same question carries a branch certificate and is labelled
`Hypothetical`.
