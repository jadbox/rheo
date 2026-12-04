# 0182 — A filter_map is one operation

**Status:** proposed (S0.3b law 2)
**Witness:** `crates/rheo-read/src/exclusive.rs:discover`

```rust
let mut groups = Vec::new();
for page in reader::pages(text) {
    for sentence in reader::sentences(&page.text) {
        if let Some(group) = from_sentence(&sentence) {
            groups.push(group);
        }
    }
}
groups
```

## The fork

The inner body is `if let Some(group) = from_sentence(&sentence) { ... }`.
Two readings were considered and both are wrong:

1. **A call predicate.** `keeps each sentence ... when from_sentence(&sentence)`.
   `from_sentence` returns `Option<ExclusiveGroup>`, not `bool`; a filter
   `|sentence| from_sentence(sentence)` is a type error. Do not accept it.
2. **A filter + map pair.** `filter(|s| f(s).is_some()).map(|s| f(s).unwrap())`
   calls `f` twice per element. A side-effecting `f` sees two calls, and the
   cost is two passes. The source calls once.

## The law

`filter_map` is one operation: one pass, one call per element, `Some(v)`
kept as `v`, `None` dropped.

- **IR.** `Body::FilterMap { collection, param, value }`, lowering to
  `CoreIR::Fold { step: "filter_map", source, params: [param, value] }`.
  The key is `fold(...,"filter_map",...)`; it is an operation, not a quote.
- **Prose.** `keeps each `x` in `xs` when `f(x)` is present, mapping it to
  `f(x)``. The cue `is present` is the option test, not a comparison; the
  map value is the unwrapped `f(x)`, not `f(x).unwrap()`.
- **Writer.** `xs.iter().filter_map(|x| f(x)).collect()`. A language without
  `filter_map` emits the guarded push loop and says so.
- **Composition.** `discover` is
  `reader::pages(text).flat_map(|page| reader::sentences(&page.text))`
  then `filter_map(from_sentence)`. The outer loop is a `flat_map`; the inner
  is the `filter_map`. The census counts the `filter_map` clause; a
  composition is a derivation, not a single distinction.

## Falsifier

A filter+map pair is called a `filter_map` (two calls), or the `if let`
binder is dropped (`f(x).unwrap()` without the `Some` test). Both are wrong
programs, even when they compile.

## Consequence

The S0.3b composition reader is in two steps: law 1 (nested loop, landed) and
this `filter_map` term. The call-predicate shortcut is refused by name.
