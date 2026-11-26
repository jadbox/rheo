# Tasks — self-improvement loop

Prior ledger: [`docs/tasks-archive/2026-11-27-tasks.md`](./docs/tasks-archive/2026-11-27-tasks.md)

## 0. Stance

Rheo is a work tool. Self-improvement is evidence, not vibes. A direction is
admitted only when it reduces work or increases trust: fewer unknowns, fewer
false answers, a faster gate, or lower review cost.

## 1. Self-observation

- [x] `scripts/self-audit.py` collects work observations with spans:
      TODO/FIXME, large files, unused allowances, clippy warnings, test failures.
- [x] Baseline: 22 observations (20 large files, 2 `#[allow(dead_code)]`).
      False positives from grep examples and a generated `todo!()` string were
      removed by tightening the scanner.
- [x] Store the ledger under `experiments/self-improve/audit.jsonl`.
- [x] Rank by impact/cost tiers, not a scalar or count: TODO/FIXME high/low,
      clippy error high/low, dead code medium/low, large files low/high.

## 2. Self-repair

- [x] Worktree harness: a detached sibling worktree gets one probe, Rheo
      repairs it, and the result is recorded. Main is untouched.
- [x] Three mutants from Rheo's own code (missing `HashMap`, `BTreeMap`,
      `VecDeque` imports): 3/3 fixed in 1.18 s, 0.93 s, 0.29 s warm.
- [x] Ten import cases (collections, sync, path): 10/10 fixed in 0.18–0.71 s.
- [x] One refusal case: missing function with no suggestion; Rheo returns
      `unknown: no attested repair`, recorded as a case.
- [x] Structural missing-`pub` mutant: fixed in 15.74 s with the gate
      (`cargo test -p plugin-calc`), recorded as `gate: true`.
- [x] Second structural kind, a wrong type (E0308, owned `String` where `&str`
      is expected): fixed in 7.84 s, gate green.
- [x] Fourth structural mutant in a third crate: an extra argument in
      `rheo-serve` (E0061) is fixed in 13.85 s by rustc's "remove the extra
      argument" (inserted 0, attempt 1); the diff is empty and
      `cargo test -p rheo-serve` passes. Structural coverage is now three
      crates: plugin-calc, rheo-read, rheo-serve.
- [x] Third structural kind in another crate: an extra argument in
      `rheo-read` (E0061) is fixed in 9.23 s by rustc's "remove the extra
      argument" (inserted 0, attempt 1), the diff is empty, and
      `cargo test -p rheo-read` passes. The worktree gate links the local
      `corpora/` and `training/` entries; without them the held-out prompt test
      fails below its 0.60 floor, so a gate in a bare worktree is not
      representative.
- [x] Smallest green candidate first: rustc's machine-applicable suggestion is
      merged with the LSP actions and ordered by inserted text, so a deletion
      outranks an insertion. The widened `pub` variant is a fallback and queues
      behind `pub(crate)`, which keeps the single-crate test green while the
      cross-crate case still widens. The E0308 case now chooses "try removing
      the method call" and the final diff is empty. Before the ranking it chose
      `&question.to_string()` (green, gated, not minimal). The ranking holds for
      all three structural cases. The harness `PATH`
      omitted rust-analyzer; with the host `PATH`, the hint is found. The
      provider also escalates rust-analyzer's `pub(crate)` candidate to `pub`
      when the red/green oracle demands it.
- [x] Manifest-first LSP detection: a Cargo workspace with helper `.py` files
      is Rust, not Python; test added.
- [x] Every repair run writes `--trace FILE`: attempt, source, title, fallback,
      inserted text, edit count, files, and `chosen`. The order the oracle saw
      is now data: E0603 tries "Remove all unused imports" twice and
      `pub(crate)` twice, then chooses the widened `pub` (fallback 1); E0308
      chooses "try removing the method call" (inserted 0) on attempt 1; an
      import case chooses its compiler suggestion on attempt 1. Traces are
      retained in both structural and import rows.

## 3. Self-learning

- [x] Case bank: ten import repairs, one refusal, and four structural repairs
      (visibility, wrong type, two extra-argument cases) across
      `self-repair.jsonl` and `self-repair-structural.jsonl`.
- [x] Structural retrieval: `scripts/self-retrieve.py` filters all retained
      cases by diagnostic, language, and oracle; E0603 now returns the
      visibility case, E0425 the import cases. No string similarity.
- [x] Retrieval also keys on rule, relation, and schema. The bank is 42 cases:
      20 definition rows (`definition_selection/property/term-definition`),
      7 scope-fold rows (`scope_quantifier/coverage/scoped-property`), and 15
      repair rows (11 import/refusal, 4 structural).
- [x] The bank is 42 cases: 20 definition rows, 7 scope rows, 11 import or
      refusal rows, and 4 structural rows.
- [x] Second retained family, from real runs: `scripts/self-language.py`
      replays the two self-knowledge runs and re-runs the seven scope tests,
      timing each. Scope result: 7/7 pass, 0.02–0.24 s. The answer gap
      (`empty_and_unindexed_scopes_are_unknown`) is now retrievable by
      `--schema scoped-property`.
- [x] The bank is a gate, not an archive: `self-language.py --check` compares
      each family with `language-baseline.json` (contract 10/10 clean and
      supported; full docs 10 clean / 10 supported; scope 7/7) and exits 1 on a
      drop. Falsifier: a baseline of 11 supported for full docs exits 1 with
      `supported 10 < 11`. Timings live in git-ignored `language-timings.json`, so
      a rerun does not dirty the bank.
- [x] Retrieval now runs in the engine: `scripts/self-cases-rhl.py` projects
      the 42-case bank to `experiments/self-improve/cases.rhl`. The reasoner
      agrees with the bank on every atom. A hit carries an inferred proof over
      `@src`-tagged observations, e.g.
      `retrievable(plugin_calc_private_parse,e0603) [inferred by rule ...]`.
- [x] The engine exposed a real gap: the structural fix was `repaired` but had
      no `gate_passed`, so `unattested` proved it. The structural script now
      runs the gate; `unattested` is `Unknown` for every repair.
- [x] One cross-key view: `retained(case, key, value)` projects case,
      diagnostic, language, rule, relation, schema, and the derived flags into
      a single predicate. One scan returns **337 matches in 5.0–7.8 ms**; the
      six targeted scans return **88 matches in 4.3–4.8 ms**. The single scan is
      correct (269/269, 0 disagreements) but costs more because it returns every
      attribute. Targeted scans stay the retrieval path; the view is the
      exhaustive projection of one case. The same falsifier now fails in all
      three views.
- [x] The candidate trace is folded into the bank as a review-cost feature:
      `cost(case, key, value)` for attempts, refused-before-winner, inserted
      text, and winner, projected into `retained`. `self-retrieve.py --by-cost`
      orders by attempts, then inserted text, then bank order.
      `--compare` measures the effect: **6 keys, 1 reorder, identical sets**.
      E0425 now leads with `Arc` (20 inserted) instead of `HashMap`; the untraced
      refusal stays last. Retrieval gains a review-cost order, not a different
      case set.
- [x] Falsifier: deleting one `gate_passed` fact makes
      `self-cases-rhl.py --check` exit 1 with
      `actionable(...) expected proven, got unknown`.
- [x] Open-atom binding is exposed by the CLI: `-p "retrievable(?c, e0603)"`
      scans and prints each match with its binding and tier. The bank is now
      **6 scans / 79 matches / 7–12 ms**; the same atoms as 117 ground queries
      cost **1,008.8 ms** (3-run best, one process each). Measured on
      `cases.rhl` at commit HEAD; `self-cases-rhl.py --check` compares scan sets
      with the bank and still fails on a tampered fact.
- [ ] Retain both fixes and refusals; a refusal with a reason is training data
      for the next retrieval, not a rule.
- [ ] Induce a rule only with a proof obligation and a held-out gate. No model
      training in the answer path.

## 4. Self-knowledge

- [x] A closed contract excerpt, ten questions, answered/unknown/support
      measured. Result: 10/10 answered, 10/10 supported, 0.02–0.06 s.
- [x] The first run found one unsupported row: `Unknown means no ...` was read
      as a negated claim. `Support::check_mention`/`check` now treat negation
      inside a definitional cue (`means`, `refers to`, `defined as`) as part of
      the definition. A regression test covers it.
- [x] Index the full `README.md`, whitepaper, and task ledger with a prose
      projection. Result: 10 answered; 10/10 clean, 10/10 fully supported. Unsupported passages are now dropped and an empty passage set
      becomes `Unknown`; a regression test covers it.
- [x] Definition selection prefers a definitional sentence, and strong
      definitions ignore reported/modal markers inside the definition.
- [x] A definition answer cites the supported definition and drops its mention
      rows; unsupported definition candidates are dropped when a supported one
      exists. Full docs: 10 answered, 10/10 clean, 10/10 fully supported (from
      5/10). The blind definition holdout still passes. Two unit
      tests: a supported definition replaces its mentions; an unsupported one
      keeps them.
- [x] The last `Unknown` (`observation`) was a corpus gap, not a reader fault.
      The full docs mentioned the term three times and never defined it; the
      reader answered `no supported passage for observation` and abstained. The
      contract already had `An observation is a source fact with a span.` The
      whitepaper now states that sentence in §Provenance; the rerun answers with
      one supported row, and the full docs reach 10/10.
- [x] Scoring fix: a missing or garbled reader run used to score 10/10 clean
      and supported. It is now `missing`, unclean, and the script exits 1;
      `--reader /bin/false` gives 0/10 and exit 1, an absent binary exits 2.
      The falsifier overwrote the retained contract rows once; a non-default
      `--reader` is now a dry run that writes nothing.

## 5. Guardrails

- [x] Self-edits run in a worktree or branch; main is untouched.
- [x] `scripts/self-repair.py --keep` leaves the repaired worktree for human
      review; the script never commits or pushes.
- [x] `scripts/self-repair.py --gate` runs `cargo test -p plugin-calc` after
      each import repair: 10/10 passed.
- [x] One-patch approval gate: `scripts/self-accept.py` refuses without
      `--approve`, applies the reviewed patch in a detached worktree, runs the
      named gate (`cargo test -p plugin-calc`, 5/5), and never commits.
- [x] Regression-test gate: `self-accept.py` refuses a patch that adds no test
      unless `--no-test-reason` is given; the row records `has_test` and the
      reason. Probes: a comment-only patch was refused (exit 1); the same patch
      with a reason was accepted (`has_test: false`, gate green); a patch adding
      `crates/plugin-calc/tests/accept_probe.rs` was accepted (`has_test: true`)
      and its new test ran and passed.
- [ ] The gate, checker, and rule-pack semantics are not self-edited without
      external review.
- [x] Compiler suggestions follow the detected profile: the unconditional
      merge added for edit-size ordering is gone, and `lsp_candidates` now sorts
      inside its existing `profile.name == "rust"` gate. The Rust run was
      already appended there, so the merge had duplicated it. Test: a Python
      workspace with a fake `cargo` first on `PATH` never touches it; the same
      fake `cargo` is invoked for a Rust workspace.
- [ ] Every accepted change carries a reproduction, a certificate, and a
      measured before/after.

## 6. Metrics

- [x] Fix rate on the ten import mutants: 10/10; one refusal recorded.
- [x] Fix rate on structural mutants: 4/4 (15.89 s, 7.81 s, 9.21 s, 13.85 s);
      minimality 4/4, each with an empty diff.
- [x] Contract self-knowledge: 10/10 answered and supported.
- [x] Full-document self-knowledge: 10/10 answered, clean, and fully
      supported after definition selection, passage support filtering, the
      strong-definition marker rule, dropping mention rows beside a supported
      definition, and defining `observation` in the whitepaper. No unknown and
      no false answer remains.
- [x] **Unified compaction engine (`docs/smartplan.md`, Phases 0–4).**
      - *Phase 0:* Markdown `<!-- page break -->` splitting and furniture
        stripping (`crates/rheo-read/src/reader.rs`); unresolved expletive/pronoun
        abstention in `consistency::check` (9/9 false pronoun contradictions on
        `The_Undivided_universe.md` eliminated); intent-word protection from
        autocorrect and `TargetKind` detection before library fallback in `ask.rs`.
      - *Phase 1:* `compact_prose` (`crates/rheo-read/src/ops.rs`) and
        `rheo-read --compact` classify `essential`, `duplicate`, `scaffolding`,
        and `unparsed` (never called dead), run integrated consistency +
        dimensional weeding, and gate `--emit` on 0 diff in claims/events/numbers.
      - *Phase 2:* `compact_workspace` and `compact_file`
        (`crates/plugin-lsp/src/compact.rs`) collect compiler-attested dead
        lints, LSP `pub` reachability (`unknown` when LSP unavailable), and
        skeleton/dispatch analysis (refusing `literals-only` parameterization).
      - *Phase 3:* `simplify_program` and `minimal_for_query`
        (`src/simplify.rs`) partition `.rhl` rules into `duplicate`,
        `redundant`, `unwitnessed` (refused), and `load-bearing`, and emit
        verified irreducible query cores.
      - *Phase 4:* Unified `TargetKind × AskIntent` routing in `ask.rs`,
        `rheo-llm simplify <file.rhl> [-p "<query>"] [--emit] [--json]` in
        `rheo-llm.rs`, and gold regression bank `tests/gold/compaction-prompts.tsv`
        + `crates/rheo-cli/tests/compaction_prompts.rs`.
- [ ] Gate wall time and flake rate.
- [x] First review-cost record: the approval probe added 1 file / 2 lines,
      ran 5 tests, and took 1.37 s. That is gate time, not review time.
- [x] Review-cost instrument: `scripts/self-review-cost.py` clocks a patch with
      `start` / `stop`, reports minutes, and `list` names the 14 repair
      patches. Nothing is recorded yet, so nothing is claimed.
- [ ] Review cost across ten accepted patches and human minutes: **requires
      the user**, by design. The tool cannot time a person.
- [ ] Unknown rate by question shape (definition, property, relation, code).

## 7. Simplification

Goal: a smaller form that covers the same function, with a check that can fail.

- [x] `scripts/self-simplify.py` sorts every rule in a program four ways:
      `duplicate` (compaction already merges it), `redundant` (deleting it
      leaves every derived atom still derived), `unwitnessed` (it produced no
      instance, so the same result proves nothing), `load-bearing`.
      Comparison is `pointwise_hash` plus counts; `proof_hash` is never used,
      because it digests the program and moves whenever a rule is removed.
- [x] Measured on the 33 parseable fixtures under `tests/gold/` plus the bank:
      **4 duplicate, 3 redundant on input, 26 unwitnessed, 63 load-bearing**.
      The engine's syntactic subsumption drops 2 of 8 rules in
      `html5-paraphrase.rhl`; `sort-valid.rhl` keeps `p(?x) :- p(?x)`
      (`subsumed_rules` 0), which the input test removes with the model
      unchanged.
- [x] `--write` re-checks the model and refuses when it differs. On the bank it
      removes nothing: `unattested` is unwitnessed, not redundant.
- [x] Falsifier: a rule whose deletion changes the model is never reported; 63
      load-bearing rules exercise that path.
- [ ] Closure equality is not equivalence. `rust-ownership.rhl` line 86 is
      redundant on its fixture only because a longer rule covers the same two
      snippets; on another input it would be the only law.
- [ ] The bank cannot express "patch applied, gate red", so `unattested` has no
      witness and the tool refuses it. A real gate-failure case would close
      both gaps.
- [ ] Rust code rather than `.rhl`: "same function" needs reachability, not
      closure equality. The checkable form is `pub` items unreachable from any
      entry point, which per-crate lints cannot see. Not measured.
- [x] Unity is measurable without new theory: `--unity` reports derived atoms
      per kept rule and the widest fold. Bank: 19.3 each, widest `retained`
      ×56. 33 fixtures: **700 derived atoms from 91 kept rules, 7.7 each**.
      `html5-paraphrase.rhl` manages 0.7: one instance per law, no leverage.
- [x] Inventing a fold is a different operation from displaying one, and it has
      a trap: the least general generalization of the two `e_aliasing_mut`
      rules over-derives `rejected(s6, aliasing)` where both originals return
      `unknown`. A proposal is admissible only if the closure does not grow.
- [x] Anti-unification over rule pairs, 33 fixtures, 88 pairs with a shared
      body atom: **78 refused as over-general, 7 were variants, 3 compressed on
      their own fixture, 0 survive generally**. The two `e_aliasing_mut`
      compressions fail on a snippet with one mutable borrow; `--selftest`
      keeps that refusal. Yield is zero because the operator only weakens, and
      a monotone fragment cannot compress by weakening.
- [ ] The same measurement on a translator-generated ledger from prose, where
      accidental variants are common and the hand-minimized corpus is not.
- [ ] Prose core: support closure of a document's stated conclusions, cutting
      sentences outside it and flagging `φ` with `¬φ` in one interval. The
      closure is ready (`cut_by_query`); the blocker is translator coverage,
      and without spans this becomes string matching.

## 8. Numeric consistency

A paper's arithmetic can be checked exactly without the reader: quantities and
units become linear constraints, and the LP plugin already decides
infeasibility. This is the one prose check that does not wait on the
translator.

- [x] Solver half of the worked case. "Three phases take 5, 6 and 4 weeks" and
      "the project ships in 12 weeks" encodes as `t >= 15, t <= 12` and answers
      `refused: infeasible`; the consistent control `t <= 16, t >= 15` answers
      `optimal 16`.
- [x] Fixed while testing this case: a named resource and a physical unit were
      interchangeable in the single-resource fallback, so `3 apples, each task
      takes 2 hours` answered `optimal 1`, and `3 days, 2 apples` answered the
      same. A flow now agrees only when its dimension matches, or when it is a
      bare number (an ellipsis). Both prompts refuse with
      `dimension mismatch: apple is not time`; `12 feet of lumber / 30 inches`
      still answers 4 and `$50 / $12` still answers 4.
- [x] Gold rows for the refusals and the control: `tests/gold/optimize-prompts.tsv`
      now carries the infeasible aggregate, the 15/16 control, and both
      mismatch refusals (24 rows, was 20).
- [x] Feature: the sentences themselves. "Phase one takes 5 weeks, phase two
      takes 6 weeks, and phase three takes 4 weeks" against "the project ships
      in 12 weeks" reports `15 weeks exceeds 12 weeks`, names `§Proposal` as
      the cut, and exits 2. The consistent control (16 weeks) is quiet.
- [x] A right-hand side is a sum: `t = 5 + 6 + 4` parses, so the phase total
      needs no manual precompute.
- [x] The conflict is printed: `crates/plugin-lp/src/prose.rs` names the
      sentences that carry the numbers, and offers a cut only when removing one
      sentence alone restores feasibility.
- [x] Sentence to constraint is wired for two shapes: an accrual
      ("phase two takes 6 weeks") and a deadline ("ships in 12 weeks"). A
      quantity's role comes from the nearest preceding verb, so a sentence can
      state a cost and a budget at once. `rheo-llm numbers <document>` and a
      contradiction question over a document both reach it; a contradiction
      exits 2.
- [x] Tests: `crates/rheo-cli/tests/numbers.rs` covers the contradiction, the
      consistent control, the question route, and JSON. Prose units convert:
      10 days + 3 weeks against a 4-week deadline totals 31/7 weeks.
- [x] Robustness pass: number words (`twelve weeks`), `a week`, abbreviation
      aware sentence splitting, and one forward pass where a verb opens a
      clause and any other word closes the run, so `three phases` is not a
      quantity. Hedged parts are skipped, floors are refused as bounds, and two
      upper bounds in one dimension produce `cannot attribute` instead of a
      false contradiction. The audit prints how many quantities it read and how
      many it skipped, so silence is distinguishable from blindness.
- [ ] Open: dimensions other than time and currency, attributing parts to one
      of several bounds (`phase A ships in 4 weeks; the project ships in 12`),
      a section whose removal is needed rather than a sentence, and any
      non-numeric contradiction.

## 9. The generator as the implicate order

`docs/brainstorming/2026-11-25-generator-as-implicate-order.md` frames
compression as `corpus = Σ aₙ Tⁿ ρ₀ + residual` (T a generator, aₙ integer
counts, ρ₀ a seed, residual the atoms that fit no iterate), after *The
Undivided Universe* §15.5–15.11. Two measured facts constrain it: LGG finds
the enclosure, not the generator (88 pairs, 0 valid compressions), and
closure-preserving reduction only deletes the already-redundant. LP enters as
the *coefficient* law (set cover over candidate T's), never as the discovery
law; the closure is the certificate.

- [x] Measured on a real book (Longchen, 1.15 M chars, 27.5 k sentences):
      3% exact-duplicate characters, 92% singleton 4-grams, 96% unique
      sentence forms. Real prose is explicate at every surface level; the
      repetition is scaffolding, not content. The implicate order of prose is
      paraphrase, invisible without the translator. `scripts/prose-repetition.py`
      is the reusable probe.
- [x] `numbers` on the book: sound (no false contradiction) but near-silent —
      2 claims, ~1260 skipped, 0.08 s. Form feeds now mark page sections, so a
      cut names `page N` for a PDF with no markdown headings.
- [x] On *The Undivided Universe*, `numbers` misread equation and index OCR as
      claims; fixed with a prose gate (equation delimiters and digit-heavy
      lines are skipped), a heading guard, and `unattributed` exiting 1 not 2.
      After the fix the book reports 2 claims, 217 skipped, no contradiction.
- [x] The logical reader over chapter 15 (130 sentences) extracts ~10 ground
      claims, checks 193 attested instances, and finds no explicit
      positive/negative contradiction; the tool states it is not a proof of
      global consistency. Sentences-to-claims is the real compression, and it
      is the translator's job.
- [x] The translator does not collapse paraphrase: Longchen's restatement-heavy
      "two levels of truth" (53 sentences) yields 86 distinct claim-triples —
      1.6 claims per sentence. Dedup is (subject, first-adjective, year), not
      meaning, so the map multiplies prose. The "diamond" is this attribution
      map; compression is not it.
- [x] The weed is narrow: it catches explicit negation ("not pure") and
      event-state transitions with years, but not "impure" or "pure"/"defiled".
      Wiring WordNet antonymy over-fires ("open"/"closed" is a state change),
      because `!` conflates complementary and contrary antonyms. The missing
      law is essential versus contingent attribution — ontology, not arithmetic.
- [ ] The one open question: does the translator collapse a paraphrase family
      into one atom, making prose unity visible? That is prose compression, and
      it is gated on the reader, not on the generator or on LP.
- [x] Elegance candidate, built: `crates/rheo-read/src/states.rs` loads
      `states.tsv` (surface → canonical → antonym → complementary|contrary),
      refuses unknown kinds, no-op when empty. `WordNet::with_states` applies it
      per invocation; `--states` reaches `ask`. The consistency check
      canonicalizes states and weeds complementary antonyms. Measured:
      `pure`/`impure` → 1 inconsistency; `open`/`closed` (contrary) stays a
      state change; `pure`/`pristine`/`unstained` collapse 3 sentences → 1
      claim.
- [x] Measured on the Longchen section: seeding the Dzogchen cluster leaves 86
      claims at 86. The paraphrase lives in subjects and attributive adjectives,
      not copular states, so the bottleneck is extraction, not the lexicon.
- [ ] Next lever: the roster (subject canonicalization) must reach the
      consistency path, and the reader must extract attributive adjectives
      (`the completely pure field`), before prose collapse is real.
- [ ] Falsifier: a consistent document must never answer `infeasible`. The
      15/16 control guards against a solver that refuses everything.

## 10. Prose collapse

The states lexicon weeds; collapse is starved by extraction. Three levers, in
order, each with a falsifier and a stop condition.

- [x] 10.1 Subject canonicalization: `Roster::canonical` and a `roster` path
      through `consistency::check`. Proven: `ground`/`basis` collapse to one
      claim; undeclared referents never merge (falsifier test). On the Longchen
      section it stays 86, because subject extraction is noisy (`which` relative
      clauses), not because the roster is wrong.
- [x] 10.2 Interval edge: the over-fire was real (`pure in 1990` / `impure in
      2000` flagged). The contradiction law is now one interval law for both
      negation and complementary antonyms: conflict only over overlapping
      intervals. Disjoint years are a state change; the same year conflicts.
- [x] 10.3 Attributive extraction: a declared state reads in the attributive
      position (`the pure field` → `field` is `pure`), but only when declared,
      so `red car` is not a claim. Tested: attributive `pure` feeds the weed
      against a copular `impure`.
- [x] Stop condition reached. On the Longchen section the count moves 86 → 88:
      attributive extraction adds coverage, not compression. Subject
      canonicalization (10.1) and attributive reading (10.3) together do not
      collapse real paraphrase, which is cross-structure and noisy. **Prose
      compression is out of reach for this project**; Rheo's prose value is the
      numeric check and the interval-law weed, both measured. Further work is
      translator-side, not extraction-side.

## 11. Refactoring (LSP)

- [x] Rename updates the definition and every reference. `plugin-lsp` plans
      through rust-analyzer; `crates/rheo-cli/tests/refactor.rs` renames
      `add`→`sum` in a scratch crate and asserts all three edits plus
      `cargo check`. 3 edits, compiles, 3.6 s.
- [x] Split: `extract lines A-B of FILE into a function` applies rust-analyzer's
      Extract into function over an explicit range, rewrites the call site, and
      gates with `cargo check`. Verified: `for item in items { sum += *item; }`
      becomes `fun_name(items, &mut sum)` and the crate compiles. Tested.
- [x] `Session::refactor_actions` requests the `refactor` kind with no
      diagnostic, with a test that asserts Extract into function is offered.
- [x] "Skeletons + residual" report: `scripts/code-shape.py` normalizes each
      function body (identifiers → `_id`, numbers → `_num`, literals removed) and
      groups by shape. Measured on real code: `consistency.rs` 0 skeletons / 23,
      `rheo-llm.rs` 0 / 33, `plugin-lsp/lib.rs` 3 groups / 65 — and all three are
      trait-impl boilerplate or one-line accessors.
- [x] Boilerplate report: `code-shape.py` reads a token stream (comments
      dropped, literals kept whole), groups trait impls, and says *what* differs:
      identical, names only, literals only, or structure. Whole workspace:
      **2849 functions, 135 skeletons, 2403 residual**; 16 macro candidates,
      1 literal-only, 1 names-and-literals, 2 partial overlaps.
- [x] The two former "parameterize" candidates are refused by inspection:
      `Display` for `SoftAssertion`/`SoftFact` differ in field names
      (`subject/predicate` vs `term/expansion`, no common trait), and
      `Plugin::name` differs in its identity literal. Neither merges; the earlier
      "parameterize" verdict was the shape normalizer erasing meaning. The
      report now says so.
- [x] No refactor is warranted: the 16 macro candidates share only a literal
      accessor (`rule()`/`name()`), where a macro trades explicit impls for
      indirection at this scale. The report's value is the verdict, not a patch.
- [ ] Merge transform: the measurement confirms it would fire on trait-impl
      scaffolding, where a bare parameterized merge is wrong; a macro or blanket
      impl is the correct shape. Not built.
- [x] Split is validated on real code and bounded. Extracting the 76-line
      `--check-cert` branch from `rheo-read::run` produced code that did not
      compile: the branch's early `return`s belong to `run`, not to the new
      function. The gate caught it (`E0308`) and the tool stopped. `plan_extract`
      now refuses a range containing `return` with a clear message, tested. Split
      is valid for pure computation blocks, not dispatch branches; the latter
      need a match-arm split, not extract-function.
- [x] Handler analysis: `scripts/dispatch-shape.py` names each top-level branch
      of a dispatch function and whether it is handler-shaped (its body ends
      with `return`, so it is already a function with the enclosing return
      type). `rheo-read::run`: **12 branches, 9 handler-shaped**. `--selftest`.
- [x] Dispatch switches bundled: `Options` holds the 15 mode/output switches
      and `run` reads `options.region_mode` and peers. No behavior change; gate
      green.
- [x] First handler extracted: `check_certificate(cert_path, text, wordnet,
      roster) -> Result<ExitCode, String>` keeps its internal `return`s and moves
      the 76-line branch into a named function; `run` dispatches with
      `return check_certificate(...)`. No clone: the branch diverges, so the
      moves are legal on that path. Gate green, clippy clean.
- [x] Five handlers extracted, each taking only what it uses: `check_certificate`
      (4), `write_patterns` (3), `write_cues` (4), `write_review` (7),
      `check_scope_cert` (3). `run` falls from 1171 to 954 lines; gate green,
      clippy clean.
- [x] The extractor must be string-aware. Counting braces per line over-extends
      through format strings (`{}`) and swallows the following code; the first
      attempt did exactly that. The fix is a character scan that skips
      comments and literals, which is now the rule for any extraction.
- [x] Sum-type dispatch: `Raw` holds the parsed surface; `into_command` applies
      precedence in one place and returns a `Command` whose required values are
      non-optional. The `if` chain is gone; the match is exhaustive, so a new
      mode fails to compile until handled, and "requires X" checks exist once,
      at construction.
- [x] Handler signatures narrowed: `check_certificate`, `write_patterns`,
      `write_cues`, `write_review` take `String` where the command guarantees
      it, so their internal validation is deleted. `region`, `term`, `index`,
      `graph` read the non-optional fields directly.
- [x] `parse_args` owns the 336-line argument loop and returns `Raw`. `AskArgs`
      and `BranchArgs` replace the two `Raw` payloads (boxed, because their size
      dominates the enum). `run_branch`, `run_ask`, and `run_reader` are named
      functions, so `run` is **88 lines**: help, parse, and one match of twelve
      one-line calls.
- [x] `load_ask_document` isolates the ledger phase (read, roster, wordnet,
      cache, certificate), so `run_ask` falls from 415 to 336 lines and the
      answer pipeline is one responsibility.
- [x] Stop here. The dispatch architecture is complete; `run_ask` at 336 is a
      linear pipeline, and splitting it further would add structs and clones
      without removing a decision. Remaining work is product-facing, not
      structural.
- [ ] Rename a public symbol whose references span the workspace.

## 12. Foundation and domain fit

- [x] `query::ReaderContext` bundles index, graph, wordnet, registry, and
      roster; `reply_with_plugins` takes the question and the context, and the
      `too_many_arguments` allow is gone.
- [x] Numeric check on real papers: on Hiley (927 KB) and Longchen (1.15 MB),
      `numbers` finds 2 claims each and no contradiction, with 217 / 1267
      skipped. Sound and near-silent; no false positive on real prose. The
      check is for plans, budgets, and schedules, not philosophy or physics.

## 13. Policy bridge

`docs/brainstorming/2026-11-25-policy-bridge.md`. A document states an
obligation; code facts decide it; the answer cites both.

- [x] First instance, from `AGENTS.md:134` ("add it to `default-members` too"):
      `scripts/policy-check.py` maps the sentence to `members ⊆
      default-members`, extracts the manifest, and cites both. It found a real
      violation: `rheo-riddle` and `rheo-repair` were members but not default
      members. Both are added; the check passes 15/15. Falsifier: a manifest
      missing one default member is flagged.
- [ ] 13.1 Predicate extractors: `public`, `tested`, `documented`, `bounded`;
      one function each over source or LSP symbols. Falsifier per predicate: one
      item that has it and one that does not.
- [x] 13.2 Claim grammar measured: `scripts/policy-claims.py` classifies
      obligation / universal / definition with spans and a declared lexicon.
      **AGENTS.md: 44 claims, 4 mapped (9%), 40 refused. whitepaper.md: 133
      claims, 0 mapped (100% refused).** The four mapped are exactly the
      structural code policies (core deps, default-members, fmt scope, storage).
      The rest are process obligations that have no code fact, or architectural
      invariants already enforced by tests. Decision: the bridge is a linter for
      *uncovered structural policies*, not a general policy reasoner.
- [ ] 13.3 Product path: a `policy` CLI command with `--json`, run on an
      external document, reporting the refusal rate.

## 14. Prose operations

Programming supplies a vocabulary of transformations with a compiler as the
gate. Prose has neither. Lend it the vocabulary: an operation is admissible
only when it changes the text and leaves the claim ledger unchanged. The ledger
is the compiler.

- [x] `scripts/prose-rename.py`: apply a **declared** substitution (`OLD=NEW`),
      re-extract, and compare claim, event, and admitted-entity atoms after the
      same substitution is applied to the original atoms. Two honesty checks:
      a term that occurs in no claim is reported **vacuous**, and a term absent
      from the text is refused.
- [x] Measured on a real book, `dzogchen-introduction.txt` (not authored here):
      `primordial -> original`, 39 replacements, 5 claim atoms contain the term,
      **0 diff** in claims, events, or entities. The rename is sound and
      non-vacuous.
- [x] Measured on a real reference book, `html5-pocket-reference.txt`:
      `O'Reilly Media -> O'Reilly`, 3 replacements, **vacuous for claims** (the
      name never enters a claim atom). Without a roster the rename merges four
      entity atoms and the gate **refuses**; with the roster declaring the alias
      it passes. This is the falsifier: the gate has teeth on the entity set.
- [ ] Arithmetic folding: the numeric grammar already reads `5+6+4 weeks`;
      the inverse edit (`15 weeks`) is exact by construction. Gate it the same
      way: the folded claim must equal the unfolded claim.
- [ ] Refuse semantic equivalence. "This paragraph says the same as that one"
      needs the translator; the measurements say the translator is the wall.

## 15. Data capabilities

Ranked by what the measurements permit, not by ambition. Every operation in §14
is gated on the claim set, so the claim set is measured first. Then the two
exact operations that need no translator, then the one cross-domain bridge that
is useful to a programmer.

- [x] 15.1 **Extractor gold.** `experiments/extractor-gold/go-ch2.tsv` (66 claims
      on *The Go Programming Language* pp. 46–49, authored before running the
      extractor), scored by `scripts/extractor-score.py` and gated in Rust by
      `crates/rheo-read/tests/extractor_gold.rs`:
      - Baseline (before `rule` and copula fix): `parse` P=18/29 (62%),
        R=29/66 (44%), F1=51%; `claim` (`--graph`): **0/66 (0%)**.
      - After adding modal + present-tense passive `rule` patterns, clause-level
        negation splitting, and replacing the WordNet verb-in-subject filter
        with syntactic clause/participle checks (`READER_VERSION=26`):
        - `parse` (`--patterns`): 44 candidates, P=24/44 (55%), R=40/66 (61%),
          F1=57%.
        - `claim` (`--graph`, `claims.tsv`): **29 candidates, P=23/29 (79%),
          R=35/66 (53%), F1=64%** (`definition` 12/21, `has` 2/4, `rule` 20/33,
          `instance` 1/4). Grammar gap drops from 41/66 (62%) to 8/66 (12%).
          All existing reader golds (`pattern-gold` 1.00/1.00, `definition_holdout`
          20/20, `prompts_holdout` 46/46, `bohm_gold` 21/21) stay green.
- [x] 15.5 **Promoted prose operations in Rust.** `crates/rheo-read/src/ops.rs`,
      `rheo-read --rename|--modality-check|--policy-check`, and `rheo-llm
      prose-rename|modality-check|policy-check [--json]`:
      - `prose-rename`: in-memory ledger-gated rename with occurrence and vacuity
        checks. Measured on *The Go Programming Language* pp. 46–49
        (`declaration=binding`): 11 replacements, 29 -> 29 claims, 0 diff,
        0 vacuous.
      - `modality-check`: spec `must`/`should`/`may` checked against Rust tests
        and non-test source (stopping at `#[cfg(test)]`), with declared map and
        unmapped refusal rate. Measured on `docs/whitepaper.md`: 21 modals,
        7 mapped, 14 refused (67%), 0 violations.
      - `policy-check`: `AGENTS.md` `default-members` obligation checked against
        `Cargo.toml` workspace manifest (15/15 ok; missing-member falsifier
        exits 1).
      - Unit falsifiers in `crates/rheo-read/src/ops.rs` and end-to-end CLI
        tests in `crates/rheo-cli/tests/prose_ops.rs`.
- [x] 15.2 **Minimal proof.** `ProofGraph::minimal(root)` and `is_irreducible` in
      `src/proof.rs` delete one support at a time until fixed point, keeping a
      deletion only when `verify()` succeeds and `root_signature` is unchanged.
      Exposed as `rheo-llm <file.rhl> -p "<q>" --minimal [--json]`, reporting
      `supports_before`, `supports_after`, `root_signature`, `check`, and
      `irreducible`. Measured on `narrative.rhl` (`entity(leto_ii)`):
      `327 -> 1` supports, `check=true`, `irreducible=true`. End-to-end test in
      `crates/rheo-cli/tests/minimal_proof.rs` (`5 -> 3` for both ground and
      open queries).
- [x] 15.3 **Dimensional type checking.** `plugin_lp::prose` reduces adjacent
      same-dimension sums (`5 weeks + 3 days` → `38/7 weeks`) and emits
      `Finding::DimensionError` with section and sentence span on mixed
      dimensions (`5 weeks + 3 dollars`), wired into `rheo-llm numbers [--json]`
      (exit 2). Separate-verb clauses (`takes 5 weeks and costs 3 dollars`)
      stay distinct. Tests in `crates/plugin-lp/src/prose.rs` (35/35) and
      `crates/rheo-cli/tests/numbers.rs` (4/4).
- [x] 15.4 **Modality bridge.** `scripts/modality-bridge.py` maps a
      specification's `must` / `should` / `may` sentences through a declared
      term map (`--map <tsv>` or default): `must`/`should` requires a test
      naming the term; `may` must not be hard-rejected in non-test source;
      unmapped modals are refused and counted. Measured on `docs/whitepaper.md`:
      22 modals, 7 mapped, 15 refused (68%), 0 violations, citing spec lines
      and test lines (`aliases.rs:5`, `ask.rs:1539`). `--selftest` verifies both
      falsifiers (`must` without test flagged, enforced `may` flagged).

## First experiments

- [x] Baseline audit: run `scripts/self-audit.py`, record findings.
- [x] Self-repair bank: ten import mutants (10/10) plus one refused function.
- [x] Self-knowledge: ten contract questions, 10/10 supported after the
      definitional-negation fix.

## Gate

- [x] `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` — 847 tests / 149
      binaries, 0 failed.
- [x] clippy clean.
- [x] Self-improve audit baseline: 22 observations ranked by impact/cost;
      10/10 import repairs and 4/4 structural, all minimal; retrieval in the
      engine as six open scans over 88 matches (2.7–12 ms).
