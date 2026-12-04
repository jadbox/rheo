# Tasks — rheo-llm

> **Keep this file under 1000 lines** (relaxed 2026-12-04 from 300). An index, not a ledger: the dream acceptance, one checklist per program item, the live contracts, and the defects with no program owner. A measurement narrative, an attempt or a loser goes to [`log.md`](./log.md); settled work goes to `docs/archive/tasks-YYYY-MM-DD.md` (this pass: [`2026-12-04`](./docs/archive/tasks-2026-12-04.md)).

**North star.** Generalized intelligence over Rust, code in general, and prose: a feature request becomes a checked program; a body becomes its contract in prose; a document's claims are judged as clauses with spans. Commander Data reasoning to the essential function — not a pattern matcher, not an LLM in the answer path.

**Motto.** One complex, two projections, one order, one ledger. Form, not magnitude. Observed never upgrades; inference is labelled; unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the package list, plus `cargo clippy --workspace --all-targets`, from a **clean checkout** ([AGENTS.md](./AGENTS.md) rule 14). Format by explicit `-p` list, never `cargo fmt --all`; run without `CARGO_TARGET_DIR`; symlink `training/lexicons`, `training/books` and `corpora/text` into the checkout and export `RHEO_LEXICONS`. The gate caps itself at 13 threads.

**Checkbox legend.** `[x]` means the item is **closed**, in one of three ways: a **landed change** (with its test and gate), a **measured boundary/refusal** (the finding is recorded; no feature shipped), or a **dropped/superseded** task. The status line splits the count so "checked" is never read as "shipped".

## Status (2026-12-04)

**Closed:** 27 = **5 landed** (D1, P0.4–P0.6, 12.5) + **19 measured boundaries** + **3 dropped**; **open:** 104.

"tree" is the shared working tree at the named gate; "clean" is a clean checkout.

| surface | figure | note |
| --- | --- | --- |
| Gate | **654, exit 0**, 280 binaries (24 heavy, 253 light) | clean `35391ec6`; 735.3s/96.3s |
| One order | **16 equal, 0 named gaps**; coverage **29/4284 (0.68%)** | C7.1 paired spec + the integer-literal key + the fold/reduce law + the plain count + the guarded count/sum + the mapped-sum quotient; the raw coverage is a diagnostic |
| Code reduction | **35 -> 11 lines (68.6%)** dense; **~6%** real `dzoglang2d` preview | C7.108/C7.113; the 68.6% is the authored fixture, not prevalence |
| Code core | **94.1%** `ops.rs`, **21 compositions** | C7.112; `reduce_forwarders` names its operations, not `sets reduced over &names` |
| Prose core | **18/2,533 (0.71%)** Undivided; term basis **52/535**, `derives_claims=false` | the book states no closure; the boundary is named |
| Prose condensation | **lossy 61.7%** Undivided (921,801 -> 353,241 chars) | C7.35; lossless witness stays `sound` |
| Reading | **4146/4146** workspace; four real trees **859/859 exact** | gate 455; a localized parse error no longer erases a file |
| Warnings | clippy **0** · build **0** | `--workspace --all-targets` |

## The dream (acceptance)

One order, two projections. Rheo is not a prose reasoner plus a code optimizer: a prose sentence and its code body are the same operation in one IR, and every law is a paired fixture. The super-compiler acceptance: a paired prose/code `Spec`, an operation-coverage denominator, a live-test witness, and a rendered prose compaction.

- [x] **D1 One order, two projections (the table).** The C7.1 paired table is **16 equal, 0 named gaps**; the last gaps are closed by the integer-literal key (C7.115), the `accumulator_sum` fold/reduce (C7.118), the plain count (C7.120), the guarded count/sum (C7.121), and the mapped-sum quotient (C7.122). A new law without a paired fixture is unproven.
- [x] **D6 One-order coverage.** The table proves the rows, not the corpus: raw coverage is **29/4284 (0.68%)**, but the census is accessors/helpers (`quote` 1258, `restate` 504), not operations. The `accumulator_sum` row closes the fold/reduce gap on a real `for` loop; **12 equal, 0 gaps**. The raw 0.68% remains a diagnostic; the operation-bearing witness is `tmpagent` **124/880 (14.09%)**. A coverage rise from a field read or a benchmark loop is a loser.
- [ ] **D7 The irreducible-basis measure.** The core is not the shortest text; it is the **irreducible basis** of the equivalence quotient and the derivation reduction: a 3-number tuple — **admitted coverage** `|D_admitted|/|D_eligible|`, **distinction core reduction** `R_dist = 1 - |B_irred|/|D_admitted|`, and **exact surface reduction** `R_surf = 1 - size(render(B_irred))/size(A)`, gated by `Pi(render(B_irred)) = Pi(A)`. Two denominators: **A canonical/expository** (target 0–15%; soundness) and **B unfolded/bloated** (real LLM-generated/CRUD/spec corpora with frozen tests; ≥25% first, >60% north star). A field accessor, an unparsed sentence, or a lossy condensation never counts in `R_dist`. Falsifier: a cut that raises either reduction by dropping an unparsed sentence, counting an accessor, or passing without a live test that kills the revert; or ≥5 real bloated corpora plateau below 25% once operation coverage exceeds 50%. See `docs/brainstorming/2026-12-04-intelligence-next-neon-plan.md`.
- [ ] **D2 A checked entailment core.** A closed factual corpus states its conclusions, so the deductive core can chain definitions at corpus scale. The Undivided **0.71%** is the measured boundary, not a target to paper over.
- [ ] **D3 A 25–50% code rewrite on a real product.** The authored dense fixture is **68.6%**; a real product's line-law preview is **~6%**. The criterion needs a redundant **feature** and a green suite (rheo itself is the current target).
- [ ] **D4 The code core names the operation.** `mechanism_summary` composes the operations a multi-step body calls (**94.1%** on `ops.rs`, 21 compositions). A loop variable is never the mechanism.
- [ ] **D5 Real-world usage.** A refusal carries `next`; a write verb is safe by default; `rheo doctor` checks the declared tools; a policy file and a latency guard exist.

## Priority 0 — the next measurable step

- [ ] **P0.1 A genuine feature-level cut in rheo itself.** The 25–50% criterion needs a redundant **feature** and a green suite. Survey (2026-12-04): **no genuinely redundant feature.** `rheo-riddle` is **3,436 lines** with no path consumer but an experiment with a falsifier (`experiments/riddles/README.md`, `--holdout`/`--paraphrases`); `rheo-catalog` is **340 lines** with no consumer but a stated foundation (decision 0167, three tests); `audit --dead-code` reports **0** in `rheo-serve`/`rheo-cli`. The only defensible cut was **P0.5** (96 lines; landed). The 25–50% criterion on rheo itself is therefore a **named refusal**: no redundant feature. Do not call a ~6% line-law preview the core. Gate: a named refusal cites the consumer/falsifier that keeps each crate.
- [ ] **P0.2 The 25–50% code criterion.** After P0.1, either a real product with a redundant feature measures **>=25%** by the line/operation count with its suite green, or the claim is a named refusal. Falsifier: a peephole is called the core, or a ~6% preview is called 25–50%. On rheo itself the measured answer is a **named refusal**: the workspace has no redundant feature; the only cut was P0.5 (96 lines; landed).
- [ ] **P0.3 The closed factual corpus.** **Moved to 10.115** (a measurement, when a real corpus is available). The Undivided **0.71%** boundary stays named; a synthetic corpus is not a natural one.
- [x] **P0.4 The one-order paired-fixture gate.** The C7.1 table is the proof: **11 equal, 0 named gaps**. A new law adds a row before it ships. Falsifier: a prose/code pair whose `Spec` differs is called equal. **Landed (2026-12-04):** `Body::clear_spelling` normalizes an integer literal added on the left of a bare name (`2 + sign` -> `sign + 2`) in the key only; a float, string, call, or longer expression is refused. `paired_spec` is **11 equal, 0 gaps**; `an_integer_literal_added_to_a_name_is_one_key` holds the positive and the float/call negatives; the emitted body keeps the source order (`round_trip` unchanged).
- [x] **P0.5 The `rheo-repair` binary is a duplicate of the `fix` route.** The 96-line `crates/rheo-repair/src/main.rs` is a narrower duplicate of the `fix` route (CompilerProvider only, `frozen: &[]`); its only reference is `experiments/repair/README.md`. Delete the binary, keep `fix`, update the experiment note, and run the `rheo-repair` tests plus the CLI `fix` tests. This is a **duplicate-operation cut (net -96 lines)**, not the 25–50% core. Falsifier: the bin has a capability `fix` lacks, or a test names it. **Landed (2026-12-04):** `crates/rheo-repair/src/main.rs` removed (net -96 lines); the CLI `fix` route keeps `frozen`, `max_depth: 6`, and the LSP/compiler provider. The covering gate `crates/rheo-repair/tests/one_fix_path.rs` is **red before** (`src/main.rs` exists) and green after; `cargo test -p rheo-repair` is 5+1 green, the CLI `fix` tests green; `experiments/repair/README.md` now uses `rheo ask "fix ..."`.
- [x] **P0.6 The JSON writer is one operation in `plugin-api`.** Three byte-identical copies: `personality-plugin/src/lib.rs:199` (`render`/`escape`/`normalize`), `world-plugin/src/lib.rs:245` (the same), and `rheo-probability/src/plugin.rs:156` (`render`/`escape`). All three depend on `plugin-api`, which owns `Json` but has no writer. Add `Json::render`/`escape` (+ the text `normalize`) there, delete the three copies, and add a one-definition test: **red before** (three copies), **green after** (one). Net ~**-97 lines**; the three plugins' JSON bytes are unchanged. Falsifier: a plugin still carries its own writer, or the cut changes a rendered byte. **Landed (2026-12-04):** `Json::render`/`escape` in `plugin-api`; `normalize_question` in `plugin-api::text`; the three `render`/`escape` copies and the two `normalize` copies are gone (3 render, 2 normalize before; 0 after). Source **net -80 lines** (74+/154-), the one-definition gate `one_json_writer_and_one_normalizer` is red before and green after, the plugin and CLI tests are green, clippy 0. The plugin JSON bytes are unchanged.
- [x] **P0.7 The one-order coverage law is the operation-bearing body, not the accessor.** Raw coverage is **29/4284 (0.68%)**, but the census is dominated by `quote` **1258** and `restate` **504** — mostly field accessors, predicates, and statement runs (`op_coverage --nonops`, 2026-12-04: `aliases.rs:len`, `is_empty`, `owner_name`, `has_block_brace`, `function_slice`). Counting them as operations would be a false claim and a linter metric. The next law is a **loop/accumulator body**: a `Sequence`/`Restate` whose loop or tail realizes a `Reduce`/`Fold`/`Transform`/`ArgMin` must be read as that operation. Measure the operation-bearing denominator and its recall; a coverage rise from an accessor is a loser. Falsifier: a `for` accumulator is counted as a non-operation, or a coverage rise comes from a field read. **Measured (2026-12-04):** `rheo-reason` accepted **1366**, operations **9 (0.65%)**, `loop` **317** (the `Sequence` loop distinction), `sequence` 426, `quote` 401, `restate` 146. The operation-bearing denominator is the **317 loop bodies**; the next law is a loop-to-`Reduce`/`Fold` reader, proven by a paired prose/code row. **Shape caveat (2026-12-04):** the 317 `loop` bodies are mostly infrastructure (`aliases.rs:from_aliases` map build, `block.rs:validate`, benchmark `run`/`snapshot`), not single-accumulator operations. The operation-bearing denominator needs a **loop-shape classifier** (accumulator vs builder vs side effect); `tmpagent` (**124/880, 14.09%**; 56 fold, 40 reduce) is the operation-bearing witness. The next law is a **single-accumulator loop -> `Reduce`/`Fold`**, proven on a real `tmpagent` loop and a paired prose/code row, not a count of `validate`/`run`. **Landed (2026-12-04):** the paired `accumulator_sum` row (a real `for`-loop sum) reads the code as `Fold { sum, 0 }` and the prose as `Reduce { Sum }`; `Body::clear_spelling` canonicalizes a plain sum/product/count fold (no `acc`, `tail`, or `prefix`) to the reduce in the **key only**; the emitted body keeps the loop. Table **12 equal, 0 gaps**; `a_plain_sum_fold_is_a_reduce_in_the_key` holds the positive, the tail/prefix negatives, and the count. The raw 0.68% stays a diagnostic. **Operation identity (2026-12-04):** a plain sum/product/count fold is `reduce`, not `fold` — the same operation beyond the key. `tmpagent` fold 56 + reduce 40 -> **reduce 96**, transform 18; a tailed/prefixed fold stays `fold`. Test `a_plain_sum_fold_is_the_reduce_operation`. **Count-loop gap (2026-12-04):** a real `for value in values { n += 1; }` prose reads `Reduce { Count }`; the code reads `Sequence { [Let, Store], tail: n }` (the loop is a quoted `Store`). The sum `+= value` is recognized; the count `+= 1` is not. The next law is a constant-increment loop -> `Fold { count, 0 }` -> `Reduce { Count }`, with the paired row as the oracle. **Neon ranking (2026-12-04):** (a) the **engine-level `Block`/`Sequence` accumulator-loop canonicalizer** ships first (domain-neutral, `Body::key()`/`operation()` only; emitted IR unchanged; the real `pending_count` fixture); (c) duplicate operation as an engine `Body::key()` quotient second; (d) prose definitional + conditional/contract chain third; (b) doc/contract last (`fracture.rs` is already fixed at 1.8, PR #2; rheo has 0 checked sections). The measure is D7. **Engine canonicalizer landed (2026-12-04):** `canonical_sequence_reduce` lifts a `Body::Sequence { Let(seed), Loop { body: Mutate | When }, tail: acc }` to `Body::Reduce` in `key()`/`operation()`; emitted IR unchanged. Tests: guarded count (`0usize`, `count += 1`) == `Reduce{Count,Filter}`, guarded sum (`*x`, `x > 0`) == `Reduce{Sum,Filter}`, and float/non-identity/multi-accumulator/prefix refused. The real `pending_count` paired row still reads a quoted `Store`; the adapter path is **P0.9**. **Plain count projection (2026-12-04):** `fold_spec` reads `for each `value` in `values`, adds `1` to `n`; returns `n`` as a **count** `Fold { count, 0 }` (the `adds 1` op; the count is not a mapped element); the paired `accumulator_count` row is green, table **13/0**. The guarded `pending_count` is still P0.9. **Guarded count/sum (2026-12-04):** `parse_clause` reads the guard; `fold_body` builds a filtered `Reduce` with the exact identity; the real `pending_count` and `positive_sum` rows are green, table **15/0**; a guarded mapped sum is refused by name. **Mapped-sum quotient (2026-12-04):** a bare mapped `LoopThen { sum/product, tail == seed, value != pattern }` is `Reduce { Sum/Product, Transform { map } }` in key/operation; the real `total_cents` row (`item.cents`) is green, table **16/0**. `tmpagent` operations **125 -> 127 (14.20% -> 14.43%)**, loop 83 -> 81. **R_dist/R_surf (2026-12-04):** `op_coverage` now reports the operation `Body::key` duplicate quotient: `tmpagent` **127 ops / 40 keys, R_dist 68.50%, R_surf 67.55%** (authored capability); `rheo-reason` **9 / 5, 44.44% / 15.98%** (real duplicate operations). **Typed quotient (2026-12-04):** the duplicate key is `(Body::key, declared return, enclosing owner)`: `tmpagent` **127/40, 68.50%/67.55%** (authored capability); `rheo-reason` **9/9, 0.00%/0.00%** (the five `new`s are different types; the type-blind 44.44% was false). **Per-artifact cut (2026-12-04):** the quotient is per artifact; the `tmpagent` collection 68.50% is the 58 `lsp-client-*` copies. The real `tmpagent/ledger` duplicate (`credits`/`positive_total`, 25.00%/23.76%) is cut: `credits` removed, crate tests 2+1 green, quotient **0.00%/0.00%**. The `invoice` duplicate is next. **Invoice (2026-12-04):** the second real intra-project duplicate (`total_amount`/`total`) is cut; 25.00%/24.18% -> 0.00%/0.00%; crate tests 4+1 green.
- [x] **P0.8 Denominator B measured: the real projects are canonical; the 60% lossless prevalence is falsified.** `op_coverage --root=dzog3d=../dzog3d`: **1982 accepted, 6 operations (0.30%), 6/6 keys, R_dist 0.00%, R_surf 0.00%**, `loop` 544, `quote` 678, `sequence` 523. With `rheo-reason` 0.00%, canonical crates 0%, `dzoglang2d` ~6%, and the Undivided 0.71%, the D7 falsifier (>=5 real corpora below 25%) is **met**: the **>60% lossless prevalence is not supported**. The 68.6% wrapper fixture and the `tmpagent` 68.5% collection are **authored overcomplexity/copies**, not prevalence. The next step is the **super-compiler** (behavioral re-synthesis from the spec), not another equivalence-preserving compaction. **Neon super-compiler decision (2026-12-04):** the honest target is a **4-tuple**, not a line count: (1) an algorithmic resource reduction (strict Pareto on passes/comparisons/allocs/space + a measured workload at N=10,000), (2) one-order IR identity (`Body::key(before) == Body::key(after)`), (3) a **live mutant-kill oracle** (100% of seeded behavioral mutants die, else `UnknownWeakOracle`), (4) an honest corpus denominator. **`dzog3d`'s basic tests are vacuous**: `mean_iou`'s only test passes a constant stub; `clear_at`/`field_chart_order` have 0 tests. The `mean_side -> Average` is a **canonical read** (the same `sum/len`; `check` exact), not a code rewrite. The first real law is the engine IR **`SortThenFirst -> Body::ArgMin`** on the live `choose_action`/`first` dogfood, with `dzog3d::mean_iou` as the shadow oracle (the weak refusal + the differential acceptance). The 544 `dzog3d` loops are a **loser** (0.30% -> ~1.5%, zero rewrites); the census now excludes `archive` (40 loops): **1982 -> 1865 accepted, 504 loops**. Plan: `docs/brainstorming/2026-12-04-super-compiler-neon-plan.md`. **Algorithmic reduction landed (2026-12-04, `dzog3d` branch `v2-rheo`):** the first real, non-authored reduction is `rheo-metrics::mean_iou`, rewired from a per-class rescan of both masks (`O(classes * n)`) to one intersection/union histogram (`O(n + classes)`), summing in class order so the result is **bit-identical**. Measured at **N=10,000, classes=8: 6.6x** (0.074 s -> 0.011 s, 2,000 reps). The old test passed a constant stub; the new **differential grid** (every mask pair up to length 3 over 3 labels, classes `0..=4`, plus out-of-range labels) compares against the pre-rewrite reference, and **2/2 named mutants die** (union double-count, used-counts-empty-classes). `rheo-metrics` **18 tests** green; `dot`/`cross` are one definition (net -14; `rheo-relations` 19 + `rheo-cli` 5). **Read-back refusal (2026-12-04):** the engine's own `SortThenFirst -> min_by_key` proposal on `choose_action` is behavior-preserving (the covering `chooses_the_shortest_import_fix` is green; the sort-removed mutant is red) but the rewritten `min_by_key(|(_, length)| *length)` returns a reference and is **not an `ArgMin` the reader reads** (`check` refused; only `.copied()` and a simple param are read), so the rewrite is **refused** under the one-order law, and `first` (`min_by_key(...).map(...)`) is the same gap. **Gate landed (2026-12-04):** the optimizer now re-reads every line law's output; `simplify crates/rheo-cli/src/repair.rs` reports `choose_action refused: the law's body does not read back` while `first` is still proposed, and `rheo-host` is **77 + 3 + 16** green. **First live self-rewrite (2026-12-04):** `simplify crates/rheo-read/src/query/mod.rs:first and overwrite` applied the engine's own `sort_by_key` + `first` -> `min_by_key` move: **1 rewritten, 0 unchanged, 0 no test, 0 refused**; `check:first` **exact**; the covering `first_keeps_equal_page_events_in_source_order` is green (two events on page 1 keep Stilgar before Alia); comparisons `n log n -> n`, net **-1** source line. The law left `mut events`; dropped, clippy 0. `rheo-read` 164 tests (query 18). **Second live self-rewrite (2026-12-04):** the refused `choose_action` move was not a missing reference-return reader; it was a **mis-read**: `argmin_body` matched a mid-body `min_by_key` and called the statement prefix its collection. The whole-body guard (no `;`, `{`, `}` in collection/key) makes it a quoted clause; `simplify crates/rheo-cli/src/repair.rs:choose_action and overwrite` applies (**1 rewritten, 0 refused**), `check` is **exact**, the covering `chooses_the_shortest_import_fix` is green, `rheo-cli` suite + clippy 0. The law left `mut candidates`, dropped. The next law is the loop-rescan -> histogram classifier (the algorithmic derivation), not the element reader.
- [x] **P0.9 The `pending_count` adapter path.** The engine canonicalizer needs a `Stmt::Loop`; the Rust `explain` for `for task in tasks { if !task.done { count += 1; } } count` still quotes the loop as a `Store` (`explain_bound` → `loop_then_tail` error). Make the adapter emit the structured loop block (or feed the block reader), then add the real `pending_count` paired row: **red before** `Sequence/[Let, Store]`, **green after** `Reduce{Count}`. Falsifier: the row passes by a string parser in the engine, or the emitted loop changes. **Trace (2026-12-04):** the adapter `explain` returns the loop sentence "`for each `value` in `values`, adds `1` to `n`; returns `n`" (`loop_then_tail` Ok), but `projects()` rejects it: `project_prose` -> **"a fold sentence is outside the reduction law"** because `fold_spec` refuses a guard (`after_in[..comma].contains(", when ")`) and `loop_then_spec` requires a post-loop binding (`effects.len() < 3`). The prose projector must read a guarded accumulation (`for each X in S, when C, adds V to acc; returns acc`) as a **filtered `Reduce`**, the same shape as the engine `Stmt::Loop`; then the `pending_count` row is green. Falsifier: a string parser in the engine, or the emitted loop changes. **Landed (2026-12-04):** `parse_clause` reads the `, when C,` guard; the `fold` effect carries it in `binders`; `fold_body` builds a **filtered `Reduce`** (`Filter::Expr(C, Some(pattern))`) with the exact integer identity (`0usize` -> `0`); `exact_integer` is shared with the `Fold` key/operation. The real `pending_count` row and `guarded_sum_loop` are **green**; the paired table is **15 equal, 0 named gaps**. A guarded **mapped** sum is refused by name; the mapped sum (`LoopThen`) is the next slice.
- [x] **P0.10 The project report is an `ask` prompt, not a verb.** `rheo ask -p "condense ./"` routes a directory + compact intent to `project::report`: the guide is auto-discovered (`README.md`, `docs/README.md`, `whitepaper.md`, `docs/whitepaper.md`; a code root walks to the nearest `Cargo.toml`/`.git`), and the report prints the census basis and the typed duplicate groups. `optimize ./` keeps the per-file simplify. Measured: `condense ./crates` **4367 accepted, 30 operations (0.68%), 30 distinct, no duplicates** with the root guide; `condense ./` 5284/155/70 (the local `tmpagent` copies). Tests: `a_directory_token_is_recognized`, `the_guide_is_auto_discovered`, `a_code_root_finds_the_guide_above_it`. Falsifier: a new top-level verb, or a guide that must be named by hand.
- [x] **P0.11 The engine derives the rescan -> histogram reduction.** `optimize::rescan_to_histogram` recognizes the `mean_iou` shape (seed `sum = 0.0`/`used = 0`, `for class in 0..classes`, two `a.iter().zip(b.iter())` scans with `== class && == class` / `== class || == class`, and the mean accumulation) and rewrites it to one intersection/union histogram, `O(classes * n) -> O(n + classes)`. The guard refuses a different predicate, collection, or accumulator (`a_rescan_with_a_different_predicate_is_refused`). The output is the C7.129 histogram, whose bit-identical result the dzog3d differential grid proves (2/2 mutants); `a_per_class_rescan_is_one_histogram` asserts the equality. **End-to-end:** a fixture with the old `mean_iou` and an independent per-class reference grid is rewritten by `simplify ...:mean_iou and overwrite` (**1 rewritten, 0 refused**), the grid passes, and `check` is **exact**. This is the first algorithmic reduction the engine derives rather than receives. Falsifier: a near-miss predicate is rewritten, or the derived histogram disagrees with the grid.
- [x] **P0.12 The engine derives multi-sum fusion.** `optimize::fused_sums` reads consecutive `let x: f64 = pairs.iter().map(|(f, r)| expr).sum();` lines over the same collection as one loop with one accumulator per sum; each accumulator keeps source order, so every value is bit-identical and six passes become one. The guard refuses a different collection, a field-name conflict, or a non-`.abs()` method (`a_sum_run_over_different_collections_is_refused`, `a_sum_run_with_a_field_name_conflict_is_refused`); `a_sum_run_is_one_pass` asserts the exact six-sum → one-pass output. **Real site:** `dzog3d/crates/rheo-dzog-render/examples/combined_gate.rs:main` (preview: 1 rewrite proposed). **End-to-end fixture:** `simplify ...:stats and overwrite` (**1 rewritten, 0 refused**), the independent one-loop reference green, `check` **exact**. Falsifier: a sum over a different collection or with a side-effecting method is fused, or an accumulator disagrees.
- [x] **P0.13 The simplification surface is one read-only unified diff.** `ask -p "simplify <target>"` and the top-level `simplify` print `--- a/path`, `+++ b/path`, `@@ -n,c +n,c @@` with context; nothing is written. `--write`, `--yes`, `-y` (before the prompt or as a suffix), `and overwrite`, and `and save` apply. A naked `simplify` is `simplify .` when the working directory has a manifest or a code file; a naked `condense` is the project report for `.`. Verified in the repo: bare `simplify` walks 1723 files; bare `condense` prints the guide and the 30-operation basis; `ask -p "simplify lib.rs:inc7"` prints the diff and leaves the file; `ask --write -p "simplify lib.rs:inc5"` rewrites and the crate test passes. A service uses its attached files instead. Falsifier: a preview writes, a naked verb falls to the document reader, or the diff is not unified.

## Priority 1 — one order, two projections

### 12. The super-compiler acceptance (merged 2026-12-04)

**Acceptance.** A repair plan, a fold, and a prose compaction produce one ledger; the receipt verifies every witness without re-running the search. The paired-spec table is the one-order proof; the composition summary is the code core; the closure is the prose core.

- [ ] **C7.1** paired spec gate. **First cut (2026-12-03):** `crates/rheo-rust/tests/paired_spec.rs` has **11 rows, 6 equal, 5 named gaps** (the `comma` metavariable, the digit-count `Quote`, the uninterpreted `.join`, the parenthesised `divmod` quote, the non-normalised `+` order). Two reader laws landed: Rust `.iter().any`/`.all` reads as the quantifier sentence, and `quantify_clause` accepts the unfenced one-letter pattern `harmonize` emits. The table is in the adapter crate; the engine cannot depend on an adapter. **Separator slice (2026-12-03):** `separator_key` canonicalizes `comma` to `", "` in the body key; the comma filter-join and list-join pairs now match. The table is **10 equal, 1 named gap**: digit count is `Body::DigitCount` and divmod is `Body::QuotientRemainder`, each with its Rust reader/emitter; `Body::key()` makes the prose and the code the same operation. The remaining gap is `sign + 2` vs `2 + sign`, refused until typed commutativity. `round_trip` is **exact=4644, wrong=0**; a quote-key erase stays refused. **C7.2 first census (2026-12-03):** `cargo run -p rheo-rust --bin op_coverage -- --detail` — rheo **29/4284 (0.67%)**, dzog3d **6/1982 (0.30%)**, dzoglang2d **0/274 (0.00%)**, tmpagent **124/875 (14.17%)**; `quote` and `sequence` dominate, so the next law is a value reader, not another line rule. Floor test `crates/rheo-rust/tests/op_coverage.rs` (50/1350 bps). **C7.3 first slice (2026-12-03):** `Witness::LiveTest` and the `live_test` step; `fix` reverts the exact edit, requires the repro red again, re-applies, and requires green; `rheo receipt --ledger` verifies the pack and prints live/unknown; a tampered payload fails. The Go attested fix is the fixture. Boundary: the multi-step planner prints `live: unknown` and its ledger is refused by the receipt. **C7.4 first slice (2026-12-03):** the wrapped numeric claim is fixed (`sentence_key`); the clean render is 905,720 chars and the annotated render 910,352 with `cuts` (semantic footnotes, grouped layout). Undivided numbers 180->180; 40-doc gold 40/40; `prose_half` 2258/2258. The 40-doc law table is identity 1, implication 1 (definitional-subsumption on doc-036), conjunction/comparative/quantifier/temporal/causal 0 — five named gaps. **R1 first slice (2026-12-03):** `--frozen` refuses a candidate that edits a frozen path; the `repair/v1` ledger records the frozen path + digest; `rheo receipt --ledger` recomputes and fails on change; `rheo receipt --assess FILE[:FN] --goal` is read-only operation/contract/goal/refusal. **Planner (2026-12-03):** the multi-step search guards and records frozen paths; `repair-plan/v1` carries frozen digests and `receipt` verifies both semantics. The planner refuses a frozen-only candidate by name. **C7.5 first cut:** cross-doc `doc-036 query is observer idempotent` -> `doc-010 The query is an observer.`; `document_set_cuts`/`render_set_cut` remove the weaker sentence with a set ledger, zero claim/event/number diff. **All-set:** 40 docs -> 2 pairs, 1 unique sentence, 0 other claim diff; the doc-036 semicolon sentence is refused by the clause/number guard. Cross-doc duplication is 10 claim keys/5 essential sentences, so the next prose law is **document-set identity**. the render is only 2.3% shorter, with 5,918 unparsed and 0 and-elimination cuts. The prose fold is still lexical/layout, not the super compiler. **Coverage census (2026-12-03):** reader **2262** claims, graph 772 admitted + 309 candidate; skip chars code 20,125, heading 8,586, no-verb 24,982, no-terminal 9,322, non-declarative 2,850, table 9,982; essential **28.8%**, candidate **240 sentences / 33,232 chars (10.5%)**, `other unparsed` 60.6%, **0 contradictions**. The auxiliary/quote law added +4 claims / +513 chars; the candidate class is visible, never cut. The next prose move is still a reader law for the no-verb/auxiliary class; set identity is secondary. **C7.5** document-set fold; **C7.6** rewrite-counterexample corpus + `Language::` thinness scan; **C7.7** one real file end-to-end (R3 acceptance). **C7.115 (2026-12-04):** the `sign + 2` vs `2 + sign` gap is closed by the narrow integer-literal key law; the table is **11 equal, 0 named gaps**.

- [ ] **12.1 A single-use helper is a distinction, not a redundancy.** 117 candidates surveyed (2026-12-04); inlining `is_pronoun(word)` replaces a name with a 32-line table. Only a pure forwarding alias or identity is elided. A single-use pure alias is the falsifier.
- [ ] **12.2 A method alias needs the receiver's type.** `fn get(&self) -> T { self.read() }` is the same mechanism as a free forwarder, but `x.get()` -> `x.read()` needs a type-resolved reference count. The shipped law stays parser-only; an LSP-validated pass is the measurement oracle, not a runtime dependency.
- [ ] **12.3 The code core composes its operations.** `mechanism_summary` returns `composes `a`, `b`…` for a multi-step body; `reduce_forwarders` names `library_function_names`, `forwarder`, `identity`, `resolve`, `only_called`, `item_range`, `substitute_calls`, `tidy`. A call inside a string is data. Falsifier: a loop binding is the mechanism, or a receiver/path call is listed.
- [ ] **12.4 A real product's line-law preview is ~6%, not 25–50%.** `dzoglang2d/grid.rs` proposes 8 line-law rewrites (67 removed / 48 added, net -19 of 311), no wrapper removal. The 25–50% cut is the authored dense fixture (68.6%); the hard criterion is P0.1/P0.2.
- [x] **12.5 The JSON writer is one operation.** The code projection of the one-order law for the plugin surface: `plugin-api` owns `Json::render`/`escape`, and the three plugins (`personality-plugin`, `world-plugin`, `rheo-probability`) import it. The one-definition test is the proof; net ~**-97 lines**. Falsifier: a second writer returns, or a rendered byte changes. **Landed (2026-12-04):** one `Json::render` in `plugin-api`; the three plugin copies are removed; source **net -80 lines**; the one-definition test is the gate.
- [x] **12.6 A shared branch is one proof graph with a base.** **Landed (2026-12-04):** the engine's own `OverlayProofs` (`overlay.rs`) was a near-identical copy of `ProofGraph` (`proof.rs`) — the same nodes/roots, `add_fact`/`add_rule`/`render_into`/`normalize_tiers`/`verify`, with a virtual offset. `ProofGraph` now carries a `base` (0 for the main graph); the branch is `ProofGraph::with_base(offset)`. **-203 net lines** (overlay -337, proof +180); the one-definition gate `one_proof_graph` is red-before (add_fact 2, add_rule 2, render_into 2, OverlayProofs 1) and green-after (1/1/1/0); `rheo-reason` **650 tests**; clippy 0. Semantic note: the old overlay dropped equal-tier alternate derivations; the unified `add_rule` keeps them as the base does; the `branch_random` differential oracle is green. This is the engine's own real duplicate cut (the Gödel-Machine dogfood), not an authored probe. Falsifier: a second `OverlayProofs` returns, or an equal-tier branch loses a derivation without a test.

### 10. The prose half — one grammar, judged

**Acceptance.** A claim is `(subject, relation, object, span)` in the same `Spec`/`Effect` the code path uses; `claim -> Spec -> sentence` is byte-stable; a seeded-contradiction gold gives `wrong 0` at recall >= 0.9. Falsifier: a finding a reader cannot check, or a claim that projects back differently. The landed reader laws are in the archive; the open items are below.

- [ ] **10.1 A noun phrase is not a claim.** `A quiet plan` is projected as a `predicate` with a span, so a docstring report counts it while a sentence with no verb is a `Skip`; it never yields a verdict, so the claim count is inflated. Law: a claim is a clause — a verb from the caller's lexicon or a declared relation — with a `Span`; a noun phrase is `Skip { span, reason }`, never a claim and never a contradiction. Files: `crates/rheo-read/src/query/prose.rs` (`read_document`, `read_document_of`, `project_claim_subject_less`), `crates/rheo-reason/src/spec.rs` (`project_claim`). Gate: the 40-doc count falls by exactly the noun-phrase summaries; `prose_half` and `prose_docs` gold stay render-exact with 0 contradictions; the noun phrase appears as a named skip. Blocked by: no tree recorded for the 2258-claim figure.
- [ ] **10.5 Two contracts can disagree.** A `contract_pair` audit compares two bodies' `Spec`s (return kind, effect class, invariant) and reports a contradiction with two citations. Falsifier: a finding that cites only one body, or a disagreement that is a spelling. (A5; proposed.)
- [ ] **10.6 A contract finding is a repair only with an oracle.** A body-vs-doc or contract-pair finding may be repaired only when a named oracle (test, goal, doc priority) chooses the authoritative side; otherwise it is `Unknown`, never a guess. Falsifier: a repair with no oracle. (A5; proposed.) **Dogfood (2026-12-04):** a scan of `crates/*/src` finds **0** function-level `# Safety`/`# Panics`/`# Errors` sections (only `contract.rs`'s own law docs), so the contract line is `Unknown`, not a finding. The real finding remains the external `fracture.rs` (doc 1.8 vs body 1.75), whose oracle is outside this workspace (C7.17). A real rheo finding needs a function with a checked section and a covering test; until then this is a **named refusal**.
- [ ] **10.114 The Undivided core boundary is a named refusal.** The Undivided core is **18/2,533 (0.71%)** because the book states no closure; the term basis is **52/535** with `derives_claims=false`. The core is the roots of a checked entailment relation, and the book supplies 18 stated chains. Falsifier: a non-entailed claim is dropped, or the unparsed frontier is hidden.
- [ ] **10.115 A closed factual corpus is the next prose target.** A taxonomy, spec, or textbook that states its conclusions (not an encyclopedia that states each fact once). Measure the chain count and the core; the Koragraph page (1 chain, 1.5%) and the 111-chain combined corpus are the current witnesses. Falsifier: a chain is reported without its triple, or a natural article is called chain-bearing.

### 4. Optimization — statement-sequence laws

**Acceptance.** A body is recognized by its `Body`/`Spec` operation, not its line count; a fold is a higher law with a red->green test. The landed laws are in the archive; the open items are below.

- [ ] **4.1 Clause and mechanism tables for refusals.** A refusal must name the mechanism clause or the binding it would erase, not fall into an unclassified bucket; the table is the one place the optimizer learns what a clause permits. Files: `crates/rheo-reason/src/optimize.rs` (refusal classes), the adapter mechanism tables (`crates/rheo-rust/src`, `crates/rheo-ts/src`). Gate: every refusal from `optimize crates/rheo-rust/src` names a clause or a binding; the clean-checkout probe at `/tmp/opencode/wt-qual` holds its **8 applied, 0 reverted, 8 refused** (4 by the borrow law); the 9-crate sweep stays 0 failed.
- [ ] **4.16 An operation is recognized by its body, not its line count.** Use the **existing** `Body`/`Spec` vocabulary (`Body::{Reduce, Fold, FoldBy, Quantify, FilterJoin}`, `Reduction::{Sum, Product, Max, Min, Count, Average}`), not a second list. Each operation row carries identity, associativity/commutativity, order/stability, empty, overflow/NaN, and duplicate cases; `sort`/`unique` are lawed or refused. The canonical form is the `Body`/`Spec`; C4.8 compares `Spec`s, not sentences. First measurement: per operation, count real bodies whose canonical form is the operation but whose current fold is a binding/law shortening (`op_yield`/`op_refusal`). Falsifier: a fold to `sum` that changes order/overflow/NaN; a `unique` keeping the wrong occurrence; an unstable `sort`; a shorter line that is not the operation. (A3/A4; proposed.)
- [ ] **4.18 Identical arms are a dead guard.** If the two arms of a conditional normalise to the same body IR, the guard is unobservable: replace the conditional by the arm and report the branch. First sites: `dzog3d/crates/dzog-play/src/sculpt.rs:1440 eval_holon_field` (`clothed` both `skin_mat`), `implicatemodel/crates/implicate-bevy/src/systems.rs:154` (`dt` both arms). Falsifier: arms that differ in an effect, a span, or a comment; a guard with a side effect. Gate: the arm collapses, `check` exact, the covering test green. (Survey, 2026-12-03; not landed.)
- [ ] **4.20 Count the algorithm shapes before a rewriter.** A1-style scan for `two_pass_same_collection`, `sort_then_first`, `nested_contains`, `unfiltered_exact_size_push` over the Rust/TS/Python corpora; record exact body names and counts in `log.md`; a zero-hit shape is a recorded loser. Add `ArgMin` to `Reduction` only if `Camera.at`/`Follow.at` is real. (A5; proposed.) **First scan (2026-12-03):** 649 Rust files over `rheo`, `dzog3d`, `dzoglang2d` (src, no tests/archives): upper bounds `sort_then_first` **25**, `nested_contains` **110**, `two_pass` **67**, `unfiltered_push` **422**. One verified site: `crates/rheo-read/src/query/mod.rs:1233 first` — `events.sort_by_key(|event| event.page); events.first()`; the stable sort's first minimum is the first minimum in source order, and the later `filter(page == min)` keeps the same rows, so `min_by_key` is a strict Pareto win (n log n → n). `apply_edits`/`score` are **not** this shape (sort for overlap/dedup), so 25 is an upper bound. The rest need the same body check; `unfiltered_push` is the loosest. The `sort_then_first` row is now 4.19; the remaining 24 candidates still need the body check.

## Priority 2 — the move calculus (merged 2026-12-04)

Merged from the archived proposal. **Triage:** the one-order receipt (item 12) is the current acceptance; the Phase 2/3 repair search and the `MoveLedger` are **parked** (not the current path). `C4.1`/`C4.8` are the measuring half; `P5` is the prose projection; `S6` is the one-ledger acceptance; `P7` is real-world usage and is promoted to D5. Every item is open unless marked.

### 11.1 Phase 0 — counters (no build)

- [ ] **R0.1 `detour_needed`** — failures where no single action greens, but a
  two-step path does, and the first step raises the raw error count.
- [ ] **R0.2 `frozen_violation`** — repairs that edit the repro or the test.
- [ ] **R0.3 `repeat_blocked`** — paths that need the same edit twice at
  different sites.
- [ ] **C0.1 `gate_blocked_moves`** — bodies where the reader refuses ∧ a
  line-law splice passes `erased_binding`, `borrowed_initializer`, the comment
  guard, and the suite.
- [ ] **C0.2 `fold_residue`** — bodies where the canonical form adds bytes or
  laws; the current fold baseline.
- [ ] **PC0.1 A genuine feature-level cut in rheo itself.** The 25–50% criterion
  needs a redundant **feature** and a green suite. Survey: `rheo-riddle` (3,436
  lines, no path consumer; its own binary/experiment), `rheo-catalog` (340, no
  consumer; a stated foundation), `audit --dead-code` 0 in `rheo-serve`/`rheo-cli`.
  Measure a feature cut or name the refusal; do not call a ~6% line-law preview
  the core.
- [ ] **PC0.2 The closed factual corpus.** The Undivided is 0.71% because it states
  no closure; a corpus that states its conclusions is the only way to test the
  deductive core at scale.

### 11.2 Phase 1 — the move calculus (parked)

- [ ] **M1.1 `Move`** — `(law, before_span, after_span, witness)` in
  `rheo-reason`, shared by `rheo-repair` and `rheo-host`.
- [ ] **M1.2 `Frozen`** — one constraint type: `FrozenPath`, `FrozenApi`,
  `FrozenSpan`, `FrozenContract`, `FrozenClaimSet`,
  `FrozenGoal { id, scope, claim, oracle }`.
- [ ] **M1.3 `Witness`** — the small enum described in M1; each variant carries
  its own proof.
- [ ] **M1.4 `MoveLedger`** — the ordered moves and witnesses.
- [ ] **M1.5 one shape test** — a repair edit and a fold rewrite produce the
  same `Move` serialization.

### 11.3 Phase 2 — repair: the frozen constraint (parked)

- [ ] **R2.1 `FrozenPaths`** — the repro and test files are immovable. A
  provider action that edits one refuses by name. A public API is movable only
  through a declared shim.
- [ ] **R2.2 state memory** — replace `seen: HashSet<action-id>` with a hash of
  the diagnostics plus the file hashes. The same edit at two sites is allowed; a
  cycle is pruned; backtrack restores the tree.
- [ ] **R2.3 local witness per edit** — every applied edit passes
  `erased_binding`, `borrowed_initializer`, the comment guard, and the sandbox;
  the compiler's next diagnostics are the observation.
- [ ] **R2.4 adjacency** — a step that raises the raw error count is lawful only
  when its span is adjacent to the frozen constraint or the diagnostic's span.

### 11.4 Phase 3 — repair: the frontier (parked)

- [ ] **R3.1 partial order, not a score** — states are ordered by
  `frozen_violations` (must be 0), then `distinct_error_classes`, then
  `unresolved_spans`. A state with more raw errors but fewer classes may be
  preferred. Ties are explored; no scalar weight.
- [ ] **R3.2 the frontier** — a bounded best-first search over that order. The
  frozen constraint is never entered; the repro is the oracle at every step.
- [ ] **R3.3 the control** — `backtracks / frozen_constraints` must rise with
  the number of frozen constraints. A flat curve is churn, not a deferred move.

### 11.5 Phase 4 — concision: laws and the most direct fold

- [ ] **C4.1 law discovery** — from the corpus, find repeated statement-sequence
  shapes not yet a law. Each candidate is a `(shape, rewrite, proof)` row. A
  law must fire on ≥N real bodies and erase no step; a law that never fires is a
  loser.
- [ ] **C4.2 `fold`** — `fold(body) -> (laws, canonical)` where `canonical` is
  a `Body`/`Spec` over the existing operation vocabulary
  (`Body::{Reduce, ArgMin, Fold, FoldBy, Quantify, FilterJoin}`,
  `Reduction::{Sum, Product, Max, Min, Count, Average}`), and the projection is
  the contract. **Operation laws:** each operation row carries its identity,
  associativity/commutativity, order/stability, empty case, overflow/NaN case,
  and duplicate case. `sort`/`unique` are lawed or refused; they are not
  monoids. **RealizationForm (A5):** one object is `(CanonicalOp,
  RealizationForm, ResourceProfile)`; a refinement law maps two realizations of the same
  `CanonicalOp` under proved obligations and a componentwise resource order.
  There is no second tier or table.
- [ ] **C4.3 concision frontier** — order candidate folds by **operation
  count/depth**, then the operation laws. `law_count` and `residue` are reports,
  never the definition. A form shorter in bytes but not the operation is not
  more concise.
- [ ] **C4.4 use-coverage witness** — a law that cannot fire because it would
  erase a binding is a use-coverage case, not a mask case. `use_coverage`
  proves the binding dead or rewrites the use. The compiler remains the oracle
  for borrow and lifetime.
- [ ] **C4.5 termination measure** — every law decreases a well-founded order:
  law count, AST size, or a structural measure. A law that can increase it is
  refused or paired with a decreasing law.
- [ ] **C4.6 local confluence** — check critical pairs of overlapping laws. A
  non-joinable pair is a missing law or a named conflict.
- [ ] **C4.7 canonical intermediate + extraction** — fold to a **law graph**,
  then extract the source deterministically. The graph is the normal form; the
  writer is the extraction.
- [ ] **C4.8 completeness falsifier** — two contract-equivalent bodies with
  different canonical `Spec`s → a missing law; record the pair. The instrument
  is `Spec` equality, not sentence equality (equal sentences with different
  `Spec`s are a false duplicate; different sentences with equal `Spec`s are a
  missed one).

### 11.6 Phase 5 — prose: the claim fold

- [ ] **P5.0 the assess intent** — `report on <file>`, `analyze <file>`,
  `assess <file>`, and `what does this say, and does it contradict itself?` are
  one intent, `AskIntent::Assess`. The first three are aliases; the question is
  the canonical spelling. The table is closed and exact: a phrase plus a prose
  target. A code target routes to the code audit, never the prose table. An
  unlisted phrasing falls through or refuses by name; it never becomes `Assess`
  by similarity. The answer is the claim table, the contradiction pair, and
  `Unknown` — not a summary.
- [ ] **P5.1 claim graph** — a document projects to claims as nodes; supports,
  aliases, contradiction pairs, and **`entails`** edges
  `(premises, rule_id, conclusion, interval)` are edges. Each claim keeps its
  span. The graph is the existing `compact_prose`/`GraphReport`, not a second
  graph.
- [ ] **P5.3 termination** — a merge or alias decreases the number of distinct
  entities or claims, under the identity law (token containment, same head, ≥2
  tokens) or a roster; reuse `compact_prose`'s four partitions. A split that
  increases the count needs a paired decrease. A cycle is a bug.
- [ ] **P5.4 confluence** — the final ledger does not depend on claim order. A
  non-joinable pair is a missing identity/alias law or a real ambiguity.
- [ ] **P5.5 extraction** — the claim graph extracts to a canonical prose
  sentence **and** to the shared `Spec`; the document projection is a render
  by deletion only (duplicates and derived claims, with derivation footnotes;
  `Unknown` kept), never a paraphrase. The witness is `re-extract(rendered) ==
  ledger`, zero diff, and every source number preserved outside a cut
  sentence. A5/A7.
- [ ] **P5.6 completeness falsifier** — two paraphrases that entail the same
  claim but compact differently → a missing reader/identity law; record the
  pair.
- [ ] **P5.7 frozen claim and definitional lift (parked)** — an unparsable
  sentence is `Unknown`, labelled `unparsed`, and kept. A definition elsewhere
  in the document may lift it; that is M6, with its own trigger.

### 11.7 Phase 6 — the ledger and the oracle

- [ ] **S6.1 one ledger** — a repair plan, a fold, and a prose compaction produce
  the same `MoveLedger` shape.
- [ ] **S6.2 `rheo receipt` verifies the ledger** — every witness, every
  frozen constraint, every round-trip; a tampered move fails.
- [ ] **S6.3 M6 stays parked** — the lift activates only when a frozen span
  survives the adapter table, or a refusal names a span. No frozen span, no
  lift.

### 11.8 R7 — the last mile (promoted to D5)

- [ ] **P7.1 Refusal `next`.** Every refusal carries `reason_code`, a plain
  `why`, and a `next` that is a command or a question, never “try again.” This
  is the first item for both audiences. Gate: no refusal without a `next`.
- [ ] **P7.2 Safe by default.** Every write verb requires `--write`; preview is
  the default. `simplify` stays preview-first. Gate: no write without
  `--write`.
- [ ] **P7.3 `rheo doctor`.** Check only the declared tools; a missing optional
  tool warns, a missing required tool fails; print the resolved policy and test
  command. Gate: a missing tool is a named refusal, not a hang or a bare
  “refused.”
- [ ] **P7.4 Policy file (P1).** `rheo.toml`: `frozen`, `test`, `write`;
  `--strict` makes a frozen violation or an unknown a non-zero exit.
  `language` is derived; the policy overrides only an ambiguous glob. Optional;
  defaults from `Cargo.toml` / `package.json`; hash it into the receipt. Gate: a
  receipt needs no flag the policy declares.
- [ ] **P7.5 Latency guard (P1).** `--timeout` on the external oracles only —
  the LSP, the suite, the network — naming the phase, the elapsed time, and the
  knob. No partial write. Gate: a cold LSP or a loaded machine returns a named
  refusal.

## Priority 3 — ergonomics and tooling (later)

### 8. Ergonomics — one request, one envelope, one artifact

The real-world usage surface. These are lower priority than the dream acceptance; they run after P0/P1. Landed items are in the archive.

- [ ] **8-A4 The service has no profile path.** `ask --json` with a profile already prints one `rheo_effect::Envelope` (`rows[0].detail` is the headline, witnesses are table rows, a proof/support failure is one `failure` row, a refusal is an empty body plus `reason`), and `/v1/chat/completions` passes `rheo-read`'s envelope through; the service never reaches a profile. Law: one envelope writer, `plugin_json` the only tree boundary; the answer is `rows[0]` and witnesses are later rows (0179). Files: `crates/rheo-cli/src/ask.rs`, `crates/rheo-serve/src/lib.rs`, `crates/rheo-effect`. Gate: the same profile request returns identical outer keys and `rows[0].detail` on CLI and service; a refusal body is empty; all `ask` tests green.
- [ ] **8-A3 LSP readiness is wall-clock.** A single-file verb must never use LSP; a workspace-symbol query may, with a visible `indexing <root>…` line, a user-settable timeout and a named local-search fallback. `RHEO_LSP_READY_MS` (20 s) bounds the `cachePriming` wait, and a cold graph on a loaded machine exceeds it. Files: `crates/plugin-lsp/src/client.rs`. Gate: a cold graph completes inside a settable wait or returns the named fallback; no single-file verb starts an index; no `library:` line for a code prompt.
- [ ] **8-A5 `@path` document targeting.** Strip target tokens from the question; one target is the source, several form one comparison scope; resolve `./`, `../`, absolute paths; a token is a document only when the path exists or has a document extension (emails and prose untouched). Files: `crates/rheo-cli/src/ask.rs` (request parse), `crates/rheo-read` (scope). Gate: `@docs/doc.md what is …` resolves; no `@` leaks into the query. Depends: A1–A2 (landed).
- [ ] **8-A6 `Read <path>. <question>`.** The same scope in natural language: the path is the source and the remainder is the question. Files: `crates/rheo-cli/src/ask.rs`, `crates/rheo-read`. Gate: `Read ./doc.md. Where did doc say …?` resolves the document and asks the remainder. Depends: A5.
- [ ] **8-A7 Document pronouns.** Normalize `doc`, `this file`, `the text` to the attached document before the reader sees them; entity pronouns inside the text still refuse. Files: `crates/rheo-cli/src/ask.rs`. Gate: a fixture where `doc` means the attachment; no cross-sentence entity antecedent is claimed. Depends: A5–A6.
- [ ] **8-A8 Multi-document comparison.** Two `@` documents load into one scope; the comparison fold must cite both; if only one is loadable, refuse by name. Files: `crates/rheo-read/src/query/multidoc.rs`, `crates/rheo-cli/src/ask.rs`. Gate: `How does @docs/a.md differ from @docs/b.md?` cites both; a missing document refuses by name. Depends: A5.
- [ ] **8-A9 Source attribution.** A bare question uses the library BM25 path; print `source: <entry>` on stderr (JSON `source`) unless `--quiet`; `--explain` shows candidates; an explicit `@`/`Read` target has no library source line. Files: `crates/rheo-cli/src/ask.rs`, `crates/rheo-effect` (`Basis`). Gate: source is visible; no source line for an explicit target. Depends: A4, A5.
- [ ] **8-A10 Extraction progress.** TTY-only and throttled; no per-page lines; `--quiet` and `--json` suppress. Files: `crates/rheo-read` (extraction). Gate: a 500-page PDF shows one start and one finish line in a pipe, an updating line on a TTY. Depends: A5–A8.
- [ ] **8-E7 Capability policy.** Declare `StdOnly`, `NoNetwork`, `ReadOnly`, `State`, `Browser`; a catalog row declares them, and the builder refuses a row that exceeds the policy. This pass is a small checked allowlist at load/compile time; the full lattice waits for the client clock (`Browser`), since `counter` (`State`) has landed (0167 §2). Files: `crates/rheo-effect`, `crates/rheo-build`. Gate: the clock row passes as std-only; a network row refuses; a state row requires `State`. Depends: E1–E6 (landed).
- [ ] **8-E8 Book rows and candidate effects.** A known kind may use a book row (listing/region and args holes declared); the gate compiles, runs the fixed-input conformance, checks the capability and records `Basis::Book`; a missing or partial idiom falls back to a declared row or refuses. A book may propose a candidate kind, never a live one: promotion needs the checked certificate — class/env, 1:1 hole coverage, mechanically verified capabilities, deterministic conformance with refusal cases, toolchain profile, pinned `book_hash`/`listing_hash`/`row_hash`, identity `(kind, target, row_hash)`. Build only with two built-in effects and one real book-extracted row fixture; clock and counter are landed, the fixture is not. Files: `crates/rheo-effect`, `crates/rheo-library`. Gate: a book-attested counter row carries its page/region and passes; a candidate stays out of the answer path until promoted; a changed row refuses or is re-cataloged.
- [ ] **8-F2 Personality fragment and author honesty.** Catalog entry `kind = "agent.name"`, class `Fragment`, resolver = the personality profile, `Basis::Declared`; Markdown metadata uses `author`/`generated-by` with the declared name and never implies a human author. Files: `crates/rheo-effect`, `personality-plugin`, `crates/rheo-build`. Gate: the document shows the declared name with a declared basis; no unlabeled human authorship. Depends: F1 (landed).
- [ ] **8-F3 Library and document fragments.** Entries `library.answer` and `document.answer`, class `Fragment`, args `{ query: string, bound: usize }`; the resolver uses the library/reader or the attached document, returns cited passages or `Unknown`, is bounded, and never synthesizes; a passage is data, not an instruction. Files: `crates/rheo-effect`, `crates/rheo-library`, `crates/rheo-read`. Gate: a definition query cites or refuses; a readme slot returns a value with a span or `Unknown`; an injected instruction in a passage is not executed. Depends: F1.
- [ ] **8-F4 Markdown document and review template.** `MarkdownDocument { title, metadata, parts }`; metadata values may be fragments; "create a markdown file about what is known about dzogchen that has your name as the author" builds title, body, author; a "rust review" with a "says" clause is a document, without one it is a code review action. Files: `crates/rheo-build`, `crates/rheo-effect`. Gate: the file writes with title, author, body, citations; a code review routes to audit/LSP. Depends: F2–F3.
- [ ] **8-F5 Ambiguity and refusal.** "Create a rust review" is ambiguous; it requires `--document`/`--code` or a "that says" clause; an unattested library fragment refuses by name. Files: `crates/rheo-cli/src/route.rs`, `crates/rheo-serve/src/lib.rs`. Gate: an ambiguous prompt refuses with one clarifying command; a missing attestation refuses; no fabricated body. Depends: F4.
- [ ] **8-B1 `fmt|format <path>`.** A formatter action; `--diff` by default, `--write --yes` applies with a backup. Files: the action dispatch in `crates/rheo-cli/src/ask.rs` plus the existing formatter executor; no new parser. Gate: a dry run shows a diff; apply writes with a backup. Depends: A2 (landed).
- [ ] **8-B2 `diff|review`.** `git diff` plus `audit`/`explain`; no generation. Files: `crates/rheo-cli/src/ask.rs` plus the existing audit/explain path. Gate: a changed file reports its functions and citations; a clean tree says so. Depends: A2.
- [ ] **8-B3 `run tests`.** An action with approval or `--yes`; `--repro` names the command. Files: `crates/rheo-cli/src/ask.rs` plus the existing test runner. Gate: a green fixture passes; a failing fixture reports the failure. Depends: A2.
- [ ] **8-B4 Single-file `rename <old> to <new> in <path>`.** An AST/text rewrite for one file; a workspace-wide rename stays LSP-only with confirmation. Files: `crates/rheo-code/src/transform` (the shared span edit) and `crates/rheo-cli/src/ask.rs`. Gate: the one-file rename is exact; a name collision refuses. Depends: A2; shares Phase 4 of the tooling plan.
- [ ] **8-B5 `add <fn> to <path>`.** Typed construction plus append plus `check`, only when the sentence projects exactly. Append-with-backup, duplicate-import dedup and the layout-preserving quoted transport are landed (`17e9a64`, `965dfd10`); open: gate on exact projection and remove the `--root` friction. Files: `crates/rheo-cli/src/agent.rs`, `crates/rheo-build`. Gate: the generated function compiles and `check` is exact; an ungrounded sentence refuses by name; no duplicate import is emitted. Depends: A1–A3, the construct grammar.
- [ ] **8-B6 `test <fn> in <path>`.** Derive a test only from an exact function projection, then compile and run it; otherwise refuse. The code-span cues and fold/search laws are landed (`942d751`, `17e9a64`, `8e4dca1`); open: test derivation for an existing function and its run gate. Files: `crates/rheo-cli/src/agent.rs`, `crates/rheo-build`. Gate: the generated test passes; an inexact projection refuses. Depends: B5.
- [ ] **8-C1 Session store.** A new session-store crate (not in `rheo-cli`, so the service does not grow a second parser), one type, two callers; `state/sessions/<id>.json` holds `{ version, request: Request, path, source: String, backup: Option<String> }`. The source is the authority, the request is provenance; a turn edits the source, a file backup is the undo; atomic write, 1 MiB cap; a volatile effect is stored as source (`format_utc(now)`), never as a runtime value. Files: the new crate, `crates/rheo-cli/src/ask.rs`, `crates/rheo-serve/src/lib.rs`. Gate: a two-turn chain works; the backup restores; concurrent writes are atomic; a clock source is stable. Depends: E1–E7.
- [ ] **8-R1 Text edits and backup.** `remove '<text>' [in '<anchor>']`, `replace '<old>' with '<new>'`; apply to the source text or its page string literal; one occurrence or an anchor-scoped one, several unanchored occurrences refuse; back up, compile/test, restore on failure. Files: `crates/rheo-code/src/transform`, `crates/rheo-cli/src/ask.rs`. Gate: "Remove World in Hello World" yields "Hello"; a repeated literal refuses without an anchor; undo restores. Depends: C1; shares transform Phase 4.
- [ ] **8-R2 Logical counter removal and prune.** Remove the counter display after an anchor, then run a source use-def/reachability pass over its state, increment, handler, imports and tests; remove only what nothing reads, else report "display removed; state kept". A Constructed removal deletes the `PagePart`; a Detached prune is the general dead-code law; an ambiguous counter needs an anchor, a missing one refuses. Files: `crates/rheo-cli/src/agent.rs`, `crates/rheo-reason` (use-def). Gate: one counter is removed completely; two need an anchor; a shared counter keeps its state; no orphan state/handler/test remains. Depends: C1 + R1, E6 (landed).
- [ ] **8-R3 Replace with just text.** `replace '<anchor>' view counter with just '<text>'` removes the display, prunes, and sets the anchor text; the generic text `replace` stays text-only; the effect-kind replace wins. Files: `crates/rheo-cli/src/agent.rs`, `crates/rheo-code/src/transform`. Gate: "Replace Hello World view counter with just Hello World" leaves exactly that; no orphan state/handler; `check` is exact. Depends: R2.
- [ ] **8-R4 Report, diff, undo, ambiguity.** Report what was removed (display, state, handler, test); `--diff` shows the source patch; `--write` applies with a backup; `--undo` / `rheo undo` restores; the service returns the patch and never writes; several counters refuse with anchors; a shared counter is reported. Files: `crates/rheo-cli/src/ask.rs`, `crates/rheo-cli/src/undo.rs`, `crates/rheo-serve/src/lib.rs`. Gate: report, diff, apply, undo; ambiguous and missing selectors refuse with candidates. Depends: R1–R3.

### 9. Plantools — third-party harness (after the phases)

- [ ] **9.0 Shared seams.** Consume A1–A4, F1–F3, C1–C3, R1–R3; add `Intent::Transform` and a `plan`/`certificate` envelope variant in that one request model. Files: `crates/rheo-effect` (envelope), `crates/rheo-code/src/transform` (intent). Gate: the same transform request has one parser and one envelope on CLI and service; no second router. Depends: item 11.
- [ ] **9.1 Catalog and explicit calls.** Parse the full `tools[]`, exact names, explicit `{tool,args}`, schema check; separate `tools/list` from `resources/list`; reuse the shared request/envelope. Files: `crates/rheo-serve/src/catalog.rs`, `crates/rheo-serve/src/plan.rs`. Gate: every OpenCode schema accepted; an unknown tool refuses; no name mangling. Depends: 9.0.
- [ ] **9.2 Capability grammar and download.** `http_get`, `file_write`, `file_read`, `glob`, `grep`, `shell`; URL/path policy, binary rule, download chain. Files: `crates/rheo-serve/src/capabilities.rs`, `crates/rheo-serve/src/chain.rs`, `crates/rheo-serve/src/slots.rs`. Gate: 10 URL/path variants; no unsafe fetch/write; text-as-PNG refusal; a missing tool refusal. Depends: 9.1.
- [ ] **9.3 MCP client and aggregator.** Stdio client: initialize, `tools/list`, `tools/call`, namespacing, timeout; optional `/mcp` aggregation of configured tools and resources. Files: `crates/rheo-serve/src/mcp/`. Gate: 5 tools across 2 servers; collisions handled; resources never appear in `tools/list`. Depends: 9.0.
- [ ] **9.4 Transform.** `rheo-code::transform` intent/plan/certificate with local apply; `rheo ask` operation keywords; the service binds the same intent. Land it before or with `8-B4` and `8-R1`–`8-R3`, never as a parallel implementation. Files: `crates/rheo-code/src/transform/`. Gate: exact `*.md` matches; `dog`/`Dogs`/`hotdogs` excluded; patch only spans; certificate valid; stale, truncated or binary input refuses. Depends: 9.0.
- [ ] **9.5 Readme → Perplexity chain.** A reasoner slot with a span, then `perplexity_search { query }`, with external results labelled; the slot uses the F1–F3 resolver and never invents a value. Files: `crates/rheo-serve/src/chain.rs`, `crates/rheo-read`. Gate: the project name is cited; the query is correct; no synthesis. Depends: 9.0, 9.2.
- [ ] **9.6 End-to-end.** OpenCode download, transform and MCP prompts; strict workspace gate and clippy; a measured report in `tasks.md`. Files: `crates/rheo-serve/tests/tooling/`. Gate: the claims in §12 of `docs/plantools.md` hold and every falsifier (an out-of-grammar prompt calls no tool; an undeclared tool is never called; a path cannot escape the root; a private URL is never fetched) is exercised. Depends: 9.1–9.5.

### 5. The translator — held-out sentences

- [ ] **5.1 A fresh held-out set.** The 40/41 set is dev-tuned after a post-fix run and is no longer a clean held-out (whitepaper, "Code → spec"); freeze a fresh set before tuning it, then report mapping, refusals and `wrong` against the frozen list. Files: `crates/rheo-reason/tests/code_phrase_holdout.rs`, `crates/rheo-reason/tests/code_phrase_holdout.txt`. Gate: the fresh set maps at least as many with **0 wrong programs**; every refusal names its missing cue; the frozen list is committed before the fix.

### 6. A prose plan is effects

- [ ] **6.1 Run the falsifier.** Demonstrate that `code_source::mentions` is the one dependency test for both the plan merge and the optimizer: add one plan law or port one, and show it needs no plan-only predicate or test. Files: `crates/rheo-reason/src/code_source.rs`, `crates/rheo-reason/src/prose_plan.rs`, `crates/rheo-reason/src/optimize.rs`. Gate: `mentions_is_the_one_dependency_test` still passes and a second predicate fails it; a merge refusal names its blocker; no new plan law carries a private dependency test. Blocked by: no recorded run of the falsifier.

### 7. The crate split

- [ ] **7.1 Remove the second tree.** `Block::from_body(body_from_spec(spec))` routes through `Body`, which duplicates the same statements; add `synth_body::from_spec_block` returning a `Block` directly, re-point one emitter at a time (Rust, then TypeScript, then Python) with the corpus unchanged, and keep `Body` for an expression row only. Files: `crates/rheo-reason/src/synth_body.rs`, `crates/rheo-reason/src/block.rs`, `crates/rheo-rust/src/spec_rust.rs`, `crates/rheo-ts/src/lib.rs`, `crates/rheo-py/src/lib.rs`. Gate: after each emitter the Rust corpus keeps every guardrail 0 and an unchanged exact count; `form_ratchet.rs` and `adapter_ratchet.rs` stay green. Falsifier: an emitter still sends a statement through `Body`.

## Priority 4 — defects with no program owner

Reader/IR laws whose program items 1–2 are complete; a fix lands with its own test and gate, and the fixed record moves to `log.md`.

- [ ] **An assigned triple-quoted value refuses; a tail return is not exact.** The try/else-return and call forms read and re-explain; `x = f"""…"""` in a nested assignment is still cut at the string, and a body that is one `return dedent(f"""…""")` is not exact because its continuation lines are not padded. One span law, not two. Files: `crates/rheo-py/src/lib.rs` (`statement_sequence`, `dedent_logical`). Gate: both bodies are byte-exact and `RHEO_REQUIRE_INPUTS=1` Python gold is unchanged. Blocked by: the string-aware re-indentation must be shared by the joiner and the writer.
- [ ] **A `let` with a braced struct-literal value loses its terminator.** `let page = Page { parts };` followed by a statement is read as one quoted step and re-emits without the `;`, so the next statement is absorbed. `parse_page` now returns `Ok(Page { parts })` directly, but the law is open (the terminator family). Files: `crates/rheo-rust/src/reader_seq.rs`, `crates/rheo-rust/src/spec_rust.rs`. Gate: the brace-literal binding keeps its `;` and the next statement stays separate; Rust corpus unchanged.
- [ ] **A statement's terminator is not in the IR.** A one-binding loop body re-emits as the bare binding; a nested control statement is phrased `returns`; semicolon-free JS gains `;`. The IR must say whether a statement ended, never a guess. Files: `crates/rheo-reason/src/block.rs`, `crates/rheo-reason/src/synth_body.rs`, the writers. Gate: a terminated call stays a step, an unterminated call stays the body's value, and JS canonical spelling is unchanged on the tmpagent corpus.
- [ ] **No spelling for two shapes.** An expression-bodied arrow and a ternary chain keep the writer's form; `let`/`const` and loop-versus-fold are translation choices, not misses. Files: `crates/rheo-ts/src/lib.rs`, `crates/rheo-rust/src/spec_rust.rs`. Gate: a stated spelling exists or the writer refuses by name; no shape is silently re-spelled.

## Live contracts

The standing review laws are [AGENTS.md](./AGENTS.md) rules 1–19; the design contracts this file tracks:

- **One condition grammar** — decision [0160](./docs/decisions/0160-condition-and-loop-grammar.md): a body is a clause list with a value tail; a condition is one grammar (code expression | prose comparison | pattern membership), normalized once; the writer's form is part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the form; an owned collect with no stated form refuses by name.
- **A clause is read whole.** A reduction cue follows at most one owner name; a binary return's trailing words are a destination or a refusal. A truncated reading is a wrong program, even when it compiles.
- **A value mechanism may be a sequence's tail.** A filter or a map after a binding is the body's value, and the clauses before it travel with it as the transform's prefix.
- **A quote is certified by its text.** A fenced value is restated verbatim; a quote with no declared signature infers the mechanism's header, and an opaque quote still refuses.
- **A question mark inside a fence is code.** A construction prompt with `??` in a quoted span is authoring, not an interrogative.
- **A value in statement position is a statement.** A terminated call or `return` is a step; a branch that ends in an exit is bracketed; one scan (`split_clauses`) decides where a clause ends.
- **An arm belongs to its owner.** `try … else …` and `for … else …` are the construct's own arms, parsed inside its clause; a sibling `otherwise` attaches to whatever `when` is open, which is a measured bug, not a design.
- **The sentence is a projection, and it re-reads.** `sentence::of_block` must emit a sentence `project_prose` accepts back to the same `Block`; a string difference is spelling, a Block that does not return is lost structure. `ir_coverage` prints `projection re-read: ok 5231 · lost 0`; equal **4343 · differ 888 · unrepresentable 105** (0176: closure compares structure, layout is canonical). Tree not recorded by the log.

## Measured boundaries (closed)

A boundary is a completed finding, not open work. The full record is in the [2026-12-04 archive](./docs/archive/tasks-2026-12-04.md).

- [x] **10.50 A frontier term is a review item, not a missing definition.** _(measured boundary; closed; see the archive)_
- [x] **10.52 A technical frontier term is used, not defined.** _(measured boundary; closed; see the archive)_
- [x] **10.58 A cue definition widens the term basis, not the deductive core.** _(measured boundary; closed; see the archive)_
- [x] **10.60 The second real-crate audit is canonical; no claim-chain corpus.** _(measured boundary; closed; see the archive)_
- [x] **10.92 No feature-level redundant command in the scanned public CLIs.** _(measured boundary; closed; see the archive)_
- [x] **10.96 A 20-example natural page yields 0 chains.** _(measured boundary; closed; see the archive)_
- [x] **10.103 A logic worksheet's invalid examples are not factual premises.** _(measured boundary; closed; see the archive)_
- [x] **10.110 A pure method alias needs the receiver's type; the parser-only law refuses it.** _(measured boundary; closed; see the archive)_
- [x] **10.113 A real product's line-law preview is ~6%, not 25–50%.** _(measured boundary; closed; see the archive)_
- [x] **10.109 A single-use helper is a distinction, not a redundancy.** _(measured boundary; closed; see the archive)_
- [x] **10.68 A property syllogism is not a kind-of chain; a plural copula is unparsed.** _(measured boundary; closed; see the archive)_
- [x] **10.70 A general colon clause boundary regresses event prompts (measured loser).** _(measured boundary; closed; see the archive)_
- [x] **10.76 Canonical public crates have no dead production module.** _(measured boundary; closed; see the archive)_
- [x] **10.84 Canonical public crates have no duplicate module.** _(measured boundary; closed; see the archive)_
- [x] **10.62 Natural corpora do not chain definitions; real apps are canonical or peephole.** _(measured boundary; closed; see the archive)_
- [x] **10.63 No local ZIM; every available natural text has zero definitional chains.** _(measured boundary; closed; see the archive)_
- [x] **10.64 A natural encyclopedia does not state the chain closure.** _(measured boundary; closed; see the archive)_
- [x] **10.66 A public app is canonical; a textbook taxonomy does not state the closure.** _(measured boundary; closed; see the archive)_
- [x] **10.47 A feature-level code deletion has no safe target in the engine.** _(measured boundary; closed; see the archive)_

## Superseded / dropped

- [x] **10.8 duplicate** — the landed 10.8 (coverage causes) is in the archive; the open copy was stale.
- [x] **The v1 mask** — a recorded loser: the mask had no consumer; the refusals are writer-side. Do not revive it.
- [x] **The R5 geometric bridge** — measured and deleted; reintroduce only with a measured win.
- [ ] **The Phase 2/3 repair search and `MoveLedger`** — parked under 11.2–11.4; the one-order receipt is the current acceptance. A later consumer may revive them.
- **P5.7 the definitional lift** — parked; it activates only when a frozen span and a real lift fixture exist. (Not a separate open item; the task is 11.6.)

## Pointers

Task-order decision: [`docs/brainstorming/2026-12-04-task-order.md`](./docs/brainstorming/2026-12-04-task-order.md). Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions: [`docs/decisions/`](./docs/decisions/). Method: [`docs/brainstorming.md`](./docs/brainstorming.md). Measurements and losers: [`log.md`](./log.md). Test plan: [`docs/testing.md`](./docs/testing.md). Second opinions: [`skills.md`](./skills.md). `audit`/`explain`/`check`/`optimize` are the four verbs this file measures; a failure in any of them over this repository is an engine gap, not a special case.
