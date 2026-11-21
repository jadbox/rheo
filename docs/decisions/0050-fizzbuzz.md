# 0050 — FizzBuzz: directness is not efficiency

**Status:** Accepted (decision-logic evidence, 2026-11-21).
**Context:** A naive FizzBuzz is a useful Rust test because it has a branch-order
bug and a cost question that are easy to state and hard to hand-wave.

## Fixture

`tests/gold/fizzbuzz.rhl`: **91 facts + 19 rules + 16 queries**. The code is
hand-lowered to 15 residue classes (`r0`–`r14`); divisibility by 3, 5, and 15 is
enumerated. No arithmetic and no Rust parser.

Three decision tables:

- **naive:** `if 3 Fizz; else if 5 Buzz; else if 15 FizzBuzz; else Number`.
- **reordered:** `if 15 FizzBuzz; else if 3 Fizz; else if 5 Buzz; else Number`.
- **nested:** `if 3 { if 5 FizzBuzz else Fizz } else if 5 Buzz else Number`.

## Evidence

```text
fizzbuzz: residues=15 naive_total=41 reordered_total=47 nested_total=30
  dead_naive_fizzbuzz=yes equivalent=15/15 contradictions=0
```

- The naive `%15` branch is **dead**: every multiple of 15 already matches `%3`.
  `dead(naive, b_fizzbuzz)` is inferred.
- The naive version emits **Fizz** for `r0`; the reordered and nested versions
  emit **FizzBuzz**. `selected(naive, r0, o_fizzbuzz)` is unknown.
- The reordered and nested tables agree on all **15/15** residue classes.
- The naive order uses **41** checks over one cycle; the flat reorder uses
  **47**; the nested version uses **30**.

The “obvious” fix — moving `%15` first — is correct but more expensive. Nesting
`%5` inside the `%3` branch is both correct and cheaper.

## Boundary

- This reasons about a hand-lowered decision table, not Rust source. The engine
  cannot read, rewrite, or compile the code.
- The check counts are enumerated facts, not an arithmetic cost model.
- A real code-improvement tool needs the deferred Rust lowering layer.

## Falsifier

A residue where the reordered and nested tables disagree, a live naive FizzBuzz
branch, or a cost claim that does not match the table.

## Consequences

- FizzBuzz is a good first benchmark for a future lowering/repair layer: small,
  familiar, with a real branch-order bug and a real efficiency trade.
- It shows the engine’s value: not “write the code,” but prove why one table is
  wrong and which correction is cheaper.
