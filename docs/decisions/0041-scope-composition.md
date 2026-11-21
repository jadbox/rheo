# 0041 — Scope composition: truth is held, not ranged over

**Status:** Accepted (engine evidence, 2026-11-21).
**Context:** The seven argument corpora were authored as separate fixtures, each
with a local argument constant. Composing them into one complex exposed a false
scope projection that the single-fixture gates could not see.

## The law

Scope is a relation on the **claim**, not a property of the argument.

```text
scopes(argument, scope).   % the argument ranges over this scope
holds(scope, claim).       % the claim is true in this scope
scoped_claim(?a, ?c, ?s) :-
    asserts(?a, ?c), scopes(?a, ?s), holds(?s, ?c).
```

`scopes` is coverage, not truth. The projection must join `holds`; without it,
an argument that ranges over two scopes projects every asserted claim into both.

Before:

```text
scoped_claim(?a, ?c, ?s) :- asserts(?a, ?c), scopes(?a, ?s).
```

After:

```text
scoped_claim(?a, ?c, ?s) :-
    asserts(?a, ?c), scopes(?a, ?s), holds(?s, ?c).
```

## Measured leak

Namespaced union of `argument.rhl` and the six Dzogchen slices:
**261 declared facts, 21 raw rules, 3 canonical rules**.

| rule | total facts | observed | inferred |
|---|---:|---:|---:|
| `asserts ∧ scopes` | 452 | 261 | 191 |
| `asserts ∧ scopes ∧ holds` | 343 | 261 | 82 |

The difference is exactly **109 false projections**, the per-slice sum of
`|asserts| × |scopes| − |held pairs|`:

```text
argument 8 + introduction 30 + continuum 35 + outer/inner 16
+ inner 6 + mengagde 6 + paths 8 = 109
```

Witness, before the fix:

```text
scoped_claim(a_outer_inner, c_outer_stages_separate, s_inner)  [inferred]
  asserts(a_outer_inner, c_outer_stages_separate)  [observed]
  scopes(a_outer_inner, s_inner)                   [observed]
```

but `holds(s_inner, c_outer_stages_separate)` was `Unknown`. The claim is outer,
not inner.

## Gold corrections

The leak had already produced false gold expectations:

- **Argument seed.** `scoped_claim(reconstruction, c_metric_not_scene,
  s_provisional)` was expected proven. The metric claim is definitive; the seed
  never declared that scope. The fixture now declares
  `scopes(reconstruction, s_definitive)`, the query asks the definitive scope,
  and the translator gold has a `Scope: definitive` record. **32 facts, 37
  translator records (32 positive, 5 refusals), 35/35 spans.**
- **Continuum.** `scoped_claim(a, c_three_aspects, s_tantra)` was expected proven
  without `holds(s_tantra, c_three_aspects)`. The missing fact is now explicit,
  with a `Holds: tantra has three aspects` translator record. The argument also
  now declares the `s_inner` and `s_outer` scopes it ranges over. **39 facts, 44
  translator records (39 positive, 5 refusals), 42/42 spans.**
- **Introduction.** `holds(s_absolute, c_emptiness_same)` cited `dz:p17` while its
  translator record and OCR cite `dz:p16`; the span is corrected. The argument
  now declares `s_relative` and `s_absolute`, so the two held claims project.
  **39 facts, 44 translator records (39 positive, 5 refusals), 42/42 spans.**

## Composition gate

`tests/dzogchen_composition.rs` namespaces the fixture-local `a` per slice,
merges sorts, predicates, facts, and rules, and checks:

- **300 declared facts, 21 raw rules, 3 canonical rules**;
- **0 contradictions, 0 orphaned holds**;
- every held claim is projected, and no claim is projected without a hold;
- a claim proves in its held scope and stays `Unknown` in a scope that does not
  hold it, including the cross-slice cases.

```text
composition: declared_facts=300 facts=439 observed=300 inferred=139
  raw_rules=21 canonical_rules=3 contradictions=0 scope_leaks=0
  orphaned_holds=0 unscoped=2/80 framing=2 scoped=39 missing=0
```

## P0.1 scope coverage

At classification, **41 of 80 asserted claims had no `holds` fact**. The leak
hid this by projecting every asserted claim into every declared scope.
`tests/gold/scope-coverage.tsv` classified all 41:

- **2 framing**: the argument seed's support-region requirement and the
  fluency-hides-a-missing-premise diagnosis. Deliberately unscoped.
- **39 missing**: doctrinal claims whose slice already declares the scope.
  Per slice: intro 7, continuum 8, outer/inner 4, inner 6, Mengagde 6, paths 8.

P0.1 filled the 39 with one `holds` fact and one translator record each.
`unscoped` is now **2/80**. The invariants remain:

- **zero orphaned holds** — every held claim is projected by an argument that
  declares the scope (now measured: `orphaned_holds=0`);
- **explicit abstention** — an unscoped claim returns `Unknown` for every
  `scoped_claim(a, c, ?s)`, never a projection;
- **partition** — every asserted claim is either scoped or recorded as
  deliberately unscoped, with the per-slice count pinned so coverage cannot
  regress silently.

Do not declare `closed holds/2` to derive "unscoped" by negation: an unstated
scope is not the same as holding in no scope.

The old-rule leak was **109** false projections at classification and **70**
after P0.1, because every newly held claim is one fewer false projection.

## Falsifiers

- A claim proves in a scope where `holds(scope, claim)` is absent.
- Composing two fixtures changes a local answer without a new fact.
- A slice's argument constant collides with another slice's argument.
- Scope coverage falls below the recorded baseline without a decision.

## Consequences

- The projection rule is strict in all seven fixtures.
- The union is a real composition gate: **70** false projections removed after
  P0.1, zero contradictions, zero scope leaks, zero orphaned holds.
- Scope coverage: **2** deliberately unscoped, **39** formerly missing claims
  now held, with the per-slice partition pinned.
