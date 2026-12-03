**Verdict: record the current `argmin_loop` source line law as a loser.** It is unsound on `NaN`, `+∞`, variable capture, and liveness, doubles key evaluations, and duplicates the canonical operation already implicit in `sort_then_first` (4.19). Neither the current line law nor `Body::ArgMin { ..., project: Option<String>, ... }` is the smallest general object.

---

### 1. Source law vs. `Body::ArgMin` — what the IR must carry, and the smallest TS test

**Why the current slice (`argmin_loop`, [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2307-L2367)) is a loser:**
- **Broken NaN semantics ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2364)):** `Iterator::min_by` calls `compare(&acc, &item)` and replaces `acc` on `Ordering::Greater`. On `[1.0, f64::NAN]`, `0.0_f64.partial_cmp(&NaN)` is `None -> Ordering::Greater`, so **`NaN` beats `1.0`** (returns `1`, not `0`). On `[1.0, NaN, 2.0]`, the interior `NaN` wipes out `1.0` and **`2.0` wins** (returns `2`, not `0`).
- **Silent binder capture ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2357-L2358)):** `replace_word(key, sample, "a")` shadows any outer variable named `a` or `b` (`(sample - a).abs()` becomes `(a - a).abs() == 0.0`, compiling cleanly with the wrong answer).
- **2× key work & unchecked obligations:** The loop evaluates `key` `n` times; `min_by` evaluates it `2(n-1)` times without proving `pure_key`. It also ignores post-loop reads of `distance`, hardcodes `"best = {index};"` ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2350)) and `"distance"` ([optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L2330)), and stamps `Obligation::Proved` unconditionally in [`argmin_certificate`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L174-L187) without checking `empty_guard` or anything else.
- **Split canonical op:** [`sort_first_certificate`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L156-L170) emits `"min_by_key(collection, key)"` and [`argmin_certificate`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L174-L187) emits `"argmin(collection, key)"` — two untyped strings outside [`Body::key()`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs#L199-L211) for the same operation.

**Why `project: Option<String>` does NOT belong on `Body::ArgMin`:**
- Putting `"self.offsets[best]"` or `"self.xs.get(best).copied()"` on `Body::ArgMin` embeds Rust spelling inside the shared IR (violating the invariant stated on [`Body::SequenceBody`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs#L408-L414)). TS and Python cannot emit `self.xs.get(best).copied()`.
- Worse, in [`Camera::at`](file:///home/jdunlap/github/jadbox/implicate_order/implicatemodel/crates/implicate-cli/src/observe.rs#L35-L49) and [`Follow::at`](file:///home/jdunlap/github/jadbox/implicate_order/implicatemodel/crates/implicate-cli/src/observe.rs#L59-L73), the empty-collection return (`0: i32` vs `None: Option<f64>`) is **not** the same type as the argmin result (`usize`) and **not** what happens on a non-empty all-`NaN` slice (`times = [NaN], offsets = [42]` returns `offsets[0] == 42`, not `0`; `times = [NaN], xs = [9.5]` returns `Some(9.5)`, not `None`).

**Smallest general object (unifies 4.19 `sort_then_first` AND 4.23 `Camera.at`/`Follow.at`, no second IR):**
Add one variant to [`Body`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs#L224) (and extend `Body::clear_spelling()` to clear `transform` + alpha-normalize the key binder so `Body::key()` is spelling-erased):
```rust
Body::ArgMin {
    transform: Transform,       // reuses collection + optional filter; map is unused or refused
    key: (String, String),      // (param, pure key expr) — compared, NOT returned
    target: ArgTarget,          // Element (4.19) | Index (4.23)
    tie: Tie,                   // First | Last
    order: KeyOrder,            // Total | Partial(KeyDomain)
    no_winner: NoWinner,        // Partial (Option/null/None) | FirstIndex (usize 0)
}
```
Leave `if self.times.is_empty() { return 0; }` / `return None;` and the tail lookup (`self.offsets[best]` / `self.xs.get(best).copied()`) in the enclosing `SequenceBody` (or untouched by the rewrite).

**What each adapter emits from that one IR node (key evaluated once per element):**
- **Rust (`Index`, `First`, `Partial(BelowPosInf)`, `FirstIndex`):**
  ```rust
  self.times.iter().enumerate()
      .map(|(index, sample)| (index, (sample - time).abs()))
      .filter(|(_, d)| *d < f64::INFINITY)
      .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
      .map(|(index, _)| index)
      .unwrap_or(0)
  ```
  (Note: `a`/`b` never touch `key`, so outer-variable capture is impossible; `!d.is_nan()` is implied by `*d < f64::INFINITY`, so `partial_cmp` is panic-free and total on surviving keys.)
- **TypeScript (`Index`, `First`, `Partial(BelowPosInf)`, `FirstIndex`):**
  ```ts
  times.reduce((best, sample, index) => {
    const d = Math.abs(sample - time);
    return d < best.d ? { index, d } : best;
  }, { index: 0, d: Infinity }).index
  ```
  (Or `no_winner: Partial` returning `number | null` with initial `null` and `d < Infinity && (best === null || d < best.d)`.)
- **Python (`Index`, `First`, `Partial(BelowPosInf)`, `FirstIndex`):**
  Python's built-in `min([float('nan'), 1.0])` returns `nan`! So Python **must** filter the domain first (e.g. `min(((i, d) for i, sample in enumerate(times) if (d := abs(sample - time)) < math.inf), key=lambda p: p[1], default=(0, 0.0))[0]`) and refuse `Tie::Last` unless explicitly handled.

**Smallest TS test:**
Construct one `Body::ArgMin { collection: "times", key: ("sample", "Math.abs(sample - time)"), target: Index, tie: First, order: Partial(BelowPosInf), no_winner: Partial }` (and a `FirstIndex` twin), assert `Body::key()` is identical across Rust/TS, emit TS via [`code_ts.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-ts/src/code_ts.rs), and run it on five vectors:
1. `[]` → `null` (or `0` for `FirstIndex`)
2. `[2, 2]` at `time = 2` → `0` (first tie)
3. `[1, NaN]`, `[NaN, 1]`, `[1, NaN, 2]` at `time = 1` → `0`, `1`, `0`
4. `[NaN, Infinity]` at `time = 0` → `null` (or `0` for `FirstIndex`, NOT `1`)
5. `[0, -0]` with `key = sample` → `0` (first tie across signed zero)

**Falsifier for Q1:**
- Against current `argmin_loop`: `times = [1.0, f64::NAN], time = 1.0` returns `1` (loop returns `0`); or `let a = 1.0;` with `key = (sample - a).abs()` silently computes `0.0` for all elements.
- Against putting `project: Option<String>` in `Body::ArgMin`: emitting `Follow.at` (`self.xs.get(best).copied()`) through the TS or Python emitter fails to produce valid target syntax without a language-specific expression translator.

---

### 2. Representing tie / empty / order so `Camera.at` and `Follow.at` are the same law

**No — `Tie::First/Last`, `Empty::Default(String)/None`, `Order::Ord/Partial` is NOT enough.** It has two concrete holes:

1. **`Order::Ord | Partial` is underspecified for IEEE-754.**
   - **No constant `partial_cmp.unwrap_or(C)` works:**
     - `C = Greater` fails `[1.0, NaN]` (returns `1`, `NaN` wins).
     - `C = Less` or `Equal` fails `[NaN, 1.0]` (returns `0`, `NaN` wins).
     - `partial_cmp` erases *which* operand was `NaN`, so every `unwrap_or(const)` is unsound.
   - **`f64::total_cmp` does NOT match `<`:**
     - Fails `[+0.0, -0.0]` with `key = x` (`(+0.0).total_cmp(&-0.0) == Greater` → picks `1`, breaking `Tie::First`).
     - Fails `[-f64::NAN, 1.0]` with `key = x` (`(-NaN).total_cmp(&1.0) == Less` → `-NaN` wins).
     - Fails `[+f64::NAN, f64::INFINITY]` (`total_cmp` picks `1`; the `distance = f64::INFINITY` loop returns `0`).
   - **Even `!d.is_nan()` (NaN-excluded) does NOT match `Camera.at`/`Follow.at`:**
     - Both loops seed `let mut distance = f64::INFINITY;` and guard `if d < distance`. Because `f64::INFINITY < f64::INFINITY` is `false`, a key that is `+∞` (including overflow: `times = [NaN, 1e308], time = -1e308`) **never updates `best`**, so the loop returns `0` whereas `!d.is_nan()` returns `1`.
   - **Smallest general representation:**
     ```rust
     pub enum KeyOrder {
         Total,                    // T: Ord (4.19 sort_then_first)
         Partial(KeyDomain),       // IEEE-754 `<` restricted to admitted keys
     }
     pub enum KeyDomain {
         NotNan,                   // !k.is_nan()
         BelowPosInf,              // k < +∞ (exact law of `distance = f64::INFINITY; if d < distance`)
         Finite,                   // k.is_finite()
     }
     ```
     Once `KeyDomain` filters the stream, surviving keys are **proved non-NaN**, so IEEE `partial_cmp` is total on them and `-0.0 == +0.0` respects `Tie::First` / `Tie::Last`.

2. **`Empty::Default(String) | None` conflates empty-collection return with no-candidate fallback.**
   - In `Camera.at`, empty returns `0i32`, while non-empty `[NaN]` returns `self.offsets[0]` (e.g., `42`).
   - In `Follow.at`, empty returns `None`, while non-empty `[NaN]` returns `self.xs.get(0).copied()` (e.g., `Some(9.5)`).
   - Once the empty guard and parallel lookup stay outside `Body::ArgMin`, **both `Camera.at` and `Follow.at` are the exact same `Body::ArgMin` row** (`Target::Index`, `Tie::First`, `KeyOrder::Partial(BelowPosInf)`, `NoWinner::FirstIndex`) — zero per-site table.

**Exact NaN/tie proof obligations (must be checked, not hardcoded `Proved`):**
1. `domain_preserved`: key domain in the realization matches the loop's sentinel (`d < f64::INFINITY` for `distance = f64::INFINITY`; `Total` only when type is `Ord` or finite/non-NaN is proved).
2. `tie_preserved`: `<` → `Tie::First` (`min_by` keeps `acc` on `Equal`; note Rust's `max_by` does `Tie::Last`!); `<=` → `Tie::Last` (must not use plain `min_by`).
3. `single_key_eval` (or `pure_key`): key computed once per element (`.map(|(i, x)| (i, key(x)))`) and does not read/mutate `best` or `distance`.
4. `sentinel_dead`: `distance` is unread after the loop, `best` is unmutated after the loop (or retains `mut`), and no `break`/`return`/comment is erased.
5. `no_capture`: emitted closure binders are fresh relative to free identifiers of `key`.

**Falsifier for Q2:**
`times = [f64::NAN, 1e308]`, `offsets = [42, 7]`, `time = -1e308`:
- `Camera::at` returns `42` (`d(0) = NaN`, `d(1) = +∞`, neither `< +∞`, `best` stays `0`, `offsets[0] = 42`).
- Any representation collapsing `Order::Partial` to `!d.is_nan()` or `total_cmp` returns `7`; any representation collapsing non-empty no-candidate into `Empty::Default("0")` returns `0`.

---

### 3. Equal-profile normalization under A4/A5, and what a finite grid cannot see

**Is an equal-profile normalization admissible under A4/A5?**
- **Yes under A4, no under A5** — [proposal-gratification-v2.md §14.8](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/proposal-gratification-v2.md#L780-L786) explicitly splits the admission predicate on one shared row: A4 (`Witness::Equivalence`) admits equal-profile canonicalization; A5 (`Witness::Refinement`) requires strict Pareto (or a goal-licensed tradeoff).
- **Two real bugs in how [`refine.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L126-L153) currently implements that split:**
  1. **[`accepted_normalization`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs#L130-L142) is symmetric and violates C4.5 termination ([proposal-gratification-v2.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/proposal-gratification-v2.md#L209-L211)).** Because it only checks `after <= before` on `ResourceProfile`, `ImperativeArgMin -> SingleScanArgMin` AND `SingleScanArgMin -> ImperativeArgMin` BOTH pass `accepted_normalization()`. An A4 normalization MUST require a **strict well-founded orientation** (`canonical_rank(after) < canonical_rank(before)`, e.g. imperative loop → canonical IR realization) *in addition to* `after <= before` on the profile and proved obligations.
  2. **The current `argmin_loop` is NOT actually equal-profile.** `Cost::Linear` hides that `min_by` evaluates `key` `2(n-1)` times vs `n` times in the loop. Computing `(i, key(x))` once in `.map(...)` fixes both the 2× work regression and the purity/capture bugs. (And in `refine.rs`, `Refinement` should carry the A5 witness sum `Equivalence | Refinement` instead of two unguarded boolean methods on the same struct.)

**Falsifiers for a wrong `min_by` that a finite grid cannot see:**
1. **`Ord` contract violation in `Iterator::min_by` (non-antisymmetry / non-transitivity):** `partial_cmp.unwrap_or(Greater)` gives `cmp(1.0, NaN) == Greater` AND `cmp(NaN, 1.0) == Greater` and `1.0 > NaN > 2.0` while `1.0 < 2.0`. Even for a comparator that happens to pass a left-to-right fold on a finite grid, violating `Iterator::min_by`'s total-order precondition is UB-adjacent logic error (any valid stdlib tree-reduction or debug-assertion check may pick an arbitrary element or panic). Only proving totality on the filtered domain (`!is_nan`) discharges it.
2. **Evaluation count & side effects (`n` vs `2(n-1)`):** Any pure-value input/output grid returns the exact same `usize` whether `key` ran `n` times or `2(n-1)` times. An instrumented/counting key (`Cell<usize>` increment) immediately falsifies comparator-embedded `key` calls.
3. **Binder capture in the caller's lexical scope:** Testing `Camera.at` (whose parameter is `time`) on any grid of `f64` values passes 100%, while any call site with a free variable named `a` or `b` silently computes `(a - a).abs() == 0.0`.
4. **Post-loop liveness of `distance` / mutability of `best`:** A grid testing the loop in isolation cannot see that `argmin_loop` deleted a `distance` binding still read after the loop or dropped `mut` on `best`.
5. **Grid-blind float regimes:** Overflow-to-`+∞` (`[NaN, 1e308]` at `time = -1e308`), signed-zero ties (`[+0.0, -0.0]`), and non-zero parallel payload on all-`NaN` (`times = [NaN], offsets = [42]`) all pass a naive finite grid unless deliberately constructed — which is why [§14.8](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/proposal-gratification-v2.md#L801-L803) treats the grid as a falsifier, never a proof.

---

### Recommended smallest next move

1. **Revert/mark `argmin_loop` as a recorded loser** (do not ship the broken `partial_cmp.unwrap_or(Greater)` rewrite).
2. **Add `Body::ArgMin { transform, key, target, tie, order: KeyOrder, no_winner }`** in [`synth_body.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs) (no `project` string), wire `Body::key()` over it, and unify 4.19 (`Target::Element, KeyOrder::Total, NoWinner::Partial`) and 4.23 (`Target::Index, KeyOrder::Partial(BelowPosInf), NoWinner::FirstIndex`) under that one canonical op.
3. **Fix [`refine.rs`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs):** split `Witness::Equivalence` (A4: `after <= before` AND strict `canonical_rank(after) < canonical_rank(before)`) from `Witness::Refinement` (A5: strict Pareto), and derive obligations from checked AST/loop facts rather than hardcoding `Proved`.
4. **Emit single-eval domain-filtered Rust + TS + Python** from `Body::ArgMin`, gated by the five-vector adversarial test above plus a key-evaluation-count test and a binder-shadowing (`a`/`b`) test.
neon-exit=0
