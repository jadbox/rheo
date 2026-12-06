# op_coverage partition — 2026-12-05

Command (read-only):

```
cargo run -q -p rheo-rust --bin op_coverage -- \
  --root=rheo=crates --root=dzog3d=../dzog3d --detail --nonops --sketch
```

## Table

| tree | accepted | operations | coverage | quote | restate | sequence | control | state | loop | compute | effect | unbuilt | refused |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| rheo | 4784 | **37** | **0.77%** | 1318 | 546 | 1434 | 238 | 14 | 1195 | 0 | 0 | 2 | 0 |
| dzog3d | 1725 | **5** | **0.28%** | 589 | 120 | 477 | 47 | 20 | 466 | 1 | 0 | 0 | 0 |

Top operations (rheo): `transform 16`, `empty_default 7`, `quantify 5`,
`first 4`, `render 3`, `reduce 2`. dzog3d: `empty_default 2`, `transform 2`,
`reduce 1`.

## The large clusters are glue, not operations

The sketch scan's top clusters are multi-clause skeletons and are
`candidate=false` by the reduction receipt:

| sketch | members | saved | ΔR_dist | skeleton | domain | restores |
| --- | ---: | ---: | ---: | --- | --- | --- |
| `bind,return` | 289 | 621 | 9659 | let | false | false |
| `bind,bind,return` | 108 | 243 | 9062 | let | false | false |
| `bind,retif,return` | 48 | 247 | 6000 | seq | false | true |
| `bind,bind,bind,return` | 78 | 158 | 8000 | let | false | false |
| `bind,stmt,return` | 56 | 67 | 1666 | seq | false | true |

The typed quotient is `37 / 37` and `5 / 5` (`R_dist`/`R_surf` 0.00%): the
operations are already distinct; the bodies that are not operations are
genuine glue (`sequence` 30%, `quote` 27.6%, `loop` 25%, `restate` 11.4%,
`control` 5% on rheo).

## Decision

The `op_coverage >= 35%` gate is **restated**, not chased:

- Reaching 35% on `crates/` would require ~1637 more operations; the only
  large classes are `sequence` (1434), `quote` (1318), and `loop` (1195).
  `sequence` is multi-statement glue; `quote` is the reader's named fallback;
  `restate` is a prose restatement; `control` is a branch. None is a
  distinction operation under the current law, and a quote is never an
  operation (rule 156).
- The largest single-effect operation class is `transform 16`. A new reader
  for every non-operation body would have to call glue an operation, which the
  receipt already refuses (`skeleton=let/seq`, `domain=false`).
- The AST lens is a second projection, not a coverage lever (rule 164): it
  reads the same simple folds and does not change the denominator.

The reachable S5.1 gate becomes: **every operation-shaped body the reader
claims is admitted, every refusal is named, and the non-operation partition is
reported beside the count.** The `>=30% net LOC` gate remains, and it needs
Denominator-B (a real bloated repo with frozen external tests), not another
reader.

The 35% figure is withdrawn for the same reason the 40% prose-condensation
gate was withdrawn (decision 0191): a ratio over the wrong denominator is not
a target. The partition chooses the law.
