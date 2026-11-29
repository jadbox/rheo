# 0143 — A match arm may bind

Status: proposed. Falsifiers named. Not implemented.

## Shape

```text
`run` binds `script` to `timed_script(&request.repro, seconds)`
      when `request.timeout` is `Some(seconds)`;
      returns `request.repro.clone()` when `request.timeout` is `None`;
      and binds `output` to …
```

Source: a match over an Option whose arms are **heterogeneous** — one arm binds
names and the bound names scope the rest of the body; the other arm returns.

## Rule

A match arm whose pattern binds is a *binding arm*: it opens a scope that the
following clauses belong to. A returning arm keeps `returns X`.

```text
dispatch „S‟ [
  „Some(seconds)‟ => bind_arm [binds …; …]
  „None‟          => return „request.repro.clone()‟
]
```

Effects: `bind_arm` (pattern, scrutinee, binders) opens, `endbind_arm` closes;
the emitter writes

```rust
match request.timeout {
    Some(seconds) => {
        let script = timed_script(&request.repro, seconds);
        /* … the scoped clauses … */
    }
    None => return request.repro.clone(),
}
```

## Why it is not a gate

The predicate law fires only because the sentence contains " is ". No number of
guards on that law produces a program: the fragment has no scope concept for a
binding arm. Three guard attempts were measured and reverted.

## Falsifiers

- `crates/rheo-cli/src/fix.rs:run` — builds identically, or refuses by name.
- The `audit` sentence — a guarded binding before a return.
- No regression: scoped round trip must exceed its baseline with wrong = 0 and a
  green gate.

## Cost

A scope in the projection (open/close), a body variant, and both language
emitters. Comparable to the bracket-block work, not to a one-line law.
