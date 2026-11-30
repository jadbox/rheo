# 0160 — One condition grammar, one loop producer

**Status:** proposed 2026-11-30. No code in this paper; it records the contract
the six measured attempts reduced to.

## Question

Why do the condition and loop unifications keep breaking exact bodies, and
what is the smallest contract that makes them land?

## Evidence

`round_trip` (exact / refused_spec / lossy):

| attempt | exact | refused_spec | lossy |
| --- | ---: | ---: | ---: |
| baseline | 3790 | 0 | 15 |
| fence-only `unfence` on the value chain | 3790 | 0 | 15 (relation, interval, source_cue still refuse) |
| loop body bracketed (v3a/v3c) | 3783 | 0 | 22 (5 fixed, 12 broken) |
| loop body via `clauses_of`, both sides (v4) | 3744 | 2 | 58 (10 fixed, 25 broken) |
| binding + guarded-return tail (`tail_chain`) | 3788 | 0 | 20 (relation still refuses) |
| classified tail, `after` excluded | 3798 | 0 | 15 |
| + lone guard with a value tail (reader) | 3801 | 0 | 13 |
| + nested control keeps its loop (reader) | **3806** | 0 | 9 |

The three audited bodies are one class:

```text
relation    binds ordering to match …; returns Some(left == right) when `op` is `"=="`; …; otherwise None
interval    when `lo > hi`, returns Err(…); returns Ok(Self::Exact(lo)) when `lo == hi`; otherwise Ok(Self::Interval { lo, hi })
source_cue  returns Some(…) when `lower…` is `"chapters" | "sections" | …`; otherwise None
```

The conditions are **prose comparisons** (`op is "=="`), **pattern
membership** (`is "a" | "b"`), or **code expressions** (`lo > hi`). The
projector stores them verbatim, and the writer emits them as Rust. The
backticks are a symptom.

The loop bodies are the same shape at another scale: a body is a **clause
list**, but the composer (`block_then_tail`/`block_clause`) and the re-reader
(`explain_sequence`/`clauses_of`) spell different clauses for the same body.

The landing was read-side, not a composer patch. A lone guard with a value
tail (`if c { return v; } w`) is a body the writer already emits; requiring two
guards refused it. A control block after another clause in a loop body cannot
be stated flat — splicing it after `, ` changes its scope — so the narrow law
**declines** and the clause composer writes the bracket. The writer never
chooses the bracket: the reader does, and the writer reproduces the same
clause list. This is why v3a/v3c failed (the composer bracketed what the
re-reader stated flat) and the read-side rule does not.

## Voices

### Carmack

The smallest shippable unit is the **tail chain after a binding**: three
bodies, one shape, one writer path (`Body::Sequence { stmts, tail }` already
exists). A parser patch that claims the tail but changes its writer form is
not shippable; the measured `tail_chain` attempt did exactly that (3788/20).

### Hiley

The whole is one grammar: a body is a **clause list with a value tail**. The
condition is not a string to be quoted; it is a small grammar with three
projections that all normalize to a code expression. The loop is the same: a
body is a clause list. The two attempts failed because they changed one side
of a relation (composer or projector) without the other side's form.

### Data

A "one grammar" claim needs an oracle. The oracle is sentence preservation:
`explain(synth(project(sentence))) == sentence`, already the `lossy` count.
Any patch that lowers `lossy` but raises it elsewhere, or that leaves the
audited body refusing, is unproven. The fences are presentation; the
conditions are grammar.

## Decision

The shared contract:

```text
body    ::= clause (";" clause)* [tail]
clause  ::= binds D to V | sets T to V | appends V to T | returns V
          | when C "," then S
          | when C block [otherwise block]
          | for each P in IT block | dispatch S [arms] | then `stmt`
tail    ::= chain
chain   ::= if_value (condition, value)+ if_default (default)
prefix  ::= clause*          (any clause run the block law projects)
condition ::= code expression
            | prose comparison   X is V   →  X == V
            | pattern membership X is "a" | "b"  →  dispatch X [{ "a" | "b" => … }]
```

1. **The tail is a chain, not a return.** A guarded-return run at the end of a
   body projects to `if_value`/`if_default` after the leading clauses;
   `sequence_body` already builds `Body::Sequence { stmts, tail }`. A
   `returns V when C` in a nested block stays a return.
2. **The condition normalizes once.** `unfence_code` removes syntax backticks
   (double fences and string contents stay); `arm_condition` lowers a prose
   comparison to `X op V` and a pattern membership to a dispatch. The writer
   emits the normalized code form; the re-reader must spell the same arm back.
   A reader's `is` is **three source forms** — a `match` arm, an equality, and
   a containment (`lower.contains`) — and the sentence does not carry which.
   The writer must not guess a match from `is`; a cue (as `else when` carries a
   chain) is the required marker. Measured: the scoped tail normalized every
   condition (`op == "<="`) but emitted `relation`'s match as an `if` chain,
   3792/20, so it was reverted.
3. **The loop body uses the same clause producer.** Flat only for one append;
   every other body is a bracketed `;` list. The composer must produce the
   exact clause list the re-reader produces, not a value-composed variant.
4. **The writer form is part of the law.** A bracketed chain or loop must
   re-read to the same sentence. The `chained` flag on `When` and the `else
   when` cue are the precedent: a form is added to both sides at once.

## Tasks

1. Tail chain after leading binds (`relation`): the first projection, with the
   condition normalizer inline.
2. Condition normalizer in `expression_chain` for a whole-body chain
   (`source_cue`, `interval`).
3. Loop body: one clause producer for both sides, measured against lossy 15.

## Falsifier

A patch that changes exactness, leaves the audited body refusing, or lowers
`lossy` by moving it into a nested body. The `lossy` counter and the corpus
ratchet are the oracle.

## Losers (kept)

- **v1** wrap the value-composed string: 3781/31.
- **v2** `clauses_of` for every block: 3747/3/60.
- **v3a/v3c** bracket a composed loop body: 3783/22 (5 fixed, 12 broken).
- **v4** loop body via `clauses_of` on both sides: 3744/2/58 (10 fixed, 25 broken).
- **tail_chain** binding + guarded return: 3788/20; `relation` still refuses.
- **fence-only** `unfence`: no change; the conditions are prose, not fences.
