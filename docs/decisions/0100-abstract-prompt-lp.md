# 0100 — Abstract unit algebra, robust specs, and LP in the prompt engine

**Status:** Accepted (2026-11-22, measured).
**Context:** `0099` bound one measured value with `--param`, and
[`2026-11-22-generic-lp.md`](../brainstorming/2026-11-22-generic-lp.md)
decided against per-domain code. A user should benefit from LP through normal
questions without knowing what LP is, across any domain and unit system.

## One abstract law (`rheo-math`)

- **`units.rs` — exact-rational dimensional algebra.** Every physical unit
  (length, mass, volume, time, area, energy, board measure, digital storage) and
  ISO currency (`USD`, `EUR`, `GBP`) maps to `(Dimension, BigRational scale)`
  against its canonical base. Any other resource (`protein`, `wood`, `cpu`,
  `coverage`, `chair`) is `Dimension::Named(singular)`. Same-dimension units
  convert exactly and record the conversion; incompatible dimensions (`feet` vs
  `pounds`, `$` vs `€`) refuse.
- **`spec.rs` — domain-free declarative optimization.** `Spec` carries `sense`,
  `activities` (bounds, `integer`, objective value/interval, unit, source), and
  `constraints` (terms, relation, RHS value/interval, unit, source).
  - Reconciles units inside each constraint to the finest compatible unit with
    exact `BigRational` arithmetic and records every conversion.
  - Compiles explicit intervals `[lo, hi]` via the **Soyster worst-case robust
    LP law** (`hi` on `<=` LHS / `lo` on `<=` RHS; `lo` on `>=` LHS / `hi` on
    `>=` RHS; `lo` for `Maximize` objective / `hi` for `Minimize` objective) and
    labels the result `robust = true`. An equality over an interval refuses.
  - Solves with pure-Rust `microlp`, verifies every bound and constraint within
    `1e-6`, and seals the LP certificate together with all conversions,
    robustness flag, and source citations into one deterministic FNV-1a
    certificate.

## Two projections of the same law

1. **Prompt engine (`rheo-read/src/query/optimize.rs` + `calculation.rs`).**
   - `calculation.rs` now handles unit conversions (`Convert 12 feet to inches`,
     `How many g are in 2.5 kg?`) and unit arithmetic (`What is 2 feet + 6
     inches?` → `30 inches`, citing `2 feet = 24 inches`), refusing incompatible
     dimensions.
   - `optimize.rs` compiles three domain-free prompt shapes directly into
     `rheo_math::spec::Spec` with **zero domain nouns**:
     - Algebraic (`Maximize 3x + 2y subject to ...`).
     - Multi-activity, multi-resource prose (four closed-class verb roles:
       cost, value, consume, produce; global supply/demand/allocation clauses;
       explicit intervals `A to B` / `between A and B`; vague qualifiers
       `about`/`roughly`/`approximately` refuse).
     - Capacity/cutting (`I have 10 feet of lumber. How many facing boards can I
       cut?`), grounding missing per-unit measurements in the attached document
       via `measurement::find` and returning cited `rows` with `src:p…` proofs.
   - `Verdict::Optimized` prints the solved values, exact unit conversions,
     document citations, `mode: robust` when interval-bounded, `note: solved,
     not observed`, and the certificate. JSON carries `optimization.{...}`.
2. **Declarative agent surface (`rheo-agent study <spec.json> [--text <doc>]`).**
   - Runs any data-only `Spec` JSON file. Values may be numbers, rational
     strings, `{"lo": ..., "hi": ...}` intervals, or live document bindings
     `{"measure": "<question>"}` resolved against `--text`.

## Measurement

| gate | result |
|---|---|
| optimize prompt gold (`tests/gold/optimize-prompts.tsv`) | **20/20**, 0 false (algebraic, workshop + mixed units, diet, farm, cloud, staffing, budget, cutting, robust intervals, 4 refusals, 1 document pass-through) |
| document-grounded cutting (`sources/carpentry-for-boys.txt`) | **3 facing boards** from 10 ft, citing p72 (`37 inches`), `10 feet = 120 inches`, certificate |
| data-only `rheo-agent study` specs | **3/3**: farm (robust interval, 2400 USD), diet (mg/g + cal/kcal, 10 USD), carpentry (live `--text` binding, 3 boards, p72) |
| held-out 46 / blind Rust 20 / Dune 30 / what-if 12 / calc 20 / carpentry 6 | **all unchanged, 100%, 0 false** |
| workspace suite | **419 tests**, strict-green, 0 clippy warnings |
| daily / agent trials | 25/25; 36/36 citations, 0 false confirmations |

## Boundary and falsifiers

- Solved optimization answers are labelled `solved, not observed`; document-bound
  coefficients carry their page and sentence proof.
- Vague prose (`about 10 hours`) refuses rather than guessing a tolerance.
- Incompatible units (`feet` vs `pounds`, `$` vs `€`) and interval equalities
  refuse.
- Normal document questions (`Who is possessed most?`, `How many times did ...`)
  fall through untouched.

**Falsifiers:** a new domain requires a Rust edit; an incompatible unit solves;
a vague qualifier is treated as exact; a document query is captured by
`optimize`; a solved plan violates a constraint or drops its citation.

## Losers

- **Per-domain modules (farm/diet/workshop/cloud).** Replaced by one abstract
  grammar + `Spec`.
- **Requiring users to write JSON or know LP syntax.** Normal prose prompts
  compile to the same `Spec`.
- **Silent unit assumptions or vague-number guesses.** Explicit conversions or
  refusal.

## Sources

- `rheo-math/src/units.rs`, `rheo-math/src/spec.rs`.
- `rheo-read/src/query/optimize.rs`, `calculation.rs`, `reply.rs`, `mod.rs`.
- `rheo-read/tests/optimize.rs`, `tests/gold/optimize-prompts.tsv`.
- `rheo-agent/src/main.rs` (`study_command`), `rheo-agent/tests/study_cli.rs`.
- `tests/gold/lp/farm-spec.json`, `diet-spec.json`, `carpentry-study.json`.
- `docs/brainstorming/2026-11-22-generic-lp.md`.
