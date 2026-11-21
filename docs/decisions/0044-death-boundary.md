# 0044 — Death is a boundary, not a contradiction

**Status:** Accepted (temporal evidence, 2026-11-21).
**Context:** P3 exercises the one engine law the Dzogchen corpus had not touched:
state change over the discourse clock.

## Fixture

`tests/gold/dzogchen-death-temporal.rhl` models the death process on PDF pages
53–55:

```text
valid alive(yogi)        @src("dz:p53") .. @src("dz:p54").
valid mortal_body(yogi)  @src("dz:p53") .. @src("dz:p54").
fact  @src("dz:p54") dissolves(yogi).
valid liberated(yogi)    @src("dz:p54") .. @src("dz:p55").
valid intermediate(yogi) @src("dz:p54") .. @src("dz:p55").
rule  @src("dz:p54") freed(?y) :- liberated(?y).
```

Six facts, one rule, six queries. `freed` inherits the liberation interval
through the rule.

## Evidence

```text
dzogchen death temporal: before=alive+boundary=dissolves+liberated+intermediate
  freed@boundary=inferred contradictions=0
dzogchen death temporal certificate: facts=6 proof_nodes=6 verify=ok
```

CLI:

```text
$ rheo-llm ... -p "alive(yogi)" --as-of dz:p53
as of @src("dz:p53")
alive(yogi)  [observed @src("dz:p53") valid @src("dz:p53")..@src("dz:p54")]

$ rheo-llm ... -p "alive(yogi)" --as-of dz:p54
as of @src("dz:p54")
alive(yogi)  [unknown]
  missing: alive(yogi)

$ rheo-llm ... -p "freed(yogi)" --as-of dz:p54
freed(yogi)  [inferred by rule #0 @src("dz:p54") valid @src("dz:p54")..@src("dz:p55")]
  liberated(yogi)  [observed @src("dz:p54") valid @src("dz:p54")..@src("dz:p55")]
```

## Boundary

- The interval is half-open: the boundary span begins the new state and ends
  the old one. `alive` is unknown at `dz:p54`; `liberated` is unknown at
  `dz:p55`.
- The model is a two-state reconstruction, not a full dissolution sequence.
  The finer stages remain future work.
- The certificate carries the derived interval; `parse_rheom` verifies it.

## Falsifiers

- A contradiction at the death boundary.
- `liberated` proven before the boundary.
- `alive` proven after the boundary.
- `freed` with a wider interval than `liberated`.
- The certificate losing the interval on round-trip.

## Consequences

- P3 is met: state change is a boundary, not a contradiction; `--as-of` selects
  the state; the certificate checks the interval.
- The temporal law now has a doctrinal corpus, not only the treaty example.
