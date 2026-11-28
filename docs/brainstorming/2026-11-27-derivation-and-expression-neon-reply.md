## False premises (verified against the live workspace)

1. **None of the three example laws in Question 1 moves `derived` above 0 on the production workspace.**
   - **Tail forwarding (`let y = E; y` → `E`):** Scanning all 3,804 non-test functions in `crates/` finds **0** functions of this shape.
   - **Loop → iterator (`for x in xs { sum += x; } sum` → `xs.iter().copied().sum()`):** Already implemented in [spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L168-L195) (`fold_spec`) and [spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L2126-L2165), and already measured at `derived = 0` because production code has no plain integer-slice sum loop.
   - **Single-use binding inlining (`let y = E; F(y)` → `F(E)`):** Of 100 single-semicolon `let`+tail functions in `crates/`, only **16** are non-`mut`, unannotated (`no : Type`), single-use, closure-free, and `?`-free—and **0 of those 16** can compile standalone or evaluate in [code_eval.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_eval.rs) (every one calls free functions or uses external types such as `Duration`, `Path`, `GroundAtom`, `TcpListener`, `SystemTime`, `parse_atom_at`, `admit`). The 1-parameter `&str` single-use bindings (`asks_manner`, `asks_how_to`, `code_intro`, `wants_json`, `speculative`, etc.) all capture the bound variable **inside a closure** (`.iter().any(|cue| lower.contains(cue))`), where inlining changes allocation/evaluation behavior and `.any()`/`to_ascii_lowercase()` are outside `code_eval`.

2. **`normalize_prose` does not preserve quoted expressions intact—it lowercases inside backticks.**
   In [spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L391-L396):
   ```rust
   if quoted {
       out.extend(ch.to_lowercase());
       continue;
   }
   ```
   `text.replace('_', "-")` survived only because it has no uppercase characters. Any quoted string literal, variant, or constant with uppercase (`"HTML5"`, `Self::Null`, `PAGE_MARKER`) is silently corrupted—a latent `wrong` generator for both `eval` and any literal-preserving derivation.

3. **The sample grid in [round_trip.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/tests/round_trip.rs#L79-L120) is vacuous for lookup/branching functions and excludes unsigned/non-`i64` integer parameters.**
   - `samples_for("&str")` is hardcoded to `["", "a", "abc", "  x ", "hello world"]`. For a string dispatch table like `kind_rank` (`"definition" | "passage" | "mention" | "measurement" | "witness"`), **all 5 samples hit only `_`**. A broken synthesis emitting the constant default `5` would agree on all 5 samples and be counted `exact` (`derived`) instead of `wrong`.
   - `samples_for` returns `None` for `u8`/`u32`/`usize`, sending `kind_name(kind: u32) -> &'static str` to `compiled` rather than `derived`.
   - Also note: `eval`’s `idempotent` short-circuit ([round_trip.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/tests/round_trip.rs#L284-L288)) bypasses both `evaluate_with` and `compiles` (so `error::from` passes as `idempotent` despite referencing `EngineError`/`Self`), and today’s live run reports `refused_explain=3013` (other counts identical: `exact=8 idempotent=8 compiled=5 refused_spec=185 refused_synth=491 wrong=0`).

4. **Bonus diagnostic:** Every `match` body explained by [code_prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_prose.rs#L397-L404) (`returns `V` when `x` is `K`; ...; otherwise `D``) currently **misparses** in `project_prose` as a bogus `predicate` effect (`subject = "when"`, `relation = "is"`) because `noun_before` rejects backticked tokens and `predicate_frame` falls back to `"when"`. That is why those ~86 `match` rows sit in `refused_synth=491` (`"a predicate is a claim, not a program"`) rather than `refused_spec=185`.

---

## 1. One derivation law that produces a *different* equivalent body

**Chosen law: Total Literal Dispatch Table (`match` over ground literals ↔ early-return equality chain).**

`code_prose::explain_function` already maps both `match x { k1 => v1, ..., _ => d }` and `if x == k1 { return v1; } ... d` to the same observed prose form (`returns `v_i` when `x` is `k_i`; ...; otherwise `d``). One implicate form—a finite, disjoint, total map from primitive ground literals to ground literals—projects to two distinct explicate Rust forms.

### (a) Effects added to `Spec` and synthesis performed

- **Effects added to `Spec`:** Two `Effect` kinds carrying the observed clause `Span`:
  - Per arm `k_i => v_i` (in source order):
    `Effect { kind: "case", subject: key_literal_i, relation: scrutinee_param, object: value_literal_i, span }`
  - For the mandatory default `_ => d`:
    `Effect { kind: "default", subject: scrutinee_param, relation: "otherwise", object: default_literal, span }`
  - Placing `key_literal_i` in `subject` gives each arm a unique `(kind, subject)` key so `Spec::compare` ([spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L1272-L1310)) reports exact per-key `Violates("case \"passage\": 1 vs 2")` rather than colliding on the scrutinee name.
- **`project_prose`:** Parse raw (case-preserved) backticked clauses of the shape `` `<name>` returns `<v_1>` when `<scrut>` is `<k_1>`; ...; otherwise `<d>`. `` (and also `` when `<scrut> == <k_i>` `` so both `match` and guard chains share one `Spec`) **before** `return_conditional` and `predicate_frame`. Enforce:
  - `scrut` is a single `slot_name`;
  - every `k_i` is a ground literal of one primitive kind (`&str`, integer, `char`, or `bool`), with no duplicate keys (`k_i != k_j`);
  - every `v_i` and `d` is a ground literal of one primitive kind (`&'static str`, integer, `char`, or `bool`);
  - at least one `case` arm plus one `default` arm.
- **`synth_with`:** Requires a declared 1-parameter signature whose parameter name matches `scrut` (or binds positionally on `update`), whose parameter type matches the key literal kind (`&str`, `u8`/`u16`/`u32`/`u64`/`usize`/`i8`/`i16`/`i32`/`i64`/`isize`, `char`, `bool`), and whose return type matches the value literal kind (`&'static str`, integer primitive, `char`, `bool`).
  Synthesizes an **early-return guard chain** (different AST from `match`):
  ```rust
  if kind == "definition" { return 0; }
  if kind == "passage" { return 1; }
  if kind == "mention" { return 2; }
  if kind == "measurement" { return 3; }
  if kind == "witness" { return 4; }
  5
  ```
  `code_eval.rs` already evaluates both `match` ([code_eval.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_eval.rs#L1183-L1206)) and `if ... { return ...; } ... tail` ([code_eval.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_eval.rs#L1042-L1060)), and `render_prose` inverts `case`+`default` back to the same observed prose sentence (`Verdict::Satisfies`).
  *(Prerequisite fix: stop lowercasing inside backticks in `normalize_prose`, or parse `case` from raw `text` as `fold_spec`/`bind_return` already do.)*

### (b) Proof obligation: what is proved vs. not proved

- **Proved (algebraic + compiler + complete partition witness):**
  1. **Domain-wide extensional equivalence on the admitted fragment:** Because `scrut` is a single immutable `Copy` primitive or `&str` parameter, keys `k_1..k_n` are pairwise distinct primitive literals, values `v_1..v_n, d` are pure ground literals, and `default` covers the complement, the `match` and the `if ==` chain are extensionally equal on every input of the parameter’s domain (the equivalence classes are exactly `{k_1}, ..., {k_n}, Domain \ {k_1..k_n}`).
  2. **Witness grid (must be arm-derived, not hardcoded):** `round_trip.rs` must evaluate both bodies on **every arm key `k_i` plus one fresh miss sentinel `k_miss ∉ {k_1..k_n}`** (supporting `&str`, `char`, `bool`, and signed/unsigned integer primitives). This checks every branch and the default, turning the evaluator grid into a complete partition cover rather than a spot check.
  3. **Type & overflow soundness:** Verified by `cargo check` in an isolated crate (e.g., catches `256` in a `-> u8` return or key/param type mismatch).
- **Not proved (explicit boundaries):**
  1. **User-defined `PartialEq` purity or structural-match equivalence:** Not proved for arbitrary types; enforced by refusing all non-primitive parameter types.
  2. **Purity, panic-freedom, or evaluation-order equivalence of non-literal scrutinees or arm expressions:** Not proved; enforced by refusing non-identifier scrutinees and non-literal arms.
  3. **Codegen/performance equivalence:** `match` (jump table / decision tree) and an `if ==` chain are extensionally equal values, not guaranteed identical assembly.

### (c) Cases it must refuse, and why

| Refused case | Example in workspace | Why |
|---|---|---|
| Non-identifier scrutinee | `ask.rs::reason_code` (`match self.outcome()`), `rewrite.rs::list_target` | Lowering to `if expr == k1 ... if expr == k2 ...` re-evaluates `expr` per arm—unsound for side effects, allocations, or `&mut`. |
| Non-literal / binding / guarded patterns | `Self::Bwrap`, `Some(x)`, `1..=5`, `pat if cond` | Needs outer type definitions (not standalone), cannot lower bindings to `==`, or introduces order-dependent guard evaluation. |
| Non-literal arm values | `consistency.rs::scale` (`Some(1_000)`), `canonical_property` (`"review".to_string()`), calls | Leaves pure ground-literal fragment; introduces allocation, panic, or external-type obligations not proved here. |
| Missing wildcard default (`_`) | Exhaustive enum/bool matches without `otherwise` | `if` chain requires a total fallback tail; non-exhaustive literal match fails Rust type-checking. |
| Duplicate keys (`k_i == k_j`) | `"a" => 1, "a" => 2` | Breaks key uniqueness in `Spec::compare` and makes arm ordering load-bearing. |
| Float types (`f32`/`f64`) or non-primitive / owned non-`Copy` types | `f64` scrutinee | `NaN != NaN` breaks `match`/`==` equivalence; non-primitive `PartialEq` is not proved pure. |
| Mixed literal kinds or uppercase corruption | `"a" => 1, "b" => "x"` | Type-unsound; must refuse before synthesis. |

### (d) Row movement and 1-day pass/fail gate

- **Workspace counts moved:**
  - From `refused_synth=491`: **3 real standalone 1-parameter functions** move directly to **`derived=3`**:
    1. [multidoc.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/query/multidoc.rs) `kind_rank(kind: &str) -> u8` (6 arms)
    2. [p1_model_gate.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/tests/p1_model_gate.rs#L129-L153) `claim_term(value: &str) -> &'static str` (21 arms)
    3. [client.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/plugin-lsp/src/client.rs#L51-L75) `kind_name(kind: u32) -> &'static str` (21 arms)
    *(A 4th pure literal match, `ask.rs::reason_code`, matches `self.outcome()` and stays **refused**.)*
  - `refused_spec=185`: **0 moved** (the `match` rows are currently misparsed into `predicate` and land in `refused_synth`; fixing `predicate_frame` so unmatched `match` explanations refuse at `project_prose` will also clean up ~83 non-literal `match` rows from `refused_synth` to `refused_spec`, which is honest accounting, not a regression).
- **1-day pass/fail bar** (under `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and `cargo test -p rheo-reason --test round_trip -- --nocapture`):
  - **Pass:** `derived >= 3` (`exact`: `8 → 11`, `idempotent == 8`, `wrong == 0`), every derived function passes both the arm-derived witness grid in `code_eval` and `cargo check` in an isolated crate, and `render_prose` → `project_prose` returns `Verdict::Satisfies`.
  - **Falsifiers (any one fails the move):**
    1. `derived == 0` or `wrong > 0` or any isolated `cargo check` failure.
    2. **Dropped-arm mutant test:** Mutating a synthesized `kind_rank` body to drop one arm (`"passage" => 1`) **must** fail with `wrong >= 1` (proves the arm-derived grid is non-vacuous).
    3. **Case-preservation test:** A fixture with `"HTML5" => "Markup"` **must** evaluate equal and compile (proves `normalize_prose` no longer corrupts quoted case).
    4. **Refusal suite:** `reason_code` (`self.outcome()`), duplicate key, missing `_`, non-literal arm (`Some(1)`), and `f64` key all return `Err` (`refused`).

---

## 2. Expression representation: Closed term algebra in `Spec` vs. refusal outside literals

**Decision: (a) A minimal, bounded, language-neutral closed term algebra (`SpannedTerm`) in `Spec`—replacing opaque string `eval` and unchecked string payloads—strictly gated by a single deciding experiment that reverts to (b) if it fails.**

**Why not keep today’s opaque `eval` string:** Opaque `eval` (`subject: "text.replace"`, `object: "'_', \"-\""`) is the worst of both worlds: it leaks raw Rust syntax into `Spec` (violating Rule 13), relies on an unsound `!chars().any(is_alphabetic)` heuristic (refusing pure literal `text.replace("a", "b")`), suffers from `normalize_prose` case corruption, and yields **0 `derived` rows**. Meanwhile, strict **(b) refusal outside literals** contradicts four mechanisms already shipped in `spec.rs` (`compute`, `map`, `filter`, `return_conditional`), which already encode expressions as ad-hoc strings (e.g., `map.object` checked only by `ch.is_ascii_alphanumeric() || " +-*/()".contains(ch)`).

### Minimal closed term grammar (terms, not Rust)

The Datalog core (`.rhl` / `Knowledge`) stays **100% function-free** (Rule 6). `SpannedTerm` lives strictly in the `Spec` IR (parallel to type terms in `contract.rs`), with a hard depth bound (`MAX_TERM_DEPTH = 4`) and fixed arity per operator:

```rust
pub enum Lit {
    Int(i64),
    Bool(bool),
    Char(char),
    Str(String),
}

/// Closed, pure, language-neutral operator table.
/// No free functions, no closures, no I/O, no mutation, no trait dispatch.
pub enum Op {
    // Arithmetic / comparison / boolean (unifies compute, guard, filter, map)
    Add, Sub, Mul, Div,
    Lt, Gt, Eq, Ne,
    Not, And, Or,
    // Closed pure string/sequence primitives (all already in code_eval.rs)
    Trim, ToLower, Replace, Split, SplitWhitespace, Join,
    Len, IsEmpty, StartsWith, EndsWith, Contains, TrimMatches, ToString,
}

pub struct SpannedTerm {
    pub term: Term,
    pub span: Span,
}

pub enum Term {
    Lit(Lit),
    Var(String),                            // lowercase snake_case slot only
    App { op: Op, args: Vec<SpannedTerm> }, // exact arity per Op; depth <= 4
}
```

- **How spans/provenance attach:** Every `Term` node is wrapped in `SpannedTerm { term, span }`, inheriting the `Observed` clause `Span` from `project_prose` (or byte/line span from the source adapter). Any derived rewrite (e.g., lowering a `case` table or inverting a negated guard) preserves the originating `Span` and marks the resulting body `derived` (`Inferred`), never dropping provenance (Rule 8).
- **How `project_prose` stays a closed lexicon (not a Rust parser):**
  - `project_prose` never parses general Rust syntax.
  - Plain prose uses the existing closed English lexicon (`"plus"` → `Op::Add`, `"is below"` → `Op::Lt`, etc.).
  - A backticked span `` `...` `` is dispatched to a tiny, closed **Rust surface-term adapter** (`parse_rust_term(raw, span) -> Result<SpannedTerm, String>`) that recognizes **only**: literals, `slot_name` variables, the 11 unary/binary operators, and chained `.method(lit_or_var, ...)` calls whose method name is in the closed `Op` table with matching arity (skipping only `.collect::<Vec<_>>()` when directly feeding `.join(...)` as the declared whitespace-collapse idiom, or refusing turbofish entirely).
  - Anything outside this closed table—free calls (`self::number`, `file_name`), paths (`::`), closures (`|ch| ...`), `?`, `&`/`&mut`, indexing, blocks `{...}`, unknown methods, depth > 4—**refuses by name**.
- **How `synth` emits code from `Term`:**
  - Pure structural recursion `emit_rust(&SpannedTerm, &Sig) -> Result<String, String>` inside the Rust adapter, checking parameter/return compatibility against the declared signature before emitting.
  - Because `Op` is language-neutral, `Op::Replace(s, a, b)` emits `{s}.replace({a}, {b})` in Rust and `strings.ReplaceAll({s}, {a}, {b})` in Go without changing `Spec` (Rule 13).
  - Replacing opaque `eval` with `return(SpannedTerm)` and unifying `guard`/`compute`/`map`/`filter` onto `SpannedTerm` removes three ad-hoc string validators at once.

### Fallback cost of (b) Refusal outside literals (if the experiment fails)

If the experiment below fails, delete opaque `eval` and keep `Spec` strictly at ground literals plus flat declared schemas (`case`, `fold`, `reduce`, `filter`, `compute`):
- **Measured cost on today’s workspace funnel:** `idempotent` drops `8 → 3` (or `0` non-test-string rows, losing the 5 `eval` rows: `error::from`, `spec::compound`, `spec::positives`, `spec::doubled`, `verbnet::clean`), `compiled` drops `5 → 0`, and **`derived` loses 0 rows** (Question 1’s `case` law needs only ground literals).

### The deciding experiment (pass/fail bar and gate)

Run under `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and `cargo test -p rheo-reason --test round_trip -- --nocapture`, measuring the workspace funnel **after** replacing opaque `eval` with `SpannedTerm` (with `normalize_prose` preserving case inside backticks):

- **Pass criteria (keep closed `Term`):**
  1. `wrong == 0` across the entire workspace funnel and all existing suites.
  2. **Coverage rise:** `exact` rises from **8 → ≥ 14** (unlocking pure closed-table string pipelines already in `crates/` such as `escape_rust`, `graph::escape`, `reader_cert::escape`, `normalized`, `collapse_whitespace`, `multidoc::flat`, `normalize_term`, plus alphabetic-argument `replace("a", "b")` that `eval` wrongly refused), with `eval` deleted.
  3. **Non-literal derivation (`derived >= 1` beyond Question 1’s literal `case` law):** Extending `return_conditional` to accept a boolean `SpannedTerm` guard and literal string branches derives an early-return body for [spec.rs::copula](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L1263-L1269) (`if subject.ends_with('s') && !subject.ends_with("ss") { return "are"; } "is"`), evaluated equal on `["tests", "class", "cat", ""]` and passing `cargo check`.
  4. **Language-neutrality witness:** One unit test lowers the same `SpannedTerm` (`Op::Replace`, `Op::And`/`Op::Not`/`Op::EndsWith`) to both Rust and Go syntax with 0 changes to `Spec`.
  5. **Complexity cap:** The Rust surface-term adapter stays closed and small (≤ 180 LOC, zero general Rust AST constructs: no closures, paths, `?`, `&`, or blocks).
- **Fail / falsifier (revert to (b) strict refusal):**
  - `wrong > 0`, **or** `exact < 14`, **or** `copula` fails to evaluate/compile as `derived`, **or** adapter parsing has to admit closures/`&`/free calls to clear the bar. On failure, delete both `Term` and opaque `eval`, record the loser in `experiments/compaction/`, and hold the literal-only boundary of **(b)**.
