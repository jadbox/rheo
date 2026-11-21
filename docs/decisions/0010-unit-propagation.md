# 0010 — R2 unit propagation

**Status:** Accepted (R2, 2026-11-21).
**Context:** R2 was conditional on a rule-heavy corpus. The 10k retrieval
workload is facts plus one rule, so it could not justify a join-plan change.
A 35-rule fixture now measures the opportunity.

## Rule

A body literal is a **guard** when it is ground and supported by an `Observed`
fact. The planner lifts every guard out of the join and carries its
`(interval, proof root)` pairs as fixed premises. Only the residual literals are
joined. A rule whose body is entirely guards is a **unit rule**: it fires once,
before the delta loop, over the intersection of the guard intervals.

The soundness boundary is provenance:

- an **absent** ground literal stays in the join; it may be derived later;
- an **`Inferred`** ground literal stays in the join; it is not static;
- a **`Predicted`** ground literal stays in the join; branch assumptions are not
  observed.

Guards are observed, so a propagated head is `Inferred`; unit propagation never
upgrades a tier. The existing tier join still lets an `Observed` fact keep its
tier if a rule derives the same atom.

Interval handling is the ordinary rule: the head interval is the intersection of
the residual matches and every guard interval. A single-interval guard narrows
the existing binding in place. A multi-interval guard forks one state per
support interval.

`Propagation::Off` is the reference path: no guards, the original delta schedule
over every body position. It exists for the gate, not for users.

## Measured result

Command: `cargo test --test unit_propagation -- --nocapture`.

```text
R2 unit: guards=132 join_literals=165->33 nodes=19283->2119 reduction=9.10x
         pointwise=ea60cf7d859e202b state=ff41488fab8d5c30 proof_equal=true
R2 proof steps: 67/67 derived facts checked
R2 certificate: 182947 bytes, independent check ok
```

| Quantity | Reference | Unit | Result |
|---|---:|---:|---|
| Ground observed guards lifted | 0 | 132 | — |
| Join body literals | 165 | 33 | 5.00× narrower |
| Materialized join nodes | 19,283 | 2,119 | **9.10×** |
| Pointwise hash | `ea60cf7d859e202b` | same | exact |
| State hash | `ff41488fab8d5c30` | same | exact |
| Derived facts with a rule proof step | 67/67 | 67/67 | complete |
| Derived facts upgraded to `Observed` | 0 | 0 | none |

`join_nodes` counts every materialized partial binding: the root of a
`match_body` call and every state pushed by a join or a multi-interval guard
expansion. In-place interval narrowing does not create a new binding, so it does
not count.

Fixture: 64 seeds, 8 gates, 32 open rules with four distinct guards each, one
fully ground rule, one ground conclusion, and one probe whose ground `base`
literal is inferred and therefore must stay in the join. 72 observed facts, 67
derived facts.

## Proof consequence

The closure is unchanged. For a **partially** guarded rule, the reference path
puts the delta literal first; the unit path joins the residual literals first
and appends guards in body order. The proof node cites the same body literals
and remains valid. The premise order can differ, but the canonical structural
`proof_hash` (R3.1, `0015`) sorts premise hashes, so the hash is equal. The
reported `proof_equal=true` holds for the probe rule as well. `.rheom`
certificates validate
premises order-independently: the fixture's 182,947-byte certificate round-trips
byte-identically, passes the independent checker, and preserves state, pointwise,
and proof hashes.

## Falsifiers

- A pointwise or state change between `Propagation::On` and `Off`.
- A guard that is absent, inferred, or predicted at plan time.
- A derived fact without a proof step.
- A head that becomes `Observed` because its guards are observed.
- A node reduction measured on written body width instead of materialized join
  states.

## Consequences

- R2 is met; the default `evaluate` path uses unit propagation.
- R3.2 persistent branch sharing remains conditional on a branch benchmark.
- R6.2 is closed for the HTML5 corpus; the argument corpus is `0031`.
