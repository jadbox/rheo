# 0025 — Proof upgrades keep alternate roots

**Status:** Accepted (proof DAG, 2026-11-21).
**Context:** A randomized differential gate found that a full branch could fail
its own proof check: an assumption seed (now `Hypothesized`) was later rederived at
`Inferred`, and replacing the seed node's support with a later rule pointed at
premises that came after it. A subsequent attempt to delete the old node and
remap ids corrupted root lookups.

## Rule

A higher-tier derivation never mutates an existing proof node:

1. Append a new rule node for the derivation.
2. Keep the old node as an alternate root for the same `(atom, interval)`.
3. `RootEntry::find` returns the newest root; `push_alt` appends an alternate.
4. After closure, normalize every rule node's tier from the final support tiers
   of its premises. An alternate proof that used a since-upgraded premise is
   relabelled `Inferred`, not left stale at a weaker label. `0029` later split
   hypothesis from prediction.
5. `.rheom` accepts alternate roots and checks that every node is reachable
   from a root, not that every node is itself a root.

No node is removed and no id is remapped. The proof DAG stays topological and
every historical support remains addressable.

## Evidence

`tests/branch_random.rs`: 60 generated programs, **1,732** ground answers at
four discourse points, open queries, counts, hashes, and certificates. 24
branches used the shared overlay; 36 fell back to the full snapshot. It found
both the original non-topological premise and the root-corruption bug.

`tests/branch_shared.rs::upgraded_roots_keep_alternate_supports_and_round_trip`
is the reduced 18-fact regression: full branch verifies, shared/full state,
pointwise, and proof hashes agree, and the branch round-trips through `.rheom`.

## Boundary

- Alternate roots add nodes to the proof graph. They are deliberate history, not
  duplicates to garbage-collect; the proof hash includes them.
- A Fact alternate keeps its seed tier. A Rule alternate is normalized to the
  tier its premises now imply.
- Reachability is weaker than direct rootedness: a premise node may be reachable
  through a rule rather than be an answer root.

## Falsifiers

- A rule premise with a larger id than its node.
- A premise interval that does not contain the rule interval.
- A rule node whose tier disagrees with its final premise supports.
- An unreachable `.rheom` node.
- A shared/full hash difference caused by an upgrade.

## Consequences

- Full branch proofs verify again under assumption upgrades.
- The shared overlay and full rebuild keep identical proof content when the
  overlay is stable.
- R3.2b's exact-hash gate is protected by the randomized differential test.
