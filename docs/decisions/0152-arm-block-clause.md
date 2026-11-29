# 0152 — Arm blocks: the design, not yet the code

**Status:** specified, not implemented. 2026-11-29.

## The shape

```rust
fn write_str(&mut self, s: &str) -> fmt::Result {
    if self.remaining_mut() >= s.len() {
        self.put_slice(s.as_bytes());   // a statement
        Ok(())                          // the arm's value
    } else {
        Err(fmt::Error)
    }
}
```

An arm whose body is statements plus a tail. The reader refuses it (`not one
outcome expression`); with a nested `if` in the arm it refuses as `a nested
control branch`. Both families (7 + 7) are this shape.

## The constraint that makes it safe

No already-exact body may change form. The prior two prototypes (0150 branch
tail, 0146 form toggle) both changed how existing arms/arms-tails emit and both
lost. So the new shape needs its **own spelling and its own effect kind**; it
must not reinterpret `if_value`, `retif`, or `arms`.

## Proposed grammar

```text
returns `V` when `C` after `S1; S2`; otherwise `W`.
```

`after` is a new clause word outside the fences; the statements are one fenced
span (so `; ` inside it is data). Effects:

```text
if_value_block  subject = C   relation = "S1; S2"   object = V
if_default      subject = ""  relation = otherwise   object = W
```

Rust emission: `if C { S1; S2; V } else { W }` — the statements each
terminated, the value as the arm's tail. TypeScript and Python refuse by name
(their adapters do not emit a block arm).

## What it needs

1. **Reader**: `if_else`'s `outcome` splits an arm into statements and a tail
   (`statements()` already returns the pairs) and appends `after `…``.
2. **Clause split**: `expression_chain` splits arms on `; ` with a plain
   `str::split`, which would cut inside the statements' fence. It must use
   `split_outside_fences` — a small, independently correct fix.
3. **Projection**: the `after` split per arm, and the new kind.
4. **Emitter**: one arm in the `if_value` fast path, plus the TS/Py refusals.

## Why it is not in this change

Each of those four is small, but the combination touches the clause splitter
used by every value chain. The last two composer changes were measured losers;
landing a third on a guess would be the same mistake with a new name. The
sequence above is the change to build next, with the 67-file scan (761 exact)
as its gate and a review of the splitter diff before anything else.

## Coverage extended this turn

The real-dependency scan now includes `itoa`, `equivalent`, `either`, `heck`:

```text
67 files · 12 crates · 896 functions · 761 exact (84.9%) · 76 refused · 59 form
```

Up from 664/797 on 52 files. The new crates read at 100% on their small files,
which is why the aggregate rate rose without a law landing.

## Implemented (same day)

```text
67-file scan   761 -> 763 exact   (refusals 76 -> 74)
workspace      3389 -> 3392 fast · 3397 full · wrong 0
```

The clause is live: `returns `V` when `C` after `S1; S2`; otherwise `W`.`
projects to `if_value_block`, and the Rust writer emits
`if C { S1; S2; V } else { W }`. TypeScript refuses by name. The reader now
states it for an arm whose body is statements plus a tail; an else block with
statements still refuses (`an else block with statements is not the shape`, 2
in the scan) — the mirror case, if it is ever worth the same surgery.

Two defects were found and fixed on the way: `expression_chain` split arms on
`; ` with a plain split (now `split_outside_fences`), and the first cut of
`outcome_parts` rejected a single terminated statement that the old law
accepted, breaking a statement-branch body. Both were caught by tests before
the gate.
