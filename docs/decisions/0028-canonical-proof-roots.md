# 0028 — Canonical proof roots

**Status:** Accepted (proof ledger, 2026-11-21).
**Context:** Alternate supports kept the proof DAG valid, but the displayed root
still followed insertion order. Two valid supports for one atom/interval could
produce different answer roots depending on rule order.

## Rule

- **Keep every distinct rule support.** `ProofGraph::add_rule` appends a node
  for each derivation, even when the atom/interval already has a root. An exact
  duplicate (same rule, span, interval, tier, and premise set) returns the
  existing node.
- **Canonical rule order.** `canonicalize_rules` sorts by the canonical
  rule key; merged-rule spans are sorted by source label. Reversing source rule
  order therefore preserves rule indices and proof hashes.
- **Canonical root.** For each `(atom, interval)`, roots sort by highest tier,
  then lowest structural node hash, then node id. `ProofGraph::root` returns the
  first canonical root. `canonicalize_roots` is skipped when no interval has
  alternates.
- **Structural identity.** `ProofGraph::root_signature(id)` returns the node
  hash. `NodeId` is an internal address; two rebuilds can address the same
  canonical proof at different node ids. The gate compares signatures and
  rendered certificates, not raw indices.
- **Fact order is the clock.** Reversing facts changes span order and therefore
  the pointwise truth sequence. The rule-order gate keeps facts fixed and
  reverses rules only.

## Evidence

`tests/canonical_roots.rs`:

```text
reversing_rules_keeps_hashes_and_the_canonical_root ... ok
a_higher_tier_support_wins_the_root ... ok
canonical_root_is_stable_across_fact_order ... ok
```

Forward and reversed rule order:

- state, pointwise, and proof hashes equal;
- **4** proof nodes in both (both `h(a)` supports retained);
- the `h(a)` root signature and rendered certificate equal;
- `.rheom` round-trip preserves the proof hash and root signature.

The tier test has an Observed `h(a)` fact and an Inferred `h(a)` rule at the
same interval; the displayed root is the Observed fact.

## Boundary

- The numeric `NodeId` is not stable across differently ordered rebuilds; the
  structural root signature is. Callers that render a proof use the current
  graph's id.
- Fact supports at one atom/interval are one Fact node with joined spans; the
  "all supports" rule applies to distinct rule applications.
- Pointwise hash remains discourse-order sensitive by design. Reversing
  independent facts is a different clock, not a commutative clause list.

## Falsifiers

- Reversing rule order changes state, pointwise, proof hash, root signature, or
  rendered certificate.
- An exact duplicate rule application creates a second node.
- A lower-tier support wins over a higher-tier support.
- A canonical root cannot be rendered or round-tripped through `.rheom`.
- `canonicalize_roots` runs over every base node even when no interval has
  alternates, regressing shared-branch query latency.

## Consequences

- The third proposed semantic gate in
  `docs/brainstorming/2026-11-21-logic-llm-review.md` is met.
- Hypothesis versus prediction followed in `0029`; translator admission in
  `0030`. Remaining proposed work: the small argument corpus.
