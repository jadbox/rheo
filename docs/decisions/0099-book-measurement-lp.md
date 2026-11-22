# 0099 — Book measurement → LP parameter

**Status:** Accepted (2026-11-22, measured).
**Context:** `0098` solved declared make plans. The first book-grounded LP test
needs a document answer to supply a coefficient. The guide had the dimensions,
but the reader had no measurement shape.

## Measurement path

- `query/measurement.rs` parses `how long/wide/high/tall/large/heavy/deep is X`
  and `what is the length/width/height/size/weight/depth of X`.
- It searches page sentences for the subject and a number with a unit
  (`inches`, `feet`, `yards`, `pounds`, `ounces`) and requires the dimension word
  near the number for `long`/`wide`/`high`/`deep`; `large` is a fallback.
- `Verdict::Measurement` carries `value`, `unit`, `page`, and the sentence. It is
  **span-attested, not converted**: `42 inches` is returned as written. JSON adds
  `measurement.{value,unit,page,sentence}`.
- Gold: 6 guide questions, **6/6**, 0 false.

## Parameter binding

`rheo-agent make <catalog.rhl> --goal <name> --param action.resource=value`
overrides one `consumes` amount after the catalog is parsed. The value is
finite, non-negative, and part of the model; the certificate covers the modified
model. The output lists each param. This is the smallest lawful bridge: the
book answer is cited by the caller, the model is declared, and the LP certificate
covers both the parameter and the solution.

## First book + LP gold

Guide: *Carpentry for Boys* (1914, public domain) under `sources/` (git-ignored).

- Measurement answers: facing boards **7 inches** wide; two facing boards
  **37 inches** long (quote also states 31); table top **42 inches**.
- Board feet for two 37" and two 31" boards at 1" × 7":
  `2*7*37/144 + 2*7*31/144 = 952/144 = 119/18 = 6.611…`.
- Catalog `tests/gold/carpentry-make.rhl`: `make_table` cost 9, `make_chair`
  cost 3, supply 24 board feet, demand 2 tables + 3 chairs.
- Bind `make_table.lumber=6.611…`, solve: cost **27**, counts **2 tables, 3
  chairs**, certificate. The test also checks the cited 7/37/42 answers and the
  quote containing `31 inches`.

## Measurement

| gate | result |
|---|---|
| measurement gold | **6/6**, 0 false |
| book + LP gold | cost **27**, counts 2/3, certificate |
| workspace | **401 tests**, strict-green |
| daily / agent | 25/25; 36/36 citations, 0 false |

## Boundary

- The measurement is the printed value; unit conversion and arithmetic are a
  separate step. `rheo-math` can compute with the value, but the reader does not
  silently convert inches to feet.
- `--param` overrides one declared `consumes` value. It does not extract a model
  from prose; the caller supplies the cited number.
- The guide is local (`sources/`, git-ignored). The tests skip when it is absent;
  `docs/testing.md` records the fetch command.
- The LP is still `Solved`, not `Observed`; the book row is `Observed`.

## Next

- A second domain (diet or farm) with two or three parameters bound from one
  book, not one.
- Unit normalization (inches/feet, grams/servings) with exact factors.
- Approximate phrases (`about 2`, `up to 15`) as intervals or refusals.
- A `study` command that binds several `@ask` results in one certificate.

## Falsifiers

- A measurement selects a number without the dimension word.
- A book answer is not on the cited page or quote.
- A param is negative, non-finite, or names an unknown action.
- The make plan violates a demand after the param override.
- The measurement or book+LP gold changes without a source change.

## Losers

- **Measurement as conversion.** It returns the printed value; conversion is
  explicit.
- **Auto-extracting a catalog from prose.** The param bridge is declared.
- **A param without a citation.** The caller must cite the book row.

## Sources

- `rheo-read/src/query/measurement.rs`, `reply.rs` (`Verdict::Measurement`).
- `rheo-read/tests/carpentry.rs`, `tests/gold/carpentry-questions.tsv`.
- `rheo-agent/src/main.rs` (`--param`, `make_plan`).
- `rheo-agent/tests/carpentry_make.rs`, `tests/gold/carpentry-make.rhl`.
- `sources/carpentry-for-boys.txt` (local), `docs/testing.md`.
- `docs/decisions/0098-make-plan-lp.md`.
