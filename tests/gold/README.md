# Gold fragments

Hand-authored `.rhl` programs with a known closure. The engine is tested here
independently of any translator.

- `html5-a.rhl` — the `<a>` element from the HTML5 Pocket Reference, pages
  14–16. Queries cover observed facts, inferred rules, and an unknown entity.

The current harness encodes expectations in `tests/gold.rs`. A companion
`.expected` format (`proven:<tier>:<span> | unknown:<missing> |
contradiction`) lands in R0.1.

Rules for adding a fixture:

1. Every fact and rule cites a real span.
2. Include at least one observed query, one inferred query, and one `Unknown`.
3. Keep the fragment small enough to audit by hand.
4. Add the fixture to `tests/gold.rs` with the expected tier per query.
