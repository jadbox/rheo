# 0197 — The dream ladder: four receipts, one demonstration

**Status:** accepted, 2026-12-06.
**Scope:** what “the dream” means as falsifiable capability, what is already
built, the one demonstration that would prove it, and the order of work.

## The dream, decomposed

The dream has four capabilities. Each is a receipt on a real artifact, not a
fixture and not a line count.

1. **Essential rewrite.** A real function with a covering test is replaced by a
   behaviorally identical body whose *essential operation* is smaller
   (passes/comparisons/allocs, not lines), gated by a compiled differential
   grid, 100% seeded-mutant kill, an exact `check`, and a green test.
2. **Algorithmic optimization.** The same artifact gains a measured resource
   win at N=10,000 (asymptotic or a large constant), bit-identical on the grid.
3. **Prose distillation.** Every cut is layout (ledger unchanged) or entailed
   (two citations, `UDR = 0`); a closed spec derives its stated closure; a
   natural expository text is honestly 0%.
4. **Bug / illogicality trim.** A real contradiction or contract violation is
   located with two citations, repaired behind a covering test (red→green), and
   the receipt records both spans.

The **one demonstration** is a single real repository on which all four are
shown, or, if no such repository exists, the closest three plus a named gap.

## What is already built

- One IR (`CoreIR`), e-graph with replayable proofs, Pareto extraction, LGG,
  duplicate quotient, and forwarder/identity cuts.
- A live-oracle stack: `rustc` differential grids, mutant kills, `NodeOracle`
  for TS, e-graph obligations (`stable_sort`, `pure_key`, `order_unobserved`).
- Algorithmic laws with real consumers: `mean_iou` histogram **6.6x** at
  N=10,000, `key_count_histogram` (per-key rescan removed), `spans_all_grades`,
  `two_pass_counts`, `fused_sums`, `sort_then_first -> argmin`.
- Generated-code wins: sandwich monomial dedup **-15.8% lines**, wrapper
  delegation **-20,581 lines**, blade loops **12 sites -> 2 helpers**.
- Prose: authored closed corpora **41.9%** (`UDR 0`), cross-projection **187**
  two-citation proofs, lossless span cut **8.18–8.79%** (40/40 sound), natural
  prose **0%** (FOLIO **0/100**).
- The harness (9.x): exact catalog, schema/policy, MCP, plan, download,
  preview-first transform, CLI/service parity.

## The missing piece

The **super-compiler loop is assembled except for candidate generation and the
writer**:

```
contract + covering test
  -> candidate terms (laws + LGG + e-graph)
  -> saturate under the site's obligations
  -> Pareto extract
  -> emit the body from the term
  -> compile a differential grid; kill 100% of seeded mutants
  -> re-read the emitted body (check exact)
  -> apply behind the covering test
```

A line law and a peephole are not this. The `mean_iou` and `sort_then_first`
laws are the template; the next proof must be a **new site** with a tested
consumer, not a new axiom.

## The dependency the plan cannot invent

A 25–50% *essential* code reduction needs a real artifact with a redundant
operation and a green suite. Canonical public crates have none (rules 73, 98,
114, 137). The available targets are:

- **A user-supplied mundane app** with a redundant feature (best; still absent);
- **A public crate with a real algorithmic site** (nested join, per-key rescan,
  fusion run) and a naming test — the survey is the first step;
- **Generated projections** (Clifford): already proven, but the generator is the
  artifact, and the wins are recorded.

If the survey finds no site, the honest move is to say the 25–50% code target is
**blocked on a product**, not to author another fixture.

### Survey C7.519

The read-only survey found no artifact at the bar:

- **`axe`** (Go, 28,818 lines, green): the provider package has six repeated
  send paths and OpenCode re-implements the Anthropic/OpenAI codecs. Folding the
  transport and codecs is ≈**−456 / 1,973 = 23% of the provider package**, 7% of
  the app, and the auth/status maps differ (partial reuse). Below 25–50%, and
  the engine has no Go adapter.
- **`implicatemodel`**: three duplicate private helpers, ≈**−17 / 242,502 =
  0.007%**; retired target, line-only.
- **`dzoglang2d`** GUI pair: cross-app copies (rule 137); **`clifford`**:
  generated bodies, generator is the target; **`holonengine`** and the engine:
  canonical.

The 25–50% *essential* cut remains **blocked on a user-named product** with a
redundant feature and a green suite. The `axe` provider unification is the only
real bounded candidate, and it is a **≤23% package** claim, not the target.

## The ladder

**P0 — one real algorithmic site (days).** Survey public/local crates for a
real nested join, per-key rescan, fusion run, or `sort_by_key + first` with a
green suite and a naming test. Apply the existing law end-to-end; record the
resource delta at N=10,000, the differential grid, the mutant kills, the exact
`check`, and the green test. Falsifier: a site with no naming test, or a
rewrite that fails its own test.

**P1 — one real bug→fix (days).** Pick a public crate with a contract violation
or a two-span architecture contradiction; add the covering test, fix red→green,
record the receipt. Falsifier: a finding without a test, or a fix that was not
red.

**P2 — the closed-spec distiller (weeks).** Productize the authored closed
corpora and the cross-projection core: ingest a manifest + guide + tests, cut
only entailed or layout spans, emit the two-citation ledger. Natural prose stays
0%; the product is specs, not encyclopedias. Falsifier: a cut that is not
entailed or layout, or a one-sided citation.

**P3 — harness polish.** Consolidate `maybe_construct`/`agent` classification;
`Clarify`/`Transform` plan shapes; the end-to-end download/README chain. This is
product, not the dream's proof.

## First measurements (2026-12-06)

- **P1 receipt (real).** `implicatemodel/crates/rheo-hd/src/hud.rs:104` promised
  a panic when a field does not fit; the body checked only the horizontal fit and
  `rows <= height`. A plate shorter than the 5-row glyph plus the 3-row offset
  (`rows < 8`) rendered out of bounds. A `should_panic` test failed red, the
  assertion `rows >= 3 + HD_FONT[0].len()` made it green, and the 2-test crate
  suite passes. The patch is an isolated worktree branch (`rheo/hud-rows`,
  `3e0b5d54`, +14 lines), not merged or pushed. The contract checker returned
  `Satisfied`; the finding is manual. Receipt:
  `docs/brainstorming/2026-12-06-hud-rows-receipt.md`.
- **P0 survey.** No external crate has a real equi-join with a naming test. The
  only real-workload site with mutant-killing tests is the engine's
  `rheo-read::ops::entailments_with` (O(n²) definitional scan); `rheo-read` is
  not green (`bohm_gold`, rule 353), so the covering scope is the gold edge tests.
  `implicatemodel/qa.rs::coverage_report` has the right shape (4 passes -> 1) but
  its test only asserts `> 0.0`; it needs a numeric red test first.
- **P0 index is neutral.** Keying the definitional conclusions by
  subject/verb/head measured **106.4 s** vs the current **107.7 s** on the
  Undivided; the earlier 23.5 s baseline was a stale binary. Reverted. The pair
  scan is not the dominant cost; profile the compact before rewriting.

## First real reduction (2026-12-06)

The compact path ran the same original ledger through
`verify_compaction_invariance_with` **five times**, rebuilding the base index,
graph, and `plugin_lp` audit each pass. The base is now computed once
(`InvarianceBase`) before the pack adds its premises, and every candidate
render compares against it. Undivided: **108.9 s -> 88.5 s (-20.4 s, -18.7%)**
on the same input; all **20** JSON keys are identical, including
`compacted_text` and `text`; `rheo-read` lib **187**, `compact_render` **47**,
`kind_of_chain` **8**, 0 failed. This is a real self-dogfood resource receipt,
not a line count. The next attribution was **sentence ledger 38.6 s**, five
after-side verify passes **23.3 s**, near-duplicates **11.5 s**. The
near-duplicate scan is now an exact prefix-filter join: **11.5 s -> 0.58 s**
(-95%), the same 20-key ledger, a differential test against the naive scan
(`the_prefix_join_matches_the_naive_pair_scan`), `rheo-read` lib **188**,
`compact_render` **47**, `kind_of_chain` **8**. The compact is **36.4 s** from **108.9 s** (-66.6%): the base cache (-20.4 s),
the near-duplicate prefix join (-10.9 s), and the consistency first-token index
(-34.4 s). The complementary-state scan was **34.6 s -> 0.23 s** (-99.3%):
`same_entity` requires the first subject token, so the affirmative facts are
grouped by it. All **20** JSON keys are identical. Gates: `rheo-read` lib 188,
`compact_render` 47, `kind_of_chain` 8, `consistency_gold` 27, `consistency` 1.
The five after-side verify passes are **23.3 s** and their candidates are
**distinct** (five hashes), so a text cache cannot collapse them. But they are
not independent: each pass is a **staged restore**, and the union of the three
restore stages is the same final text. Applying all three stages in **one**
rebuild collapses five verifies to **two**: initial 911,148 -> bulk 937,609,
the identical final hash (`207a99d1183d037b`) and all **20** keys unchanged.
Render **31.1 -> 15.5 s**, compact **38.0 -> 21.8 s** (warm). Gates: lib **188**,
`compact_render` **47**, `kind_of_chain` **8**, `consistency_gold` **27**,
`consistency` **1**. The staged loop remains the fallback if the union is
unsound. The filtered after ledger is **deferred**: the bulk union is simpler
and behavior-preserving; a filter is justified only if a future candidate set
is not a union of the stages.

The target policy (AGENTS.md): `implicatemodel` is retired; `../dzog3d` is the
active external target behind a worktree/branch; self-dogfood is the default.

## What to delete or defer

- **Delete:** more line-count peepholes as “code core” (rule 66/67); more
  natural-prose reader laws without a closed corpus (rule 322); a 40% lossless
  claim (0191); a second intent/router crate without a second consumer (0198).
- **Defer:** quantified/disjunctive FOLIO fragment until a claim form is
  admitted (C7.495); LLM-in-the-loop synthesis (never the authority).

## The first measurement

A **site survey** over `~/github/jadbox`, `crates/`, and `~/.cargo/registry`,
read-only: find a real algorithmic site with a green suite and a test that names
it. The table decides P0: if a site exists, take it; if not, the code dream is
blocked on a product target and P2/P1 proceed.

## Falsifier

A rewrite accepted with a surviving mutant, a resource delta measured only in
lines, a prose cut with `UDR > 0`, or a bug fix whose covering test passed
before the edit.

## Losers

- “One more prose reader law will unlock the natural core” — FOLIO 0/100 and the
  12-text survey say no; the corpus, not the reader, is missing.
- “Move `route.rs` into `rheo-effect`” — dependency inversion for two call sites
  (0198).
- “A 25–50% code cut on a canonical crate” — the audit is 0.

## Sources

`AGENTS.md` rules 65–84, 137–145, 309–322; `docs/decisions/0191-s5.2-gate.md`,
`0193-prose-floor.md`, `0196-s4.2-ts-boundary.md`; C7.495; the `mean_iou` and
`sort_then_first` receipts.
