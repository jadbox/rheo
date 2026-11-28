# The quantifier is the fold

Status: design note. Written 2026-11-28, after the reader reached 240
refusals, exact 1759, wrong 0.

## The observation

Two subsystems ask the same question in different words.

```text
prose consistency   no A is B        every A is not B
                    some A is B      there exists an A that is B
code synthesis      available(xs)    the cells where the predicate holds
                    winner(board)    some line where all three cells agree
```

`No A is B` is `all` with a negation. `some A is B` is `any`. `winner` is `any
line. all cells equal`. `available` is `filter`. The reasoner already carries
the quantifier as a field (that is how `no` and `every` meet); the synthesizer
carries a filter and a numeric fold. They are one law seen from two sides.

## The law

A quantified claim is a fold over a structure under a predicate:

```text
any  <pattern> in <iter>  where <condition>      #∃
all  <pattern> in <iter>  where <condition>      #∀
none <pattern> in <iter>  where <condition>      #¬∃ = ∀¬  (not a new node)
```

In code the same node is `.iter().any(|x| …)`, `.iter().all(|x| …)`, or a
filter; in prose it is the quantifier field of a fact. One node, three
projections: a Rust body, a TypeScript body, a truth value with a citation.

## What it buys, measured before it is claimed

```text
winner(board)      any line in LINES where line.all(|i| board[i] == mark)
available(board)   cells in 0..9 where board[cell] == ' '
contains(xs, x)    any e in xs where e == x
No A is B          all a in A where a is not B
Some A is B        any a in A where a is B
```

Tic-tac-toe's `winner` is the current synthesis blocker and the cleanest
instance: it is readable today (5/5) and rebuilds identically, but cannot be
*synthesized* because no mechanism names `any … all …`.

## Why not a `line` mechanism

A `line` mechanism would be a script for one game: eight index triples, one
board shape. The fold is the abstraction underneath it: `any`/`all` over any
iterable with any predicate, of which a line is one instance. The project's
rule is to prefer the fold that unifies a requirement at its proper level.

## Falsifiers

- `any` over an empty iterable is false; `all` over an empty iterable is true.
  A generated body must keep that, and a prose `No A is B` over no A is true.
- A predicate with a side effect must not be re-evaluated differently by the
  filter and the fold forms; the emitter picks one.
- A quantification whose pattern is not bound by the iterable must refuse.

## Order

1. `Body::Quantify { any: bool, pattern, iter, condition }` in the shared IR.
2. Projection from `any | all <pattern> in <iter> where <condition>`.
3. Rust/TS/Python emitters (`.any/.all`, `.some/.every`, `any/all`).
4. Use it for `No A is B`/`Some A is B` in the consistency facts, so the
   prose pair and the generated predicate are the same node.
5. Then the placement family for tic-tac-toe, with `winner` derived.
