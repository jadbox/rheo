# 2026-12-09 — Are there more powerful laws than the twelve?

## Question

Which laws, if any, are missing from the draft twelve — distinct from every
existing law, with a code projection and a prose projection, and with evidence
that they carry reach?

## Evidence

- The certificate spine is already load-bearing: `.rheom` verification, the
  e-graph proof replay (a tampered step fails), and the law pack's digest
  refusal (`LAWPACK 2`, a tampered body refuses).
- Duplicate operations are the session's largest measured wins: the
  three-adapter traversal (net −16), the TS expression (net −10), the 1,331
  contracts deduplicated to two-citation proofs, and the earlier Clifford
  generator cut (net −20,581 lines).
- The generator law is measured: a generated projection is the shipped code,
  and the fix belongs in the generator (`traits.rs` −15.8%, wrapper delegation
  −20,581 lines).
- `/` boundaries are real: `layout-code` was retired because a fence is a
  boundary, not a sentence; a table row is data, not a claim.
- Contradiction is scoped: the Dune quoted-speech and cross-page-action laws
  took seven contradictions to zero.
- The caller-guarantee half: **4 of 55** paired, **0** in the numeric fragment;
  the prose organ: **4/22**, **0/14**, **3/67**.

## Distinctness test

Two laws are distinct only if a corpus can make one **fail while the other
holds**. If every corpus moves both together, they are one law. This is the
same test the pack's `unit` field made possible: compare like with like.

## Candidates

| Candidate | Code projection | Prose projection | Evidence |
|---|---|---|---|
| **Certificate replay** | `check` verifies every step, support, tier, interval, root, hash; a tampered step fails | a citation is checked against its span, not trusted | `.rheom`, e-graph replay, pack digest |
| **Duplicate is one operation** | two byte-identical bodies are one law with two spans; a type-blind key never merges two owners | a repeated claim is one atom with many spans; repetition never strengthens | folds −16/−10; 1,331 proofs; `R_dist` |
| **Generator is the target** | never edit a generated file; fix the generator and regenerate | never edit a derived condensation; fix the source render | Clifford −20,581; condensation |
| **Boundary is not a claim** | a fence, attribute, or `#[cfg]` is a boundary, not a body | a fence, table row, heading, or page marker is layout, not a claim | `layout-code` retired; table rows are data |
| **Observation is idempotent** | a pure query run twice yields the same value and mutates nothing | re-reading a passage yields the same clauses; a query never consumes the document | contract scan is read-only; `reply` is pure |

## Dialectic

**Carmack.** Four of the five are already tested; admit them. *Duplicate* and
*generator* are the largest measured reductions in the log. *Certificate replay*
is the reason a number can be trusted at all. *Boundary* is the reason a zero
was retired instead of fitted.

**Hiley.** *Observation idempotent* is the motto, not a slogan: a query is an
observer, and an observer that changes what it observes is not one. It is the
law that separates a reader from a crawler.

**Data.** All five are checkable. I will certify *certificate replay* today
(tamper tests exist), and *duplicate* (the folds and the deduplicated proofs).
*Generator* and *boundary* have measured witnesses but no gate over the pack;
*idempotence* has a pure-function test, not a query-level gate.

## Decision

**Replace the twelve with this stronger twelve**, keeping the same count and
folding three weaker draft laws into stronger ones:

1. A claim is a distinction with a span; **a boundary is not a claim**.
2. Closure is the only inference; proofs are DAGs.
3. **A certificate is replayed, not trusted.**
4. Equivalence is value, not spelling.
5. A projection must re-read.
6. A change is admitted only by a strict improvement, and a cut needs a licence.
7. A condition is judged in context (own ∧ callers ∧ callees).
8. Contradiction is scoped polarity; **absence is a state**; state change is an
   interval, not a contradiction.
9. A quantifier binds a domain.
10. **A duplicate is one operation** (form, not magnitude).
11. **A generated artifact projects its generator; the generator is the target.**
12. Tiers never upgrade; **unknown is a typed step**.

Dropped as absorbed: *reach is measured* (it is the pack's construction rule, not
a law of reasoning — it belongs in the pack format, and it is already there),
*absence* and *quantifier* stay where they earn their place, *idempotent
observation* is kept as a **thirteenth candidate**, pending a query-level gate.

## Critique

Both halves of the goal are served by the same four new laws. *Certificate
replay* makes every claim checkable; *duplicate* is the self-perfection law;
*generator* is the projection law; *boundary* is the reading law. That is not a
coincidence: they are the laws that survived having their falsifiers run.

Unexamined: *idempotence* may be a theorem of *closure* (a closed set is fixed
under re-derivation), which would make it a corollary, not a law. That is the
next distinctness test.

## Tasks

- [x] Add certificate replay, duplicate, generator, and boundary to the pack as
      laws with their units and reach (proofs/bodies/sentences). **Landed:** 14
      entries, each with its gate in `evidence`. The pack now kinds every entry:
      `cut` (reach-bearing), `gate` (pass/fail: certificate replay, generator,
      boundary), `retired` (a cut law whose zero reach retired it). A gate and a
      retired law are **not** counted as unmeasured. `duplicate-body` counts
      removable bodies (`members - 1`) and is opt-in (`RHEO_PACK_CENSUS=1`).
- [x] Test idempotence against closure: if every closed set is fixed under a
      second `close`, it is a corollary and is recorded as one. **Measured:**
      `closure_idempotent.rs` re-closes a chain's closure and the atom set is
      identical, so idempotence is a corollary of law 2, not a thirteenth law.
- [x] Publish the revised twelve with their certified/hypothesis split. See the
      decision table above; the caller-guarantee falsifier (law 7) is **0 in
      both fragments** — the four "paired" sites were artifacts (a local, an
      early-exit branch, a loop branch), and real equality preconditions are
      never restated at a call site.

## Falsifier

The revision is wrong if a corpus makes *duplicate* fail while *equivalence*
holds (then duplicate is not distinct), or if *certificate replay* can be
satisfied by a tampered proof.

**Law 7 (condition judged in context) — first join landed 2026-12-09.**
`OperationGraph::join_contracts` puts the contract verdict on the same node as
the callers/guards/refusals/tests: clifford **14 engaged, 4 proved**, our
crates 0 engaged. The first judgment (four-edge `complete` ∧ proved) was 0; the
cause was not only the refusal reader (it now reads `=> Err(`, `Ok(None)`, `?`)
but **caller resemblance**: the graph counted doc examples (`/// let e1 =
Multivector::basis_vector(0);`, 104 "callers") and other types' methods
(`Blade::basis_vector`). After skipping comments and resolving the `impl` owner,
clifford is callers 15 · tests 3, and **judged-in-context = proved contract ∧
caller ∧ test = 1/45**: `Multivector::vector`, doc `# Panics len > S::DIM` at
:256 vs `assert!(len <= S::DIM)` at :282, two real callers in `arbitrary.rs`,
tested. The law has one true instance on real code and a named reason the rest
are not judged. **2026-12-09:** the caller edge is now the compiler's reference
index (`textDocument/references`), not a word scan: judged rises **1 → 3/45**
on clifford and **0 → 6/23** on bytes, with the lexical scan kept as the
labelled fallback and never mixed. The denominator is now the documented
operation basis (clifford **269 fn**, bytes **65**), so the honest rates are
**3/269 (1.12%)** and **7/65 (10.77%)**; the 45/23 were the drift queue.

## Sources

`AGENTS.md` (rules 11, 60, 137, 316, 336), `docs/whitepaper.md`, and this
session's measurements (1,331 proofs; 102 organ; 4/55 caller pairs; folds
−16/−10; pack digest `69e7bba438551d2e`).
