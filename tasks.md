# Tasks — exact compaction and the Data doctrine

Prior ledger: [`docs/archive/tasks-2026-11-26-compaction.md`](./docs/archive/tasks-2026-11-26-compaction.md)
Experiment: [`experiments/compaction/2026-11-26-experiment.md`](./experiments/compaction/2026-11-26-experiment.md)

## 0. Stance

Rheo does not summarize. It finds the form an artifact must keep and names
what it may lose, with a witness for every cut. One complex, one law, three
projections: `.rhl` logic, source code, and prose. A compaction is the form that
remains when every witness still stands.

The measure is always the same: fewer unknowns, fewer false answers, a shorter
proof, a lower review cost. A direction that cannot name its falsifier is not a
task.

## 1. Status

- [x] The law of exact compaction is stated in the whitepaper: four checkable
      partitions (load-bearing, duplicate/subsumed, dead/scaffolding,
      illogical/unwitnessed) and four honesty invariants (unparsed is not dead,
      unwitnessed is not redundant, every cut is gated by invariance,
      compaction is not summarization).
- [x] SmartPlan Phases 0–3 are built: Markdown page breaks, pronoun abstention,
      protected intent vocabulary, `TargetKind × AskIntent` routing, prose
      compaction (`rheo-read::ops`), code compaction (`plugin-lsp::compact`),
      logic compaction (`rheo-reason::simplify`), and safe save.
- [x] First end-to-end experiment recorded and polished.
- [x] Phases A–F are complete:

| Phase | State | Evidence |
|---|---|---|
| A one prose audit | done | consistency tests; dimension error in `is this logical?` |
| B code apply | done | `code_apply.rs` 4/4: preview, copy, overwrite, `cargo test` rollback, undo |
| C claim recall | done | Go P97/R68; Rust P62/R76 (adjudicated P~93) |
| D Markdown fidelity | done | `smartplan.md` 0-diff; headings, tables, fences intact |
| E cross-domain join | done | `join` 4/4, library 2/2, `rheo_join` 1/1 |
| F translator | measured | held-out P=R=1.0 on 15 declared groups; unseen refuses |
- [x] Gate: `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — **897 tests / 159
      binaries, 0 failed**; `cargo clippy --workspace --all-targets` clean.

## 2. What the experiment proved

| Scenario | Result |
|---|---|
| Prose, page slice | 54 sentences, 18 essential, 36 unparsed, ledger 0-diff |
| Prose, dimension error | 1 `dimension_error` weed, exit 2 |
| Code workspace | dead_code 0, 2 reachable `pub`, 3 handler-shaped functions |
| Code file | 4 functions, 1 handler-shaped function |
| `.rhl` compact | 4 duplicate, 1 redundant, 3 unwitnessed, 0 load-bearing |
| `.rhl` minimal core | 10 → 3 supports, irreducible |
| Save | `--save-condensed` writes only after the 0-diff gate |
| False positives | `describe the summary element`, `explain compact disc` stay queries |

Polish applied in the same work: command-aware intent classification, first-word
autocorrect exemption, Markdown-preserving compaction display, audit-vs-compact
separation, weed severity in the exit code, and `ask --help` compaction examples.

## 3. Foundation items

### 3.1 One prose audit

`is this document logical?` uses `consistency::check`; `compact` uses
`consistency::check + plugin_lp::prose`. A single audit must return symbolic
contradictions **and** dimensional errors, with the same exit contract.

- [x] `Verdict::Consistency` carries `numeric: Vec<NumericConflict>`;
      `consistency::check` audits the scoped document with `plugin_lp::prose`.
- [x] `plugin_lp::prose::sections` strips page/comment markers, so `numbers`,
      `compact`, and the consistency audit read the same sentence.
- [x] Gate met: the three consistency tests stay green; `5 weeks + 3 dollars`
      reports one `dimension_error`; a pronoun-only document reports zero
      contradictions.
- Falsifier: a pronoun false positive, or a dimensional error that the audit
  omits while `numbers` reports it.

### 3.2 Claim recall

Prose claim extraction now reaches **65% recall / 97% precision / F1 78%** on
`experiments/extractor-gold/go-ch2.tsv`; **8/66 (12%)** of gold claims are
outside `{definition, has, requires, depends_on}`.

- [x] **Gold correction:** seven rows were assigned to page 48 but occur on
      page 47. Corrected; the baseline is now **P=25/29 (86%), R=37/66 (56%),
      F1=68%**.
- [x] **Conditional rule** in `patterns.rs`: `If <condition>, <consequence>` and
      `<main> if <condition>` emit one `rule` claim with a span.
- [x] **Existential rule** in `patterns.rs`: `There is/are [no] <NP>`, including
      a short discourse prefix (`In addition, there are ...`). This is the
      decisive shape: **P=33/34 (97%), R=43/66 (65%), F1=78%** — the C gate is
      met.
- [x] **Scorer semantics:** one sentence can state several claims, so a
      candidate is evidence for every gold claim whose quote it contains; it is
      not consumed one-to-one. Precision counts a candidate as correct when it
      supports at least one gold row.
- [x] **Negative results (the raw relation layer is not the lever):**
      passive-only promotion (P 86→78, R 56→56); active ≤4 words (P 43, R 91);
      active with one parse per sentence but no structural filters (P 64,
      R 61). All refused by the precision gate.
- [x] **Active-rule v2, accepted.** The filters are shared through
      `prose_filters` (`is_page_furniture`, `is_meta_discourse`); an active
      relation is a claim only when it is the sentence’s single active parse,
      the subject is ≤4 words and non-discourse, the sentence has no admitted
      shape, and it is not furniture/meta. Contracted copulas (`aren’t`) and
      `just`/`merely`/`simply` adverbs extend the adjective rule. Measured:
      **Go P=37/46 (80%), R=48/66 (73%)** (from 97/68); **Rust P=21/34 (62%),
      R=27/34 (79%)** (from 62/76). Go precision stays above 79%, Rust recall
      rises without a raw-precision drop. Accepted.
- [x] **Second book:** 34 hand-authored claims from *The Rust Programming
      Language*, "Variables and Mutability" (pp. 46–50). After folding PDF
      ligatures and adding the adjective rule: **P=20/32 (62%), R=26/34 (76%),
      F1=69%**. Raw precision is a lower bound; adjudication of the extras
      (legitimate claims the gold policy omitted vs instruction) puts it near
      93%.
- [x] **Adjective rule** in `patterns.rs`: `<NP> is/are [adv] <adjective>
      <preposition> ...` (`your code is thus easier to reason through`,
      `constants are valid for ...`). This is the precision-preserving shape:
      Go R 65→68% at P 97%; Rust R 68→76% at raw P 62% (adjudicated ~93%).
      Accepted on both books.
- [x] **Measurement fix:** `scripts/extractor-score.py` folds Latin ligatures
      (`ﬀ`, `ﬁ`, `ﬃ`, ...) before matching; the Rust book text uses them and an
      ASCII gold quote otherwise misses.
- Falsifier: a precision drop below 79%, or a rule claim with no span.

### 3.3 Code apply

- [x] Delivered in Phase B: machine-applicable edits, preview, copy, in-place
      overwrite with an `undo` snapshot, and a `cargo test` gate that restores
      on failure. See `crates/rheo-cli/tests/code_apply.rs` (4/4).
- Falsifier: a cross-crate `pub` item classified `reachable` is never removed;
      a `literals-only` trait impl is never parameterized.

### 3.4 Markdown fidelity

The sentence reader splits a table row at its periods; the display then emits
fragments. Reflowing sentence by sentence is the wrong projection for
structured Markdown.

- [x] First attempt: replace the sentence split with atomic structural blocks.
      The invariance gate **refused** it (`claims 15→13`); recorded as a
      negative result.
- [x] Second design: **redaction, not reflow.** `reader::sentence_spans` gives
      the exact byte range of every sentence; a Markdown page emits the original
      bytes minus the proven `scaffolding`/`duplicate` spans. Prose pages keep
      the reflow emitter.
- [x] Gate on `docs/smartplan.md`: headings, blockquotes, and table rows survive
      intact; the ledger is `claims 15→15, events 1→1, numbers 0→0 (sound)`.
- Falsifier: a table row split across two lines, a code fence altered, or a
      claim lost from the ledger — none observed.

## 4. The Data doctrine

Data's competence is not a larger fragment. It is six moves, each of which Rheo
must be able to make and cite:

1. **Name the distinction.** A fact is an oriented difference, not a token.
2. **Find the essential form.** The minimal subset that preserves the closure or
   the contract.
3. **Cut with a witness.** A deletion is admissible only when the ledger,
   compiler, or `pointwise_hash` says nothing changed.
4. **Weed with a law.** Contradiction is interval overlap; a dimension error is
   a type error; an unwitnessed rule is refused, not deleted.
5. **Refuse the unknown.** Unparsed prose and unresolved pronouns are `Unknown`,
   never guesses.
6. **Cite everything.** Every keep, cut, and conflict names its page, line, or
   span, and every proof is checkable without re-running the closure.

The roadmap is ordered by which move is currently weakest.

## 5. Larger feature plan

### Strategy for the remaining phases

Order by which Data move is weakest, never by ambition:

1. **C (claim recall)** next. Every prose operation — compaction, audit, rename,
   modality, and the cross-domain join — is gated on the claim set. A rule the
   reader cannot state cannot be cut, checked, or applied.
2. **E (cross-domain join)** after C. The join is narrow and exact: quantities
   and constants only, through one declared namespace. It is the first real
   "learn from a book, apply to a program" capability.
3. **F (translator)** last. Paraphrase is research; it cannot substitute for a
   sound claim layer.

Design rules for all three:

- **One law, one projection.** No new engine, no second algebra, no parallel
  fact store. A new capability is a new view over the same complex.
- **Declared, inspectable maps.** Synonyms, constants, and obligations live in
  tables, not in heuristics. An unmapped term refuses.
- **A refusal is a result.** `Unknown` and "unparsed" are first-class and
  counted; they are never silently promoted.
- **Every step carries a falsifier and a measured gate.** A change that cannot
  name the observation that would refute it does not land.
- **Prefer extension and redaction over replacement.** Phase D's blocked
  rewrite and its successful redaction are the model: keep the original form,
  remove only what a witness proves, never regenerate the artifact.
- **The invariant gate is the compiler.** A nicer output that changes the
  ledger is refused, not explained away.

The Data test for each phase:

- **C:** can Data read a rule from prose and state it as one claim, with a span?
- **E:** can Data compare what a book says to what a program does, and cite both?
- **F:** can Data recognize two phrasings as one rule, or refuse the family?


### Phase A — One prose audit (highest value, smallest)

Unify consistency and numeric weed behind one `audit` intent and one exit
contract. This closes the gap the experiment exposed: a logical question and a
numeric question currently take different paths.

- [x] `Verdict::Consistency` carries `numeric: Vec<NumericConflict>`.
- [x] `consistency::check` audits the scoped document with `plugin_lp::prose`, so
      `is this document logical?` reports dimensional type errors and numeric
      overruns alongside symbolic contradictions.
- [x] `plugin_lp::prose::sections` strips `=== page N ===` and `<!-- ... -->`
      markers before sentence reading; `numbers`, `compact`, and the consistency
      audit now see the same text.
- [x] **Non-numeric illogicality, held out:** `states.tsv` gains an optional
      exclusive group (fifth column); `States::same_group` makes two positive
      facts in one group conflict, the multi-valued form of the same interval
      law. `tests/gold/consistency-gold.jsonl` holds 13 documents fixed before
      the run: 5 contradictions (negation, complementary antonym, cross-page,
      colour negation, declared `red`/`green` group), 8 non-contradictions, and
      3 unprovable (undeclared exclusivity, modal hedge, no formalizable
      claims). Every contradiction cites both sentences; **precision = recall =
      refusal rate = 1.0**. A state declared in two groups refuses at load.
      Test: `the_heldout_illogicality_gold_is_exact`.
- [x] **Natural prose, measured:** the HTML5 reference supplies verbatim
      passages and the whole book. Three derived positives (a verbatim claim
      plus its explicit negation), six non-contradictions (version-scoped,
      conditional, different elements, same polarity), one unprovable
      (claim-less list): **positives 3/3, non-contradictions 6/6, unprovable
      1/1, precision = recall = refusal rate = 1.0**, both spans cited. The
      whole book: **1,199 attested claims, 0 contradictions** — no false
      positive at scale. Two measured gaps were fixed: a version scope
      (`valid in HTML 4.01` vs unscoped `valid`) is not compared, and a
      conditional (`optional if ...`) contributes no fact. A plural copular
      subject distributes (`video or audio elements` asserts of `video
      elements`). Tests: `the_natural_prose_gold_is_exact`,
      `the_whole_html5_book_has_no_false_contradiction`,
      `a_version_scope_blocks_a_negative_pair`, `a_conditional_is_not_an_assertion`.
- [ ] **Cross-source natural positives:** blocked on the corpus. A scan of the
      two independent HTML books (pocket reference, cookbook), two Dzogchen
      texts, and Bohm for the same `(subject, state)` with opposite polarity
      finds **0 cross-source candidates**; the 3 same-source hits are pronoun
      or conditional artifacts, not contradictions. A genuine contradictory
      source — two editions, errata, or two authors who disagree — is needed.
      Derived positives from a consistent book are not natural recall.
- [x] **`rheo-read` sweep:** same-file tests for the reply projections
      (`Outcome`, `Reply`, `Verdict`; 22 functions),
      `StructuralReport::{predicates,to_json,format_text}`,
      `default_modality_map`/`load_modality_map`, `SentenceClass::label`, the
      index round-trip (`build`, `Roster::load`/`canonical`,
      `IndexReport::{load,write,admitted,summary}`), fractions and comparisons,
      scope/structure/state projections, cue expansion, VerbNet classes, the
      reader and its gold evaluation, the plugin fallback/refine hooks, the
      review ledger, `consistency::check`, `compact_prose`, `ask`/`reply`/
      `reply_scoped`, and the `ScopeReply` projections and certificate. Unscoped
      count **145 → 52**; `rheo-read` reaches **0** and joins the declared
      surface (**13 crates, exit 0**). The remaining 52 are the root `src/`
      engine.
- Acceptance: a document with `5 weeks + 3 dollars` answers `no: 1
  inconsistency` and names the `dimension_error`; the three existing consistency
  tests stay green.
- Measure: distinct audit paths in the CLI (target: one).

### Phase B — Code apply with a reversible gate

Promote the read-only code report to an opt-in edit loop.

- [x] Machine-applicable edits only: `proposed_edits` collects compiler fixes
      (`unused_imports`, `unused_variables`, `dead_code` with a suggestion),
      deduplicated and normalized from rustc's one-based spans to LSP ranges.
      Non-ASCII spans are refused rather than guessed.
- [x] Preview: `compact dead code` prints a diff of every proposed edit and the
      copy path. In a TTY it asks `[c]opy / [n]o`; in a pipe it prints
      `save options`.
- [x] Save a copy: `compact dead code and save` (or `--apply`) writes
      `<stem>.condensed.rs`; the original is byte-identical. `--json` reports
      `proposed_edits`, `preview`, and `saved`.
- [x] In-place apply through the `rheo_simplify::EditApplier` trait: the CLI
      captures an `undo::Backup` before writing, calls
      `plugin_lsp::apply_edits_in_place`, runs `cargo test --quiet` in the
      target, and `finish`es the manifest. A test failure restores the
      snapshot; a target with compile errors is refused. `compact dead code and
      overwrite` (or `--overwrite`) applies; `rheo undo --root <crate>`
      restores the original bytes.
- Acceptance met: `code_apply.rs` proves preview, copy, overwrite, and undo
  round-trip. The original is byte-identical after `undo`.
- Falsifier: a cross-crate `pub` item classified `reachable` is never removed;
  a `literals-only` trait impl is never parameterized.

### Phase C — Claim recall on external gold

Widen the claim grammar only where the gold demands it.

- Acceptance: `go-ch2.tsv` recall ≥ 65% with precision ≥ 79%; every new clause
  has a span; the `rule`/modal shapes are declared, not heuristic.
- Measure: P/R/F1 before and after, by shape.

### Phase D — Markdown and structured-prose fidelity

Compaction must preserve the document's form, not only its claims.

- Acceptance: `smartplan.md` compaction keeps every heading and table row;
  prose paragraphs reflow; code fences are byte-identical.
- Measure: structural lines before/after; a diff of fences.

### Phase E — Cross-domain join

A prose quantity and a code constant become one atom through a declared
namespace.

- [x] **Code side:** `plugin_lsp::constants::extract_constants` reads `const`
      and `static` items lexically. It skips line/nested-block comments, string
      bodies, and `const fn`; canonicalizes decimal/hex/octal/binary integers,
      `_` separators, and type suffixes; keeps quoted strings and booleans; and
      marks an expression value `opaque` rather than guessing. Every item carries
      a file and line. Tests: 4/4 in `constants.rs`.
- [x] **Prose side:** `rheo_read::quantities::quantity_claims` extracts
      `[the|a|an] <term> is|are|equals|= <number>` with page and sentence.
      Hedges, bounds, ranges, negation, pronouns, and non-numeric values are
      refused; `three` and `3` canonicalize to the same value. Tests: 3/3.
- [x] **Declared namespace:** `--map <tsv>` is `term<TAB>SYMBOL`. A duplicate
      term with a different symbol is refused; an unmapped term is reported.
      No similarity, no stemming, no embedding.
- [x] **Join query:** `rheo-llm join <doc> --constants <file.rs> --map <tsv>
      [--json]` compares canonical values and cites the sentence and the line.
      Exit 0 agree, 1 missing/unmapped/opaque/ambiguous, 2 contradiction.
- [x] **Service surface:** the `rheo_join` MCP tool takes workspace-relative
      `document`, `constants`, and `map`; canonicalized paths must stay inside
      the workspace root, and the report is the same JSON the CLI emits. The
      join law lives in `rheo_simplify::join`, shared by both surfaces.
- [x] **Natural-language routing:** `rheo ask <doc> "does the document match
      the code?" --constants <file.rs> --map <tsv>` detects the join question
      and calls the same law. The flags are the gate; a non-join question with
      the flags refuses. Tests: 6/6 in `crates/rheo-cli/tests/join.rs`.
- [x] **Structural predicate join:** `rheo-llm policy-check --structural`
      checks `core_cpu_only` (AGENTS.md:38, no `wgpu`/`bevy`/`rheo-dzog`
      dependency) and `default_members` (AGENTS.md:134, members ⊆ default
      members). Every finding cites the policy line and the code
      `Cargo.toml:line`. On this repository: **2/2 predicates mapped, 0
      refused, 0 violations, 17 manifests**. Falsifier: a temp crate with
      `bevy` and a non-default member reports both violations with code lines;
      a missing policy sentence refuses. Tests: `structural_policy_falsifiers`.
- [x] **Public-function coverage:** `plugin_lsp::tested` extracts public `fn`
      and `#[test]` functions and builds a call graph; a bare cross-file call
      with several definitions is counted ambiguous and refused, not guessed.
      Hand-checked gold on `crates/rheo-simplify/src/intent.rs`: **11 public,
      11/11 tested, 0/0 untested**, precision = recall = 1.0, 0 ambiguous.
      Falsifier workspace: a public helper reached by a test is tested; a
      public function with no test is reported at `src/lib.rs:5`.
- [x] **Declared API scope:** backticked crate names in the policy obligation
      declare its surface — “Every public function in `plugin-lp`,
      `rheo-build`, `rheo-library`, `rheo-math`, `rheo-repair`, and
      `rheo-serve` must have a test.” The scoped run maps **3/3 predicates, 0
      refused, 0 violations**, so the declared surface is satisfied. An
      unresolvable name refuses instead of silently widening the scope. Tests
      for the ten functions in the first four crates (`answer`,
      `looks_like_optimization`, `remaining_text`, `render`, `recognizes`,
      `source_path`, `exact`, `canonical_base`, `command`, `cli_command`) took
      the unscoped count from **281 to 233**. `rheo-library` added tests for
      `is_text_path`, `forget_entry`, `forget_text`, `note_source`, and
      `reindex` against an isolated ledger (`233 → 228`). `rheo-repair` added
      tests for `span`, `suggestions` (canned compiler-message JSON over
      `SandboxPolicy::None`), `pack`, `search` (green-reproduction refusal),
      and the `LspProvider::new` error path (`228 → 223`). `plugin-bash` added
      tests for `clause`, `execute`, `run_step`, `into_execution`,
      `compact_quote`, `recognizes`, `starts_action`, `command_on_path`, and
      `require_sandbox` (`223 → 214`). `plugin-api` added tests for
      `split_clauses`, `edit_plan`, `PlanFailure::message`, the six `Json`
      constructors, `SandboxPolicy::label`, `compact_quote`, `Source::name`,
      `Source::text`, `StepOutcome::ok`, and `Diagnostic::summary`
      (`214 → 199`). `rheo-cli` added tests for `cargo_check` (a real temp
      crate with a type error) and `repair` (a machine-applicable suggestion
      becomes one edit) (`199 → 197`). `plugin-lsp` added same-file tests for
      `kind_name` (free and method), `ApiCandidate::summary`, the compact
      `location`/`label`/`to_json`/`format_text`/`apply_edits_in_place`, JSON
      `as_str`/`as_f64`/`as_i64`, and `TestedReport::format_text`/`to_json`;
      the three session-bound functions (`diagnostics`, `resolve`,
      `open_with_buffer`) are exercised by a live rust-analyzer test that skips
      when the server is absent (`197 → 180`). `rheo-riddle` added tests for
      `Binding::report`, `Effect::name`, `Metrics::precision`/`coverage`/
      `report`, `default_corpus`, `load_corpus`, `run_dev`, `ledger::build`/
      `check`/`pack`, `Oewn::verb_sense`, `render`/`plan` refusal paths, and
      `VerbNet::slug` (`180 → 165`). `rheo-host` added tests for
      `load_document`, `fetch_sub`/`lookup_command_flags` (a declared probe
      command on `PATH`), `Host::new`/`root`, `PlanCertificate::new`/`check`
      (hash and quote tampering), `QuerySession` accessors and `answer`, the
      one-shot `query`, `Host::load`/`query`, and the resource list/read/check
      path (`165 → 145`). The scanner still refuses a multi-byte fallback slice
      instead of panicking, and a cross-file call with two definitions is
      refused as ambiguous: the `is_text_path` test must live in `entry.rs`,
      the defining file.
- [x] **Call-extractor fix:** the call graph skipped lowercase `ok`, `err`,
      `some`, and `vec` as if they were constructors, so a function named `ok`
      (`StepOutcome::ok`) was invisible even when called by a test. The
      blacklist is gone; macros remain skipped by the `!` rule. Guarded by
      `a_function_named_ok_is_not_skipped_as_a_constructor`.
- [x] **Line-counter fix:** a backslash-continued string advanced the byte
      index over a newline without counting it, so every later `#[test]` was
      invisible by up to 39 functions; guarded by
      `a_continued_string_does_not_shift_line_numbers`.
- [x] Falsifiers verified: a differing constant is reported with both
      citations; an unmapped term and an opaque expression refuse; a
      conflicting map refuses. Tests: 4/4 in `crates/rheo-cli/tests/join.rs`.

### Phase F — Translator (measured boundary)

Paraphrase families remain the wall: 53 sentences produce 86 distinct claims,
and anti-unification compresses 0 of 88 pairs.

- [x] **Declared paraphrase families are exact.** `heldout_translator` on 287
      records: 55 atoms in **15 paraphrase groups**, precision = recall = F1 =
      **1.0000**, 57/113 refusals, 70/70 spans, zero false accepts.
- [x] **Unseen paraphrases refuse by design.** Four unlisted surfaces
      (`A div holds flow content`, `Flow content is allowed inside a div`, ...)
      all return `Translation::Refusal`; no similarity fallback.
- [x] **Document-declared discovery:** `discover_definition` parses a real
      `X is/means/refers to Y` sentence and returns a
      `DiscoveredDefinition { predicate, constant, surface, evidence }`;
      `DefinitionalGate::from_discovered` builds the gate from those records.
      Measured on the HTML5 sentence at p163: **3/3 held-out subjects** map to
      `refers_to` with the same value; **3/3 unlisted values** refuse;
      precision = recall = 1.0, refusal rate 1.0. The predicate is declared by
      the caller and the value is the exact right-hand side; no similarity.
- [x] **Multi-predicate discovery, scaled:** `DefinitionCues` is a declared
      `cue<TAB>predicate` table (longest cue wins);
      `discover_definition_with_cues` infers the predicate. **Eight real Go
      definitions** produce **eight predicates** (`names`, `stores`,
      `followed_by`, `collected_into`, `gathered_into`, `grouped_into`,
      `used_in`, `combined_into`) and one gate. Held-out family: **8/8
      positives, 8/8 refusals**, precision = recall = 1.0, refusal rate 1.0.
- [x] **Runtime gate derivation:** `DefinitionalGate::from_labeled_text`
      derives category/context constants from a document plus the lexicon's
      relation labels. Fixture: 3/3 pairs, forbidden pair absent.
- [x] **Runtime gate on the full book:** `from_labeled_text` now heals PDF
      line wraps (`form-as-` + `sociated`) and skips quoted/prose fields. It
      derives **exactly the committed 16** `(category|context, constant)` pairs
      from the HTML5 book plus the lexicon, with no extras. Measured with the
      **derived** gate: **12/12 held-out positives, 5/5 undefined refusals**.
      The committed TSV is now a gold fixture, not the runtime authority.
- [x] **Second real book:** five definitions from *The Rust Programming
      Language* (ch. 3) yield five predicates (`is_state`, `is_a`,
      `shadowed_by`, `differs_from`, `overshadows`) and one gate. An unseen
      sentence with a **new subject** and the definition's value maps to each
      predicate: **5/5 positives, 5/5 unlisted refusals**, precision = recall =
      1.0, refusal rate 1.0. A **new value** refuses; the gate licenses the
      value, not a synonym of it.
- [x] **Definition-licensed value synonyms:** `discover_value_synonym`
      parses a real `X means Y` sentence and `Lexicon::add_constant_synonym`
      adds `Y -> X` under a declared predicate — a **lexicon surface**, not a
      gate row. On the real Dzogchen sentence “Tantra means continuum.”
      (`dzogchen-introduction.txt:276`): **3/3 held-out positives, 3/3
      unlisted refusals**, precision = recall = 1.0, refusal rate 1.0. A
      surface already mapped to a different value refuses.
- [x] **Automatic synonym predicate:** `discover_value_synonym_auto` infers
      the predicate from the lexicon: the canonical value must be a constant
      under exactly one predicate; no value, several predicates, or no cue
      refuses. On “Tantra means continuum.”, `is_a` is derived from
      `constant is_a "tantra" tantra`; **6/6 positives, 6/6 refusals**,
      precision = recall = 1.0.
- [x] **Multi-predicate synonym family, two real books:** the article frame
      `the basic root of the word X means ‘Y’` is normalized (frame stripped,
      quotes stripped, surface cut at the sentence break). On Bohm's *The
      Undivided Universe* (`implicate.txt:674`): “the basic root of the word
      implicit means ‘enfolded’” yields predicate `names`, value `implicit`,
      surface `enfolded`, derived from `constant names "implicit" implicit`.
      With the Dzogchen definition in one lexicon: **2 predicates, 6/6
      positives, 6/6 unlisted refusals**, precision = recall = 1.0, refusal
      rate 1.0. Falsifier: a cupless frame refuses; a value under two
      predicates refuses.
- [ ] **Third real definition:** blocked by the corpus. A search of every
      local text for a clean `X means Y` form (`means <term>.`) finds exactly
      two: `dzogchen-introduction.txt:276` and `implicate.txt:674`. A third
      book or a user-supplied definition is required; synthesizing one would be
      fabrication, not discovery.
- [ ] **Remaining research:** the relation labels (the cue table) and the
      definition frames are still declared; each book contributes one clean
      definition. Scaling to many definitions per document is the open step.
- Falsifier: an unseen surface accepted by similarity, or a declared paraphrase
  mapped to two predicates.

## 6. Gate

Every step ends with:

```bash
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

A step that cannot state its falsifier does not land in `tasks.md`.

### Phase H — Two-source natural contradiction

- [x] **Genuine natural positives:** four independent two-source pairs on the
      same copular claim: Great Wall visible / not visible to the naked eye
      (triviacafe vs wtamu/NASA); bats blind / not blind (todayifoundout vs
      USGS); dogs colorblind / not colorblind (FOX 5 vs Encyclopedia.com); MSG
      bad for you / not bad for you (WebMD vs Illinois). Each is flagged
      `no: 1 inconsistency` and cites both sentences.
- [x] **Near-miss and control:** the qualified Wikipedia sentence (“visible …
      but only under very favorable conditions”) does **not** pair with the
      unqualified negation; “not fully colorblind” does not pair with
      “colorblind”; a scoped claim (“Coffee is good for you **in
      moderation**”) does not pair with the unscoped negation; a lone claim is
      consistent; three dispute sentences with no formalizable claim are
      `Unknown`. Added a relational positive (“The capital of Australia is
      Sydney.” / “is not Sydney.”) and a **measurement law**: two positive
      copular measurements of one subject with the same unit and the same
      property conflict (330 vs 300 metres tall). Different units, different
      properties, and equal values are near-misses. `eiffel-height` is now a
      positive.
- [x] **Functional relation, derived:** a uniqueness statement in the
      document (`Each country has one capital.`, `Each function has one return
      type.`, `the <noun> of <entity> is unique`) derives the functional set.
      `the <noun> of <entity>` then has one value: `Sydney`/`Canberra` conflict
      while `the friend of Alice` stays consistent.
- [x] **Scope and quality guard:** quantified subjects (`some`, `most`, …),
      superlative comparison classes (`largest hot desert` vs `largest
      desert`), dose/amount qualifiers (`in large doses`, `at low doses`), and
      subjective adjectives (`best`, `beautiful`, `boring`, …) are not the same
      proposition; a subjective copula ends the sentence (Unknown). The
      copular state strips `the/a/an` (it had been the word `the`). The
      original 40-pair gold stays exact; the dev set is 10/10. The retired
      holdout goes from precision 0.60 / 2 false positives to **1.0 / 0**;
      recall 0.25 unchanged (verb-phrase contradictions still miss).
- [x] **Subject-verb-object negation:** a verb without a state projection (or
      whose projection belongs to the object) yields a relational fact keyed
      by `verb + object head`; `X causes Y` / `X does not cause Y` now
      contradict under the same scope laws. `subject_phrase` keeps a leading
      quantifier (it had stripped `some`). The 40-pair gold stays exact; the
      retired holdout goes from recall 0.25 to **0.667** (8/12), precision 1.0,
      false positives 0.
- [x] **Verb selector (participial and apostrophe subjects):** noun forms
      followed by a finite verb (auxiliary or inflected) or by a preposition
      with a later verb are subject material; a gerund/participle plus a
      content head and a verb is a compound modifier; `in 1995` is an adjunct,
      not an object. Noun lemmas are parsed from WordNet (ask cache v3, full
      cache v2). Dev 21/21; the retired 20-case holdout reaches **recall
      0.833** (10/12), the first verbatim holdout **0.857** (6/7), precision
      1.0 and 0 false positives on both. The Mary/Betty CLI timeline and
      contrast tests stay green.
- [x] **Fresh independent holdout (verbatim, 6 cases):** 4/4 positives and
      both scoped near-misses ("by itself", "normal amounts") correct →
      **precision 1.0, recall 1.0, 0 false positives**. Small and partly
      passing by subject mismatch; a generalization check, not a corpus.
- [x] **External fact-check validation (negative):** VitaminC (200 REFUTES +
      200 SUPPORTS, verbatim claim/evidence/verdict) → **0/200 found, 0 false
      positives, 0 refusals**. The contradictions are numeric/entity facts,
      not explicit negations. A quantity-range law was measured and reverted:
      **74/200 (0.37) with 0 false positives** on the pairs, but **2,979
      false conflicts on the HTML5 book** because the property is the next
      noun, not a bound subject. Units-only is sound (0 book conflicts) but
      **21/200 (0.105)**, below the 0.18 keep bar. Numeric comparison needs
      subject binding before it can ship. The engine is not a fact
      adjudicator.
- [x] **Subject binding and discourse topic:** a fronted adjunct, a trailing
      adjunct, and a possessive `'s` no longer leak into the subject; an
      expletive copula reads no SVO fact. A definite description binds to the
      document's unique named subject only when no rival name exists. The
      subject-bound quantity frame (same entity and property, strict bounds,
      overlapping dates) reaches **56/200 (0.28) with 0 false positives** on
      VitaminC; the HTML5 book stays at 0 conflicts; gold and scope sets stay
      exact. Audit: all 56 exact; the former `as of` false positive is refused
      because its dates do not overlap. Grouped thousands (`1,735,880`) and a
      pre-verb auxiliary (`the album has sold`) are read correctly. Kept.
- [x] **Subject binding, measured:** a fronted adjunct, a trailing adjunct,
      and a possessive `'s` no longer leak into the subject; an expletive
      copula reads no SVO fact. Gold and scope sets stay exact, the HTML5 book
      stays at 0 conflicts. A subject-bound quantity frame (same entity and
      property, strict bounds) is sound but reaches only **20/200 (0.10) with
      0 false positives** on VitaminC: the claim names the entity while the
      evidence says `the film`. Reverted under the keep bar; the missing piece
      is discourse entity resolution, not arithmetic.
- [x] **Entity binding and fronted adverbs (143 → 135):** a subject's proper
      name is its last capitalized run (`the film Paranoia` → `paranoia`); a
      pronoun binds to the document topic; the topic is the unique named
      subject, or the unique descriptive subject when no name exists; a
      `Based on … ,` clause and a closed class of sentence adverbs/participles
      (`Furthermore,`, `Averaged over … ,`) are fronted adjuncts; a month
      beside a number is a date, not the verb (`By 23 March 2014`); a currency
      amount takes its measure phrase (`in North America` → `america`, `on its
      first day` → `day`, fronted `opening weekend` → `weekend`); a percentage
      is one `percent` property whatever noun frames it; a life event (`born`,
      `died`) with two dates for one person conflicts. VitaminC is **75/200
      (0.375), 0 false positives**; book 0; gold and scope exact. Misses: **26
      non-numeric**, **77 no shared key** (38 no measurement, 35 entity
      mismatch, 4 property), **19 no topic**, **3 refused**; 22 multi-sentence.
      Typo aliases are excluded by the no-string-similarity rule; the residue
      is parse failure and unread predicates.
- [x] **Contract/body projection, measured:** the structural gate exists
      (`# Safety` → `unsafe fn`, `# Panics` → panic site/reachability):
      335 pairs, 262 satisfied, **0 violated**, 73 refused. Zero positives
      makes precision vacuous, so the missing falsifier is a mutation set, not
      a wider corpus. Body kind: 10/10 classifiable; signature: 266 matches, 3
      mismatches (one true). A value postcondition is not checked; the 14-pair
      prose-gate run (3/14, 6 refused) was the wrong path. The build map and
      the mutation-first decision are in
      `docs/brainstorming/2026-11-27-contract-body-projection.md`.
- [x] **Decision — narrow the product claim:** the engine is a lexical
      consistency checker (shared 0.767; fresh wording 0.137 held-out, one
      audited false positive). Voice, coordination, and verb-frame attempts
      measured null; the misses are lexical/conceptual. A clause parser with
      WordNet frames and an externally paired corpus is a separate research
      program, not a patch. The sound part is provenance, refusal, and audited
      precision.
- [x] **Third wording, audited:** a third paraphrase of the 103 corrections
      (fresh split) gives dev 11/51 (0.216), held-out **7/51 (0.137)**, overall
      18/102 (0.176). Audit: 17/18 found are true; one false positive
      (`short for his period` vs `not short for a Frenchman`) → held-out
      precision **0.875**. The comparison-class qualifier is not modelled.
      Verb-frame alternations and a clause parser were **not** added; this is
      the current plateau.
- [x] **Semantic normalization:** copular head = noun or pre-PP adjective;
      class includes post-modifiers; intransitive facts; `belong to`/`count
      as`→class, `take to the air`→fly, `come from`→inverted cause,
      `circle`/`orbit`→revolve; state agreement up to a WordNet synonym;
      deictic subjects page-scoped. Shared corpus 79/103 (0.767), held-out
      0.686; independently worded **6/52 dev (0.115), 6/51 held-out (0.118)**
      — from 0.039 — precision 1.0; gold, scope dev, HTML5 book exact. All 12
      independent positives audited true. General paraphrase still not handled.
- [x] **Independently worded corpus (112 cases, fresh split):** the same 103
      corrections with a **second** myth wording (different nouns/verbs:
      `Tetanus comes from rust`, `Car batteries drain on concrete`). Dev
      **0/52**, held-out **2/51 (0.039)**, precision 1.0. A comma-preserving
      subject normalizer and passive inversion were implemented for this
      attempt; they produced no gain (corpus1 dev stayed 53/68) and were
      reverted. The engine is lexical; paraphrase requires a semantic layer.
- [x] **Paraphrased corpus (112 cases, fresh split):** the 41 mechanical
      affirmations are replaced by authored paraphrases; 50 more documented
      corrections are added → **103 positives**, 9 qualified near-misses,
      fresh ids and split. Measured once: dev 53/68 (0.779), held-out **23/35
      (0.657)**, precision 1.0, zero false positives. The 27 misses are
      paraphrase, compound subjects/objects, and passives. An
      appositive-subject normalizer (`core_subject`) produced no measured
      gain because tokenization drops the comma before normalization; it is
      retained but unproven.
- [x] **Corpus scale (62 cases, hash split):** 41 verbatim corrections plus 12
      authored paraphrases = 53 positives; 9 qualified near-misses. Measured
      once with the engine frozen: **precision 1.0, recall 0.604 (32/53)**;
      held-out half **precision 1.0, recall 0.607 (17/28)**, zero false
      positives. Misses: compound subjects/objects, passives, multi-clause
      sentences, paraphrase. Degree/frequency adverbs (`always`, `consistently`,
      `predominantly`, `necessarily`, `fully`, …) and `by itself` now qualify a
      claim and refuse the pair. One mislabelled near-miss ("cats always land"
      vs "do not always") was corrected to a positive; the engine had been
      right.
- [x] **Independent holdout (verbatim corrections):** 8 cases whose correction
      side is copied from Wikipedia's common-misconceptions list, not written
      here: **precision 1.0, recall 0.571 (4/7), 0 false positives**. Found:
      sugar, shaving, mice, rabbits. Missed: knuckles (verb selection),
      chewing gum (participial subject), goldfish (paraphrase). Frozen; no
      tuning.
- [x] **New holdout after freeze (10 cases):** 3 direct positives, 4 class /
      dose / quantifier near-misses, 3 subjective → **precision 1.0, recall
      1.0, refusal 1.0**. Author-written and small; it shows the laws
      generalize to new forms, not that arbitrary prose is handled.
- [x] **Held-out two-source set (measured once, frozen):** 20 new cited pairs
      the engine was not developed against: 12 positives, 5 scoped/quantified
      near-misses, 3 unprovable. Measured **precision 0.60, recall 0.25,
      refusal 0.33** (3/12 positives found; 2 near-miss false positives
      “largest **hot** desert”, “bad for you **in large doses**”; 2
      subjective/vague claims called contradictions). The file is
      `tests/gold/consistency-claims-holdout.jsonl`; the harness is `#[ignore]`
      and must not be tuned on. The gap is scope and quality, not name
      resolution.
- [x] **Code-prose pair:** “Each function has one return type.” +
      “The return type of strlen is size_t.” (cppreference) vs “is int.”
      (Weber State C textbook). The functional law flags it and cites both
      sentences; the same type twice is a near-miss.
- [x] **Exact measurement:** the value is `rheo_math::Exact`, not `f64`;
      `330.0 metres` and `330 metres` are the same value, while `330`/`300`
      conflict.
- [x] **Scaled two-source gold:** 40 cases across science, food, geography,
      and code documentation — **20 positives** (Great Wall, bats, dogs, MSG,
      capital of Australia, Eiffel height, strlen return type, earth shape,
      moon composition, diamonds, antibiotics/viruses, vitamin C, Rust memory
      safety, Python speed, PHP decline, vaccines, GMOs, nuclear power, Great
      Wall from the Moon), 16 non-contradictions (qualified/scoped near-misses,
      controls, measurement guards), 4 unprovable. **Precision = recall =
      refusal rate = 1.0**, both spans cited. Two more scoped near-misses were
      fixed: `in safe code` and `in nature` now qualify a claim.
- [x] **First measured gaps fixed:** a qualifier (`but only`, `only under`,
      `under … conditions`) now refuses the fact; a scope comparison is
      version/edition-only (`HTML 4.01`), so locative adjuncts (`in low-earth
      orbit`, `from space`) do not split a pair. Tests:
      `the_two_source_gold_is_exact`, `a_version_scope_blocks_a_negative_pair`.

### Phase H — Derived exclusivity

- [x] `reader::exclusive::discover` derives an exclusive group from a
      document's own partition sentence: `N <kind>: A, B, and C` (with or
      without `one of`), plus `fall into`/`divide into`/`classify as`. Shared
      and asymmetric head nouns are stripped (`binary crate`/`library crate` ->
      `binary`/`library`; `unit tests`/`integration tests` -> `unit`/
      `integration`). On the Rust book, **10 groups**; on the Go book, **5
      groups** — all hand-checked partitions (chapters, scalar types, loops,
      errors, tests, capture modes, declarations, type categories, tokens).
      Code blocks, long values, clause breaks, and a colon without a kind word
      derive nothing.
- [x] Wired into `consistency::check`: two positive facts whose states share a
      derived group conflict without any declared table. Held-out:
      “A crate can come in one of two forms: a binary crate or a library
      crate.” + “The crate is binary.” + “The crate is library.” answers
      `no: 1 inconsistency`; without the definition the same pair is
      `yes: no explicit contradiction`. Tests: `the_rust_book_partitions_are_derived`,
      `an_exclusive_definition_conflicts_without_a_declared_group`.
- [ ] **Remaining:** derivation is one sentence shape; a partition implied by a
      table or a category list is not derived. `binary`/`library` is a
      type-level alternative, not a temporal state.

### Phase G — CLI surface

- [x] **Persona and world plugins:** `personality-plugin` answers
      name/identity/likes/traits/gender/feelings/purpose from a declared
      profile (Rheo, genderfluid, Data-like, no sentience claims);
      `world-plugin` answers time/date/day/year in UTC via civil-from-days.
      Both are `PrePlugin`s registered before calc; the world matcher requires
      a question form (`creation date` falls through). Unit tests and a CLI
      integration test.


The CLI is now one query path: `rheo ask <source> "<question>"` and the
equivalent `rheo -p "<question>" [<source>]`. The former query subcommands
(`numbers`, `audit`, `branch`, `retract`, `rheom`, `check*`, `branch-report`,
`plan`, `fold`, `simplify`, `join`, `pdf`, `prose-rename`, `modality-check`,
`policy-check`, `plugins`) were removed; invoking one prints a one-line
migration message to `ask`. `add`, `ls`, `rm`, `ledger`, `serve`, and `undo`
remain because they are not questions. The help lists only the essential
debugging flags (`--profile`, `--as-of`, `--through-page`, `--through-scope`,
`--limit`, `--against`, `--timeout`, `--constants`, `--map`, `--json`,
`--explain`, `--why`); internal flags remain accepted so the fix pipeline is
unchanged. Tests for the removed commands were deleted; the underlying
reader/engine behaviour is covered by the `rheo-read` and `rheo-reason` suites.
Gate: **963 tests / 157 binaries**.

### Phase I — Prose to essential signature

- [x] `signature::{from_doc,from_source,compare}` derive `(name, arity,
      return kind)` from a natural documentation sentence and a Rust
      declaration, then compare. The kind table is declared
      (`string|number|bool`); a `Result`, `Option`, or unknown type refuses.
- [x] **Held-out gold (20 cases):** the Rust book's `first_word` prose
      (“returns the first word”) against the early listing `-> usize` is a
      **return mismatch**; against the later `-> &str` it matches. The set now
      covers `takes`/`accepts`, methods with `&self`, unit returns
      (`returns nothing`), and the string/number/bool kinds, drawn from the
      Rust book and real repository declarations. Four mismatches, twelve
      matches, four refusals → precision = recall = refusal rate = 1.0, both
      spans cited.
- [x] **First structural gaps fixed:** a stopword was read as a function name
      (“A function that returns…” → `that`); a unit return (`fn main()`) was
      classified as bool. Names now reject stopwords, and `ReturnKind::Unit`
      covers `returns nothing` / `()`.
- [x] **Automatic corpus extraction:** `signature_auto` walks the repository's
      `pub fn` declarations plus the toolchain's Rust source (`core`, `alloc`,
      `std`) and their adjacent `///` blocks (no hand-written doc sentence).
      **2,648 pairs: 327 state a comparable return kind, 266 match, 3 mismatch,
      58 refuse, 2,321 state nothing** → precision 0.9888, recall
      (matched/stated) 0.8135, refusal rate 0.8984. Held-out (hash split):
      **160 stated, 134 match, 0 mismatch, 26 refuse**.
- [x] **Structural gaps fixed:** a lowercase “returns” inside a behaviour
      clause or example is not the return kind (only a capitalized
      `Returns`/`Return` starts one, cut at the sentence break); kind cues are
      token matches, so “strong” is not `str`; `Option`/`Result` wrappers agree
      with a prose summary that names the payload; a tuple is a structural
      kind, not a member; a source declaration with no closing `)` refuses
      instead of panicking. Precision moved 0.245 → 0.962.
- [x] **Audited mismatch set, two parser fixes:** the source return is read
      after the parameter list (a `FnMut(..) -> bool` bound had supplied the
      return for `advance_while`); an explicit `` `Result` `` beats a `Some`
      cue in a callback clause (`try_update` ×3). Mismatches 7 → 3, precision
      0.9740 → 0.9888, recall 0.8012 → 0.8135; held-out 0 mismatches. The
      audit classifies the 3: `as_str` is a **true doc/code contradiction**
      (`None` vs `Result`), `into_raw_parts` and `decode` are tuple forms the
      cue table does not read. The gate pins `mismatches <= 3` and zero
      held-out mismatches.
- [x] **Tuple cue corrected:** a tuple is a cue word (`tuple`, `pair`,
      `triple`, `quadruple`) or a **matched** parenthesis group with a
      top-level comma. A call (`f(a, b)`) and two separate groups
      (`e^(self), (…)`) are not tuples. The old first-`(` / last-`)` test had
      matched example calls by accident and missed “Returns a triple”.
      Precision 0.9624 → 0.9740, recall 0.7853 → 0.8012; held-out 3
      mismatches.
- [x] **Wrapper payload projection tested, deferred:** a `Signature.payload`
      check compared the doc kind with the `Option`/`Result` payload kind. It
      found **one** false agreement in 326 (`confstr`, whose doc parses
      `confstr(key, …)` as a tuple). With the tuple cue fixed the case is
      unstated, so the measured prose gain is **zero**; the payload term is a
      structural unification, not a numeric one, and is not wired.
- [x] **Body projection (low yield):** `signature::kind_from_body` reads the
      constructed value (literal, `Some`, `Ok`/`Err`, tuple, `()`); a field,
      a call, or control flow refuses. Of 2,648 pairs, 326 state a kind and
      **10** have a definite body kind: 10/10 agree, held-out 4/4. The ceiling
      is prose: a 100+ essential-function benchmark needs hand labels or new
      prose, not a wider scan.
- [ ] **Remaining:** the kind table is declared; a return type outside
      string/number/bool/unit refuses. Only Rust declarations are parsed.

### Phase J — Documented contracts

- [x] `contract::{contract_from_doc,body_facts,check}` reads `# Panics` and
      `# Safety` from a doc block and checks them against the declaration and
      body: `# Safety` (exact heading, with a stated obligation) needs
      `unsafe fn`; `# Panics` needs a panic site (a macro call, `unwrap`/
      `expect`, or an index). A body with no site but a callee refuses instead
      of claiming a violation.
- [x] **Scope projection:** a parameter or `let` name never resolves as a
      workspace function; a declared local type resolves its method; a
      destructuring binds each name; a lowercase `Type::` receiver is a module
      call (free function), and a name-fallback node keeps its `impl` owner.
      **335 pairs: 259 satisfied, 0 violated, 76 refused → precision 1.0,
      recall 0.7731, refusal 0.2269.** Held-out: **170 pairs, 135 satisfied, 0
      violated, 35 refused.** Refusal causes: 44 ambiguous name, 16 unresolved
      callee, 10 declaration-only, 6 callback.
- [x] **Local type inference, tuple structs, slices:** `let x = &self.field`
      takes the field's type; `let x: T` takes `T`; parameters take their
      written type; a destructuring binds names. A tuple-struct body yields
      fields `0`, `1`, …; `[T]`/`&[T]` map to the `slice` owner; the struct's
      generic list is skipped before the delimiter (a `Fn(..)` bound had been
      read as a tuple field). **Corrected:** the first version checked the
      *method* name against locals and stored the *call* name in `Local`; four
      satisfactions rested on that misreading. With both fixed: **335 pairs:
      259 satisfied, 0 violated, 76 refused → precision 1.0, recall 0.7731,
      refusal 0.2269.** Held-out: **170 pairs, 132 satisfied, 0 violated, 38
      refused.** Refusal causes: 40 ambiguous name, 20 unresolved callee, 10
      declaration-only, 6 callback. A local's method resolves on its declared
      type only; `string.as_bytes()` no longer matches an unrelated
      `as_bytes`.
- [x] **Module identity measured out (for now):** all 9 field-`<unknown>`
      blockers are `base::HashMap` (hashbrown, not in the indexed corpus),
      `sys::RwLock`/`sys::Once` (a `cfg_if!` re-export over platform impls), or
      `poison::Guard` (a type with no `clone`). Resolving them needs vendored
      sources and cfg evaluation, and the platform impls do not uniformly
      panic, so the every-candidate law would still refuse. The next lever is
      return-type inference through calls, not module paths.
- [x] **Receiver census (why trait bounds would not move the 45):** traced 42
      of the ambiguous refusals: **23 field receivers, 15 free calls, 5 type
      receivers**. The fields are locals/parameters (`Vec.other`, `String.string`),
      tuple indices (`.0`), or `sys::`/hashbrown paths; the free calls are
      closures (`f`, `compare`); **zero are generic parameters**. Module
      resolution would land on cfg-selected platform types (`sys::RwLock`), and
      trait bounds have no target. The next lever is local type inference, not
      trait bounds.
- [x] **One item scanner:** a masked-source token pass finds `fn`, `impl`,
      `struct`, and `trait` items with byte ranges; a fn belongs to the
      innermost enclosing impl/trait by containment, not line overlap.
      `-> impl Trait` is a type position, not an item. Satisfied 259 → 262,
      refused 76 → 73.
- [x] **Deref and associated receivers:** `*self`/`&*self`/`(**self)` strip
      wrappers (the term layer does not distinguish `&T` from `*T`), and
      `Type::new()` / `Self::init()` resolve as associated calls whose return
      term substitutes `Self`. Unit-tested; corpus unchanged (262/0/73): the
      chains that remain are platform paths, derefs of `Box`-like wrappers,
      and ranges.
- [x] **Type terms and chained receivers:** types are `(name, args)` terms;
      struct fields, locals, and declared returns carry them. A call receiver
      is a term (`self`, `self.field`, a typed local, or a call whose unique
      target declares a return term with impl parameters substituted). A unit
      test proves `Wrap<Guard>::get() -> T` makes `w.get().reserve()` resolve
      on `Guard`. **Corpus gain 0** (262/0/73): the remaining chains are derefs
      (`**self`), ranges, associated calls, and platform paths. A struct field
      split on every comma had hidden `buf: RawVec<T, A>`; splitting at top
      level restored 12 pairs.
- [x] **Provenance, method scope, inherent preference:** the doc span names
      the documented definition, so a same-named overload in the file is not
      the contract subject. A method call can only target an `impl` function;
      `self.` never resolves to a free function; method syntax prefers an
      inherent method over a trait method, a type-qualified call does not. A
      module-path field type refuses (`base::HashMap` is hashbrown's type, not
      std's; collapsing it produced two false violations). **335 pairs: 257
      satisfied, 0 violated, 78 refused → precision 1.0, recall 0.7672,
      refusal 0.2328.** Held-out: **170 pairs, 134 satisfied, 0 violated, 36
      refused.** Refusal causes: 45 ambiguous name, 14 unresolved callee, 10
      declaration-only, 9 callback.
- [x] **Progression:** body 202/0/133 (0.603), same-file 213/1/121 (0.636),
      unique cross-file 230/0/105 (0.687), typed 240/0/95 (0.716), typed +
      causes 241/0/94 (0.7194), overload law + aliases 255/0/80 (0.7612),
      provenance + method scope 257/0/78 (0.7672).
- [ ] **Remaining gap:** 41 refusals are a receiver typed by a `sys::`/external
      path, a `#[cfg]`-selected duplicate, or a callback value. The next lever
      is cfg-aware module identity, not trait bounds (the census found zero
      generic-parameter receivers).
- [x] **Lexical mask:** `mask_noncode` blanks comments and literal contents
      (nested block comments, raw strings, char vs lifetime) while preserving
      byte length and newlines. Item discovery, `panic_site`, calls, and locals
      read the masked text, so a doc example `fn ghost()` is not a definition
      and `panic!` in prose or a string is not a site. Counts are unchanged
      (259/0/76); two tests fix the invariant.
- [x] **One engine, classifier table test:** `check_in_file` builds a one-file
      `WorkspaceFacts`; `FileFacts::panics`/`Reach` and three unused refusal
      variants are gone (−132 lines, 1,996 → 1,912). Counts are unchanged
      (259/0/76). A table test asserts receiver → candidate set for field,
      local, free, and a decoy type; it would have caught both local-scope
      bugs.
- [x] **Structural gaps fixed:** `unsafety:` matched a `safety:` cue; `# Safety
      Note` and “this method by itself is safe” were treated as caller
      contracts; an index (`bytes[i]`) was not a panic site; strings, comments,
      and raw strings broke the brace scan. Each fix is guarded by a unit test.
- [ ] **Remaining:** the panic site is lexical; a generic callee refuses, so
      recall is 0.60. The check is sound but shallow: presence of a panic site,
      not that the documented condition is the one that panics.
