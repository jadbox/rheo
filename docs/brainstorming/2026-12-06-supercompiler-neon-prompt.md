# Neon prompt — the super-compiler’s missing slice

## Context

Repository: `/tmp/opencode/rheo-crossowner` (add as workspace). Read
`docs/decisions/0197-dream-ladder.md`, `docs/whitepaper.md`,
`docs/philosophy.md`, `docs/testing.md`, and
`crates/rheo-reason/src/{core_ir.rs,egraph.rs,anti_unify.rs,optimize.rs,cegis.rs}`.

The dream decomposes into four receipts on a real artifact: (1) an essential
rewrite with a compiled differential grid, 100% mutant kill, exact `check`, and
a green test; (2) a measured resource win at N=10,000; (3) a prose cut that is
layout or entailed (`UDR = 0`, two citations); (4) a real bug repaired
red→green.

Already built: one `CoreIR` (Atom/App/Let/Branch/Fold/Loop/Seq/Law), a
hash-consed e-graph with replayable proofs and obligation-guarded axioms, LGG
(`anti_unify`), Pareto extraction on a resource profile, duplicate quotient,
compiled `rustc`/Node differential oracles with seeded-mutant kills, and real
laws with sites (`mean_iou` histogram **6.6×** at N=10,000;
`sort_by_key + first → min_by_key`; `two_pass_counts`, `fused_sums`,
`key_count_histogram`, `group_by`, blade loops, generated sandwich/wrapper
dedup).

Missing: **candidate generation from a contract and a covering test**, and **a
writer that emits the body from the extracted term** (today some text laws still
splice text; a quoted `Seq` core cannot be rewritten). Canonical public crates
have no redundant operation (audited); a real site with a green suite and a
naming test is being surveyed.

## Questions (two, hard)

1. **Candidate generation + writer.** Given the existing `CoreIR`, e-graph,
   obligation-guarded axioms, LGG, and Pareto extraction, what is the smallest
   robust design that (a) proposes candidate terms for a **real function with a
   contract and a covering test**, and (b) emits a body from the extracted term
   so a new law is **data**, not a second execution model or a text splice?
   Concretely: what is the boundary between the adapter (syntax) and the engine
   (mechanism), and what is the first slice that can be built and measured in
   days? Name the false assumption you would remove first.

2. **Behavioral identity and the north star.** A 121-case grid + seeded mutants
   is the current live oracle; the input space is infinite. What is the strongest
   **practical** falsifier for an emitted rewrite on a real site (property/
   differential/compiled/allocator/quantified domain), and how should the
   `Live` verdict be scoped so it is not a slogan? Second: is a 25–50% *line*
   reduction the right north star, or is the honest claim an **algorithmic
   resource reduction** (as `mean_iou`) with bit-identical behavior? If the
   latter, what must the certificate and the prose claim say?

## Constraints

One logic; no LLM in the answer path; spans/provenance; no second execution
model; a rewrite needs a covering test; a generated-code cut is a first-class
win; `../dzog3d` is read-only. Advisory only — I will verify every claim against
the source or a measured gate. Under 900 words, concrete, name the falsifier.
