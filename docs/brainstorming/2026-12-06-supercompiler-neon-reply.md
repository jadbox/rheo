### 1. Candidate Generation and `CoreIR` Writer

#### False assumption to remove first
Remove the assumption that a rewrite can be **recognized by line-window text scanners, proved on a cached toy fixture, and applied by string splicing** (`histogram_at` in [optimize.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/optimize.rs#L3898-L3960), `next.replace` in [optimize.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/optimize.rs#L2489-L2491), and `OnceLock` fixture proofs like `prove_map_count` in [optimize.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/optimize.rs#L2681-L2727)). That bypasses `CoreIR`: `Body::Sequence` quotes statements into opaque strings ([core_ir.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/core_ir.rs#L991-L1011)), `Branch`/`Loop` are opaque leaves in `EGraph` ([egraph.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/egraph.rs#L242-L245)), axioms are hardcoded methods/proof arms ([egraph.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/egraph.rs#L127-L138), [L345-L623](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/egraph.rs#L345-L623)), and [spec_rust.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-rust/src/spec_rust.rs#L1-L5) emits from `Body`, not `CoreIR`.

#### Engine vs. adapter boundary
- **Engine (`rheo-reason`, mechanism — zero syntax, zero processes):**
  - Owns `CoreIR` (8 primitives; add an explicit `App("opaque", [Lit(span_id)])` convention for untouched statements inside `Seq`, never a 9th primitive).
  - Replaces `apply_*` methods with a **data table** of `RewriteRule { name, lhs: Pattern, rhs: Pattern, obligations: Vec<PredKey> }` and one generic `Step::Rule { name, subst, obligation_roots }` in `EGraph::verify`.
  - Discharges obligations in `Knowledge` (Datalog); on `Unknown`, calls `abduce_unknown` ([abduction.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/abduction.rs#L237-L250)) to emit `Action::Lookup` / `Action::Probe` rather than guessing.
  - Runs saturation + `table::optimize` (`Branch` cascades) + `math_site` (exact guards) + `generalize_with` (LGG across sibling arms/bodies), then extracts the Pareto-minimal `CoreIR` with $\Delta R_{\text{dist}} \ge 0$ and a replayable proof.
- **Adapter (`rheo-rust`, `rheo-ts`, `rheo-py`, syntax only):**
  - **Reader:** tree-sitter AST → `CoreIR` with statement-level granularity inside `Seq` (unknown statements become `opaque(span_id)` passthroughs, so surrounding code is preserved without making the whole body opaque) + site facts (reads/writes, mutability, purity, key types, escapes) emitted as spanned Datalog facts.
  - **Writer (`emit_core(term, spans) -> Result<String, EmitError>`):** 8 structural arms (one per `CoreIR` primitive; `opaque(span_id)` copies its source span verbatim) plus a **flat op-spelling table** for `App(op, args)` / `Fold(step)` (`"argmin"`, `"fused"`, `"index_by"`, `"probe_join"`, `"histogram"`). Adding a law that composes existing ops requires **zero writer code**; adding a new op adds one table row per adapter. Unmapped ops refuse by name.
  - **Re-read gate:** immediately re-lower the emitted body through the same adapter and demand `lower(emitted).key() == extracted.key()`.

#### First slice (buildable and measurable in days)
Migrate **`sort_then_first` + `banana_split` (count/sum fusion)** inside real `Seq` bodies:
1. Make `Branch`/`Loop` structural in `EGraph` and convert `apply_argmin`, `apply_identity_map`, `apply_count_map`, and `apply_banana_split` into declarative `RewriteRule` rows with one generic `verify`.
2. Add `emit_core` in `rheo-rust` (and one `argmin`/`fused` row in `rheo-ts` to prove adapter thinness) supporting `Seq`, `Let`, `Fold`, `App`, and `opaque(span_id)` passthrough.
3. Delete the string-splicing paths in `sort_then_first_with`, `rewrite_sums`, and `two_pass_counts`, routing them through `ast_lower -> Datalog obligations -> saturate -> extract -> emit_core -> re-read`.
4. **Falsifier:** a rewrite emits code that fails `lower(emitted).key() == extracted.key()`, mutates an untouched sibling statement in `Seq`, or requires adding an `if rule_name == ...` branch in the writer.

---

### 2. Behavioral Identity and the North Star

#### Strongest practical falsifier on a real site
Today’s `oracle.rs` tests a hardcoded `&[Item]` toy, `core_ast.rs` hardcodes `total_key_eq: true` ([core_ast.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-rust/src/core_ast.rs#L175)), and `r == c` in [rheo-rust/src/oracle.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-rust/src/oracle.rs#L61) misses `NaN`, `-0.0/+0.0`, panics, and allocations. Replace that with a **4-layer site-compiled falsifier**:
1. **Unassumed obligations:** Every obligation (`total_key_eq`, `pure_key`, `no_aliasing_mutation`, `order_unobserved`) must be proved from AST/type/Datalog facts (never hardcoded `true`); float reassociation without `order_preserved` refuses.
2. **Site-compiled differential harness:** Compile the *actual* before/after functions against the crate's real types and run:
   - *Adversarial boundary basis:* empty, len 1, all-equal keys (tie stability), sorted/reverse/sawtooth, integer `MIN`/`MAX`/`0`, float `NaN`/`±0.0`/`±inf`/subnormals/`1e16 + 0.1 - 1e16`, hash-collision/duplicate keys.
   - *Seeded SplitMix64 property sweep:* 1,000 deterministic inputs up to medium $N$, plus one $N=10{,}000$ resource/equivalence run.
   - *Bit & effect parity:* compare floats by `.to_bits()`, wrap in `catch_unwind` for panic parity, compare `&mut` out-params, and wrap `GlobalAlloc` in the harness to verify the allocation delta matches `ResourceProfile.allocs`.
3. **Site-scoped mutation kill:** Apply systematic mutants to the *emitted* body (tie `<`↔`<=`, off-by-one, dropped residual, `insert`↔`or_insert` for first-match joins); every mutant must be killed by the differential harness.
4. **Real naming test + revert kill:** Run the repository's own naming test (`cargo test <name>`) and verify it passes on the rewrite and fails on a seeded mutant of the rewritten body.

#### Scoping `Live` so it is not a slogan
Stop allowing `Evidence::Obligations` ([cegis.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/cegis.rs#L134-L152)) to return `Verdict::Live`. Split `Live` into two explicit scopes:
- `Live::ProvedExact { theory, proof_steps, domain }` — only for decidable/total proofs (`Table` exhaustive enumeration, `Math` exact rational implication, verified `EGraph` proof with compiler/Datalog-discharged obligations).
- `Live::BoundedDifferential { proof_steps, obligations, cases, seed, domain_bounds, bit_exact_floats, panic_parity, mutants_killed, mutants_total, naming_test }` — requires `mutants_killed == mutants_total > 0` and green `naming_test`; explicitly bounded to the declared generator, obligations, and domain.

#### North star, certificate, and prose claim
A **25–50% line reduction is the wrong north star**: canonical crates have ~0% redundant operations (`0197-dream-ladder.md`), and real algorithmic wins (`mean_iou`, hash joins) often *increase* line count to gain 6.6× or $O(n^2)\!\to\!O(n)$. The honest north star is **algorithmic resource reduction ($\Delta\text{ResourceProfile}$ measured at $N=10{,}000$) + distinction-core reduction ($\Delta R_{\text{dist}} \ge 0$, including generated-code dedup), with bit-identical behavior**.

- **Certificate must record:** `(file, fn, span_hash_before/after)`, `CoreIR` proof steps + provenance of every discharged obligation, exact `Live` scope (`cases`, `seed`, `domain_bounds`, `bit_exact_floats`, `panic_parity`, `mutants_killed/total`, `naming_test`), re-read `check` equality, and predicted vs. measured $N=10{,}000$ resource delta (time/comparisons/allocs, machine, clean-checkout commit).
- **Prose claim must say:** *"Rewrote `<site>` via `<rule>` (`<before>` → `<after>`, measured `<X>×` / `<Y>` fewer allocs at $N=10{,}000$); bit-identical on `<K>` site-compiled differential cases (seed `<S>`, bounds `<B>`), `100%` (`<M>/<M>`) mutant kill, green `<naming_test>`, valid under `<obligations>`."*
- **Falsifier for the north star:** any `Live` verdict backed only by hardcoded flags or a toy fixture, any surviving mutant, any unmeasured resource claim, or any prose claim omitting its obligations or domain bounds.
