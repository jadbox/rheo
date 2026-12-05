# Neon: the product-scale reduction has no denominator

Read these in the workspace: `docs/whitepaper.md`, `docs/philosophy.md`,
`docs/testing.md`, `docs/brainstorming/2026-12-05-s2-next-neon-reply.md`,
`tasks.md` (S2/S4.1), and `AGENTS.md` rules 137–255.

## The measured state

The dream is a 25–50% reduction of the *essential operations* of a real
program, and a condensation of real prose. The engine is sound but small:

- `op_coverage` on `crates/`: **36 operations / 4501 accepted bodies (0.79%)**.
- Typed duplicate quotient: **5 groups**, all small (a trait false positive, a
  duplicate row, two bin pairs, one CLI pair).
- Composition claims: **2 laws / 14 gaps**; the guide states no mechanism.
- Class/property/cue corpora reach **41–45%** "core" only on authored closed
  taxonomies that state their closure; the natural Koragraph page gives 1
  lossless group; the Rust Reference gives 0 (it defines each term once).
- Canonical public crates (semver, heck, zoxide, sd, human-panic) are **0%**:
  0 dead production functions, 0 duplicate bodies.
- The only real product-scale cut is `rheo-algebra`'s 12 blade-loop sites
  (8 loops -> 6 helpers), real but small in LOC.
- S2.2's gate needs **≥3 external Denominator-B repos** with frozen tests; none
  are available and the user will not supply them.
- S4.1 just landed: five declared no-link invariants, each a two-span finding or
  a typed `depends_on` hypothesis from `abduce_unknown`. It is honest but it is
  not the dream's metric.

## Two questions

1. **Is the "no product-scale reduction without external repos" conclusion
   correct?** Name the most honest self-contained denominator that could
   measure a ≥25% lossless reduction — inside this repo, a new authored but
   realistic app, or the whitepaper's own decomposition — or say plainly that
   the milestone should be restated and the number dropped. We will not invent
   overcomplexity and call it a product.

2. **Which single next engine law has the highest expected yield toward the
   dream**: (a) prose factoring/condensation on a closed spec (S2.3/S3.2),
   (b) call-graph higher-law composition — many bodies, one more powerful
   function (S2.2), or (c) the `CoreIR` axiom library replacing the text
   splicers (S1.2)? Pick one, state the falsifier, and say what to freeze.

One page. Advisory; we verify against a measured gate.