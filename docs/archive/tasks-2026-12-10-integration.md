# Tasks — rheo-llm

> **Keep this file under 1000 lines.** An index, not a ledger: the dream acceptance, one
> checklist per program item, the live contracts, and the defects with no program owner.
> A measurement narrative, an attempt or a loser goes to [`tasks.md`](../../tasks.md); settled work
> goes to `docs/archive/tasks-YYYY-MM-DD.md`. **This pass:** closed P1–P10, P11/P12
> narratives, and the 2026-12-08 status paragraph are archived at
> [`2026-12-10`](./docs/archive/tasks-2026-12-10.md); earlier at
> [`2026-12-09`](./docs/archive/tasks-2026-12-09.md),
> [`2026-12-08`](./docs/archive/tasks-2026-12-08.md), and back.

**North star.** Generalized intelligence over Rust, code in general, and prose: a feature
request becomes a checked program; a body becomes its contract in prose; a document's claims
are judged as clauses with spans. Commander Data reasoning to the essential function — not a
pattern matcher, not an LLM in the answer path. One relational-equational-inductive complex
(**Deduction $\sqcap$ ⋈ Equivalence $\equiv$ ⋈ Generalization $\sqcup$ + Abduction $\Delta$**)
condensing both prose and code to the smallest set of distinctions from which the rest is
derived.

**Motto.** One complex, two projections, one order, one ledger. Deduction unfolds ($\sqcap$);
Equivalence relates shadows ($\equiv$); Anti-Unification enfolds ($\sqcup$); Abduction probes
the boundary ($\Delta$). Form, not magnitude. Observed never upgrades; inference is labelled;
unknown abstains.

**Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the package list, plus
`cargo clippy --workspace --all-targets`, from a **clean checkout** ([AGENTS.md](./AGENTS.md)
rule 14). Format by explicit `-p` list, never `cargo fmt --all`; run without
`CARGO_TARGET_DIR`; symlink `training/lexicons`, `training/books` and `corpora/text` into the
checkout and export `RHEO_LEXICONS`. The gate caps itself at 13 threads.

**Checkbox legend.** `[x]` means the item is **closed**, in one of three ways: a **landed
change** (with its test and gate), a **measured boundary/refusal** (the finding is recorded; no
feature shipped), or a **dropped/superseded** task. The status line splits the count so
"checked" is never read as "shipped".

## Status (2026-12-10)

**Closed and archived** ([`2026-12-10`](./docs/archive/tasks-2026-12-10.md)): S0–S5, P1, P2,
P3, Stage 12, P4, P5, P6, P7, P8 (8.00–8.3), P9, P10 — each with its landed change or its
measured refusal and trigger. **P11 and P12 are now closed too**; the list carries no open
item. P11.3's *prevalence* claim is refused by design (no product with a redundant feature and
a green suite exists in the scanned set) while its *mechanism* is measured on a synthetic
product; the trigger for reopening is a user-named product.

**Whole-tree code partition** (`RHEO_GRAPH_LSP=1 report ./crates`, binary 2026-12-10 11:36:52;
HEAD `2982de23`; one row per public function, 1,316 unique rows, 0 duplicates; run by a binary
built from this tree):

```
judged         70   decided contract (non-echo) ∧ exact caller ∧ test
independent     8   proved non-echo, missing a caller or a test
echo           36   proved by restating the body
contradicted    0   two-citation findings (8 doc defects + 20 false boolean sentences repaired)
refused        11   a contract the engine will not read
silent      1,192   no checkable contract
             ─────
total       1,317
```

`part-82` corrects the caller/test boundary: `test_ranges` (brace-matched test items, not the
first `#[cfg(test)]` line) moves `is_state`, `known_or_conflict`, `region_view`, and
`corresponds` to **judged**, and moves `recognizes` and `contains_word_ci` back to **independent**
(their "callers" were test calls after an inline test module). Net 2 rows: **judged 70, independent
8**. The old heuristic had undercounted callers in every file with an early test block.
`part-80` adds one row (`derived_value_sentence`, the value writer, **silent**) and confirms
`census::distinct_keys` judged; `rheo-effect::is_state` stays **independent** even with its new
test, so the missing side is the caller edge (the `catalog.is_state` method guard in
`rheo-build:1186`) — a named measurement gap, not a contract gap. The move from `part-77` is
**20 rows, all false proofs removed**: independent -> silent 11,
echo -> silent 7, refused -> silent 1, judged -> silent 1; `part-79` then moved one honest row
(`census::distinct_keys`, independent -> judged, with a test that kills `len()+1`). Commit `02a82f62`'s derived-contract
pass had written `Returns `true` when `Vec::new()`` (and `Document::default()`,
`ComplexProgram::new()`) onto non-boolean returns; the loose comparator matched the doc expression
to the body and counted 19 as proofs. The return-type law now makes that a two-citation finding,
and the 20 false sentences are deleted. A lower count that refuses to lie is the correct trade.

Proven **114** (partition); the standalone `rheo-read` contract report over `./crates` is
**113 proofs / 0 findings / 9 refusals / 1,209 disengaged**; discernment corpus **22 rows at
precision 1.00**; frozen fault corpus **64 red
faults → 32 repaired-exact / 32 refused / 0 false repairs** (all gates re-run 2026-12-10; the
last rows are the P11.6 witnesses, so every new test is auditable, and one of them exposed a
**false repair** that the strengthened witness now kills).
The 1,417-row figure before 2026-12-10 was duplicate-inflated by relative/absolute path
spellings; the join fix publishes one node per operation.

**Gate 81 (2026-12-10, `RHEO_REQUIRE_INPUTS=1 cargo test --workspace --no-fail-fast`):** 495
targets green, **2 failed targets, both named and outside the engine path**: `plugin-lsp --test live`
(`live_typescript_symbols_and_rename`: no usable `tsserver.js`, TypeScript 7 ships none;
`live_rust_analyzer_suite`: "duplicate must refuse" — the live RA returned an edit the guard did
not refuse) and `rheo-cli --test cli` (`agent_repairs_compiler_errors`: the shared tree's
uncommitted `rheo-cli` WIP proposes `let total = 0; total += a; total`, an uncompilable repair).
Scoped `rheo-reason` 746, `rheo-read` 248, `rheo-host` 139, `rheo-rust` 151 green; the contract
and value laws are not implicated by any failure. The nested `lookup_apply --lib` mutant failure
is the expected seeded mutant the outer test passes, not a failed target.

**LSP session staleness fixed (2026-12-10).** `plan_create`'s duplicate guard queried
`document_symbols` through `ensure_open`, which opened a file once and never re-synced it; after
`apply` writes a file directly, the server's `didOpen` buffer is stale and a second "add a
function square" was not refused. `Session` now carries a **sent-text digest**; `sync_document`
records it and `ensure_open` re-reads and re-syncs only when the text changed, so a read-only
query still sends nothing per request. Oracle: `RHEO_LIVE_TESTS=1 cargo test -p plugin-lsp
--test live live_rust_analyzer_suite` — red in gate-81 ("duplicate must refuse"), **green in
12.34 s**; `plugin-lsp` 53 + 4 + 5 + 1 + 2 + 1 green, clippy 0. The tsserver test stays a named
environmental failure (TypeScript 7 ships no `tsserver.js`).

**External receipt — a real crate, a two-citation finding, a repaired guard (2026-12-10).** The
contract report over `regex 1.13.2` (crates.io, read-only registry source) returns **0 proofs,
2 pairs, 14 refusals, 70 silent of 86 rows**; the two pairs are real:
`regexset/bytes.rs:336 vs :350` and `regexset/string.rs:332 vs :346` (law `guard`). The doc states
*"`matches` must have a length that is at least the number of regexes in this set"*, and the body
indexes `matches[pid] = true`, so a short slice panics with an opaque `index out of bounds`. The
repair is an explicit `assert!(matches.len() >= self.meta.pattern_len(), "matches must have a
length of at least the number of regexes in the set")` in both twins, with the test
`a_short_matches_slice_is_refused`: **red-before** `index out of bounds: the len is 1 but the index
is 1` (the expected message is absent), **green-after** passed. Work copy:
`/mnt/storage/opencode/tmp/regex-repair`; the registry source is untouched. This is the first
out-of-tree find -> cite -> repair -> oracle loop; it is a quality finding (an unchecked documented
precondition), not a claim that upstream accepts it.

**External audit, corrected (2026-12-10, after the partial-doc and pure-accessor fixes).** **28**
crates.io sources, **167** satisfied doc/body checks, **7** two-citation pairs, **245** refusals.
The strongest pairs are **two real false docs in `regex-automata 0.4.19`**: `util/look.rs:899`
(`is_start`) and `:911` (`is_end`) both say *"# Panics … This may panic when
`at > haystack.len()`"*, while the bodies are `at == 0` and `at == haystack.len()` — neither can
panic. A work copy at `/mnt/storage/opencode/tmp/regex-automata-repair` removes the copied section
from both; the checker re-run has **0 panics pairs** there (the original keeps 2). The recall gap
was real: `.len()` on a slice parameter was an "unresolved callee", so the panic law refused; a
closed pure-accessor table (`len`, `is_empty`, `as_*`, `iter`, …) on std container types
(`slice`, `str`, `Vec`, `String`) now lets the body be judged. The remaining
pairs are conventions: chrono 4 and regex-automata 1 (`# Errors` on `Option`), bytes 1 (`# Safety`
on a safe fn). Named recall gap: `is_end` is not flagged because `.len()` counts as a call ("the
panic may be in a callee"), though it is a pure std method. One precision fix came from this sweep:
`Result<bool, E>`/`Option<bool>` are boolean-bearing returns (7 false `return-type` pairs in
regex-automata's `util/look.rs`); the other: a partial doc (two fenced atoms in prose) may **agree** and prove, but a prose-only
**difference** is refused, not reported; a shared threshold with a different value stays the real
finding (`energy >= 1.8` vs `1.75`). The tree's own report moves 113 proofs / 9 refusals to
**114 / 8** (one partial agreement recovered). The earlier
regex `matches` guard candidate is now a **refusal** under that rule; the repair (an explicit
assert) remains a quality suggestion, not a live checker finding.

**External audit across seven real crates (2026-12-10).** The same contract report run, untuned,
over crates.io sources: `aho-corasick 1.1.5`, `bytes 1.12.1`, `chrono 0.4.45`,
`indexmap 2.14.2`, `itertools 0.15.0`, `log 0.4.34`, `regex 1.13.2`.

```
satisfied doc/body checks   56   (ao-ho 7, bytes 11, chrono 37, itertools 1, regex 0, ...)
two-citation pairs           7   (regex 2 guard, bytes 1 safety, chrono 4 errors)
refusals                   114
```

The 56 satisfied checks show the fragment **transfers** to foreign code with no tuning. The 7 pairs
are the actionable part: the regex pair is an unchecked documented precondition and was repaired
red->green; the bytes pair is a `# Safety` section on a safe fn; the four chrono pairs are `# Errors`
sections on `Option`-returning functions. Those five are **doc-convention mismatches** (Rustdoc
reserves `# Errors` for `Result` and `# Safety` for `unsafe`), not logic bugs — real by convention,
but a maintainer may call them intentional. No logic contradiction was found. The honest claim is
generality at the doc/body layer, not bug-finding.

**Intention census, first measurement (2026-12-10, `part-86`).** Exact call-site usages:
**1,614** — condition **403**, value **603**, discard **90**, unwrap **4**, other **514**; **11**
bool contracts are discarded at a call site (review items, not findings). Predicate candidates
(job label, condition-only exact uses, bool body): **4** — `is_entity_overlap_question` (1 use,
0 examples), `external_public` (1, 0), **`is_echo` (1 use, 3 observed examples)**, and
`states_return_predicate` (2, 0). `is_echo`'s asserted examples are `Observed`; its universal
(`canon(&found.expr) == canon(&body)`) stays a `Hypothesis`, and a written universal would be an
echo (a drift-pin). **0 of 4** candidates has a worded-threshold body, so no authored surface row is
provable non-echo from this list; the surface's first real row waits for a threshold body.

**Measured line (`part-88`, rebuilt binary, LSP exact callers 117):** `70 judged / 8 independent /
37 echo / 0 contradicted / 11 refused / 1,197 silent / 1,323 rows`; contracts proven **115**,
pairs **0**, refused 11; census **1,614** exact uses (condition **403**, value **603**, discard
**90**, unwrap **4**, other **514**); **4** predicate candidates; the first real surface row
**proves**: `rheo-reason/src/complex.rs:len` -> `Returns the count of `self.facts`.` (`surface 1
rows · 1 proved · 0 refused`, non-echo; a value identity, so a restatement caveat stands and the
ledger does not ingest it yet). The run also prints **unjudged-proved 8** — 3 have exact callers
and no naming test, 5 lack a caller; that is the measured gap from "proved" to "judged", and it
is a test/caller gap, not a contract gap.

**The surface is a node source, and it moved the ledger (`part-90`).** The authored proof is attached
**before** `exact_callers`; a target with no doc block becomes a first-class node. Measured:
`judged 71` (+1), `independent 8`, `echo 37`, `contradicted 0`, `refused 11`, `silent 1,197`,
**1,324 rows**; `exact callers 118` (was 117). The new judged row is
`./crates/rheo-reason/src/complex.rs::len` — an undocumented public function that was **not a row**
before, now judged by an authored surface contract + an exact caller + a test edge. This is the
first row moved by the intention surface rather than a docstring. The remaining denominator gap is
explicit: `operation_graph` still builds rows from doc blocks, so the other undocumented public
functions are absent; closing it needs the adapter to expose visibility (a parsed `public` fact),
not a second text parser.

**Full denominator (`part-91`): every public function is a row.** `operation graph 2,023 operations
(1,998 fn, 25 module)`; `judged 71 · independent 8 · echo 37 · contradicted 0 · refused 11 · silent
1,871 · 1,998 rows`. The 675 undocumented public functions are now **silent** rows; judged is
unchanged and `complex::len` stays judged via the authored surface. The honest rate is **71 / 1,998
= 3.6% judged, 93.6% silent** — the previous 71/1,323 overstated coverage by not seeing the
undocumented membrane. The usage census printed **3,244** because the no-doc nodes carried
**lexical** callers (`edges_exact=false`); `usage_census`/`usage_review` now count **exact** callers
only (the previously measured 1,625 with the surface node; the lexical fallback is a labelled
non-witness). This is the membrane law's first honest denominator.

**`part-92`: one row moved, and the exact census is 390, not 1,625.** `contains_word_ci` moves
**independent -> judged** (naming test, mutant `count >= 0` killed; production callers in `ops.rs`).
Ledger: `judged 72 · independent 7 · echo 37 · contradicted 0 · refused 11 · silent 1,871 · 1,998
rows`; `unjudged-proved 7` (2 have callers and no naming test, 5 lack a caller). **Correction:** the
earlier 1,614/1,625 usage figures were **lexical callers on doc nodes**, not exact references; the
exact-only census is **390** (condition 233, value 45, discard 19, unwrap 0, other 93). The exact
witness set is smaller than the earlier record claimed, and the 390 is the honest denominator for
the intention projection.

**The two "caller without a test" rows are restatements, not test gaps (`part-93`).**
`recognizes` ("Returns `true` when `classify(question)` is not `Request::NotMine`") and
`has_return_cue` ("Returns `true` when `return_cue_rest(doc)` is present") each name the body's own
call in the return sentence. A naming test would judge a tautology; the honest status is
**restates the code**, not `judged`. No test was added. The other five unjudged-proved rows lack a
caller (test-only predicates), so no authority-free judged row remains: `unjudged-proved 7` splits
into **2 restatements + 5 caller-less**. The exact usage census stays **390**, and the ledger stays
`72 / 7 / 37 / 0 / 11 / 1,871 / 1,998`. The next coverage step requires authored contracts or a
product, not another test.

**The membrane law: a distinction no environment reads is not a decision (`part-94`).**
`telos::morphology` reads the declared return of every public function (the syntax, not a doc)
and the exact uses (production callers and test callers, imports excluded, the call's end read
so `outer(inner())` and a binding are not discards). Classes over 2,004 rows: **observed 109 ·
unobserved 0 · collapsed 0 · data 1,039 · absent 856 · unknown 0**. The first two findings were
the law's own defects, found and fixed before publication: `enfold` was `unobserved` from its
`pub use ... enfold as enfold_arms` line (a re-export is a name reference, not a use), and
`add_signed_spec` from two production calls whose bool a test asserts (a test assertion is an
observation). The corrected exact-usage census is **376** (condition 233, value 121, discard 2,
unwrap 0, other 20), superseding 390: fourteen references were imports or outer-call/binding
misreads. Ledger: `judged 72 · independent 7 · echo 37 · contradicted 0 · refused 11 · silent
1,877 · 2,004 rows`; the four new public engine functions are silent rows by the denominator law.
**0 findings is the measured result**, not an empty run: no membrane in this tree computes a
distinction its environment does not read. The law's teeth are its six tests (a discarded bool,
a condition, a collapsed `Result`, a command, an absent environment, a re-export, a test
assertion, an outer call).

**The surface law: the program's telos is its interaction grammar (`part-95`).**
`rheo-code::surface` binds **promises** (the help text's usage lines) to
**realizations** (the top-level dispatch arms), and a body that only refuses is a
**tombstone**, not a hidden command. Measured on the real `rheo` CLI: **11
promised verbs**, **3 hidden** (`clarify`, `doctor`, `update` are dispatched but
absent from `--help`, and `rheo help <cmd>` refuses them), **2 tombstones**
(`audit`, `suggest`). The gate `crates/rheo-cli/tests/surface.rs` fails on a new
hidden command or a new unimplemented promise; the hidden set is a ratchet until
the surface is healed. A reference-reachability probe over `rheo-cli` (LSP,
1,292 functions) measured **126 surface** (public + `main`) against **659
interior**; its 164 "orphans" are mostly trait impls and tests, the measured
proof that LSP dead code is the floor of this judgment, not the judgment. The
next projections are the HTTP route table and semantic inertness (a flag parsed
but never consumed).

**The held-out Go run: `glow` at `6ede681` (`part-96`).** 4,920 production lines, 217
functions, 2 user commands + `man` (`Hidden: true`) + 13 flags. One **inert config binding**
(`main.go:486` binds `debug` to `Lookup("debug")`, which is nil; the error is discarded) was found
with two citations and repaired red→green: `binding_test.go` fails before, the full `go test ./...`
is green after, and the repair is one deletion. **0** byte-identical bodies, **0** dead unexported
functions, **0** duplicate commands; the 25–50% condensation gate is **refused** on a canonical
project (1 line, 0.02%). The new class is the **binding law**: a key must resolve to a defined
target and be observed; a `Hidden: true` marker is adapter syntax, not a finding. Report:
`docs/experiments/2026-12-10-glow-surface.md`.

**The autonomous linter (`part-97`).** `crates/rheo-lint` discovers inert config bindings
from the source shape (not a per-project test), resolves each key against the **package's** flag
declarations, and reports `inert-binding` with a citation. `--json`, `--fix`, `--tests`; `_test.go`
is a fixture and is skipped unless `--tests` is set (the first false positive was Viper's own test).
Real runs: `glow` original **1 finding** (`debug`) -> fixed **0**; Go module cache **10,908 files,
0 production findings**; `goreleaser` 415, `hugo` 965, both 0. This is the first "fancy linter"
projection: fast, citation-first, autofixing, 0 false positives on the scanned corpora. Next laws:
`read-without-declaration`, dead flag, route binding.

**The organ schema and the generated witness (`part-98`).** `rheo-lint --organs` extracts
every `cobra.Command` and its **local** effects, infers that every non-hidden command needs a
witness (the hidden `man` is exempt), and finds `configCmd` on a fresh `glow` clone. `--repair`
reads the command's effect (`ensureConfigFile`), the file-create shape (`os.Create(configFile)`,
`WriteString(defaultConfig)`), and the `.yml` extension from the body, then writes
`witness_configCmd_test.go`. The generated witness is green; a mutant (`WriteString("")`) fails it;
restore green; the full `go test ./...` suite is green; the re-scan is 0. This is the morphogenic
step — the whole's form synthesizes the missing organ part from the effect's own terms — not a
linter rule. Boundaries: one effect template (file create), the package clause is `main`, and the
covering-scope run is the next gate.

**The forwarder optimizer (`part-99`).** `rheo-lint --optimize [--write]` collapses a private
one-line forwarder chain — the Rust `reduce_forwarders` law projected onto Go. Fixture
`tmpagent/go-forwarder`: 6 forwarders, **21 -> 9 lines (57.1%)**, `go test ./...` green, mutant
`x: v*2 -> v*3` fails `TestTotal`; restore green. Real previews: `hugo` 160,134 lines and
`goreleaser` 37,295 lines, **0 forwarders** — maintained Go is canonical, so the win is on an
overcomplex chain, not a typical repository. The tool now **repairs** (inert binding, missing
witness), **optimizes** (forwarder chain), and **generates** (witness test).

**The coherence law and the perfection receipt (`part-100`).** `rheo-lint --coherence` compares
the written default document (`defaultConfig`) with the runtime defaults (`viper.SetDefault`). On the
original `glow` it finds `all` (**false** in the document, **true** at runtime) and `width` (**80**
vs **0**): the first run writes the document, later runs read it, so the TUI's file filter and wrap
width flip. Two behavioral repairs, each red→green: `defaultAll=false`
(`TestDefaultConfigAgreesWithTheRuntimeAllDefault`) and `defaultWidth=80`
(`TestDefaultConfigAgreesWithTheRuntimeWidthDefault`); full suite green. **Perfection receipt** on the
repaired fresh clone: bindings **0**, organs **0**, coherence **0**, forwarders **0**, `go test ./...`
green. The claim is bounded to these laws: it is a receipt, not general perfection.

**The perfect driver and the autonomous coherence repair (`part-101`).** `--coherence --repair`
generates a config witness, runs it **red**, rewrites the runtime literals to the written document,
and runs it **green**. `--perfect` runs `--fix`, `--organs --repair`, `--coherence --repair`,
`--optimize --write`, then `go test ./...`; a red suite exits **2**, never published. Fresh `glow`
clone: **1 binding fixed, 1 command witness generated, 2 config defaults repaired red→green, 0
forwarders, suite green**, exit 0; a second run is idempotent.

**HTTP routes and the second language (`part-102`).** `--routes [--repair]` extracts method + path
+ handler + receiver, reports `unwitnessed-route`, and writes a `httptest` handler witness. On the
real `go-chi/chi` `_examples/todos-resource` (13 routes, no tests) `--perfect` generated 13
witnesses and `go test` is green. `--rust-cli [--repair]` applies the surface promise law to a Rust
CLI; on a fresh copy of the `rheo` source it found **3 hidden commands** (`clarify`, `doctor`,
`update`), documented them, and `cargo test` is green. `--perfect` now detects `Cargo.toml` and runs
the Rust surface + `cargo test`, refusing red. Columns: `glow` Go 4 repairs red→green; `chi` Go 13
route witnesses; `rheo` Rust 3 hidden → 0. Boundaries: the route witness calls the handler directly,
not the router dispatch; the Rust repair is help text, gated by a text-level surface test.

**Router-level routes and TypeScript (`part-103`).** The Go route witness resolves
`Route("/prefix", ...)` scopes and calls the router (`rs.Routes().ServeHTTP`); the chi
`todos-resource` nested paths `/{id}/`, `/{id}/sync` become `/1/`, `/1/sync`, 13 witnesses, `go
test` green. `--ts-routes` parses Hono/Express routes and `app.route('/book', book)` prefixes,
writes vitest witnesses; on the real `honojs/examples/basic` app it found **15** unwitnessed routes,
generated **15** witnesses, and the project's own `npm test` is **16 passed / 2 files**. `--perfect`
detects `package.json`, runs the TS route organ and `npm test`, refusing red. Columns: glow Go 4
red→green repairs; chi Go 13 router witnesses; rheo Rust 3 hidden → 0; Hono TS 15 route witnesses.
Boundary: the TS witness asserts a defined status (`<600`), so it proves reachability, not non-stub
behavior.

**Status promises and the real Rust crate (`part-104`).** The TS route witness infers the handler
promise: exact `404`/`500`/`302`/`401`/`201`, `2xx` for normal routes, `501`/`TODO` as a **stub**
that fails the witness, `fetch(` as an **external effect** stubbed via `globalThis.fetch`, and
`/auth/*` as `401`. On the real Hono app the witness was red (`GET /auth/*` expected 401, got 500);
the app's `onError` swallowed `HTTPException`; preserving it made the test green and `npm test`
**16 passed / 2 files**. A temporary `/stub` 501 failed (`expected 501 to be less than 400`). POST
methods and mounted roots (`/book`, not `/book/`) are now correct. A clean `rheo-cli` worktree at
HEAD: **3 hidden commands** → help + test ratchet, `cargo test --test surface` **1 passed**. The
crate's full suite has 2 pre-existing `write_gate` failures, named.

**Effects beyond fetch (`part-105`).** The TS route witness classifies the handler effect: `fetch`
is stubbed; a clock (`Date.now`, `new Date`, `performance.now`) is frozen with
`vi.useFakeTimers()`/`setSystemTime(0)`; filesystem and database effects are **refused by name**,
never faked. The effects fixture shows `/clock -> [clock]`, `/files -> [filesystem refused]`,
`/db -> [database refused]`, one clock witness written, exit 1. The real Hono app still `--perfect`
green (15 witnesses, 16 tests). **The real Rust crate with a green full suite is blocked:** the
`rheo-cli` suite has pre-existing `write_gate` failures at HEAD and `e0627154`; `3655387c` does not
resolve the current `rheo-algebra` path; the `regex-automata` contract-repair copy is incomplete for
a full build. The covering surface test remains green.

**The real Rust contract receipt (`part-106`).** The complete `regex-automata` 0.4.18 source from
the `rust-lang/regex` git tag (the registry package omits integration-test data) carries **3 genuine**
doc/body defects: a false `# Errors` on `start_pattern` (returns `Option`, not `Result`) and false
`# Panics` on `is_start`/`is_end`. `--rust-contracts --repair` removes the three sections, re-scanning
after each cut so line shifts cannot stale a citation: **3 removed, 0 findings remain**. The crate's
own full `cargo test` is green before and after: 204 + 60 + 460 tests (458 passed, 2 ignored);
`--perfect` exits 0. The `--perfect` library branch detects `src/lib.rs`, repairs contracts, and gates
on the full suite. Tests: `rheo-lint` 17, `rheo-code` surface 10.

**The inferred binding law (`part-107`).** On a fresh `glow` clone, the twelve healthy
`BindPFlag(key, Lookup(target))` instances are generalized with the engine's anti-unification:
**`(bind(?0, ?1), declared(?1))`**. The outlier `bind("debug","debug")` lacks `declared("debug")`
(exit 1). `--declare` synthesizes the missing premise — `var debug bool` and
`rootCmd.Flags().BoolVarP(&debug, "debug", "", false, ...)` — the re-scan is 0, and the project's
full `go test ./...` is green. The schema is the program's own form, not a hard-coded table;
`--fix` is the cut alternative. Tests: `rheo-lint` 18.

**The extractor shape is induced from the call sites (`part-108`).** A generic call-site parser records
name, raw args, the first string literal and position, address-of, receiver, and citation. On a fresh
`glow` clone, without naming Viper, the healthy pairs induce
**`Lookup#0 -> BoolVarP#1, IntVar#1, StringVar#1, StringVarP#1, UintVarP#1`** (10 healthy); the
outlier is `Lookup#0 "debug"`. `--declare` synthesizes the definition from the induced template
(`var debug bool`; `BoolVarP(&debug, "debug", "", false, "generated from the induced shape")`); the
re-scan is 11 healthy / 0 outliers, and the full `go test ./...` is green. A fixture with a new idiom
(`config.Get` + `config.Set`) induces `Get#0 -> Set#1` and repairs `missing`; the tool was never told
`Get`/`Set`. A lower-support false candidate (`Count#1 -> Fprint#1/Fprintf#1`) has no outlier; the
address+literal definition heuristic is the named boundary. Tests: `rheo-lint` 19.

**Definition beyond address-of; the different-project attempt (`part-109`).** The shape induction
accepts a definition with no address-of (a call with the key literal that does not contain the
reference and is not on the binding line). The `config.Get`/`config.Set("alpha", false)` fixture
induces `Get#0 -> Set#0`, repairs `missing`, and re-scans 0. On `glow` the `--shape=Lookup#0` pin gives
the red→green receipt (`debug` outlier → `BoolVarP(&debug, ...)` + `var debug bool` → 11 healthy, 0
outliers) and the full `go test` is green. **The different real project is not delivered:** on
`go-task/task` the top shape is `Outf#1` with five false outliers; the task's `Lookup#0` family is not
selected. The task full suite is green, but the genuine-outlier receipt remains open; a corpus with a
stale lookup or a stronger definition role is needed.

**The definition role and the task attempt (`part-110`).** The shape induction now requires a
definition role (address-of, flag-set receiver, or a literal default after the key) **and** the same
receiver tail (unless flag-set/address). This rejects the formatting families `Outf#1`,
`WriteString#0`, and `Getenv#0`; the stateless `glow` scan after the repair is the **Lookup** family
(11 healthy, 0 outliers), and the pinned `--shape=Lookup#0` receipt is red→green with the full `go
test` green. On `go-task/task` the role gate rejects the false families but the `Lookup#0` family is
not induced (`no induced shape`), though its lookups are defined; the task full suite is green. The
different-project genuine-outlier receipt remains open; the task parser's receiver/position handling
is the next bug, not a corpus defect.

**The pflag receiver fix; the task shape (`part-111`).** The task failure was directory grouping: a
`fs.Lookup("taskfile")` and its `fs.StringVarP` were in different packages. The induction now groups
by the nearest `go.mod` module and prefers the **fewest-argument** reference (a pure lookup) before
healthy support, with the address/flag-set/default role and same receiver. On `go-task/task`:
**`Lookup#0 -> BoolVarP#1, StringVarP#1` (2 healthy)**, the false formatting families rejected, and
the full `go test ./...` green. This is a **precision** receipt: both task lookups are defined, so no
genuine stale-lookup outlier exists to repair. The glow pinned law and the `Get/Set` fixture still
pass. Open: a different real project with a genuine stale lookup and green suite, and an induced
shape on a non-Go project.

**The TypeScript route shape (`part-112`).** The non-Go induced shape is the route/test pair. On the
real `honojs/examples/basic` app the existing test covers only `/`; the induced shape is
`get#0 -> request#0` with **1 healthy and 15 outlier routes**. The route organ generates the 15
witnesses; the re-scan is **16 healthy, 0 outliers**; the project's own `npm test` is **16 passed / 2
files**. A parameterized path is observed by its prefix. The Go stale lookup is still not found:
`go-task/task` lookups are all defined (precision), and `goreleaser`'s `language` is `fang` data, not a
call-site definition. The different-project Go red→green remains corpus-blocked.

**Broad Go corpus; behavior-level Rust receipt (`part-113`).** The Go stale-lookup search found no
stale literal lookup: `cli/cli` induces `Lookup#0 -> BoolP#0, BoolVar#1, BoolVarP#1, GetBool#0,
NilBoolFlag#2, StringEnumFlag#2, StringVarP#1` with **12 healthy, 0 outliers**; its
`Lookup(flagName)` calls take a variable and are a named gap. `lazygit` and `soft-serve` have no flag
`Lookup`. The different-project Go genuine-outlier red→green remains corpus-blocked. **A non-doc
behavior-level Rust repair is recorded:** `choose_action` went from `sort_by_key`+`first` to
`min_by_key` (commit `6806724e`); the covering test `chooses_the_shortest_import_fix` is green, and a
seeded `max_by_key` mutant fails it (left `use std::os::linux::fs`, right `use std::fs`). The full
`rheo-cli` crate suite still has the pre-existing `write_gate` failures; the covering bin scope is
the gate.

**The filesystem witness; the stale-lookup corpus (`part-114`).** A TypeScript route with a literal
filesystem effect is now **witnessed** with a temp cwd and a fixture file (not refused): the
`/files` route reads `x`, the witness writes `"fixture"`, and restores the cwd. The `/db` route
remains a named refusal. The effects fixture generates the fs witness (2 witnesses, exit 1 for the
db). The stale-lookup search found none: `cli/cli` 19 `Lookup` sites, literal family **12 healthy /
0 outliers**, `Lookup(flagName)` a variable gap; `lazygit`, `soft-serve`, `gotify`, `miniflux`,
`lazydocker` no flag `Lookup`. Open: a real Go stale lookup and a real filesystem/database route
(the fs law is fixture-proven).

**Variable flag names; one key one flag; the poutine receipt (`part-115`).** The call-site reader
resolves a file-level `const flagName = "attach"` (a twice-assigned name is ambiguous and is not
resolved), so `cli/cli`'s `Lookup#0` family gains `StringArrayVar#1` (**13 healthy**). Receiver
precision: a `pflag.Lookup` pairs with `flags.StringVarP`, one package-level `pflag.Lookup` makes the
family a flag lookup, and `pprof`/`reflect.StructTag`/`token` lookups are excluded. `rclone`'s
`stats` is now defined by `flags.DurationP`; its two remaining outliers are configstruct data flags
(a named boundary). A 25-CLI sweep found **no second genuine stale lookup**; glow's `debug` remains
the only one. The different-project defect is **poutine**: `cmd/analyzeRepo.go:48` binds viper key
`token` to `analyzeOrgCmd`'s flag, so with `GH_TOKEN` set `analyze_repo --token` uses the environment.
`--bindings` reports a cross-command binding and a key conflict; `--repair` retargets the receiver and
qualifies the key (`analyzeRepo.token`, `analyzeRepoStaleBranches.token`). Covering test
`cmd/token_binding_test.go`: red `== ""`, green, a receiver mutant fails `"env-secret"`, restore
green; **full `go test ./...` green**. `rheo-lint` 21, `rheo-code` surface 13.

**The in-memory SQLite service witness (`part-116`).** A TypeScript service entry (`serve(...)`/`.listen(...)`)
is witnessed by spawning the real process with `STATE_DB=:memory:`, a free `PORT`, and a temp side directory,
then probing its static `/api` GET routes; the app opens its own `node:sqlite` database (no mock). A route
path must start with `/`, so `c.get("user")` is no longer a route. Real project `kilolonion/etymology-site`
(Hono + `DatabaseSync`): `npm run test:hide-ai` and `npm run typecheck` are green; red `GET /api/auth`
unwitnessed; `--repair` writes `src/route_witness.test.mjs`; `node --test` is **1 pass** (`/api/auth` 200);
the re-scan has no `/api/auth` gap. Native fixture `tests/fixtures/ts-db-service/app.mjs` pins and runs the
witness. Boundary: static `/api` GET routes only; parameterized and mounted sub-routes are named, not faked.

**Seeded witness; synthesized route (`part-117`).** `--ts-witness=<spec.json>` compiles a seed chain into a
`node:test` witness: boot the project harness, POST the parent, capture the id, POST the child, request the
parameterized route, assert the payload. It can also synthesize a missing route (`kind: count|list`) and register
it. Second real service `selfdash` (Fastify + `node:sqlite`, 376 tests green): unseeded witness red (length 0);
seeded `GET /api/pages/:pageId/tiles` green; the missing `/tile-count` is 404, the synthesized route flips it to
200 `{count:1}`; **`npm test` 378/378**. The witness is in `test/api/`, so the project's own suite gates it.
Fixture `tests/fixtures/ts-witness/` pins the capture, interpolation, assertions, route SQL, and idempotent
registration. Boundary: closed `count|list` route shape; the seed is stated, not inferred.

**Prose route; measured argmax (`part-118`).** `--ts-prose="GET /api/pages/:pageId/latest-tile returns the most
recent tile on the page"` parses method/path/operation/entity/owner, synthesizes `src/routes/latestTile.js`
(`ORDER BY position DESC, id DESC LIMIT 1`), registers it, and writes a seeded witness (page, tile A, tile B,
assert B). On `selfdash` the prose witness passes **1/1**. The argmax law (`first(sort_by(xs,k)) = argmin(xs,k)`,
the engine's `sort_then_first` identity) is applied to the real `hostStats` selection: a one-pass
`busiestInterface`, a unit test (max, first-on-tie, empty), a `>` -> `>=` mutant that fails (`b` vs `a`), and a
measured win 0.228 -> 0.088 ms (1k), 3.600 -> 1.442 ms (10k), 58.530 -> 20.956 ms (100k). **`npm test`
380/380.** The prose grammar is bounded (latest/oldest/count, one entity/owner); the JS application is manual,
the law is the engine's.

**The certified argmin on a real body (`part-119`).** The public `sort_by_key` corpus (691 files) has no
adjacent `.first()` for a canonical pure-field key. `cockpit`'s `find_matching_account_id` has the adjacent
site with a pure tuple key `(acc.disabled, Reverse(acc.last_used))`; `pure_key` now accepts a tuple of field
paths optionally wrapped in `Reverse` (unit test; calls/operators still refuse). `rheo ask ... "simplify"`
proposes the certified rewrite with **proof 1, grid 121, "argmin"**. The covering test (three same-email
accounts: old enabled, newest enabled, disabled -> newest) passes; `cockpit-core` is **77/77**; a
`min_by_key` -> `max_by_key` mutant fails (`disabled` vs `newest`); measured 0.023 -> 0.017 ms (1k), 0.186 ->
0.077 (10k), 2.500 -> 0.788 (100k).

**The held-out test refuses; the missing premises are named (`part-120`).** Two fresh, green clones:
`etymology-site` (TS; `test:hide-ai`, `tsc` clean) and `glow` (Go; `go test ./...` green). The project report
reads **0 bodies/operations** in both; the Go CLI surface says **3 documented / 0 implemented**, but the flags
are real at `main.go:476-477` (a false contradiction). The TS `receipt --assess` reads 117 functions (0 refused)
but the crawl does not use it. No two-citation defect outside the table; the 30+ TS route gaps are tests. The
code core is **68.9% lossy** (46,816 -> 14,540 chars), a spec, not a proved cut. The ledger is not coherent on
Go and the capability does not transfer. Named next laws: (1) feed the assess reader into the project crawl;
(2) a Go implementation reader for the CLI surface; (3) a proof-carrying code cut law; (4) a docs-claim ↔
realization contradiction law for a service.

**The TS crawl reads the held-out service (`part-121`).** The TS adapter exposes `function_bodies`; the CLI
maps them to the same `BodyFact` with the engine's operation and lowered core. On the fresh `etymology-site`
backend the report goes **0 -> 514 accepted, 26 operations (5.05%), 24 distinct**, and finds **6 duplicate
groups** with two-citation findings (`daysBetween` x3, `minutes` x2, `sha256` x2, `body` x2, `primary` x3,
plus an `mcp` artifact). Five are refused: "a quoted expression, not an operation". The real `daysBetween`
trio is consolidated into `src/dates.ts`; `tsc` clean, `test:hide-ai` passes, the report is **512 accepted /
5 groups**, and the trio's citations are gone. Named next laws: a quoted-expression duplicate cut; a duplicate
key that includes the body (the `minutes` group is a false positive); a guide locator that climbs to the repo
root; an entry-point count for `main.ts`/`index.ts`. Test `ts_census` reads 2 TS bodies (was 0).

**The quoted-duplicate cut; the Go body census (`part-122`).** `rheo-lint --ts-cut-duplicate=NAME [--write]`
extracts top-level TS definitions, normalizes the body, and refuses unless params and body match; it writes
`<dir>/<name>.ts` and imports. On a fresh etymology backend the `daysBetween` trio (recommend:50, daily:131,
paper:35) is cut; `tsc` clean, `test:hide-ai` passes; the report is 512 accepted / 5 groups and the trio is
gone. The `minutes` group is a **real** duplicate (`mail.ts:588`, `push.ts:43`), not a false positive; the
`mcp.delete/get` group is the artifact; a differing-body fixture is refused. The cut is in the TS adapter, not
the reasoner. The Go census reads **167 accepted, 0 operations** on glow (was 0); the 3 documented flags are
still falsely missing (the CLI implementation reader is the next law).

**The Go CLI surface resolves (`part-123`).** The host surface read Rust sources only. It now reads `.go` and
resolves a documented `--flag` to `Flags().BoolVarP/IntVar` (the first string after the call), `Lookup("flag")`,
and the built-in `help` for cobra/pflag. On the fresh glow clone: **167 bodies, 3 documented / 3 implemented /
0 missing** (was 0 implemented, 3 missing). Test `crates/rheo-host/tests/surface.rs` pins it. Held-out rerun:
TS 512 bodies / 26 ops / 5 duplicate groups; Go 167 bodies / 0 ops; the `daysBetween` cut is green; the
remaining refusals are a Go operation reader and a proof-carrying >25% code cut.

**The Go AST lens (`part-124`).** `rheo-go` reads the accumulator loop: `x := 0; for _, v := range xs { x += e };
return x` is the engine's `Reduce`; a plain sum has no map; `n++` is a count; `*=` a product. The census parses
each file once (`bodies`) and maps the body to the same `BodyFact`. On fresh `restic` (own `go test
./internal/ui` green): **2092 accepted, 2 operations (0.09%)**; `DisplayWidth` is the first Go operation. The
lens is exactly three statements (init, one range loop, return); a build map or a longer body is a named
non-operation. Tests: rheo-go 4, ts_census 3 (TS bodies, Go bodies, Go operation). The >25% proof cut remains
refused.

**A proof-carrying duplicate cut with a suite gate (`part-125`).** The cutter records the per-cut proof
(the normalized body `fnv1a`, equal across members), the interior (N copies -> 1 helper), and runs `--suite=CMD`
before and after; a red baseline refuses, a red after restores. Fresh etymology: `--suite=false` refuses before
writing; the `daysBetween` trio (121+103+103 chars) cuts to one helper, **proof 4c95605a67030a3e, interior 3 -> 1
(66.6% fewer definitions)**, suite before/after green; report 512/5, the trio gone. The **file-level >25%** cut
is not claimed (327 chars of definitions replaced by one helper and three imports); the duplicate interior is
cut >25% with a proof. Tests: rheo-lint 27 (red-suite gate, proof/interior receipt).

**The dead-file law and the file-level refusal (`part-126`).** `rheo-lint --ts-cut-dead=PATH [--write]
[--suite=CMD]` builds the import census over src/test/web, refuses on any importer, and gates removal on the
suite. The selfdash `src/shared/containerUpdates.js` candidate (dead in a src-only scan) is refused by the full
census: `test/unit/shared.containerUpdates.test.mjs:10`, `web/components/TileCard.jsx:7`, `web/store.js:3`.
The Go/Rust candidates are live (a method set with an intra-file `isFile`, `_windows/_linux` build tags,
`#[path]` modules present in the compiler dep-info). No genuinely dead file exists in the held-out corpus, so
the file-level >25% proof-carrying cut is refused; the next law needs a compiler/LSP reference oracle and a
target with real dead code.

**The compiler oracle cuts a dead module (`part-127`).** `--rust-cut-dead=FILE` runs `cargo check
--message-format=json`, collects the file's `dead_code` items, refuses unless every function is warned dead,
removes the file and its `mod` line, and gates on the suite. Cockpit `qoder_native_profile.rs`: 227 lines,
8,437 bytes, **6 dead items**, `mod` at `modules/mod.rs:78`, **100% of the file cut**, `cargo test
--no-default-features --lib` **77/77** green before and after. Test
`a_compiler_dead_module_is_cut_with_the_suite_gate`. Go `deadcode`: glow 0; restic 14, but the files are live by
build tag/platform (Windows test, `selfupdate` tag). The file-level >25% cut is earned in Rust (100% of the
file); TS/Go candidates remain live; the project-level total is not claimed.

**Tag-aware Go, the TS dead body, the wider grammar (`part-128`).** `deadcode -tags selfupdate` and
`GOOS=windows` show restic's dead functions are platform-live (Linux vs Windows sets; the selfupdate package under
its tag); glow 0. The TS reference census finds `getMailLog` (`src/db.ts:384`, 4 lines/256 chars) with 0 references
in 27 files; `--ts-cut-function=getMailLog` cuts it with the definition + the entry `src/main.ts` as the receipt,
`tsc` and `test:hide-ai` green, the report 513. The prose grammar adds `sum of <field> for the <entity> on the
<owner>`: the `tile-width-sum` route (`SUM(w) AS total`) with a seeded witness (`w:2`,`w:3` -> 5) passes and
selfdash is **377/377**. The Rust dead module remains the 100% file-level cut. Open: TS/Go file-level >25%, the Go
2-operation basis, the cue grammar.

**The Go lens widens; the dead file refuses (`part-129`).** `rheo-go` now reads the build map (`out := []T{}` +
`append` + `return out` -> `Transform`) and the guard (`if pred { ... }` -> `Filter::Expr`) for both build maps and
accumulators; 7 tests. The real corpora stay multi-statement: restic 2092 bodies/2 ops, fzf 831/1, helm 1687/3,
gosec 2314/3, yq 790/2, gojq 546/0. The tag-aware deadcode oracle shows only platform-dead bodies (Linux vs
Windows sets; `inode` in a live Windows helper; `selfupdate` live under its tag); no whole dead Go file and no
production-dead TS file (the integrations are dynamic; `getMailLog` was a 4-line body). The TS/Go file-level
>25% cut is refused; the Rust dead module remains the only 100% file cut.

**External sweep, 150 largest crates (2026-12-10): 5,648 satisfied checks, 71 pairs, 2,027
refusals.** Laws: `return-type` 26, `safety` 25, `panics` 12, `errors` 8. The sweep is a precision
harness: it found **our** defects, not only theirs. Fixed: `nalgebra::try_inverse_mut` (a multi-line
`-> bool\nwhere …` made the `where` clause the return type; `declared_return_type` now collapses
whitespace before splitting, test `a_multiline_where_does_not_make_a_bool_return_a_finding`).
Named gaps: `bevy_ecs::linked_cloning` is a duplicate name (accessor `-> bool` and builder `-> &mut
Self`); the checker's last-definition wins checks the doc against the wrong body, so an ambiguous
name must be refused or resolved by the locator's fn cite/owner. `rug::modulo` documents a panic
that lives in the FFI/GMP callee; an external call is `Unknown`, not a finding. The true external
class remains `regex-automata`'s two false `# Panics` (repaired). The 71 pairs are a review queue,
not 71 bugs.

**The census caught a false finding in the new law.** The first `part-86` partition reported
**1 contradicted**: `docdrift.rs:3093` (my own `predicate_candidates` doc) quoting
`` `Returns true when <body>.` `` on a `Vec` return. The return-type law matched the phrase
**inside backticks** — a mention, not a claim. `boolean_call_cue` now ignores a cue inside a fenced
span (test `a_quoted_boolean_cue_is_a_mention_not_a_claim`); the report returns to **114 proofs / 0
pairs / 9 refusals**. The ledger line is `70 judged / 8 independent / 37 echo / 0 contradicted /
11 refused / 1,197 silent / 1,323 rows` (the 6 new public fns are silent; the contradicted row is a
refusal after the fix).

**Intention as a multi-witness hypothesis (2026-12-10, decision 0208).** The docstring is
demoted to one witness; an intention is a cited set (exact usage, body kind, test, role, name), and
it is `Observed` only when an authoritative witness asserts it, otherwise a `Hypothesis`. The first
rung lands: `docdrift::usage_of` classifies an exact call-site line as `Condition`, `Value`,
`Discard`, or `Unwrap` (test `a_call_site_usage_is_condition_value_discard_or_unwrap`). The crude
text-level probe was **invalid** — its 35 "conflicts" were `contains`/`insert` name collisions — so
the witness must ride the compiler's reference index. Next rung: attach the class to
`ImpactCitation` in `exact_callers`, count the classes in the partition, and report predicate
candidates for job-label functions. A completion is a `Hypothesis`, never `judged`; a repair needs a
failing covering test as its oracle.

**Explicit contract surface (2026-12-10).** `rheo-read::contracts::check_surface(dir,
contracts.tsv)` reads an **authored** second witness per function (`path:fn<TAB>sentence`) and
checks it with the one checker; the docstring is never rewritten. A row is `Proved`, `Violated`,
or a named `Refused` (no file, no function, malformed row). Demonstrated end to end on a job-label
function: `surface 3 rows · 1 proved · 2 refused` (the authored conjunction sentence proves; the
wrong conjunction and a missing target refuse). The `report` command prints the surface when
`contracts.tsv` exists at the project root. This is a capability, not a coverage number: the
denominator is the surface's rows, and the tree publishes 0 rows until a contract is authored.
Test: `crates/rheo-read/tests/contract_surface.rs` (3 rows, 2 tests).

**Document receipt (2026-12-10, `rheo-read --compact --text docs/whitepaper.md`):** the derived
cut loop runs on a real document and **refuses it**. 2,158 sentences; `sentence-conclusion`
entailments **2** (one reciprocal pair `c_1906 <-> c_1907`, from the schema example
`A is B, B is C, therefore A is C`), **removed 0** — cutting either side would lose the other's
premise. The other 7 mid-sentence `therefore` sites carry no in-sentence premise clause (the
premise is the previous sentence), and 1 site is code. The 37 cuts the render applies are
duplicate/layout spans, and the invariance is sound: claims **1,470 -> 1,470**, events
**82 -> 82**, numbers **124 -> 124**, 0 diff. So the whitepaper is not shortened by derivation;
the derived-cut core exists only on the authored `claim-combined.md` (41.9%, UDR 0). This is the
published floor, with each site's cause.

**The silent class is a fragment boundary, measured** (`rheo-read` contract report over
`./crates`: 113 proofs, 9 refusals, 0 findings, **1,209 disengaged doc blocks**):
`plain_description` **1,195**, `nonboolean_return` **12**, `prose_condition` **2**. The partition's
1,191 silent rows are almost all docs that state a *job* ("Parse a feasibility prompt", "Returns
the merged source") rather than a proposition about a boolean return; 1,066 contain no return word
at all. The description→effect law is **measured and refused**: of 219 effect-worded plain
docs, 38 have a direct effect, 189 delegate to a call, and **0 are refutable leaves**; a
class-only proof would bless "writes the report" from a body that writes something else, so
the law waits on an interprocedural effect summary (`docs/decisions/0206-silent-value-contract.md`). A report must also be run by a
binary built from the tree it reads and never while a source file is being edited: a stale binary
read the worded `entry_point` doc as `refused` (`part-61`), and a scan overlapping an edit read
three `contract.rs` rows as `silent` (`part-60`).

**Fulfilment is proof-gated, and measured** (`derived_contract_cause` over the same
1,213 plain docs): the writer can state a doc only when the body carries a
boolean condition. Reach: **1 writable sentence** (`docdrift::complete`), down
from 4 before the heal, and every written sentence must now pass the checker
(`check_in_file_with_pack == Satisfied`) or it is refused. The causes are the
value/effect frontier: `not_option_bool_or_result` **610**, `loop_body` **202**,
`result_reader_missing` **176**, `match_body` **73**, `value_is_not_a_condition`
**69**, `body_dump` **58**, `no_readable_guard` **3**. The loop/dispatch check now
runs before the condition read: it removed three false derived docs (a loop
mis-read as a condition, one of them unprovable). The **pack-bound value law**
(`bound_value_proof`) is a bounded landing: a doc `returns the <prose>` proves
when the pack declares `<prose> -> <symbol>` and the body's tail is exactly the
bound call; a compound noun, a suffix, a tuple, a wrong symbol, or no pack
refuses. A product-scale re-search of the **49 value-worded docs** found **0** whose prose
names the symbol its body returns: they state a value description or an
expression (`Returns the doubled count` / `count(x) * 2`, `Returns `(rewritten,
count)`` / `(out, count)`, `Returns the lexicon` / `self`). The binding would be
human-authored domain data, and no pack exists; the next lever is the value term
algebra, not a glossary. The workspace declares **0 value bindings**, so the ledger is unchanged
(`part-77`, clean: 68 · 22 · 43 · 0 · 12 · 1,171 · 1,316; the local-class law raised the report proofs 128 -> 132 but added one silent public-helper row; the five closure rows were already judged by the drift path). The Result-condition
reader is **landed for the guard-exit class**: `derived_contract` reads **87**
Result conditions (was 0; 81 still `result_no_readable_guard`), the writer's
proof gate admits **2**, a `?` body refuses (it needs an `is_ok()` law), and a
one-guard body is an echo (no write). The two-guard fixture wordifies, is
non-echo, and proves. The **`?` slice** also lands: `let x = EXPR?;` contributes
`EXPR.is_ok()` (the `is ok` atom), a single `?` is an echo, and `Ok(expr?)` is
`value_is_not_a_condition`. Reach: `derived_contract` reads **151** conditions
(result 129; was 109), the proof-gated writer admits **16**, and the contract
report is unchanged (proofs 119, refusals 10), so the ledger stays
61 · 20 · 43 · 0 · 12 · 1,177 · 1,313. The remaining unread classes:
`not_option_bool_or_result` 610, `loop_body` 202, `body_dump` 93,
`value_is_not_a_condition` 80, `match_body` 74, `no_readable_guard` 3.

**A variant-set atom converts the one real `body_dump` predicate.** `contradicts`
(`self.findings.iter().any(|f| matches!(f, Finding::Overrun(_) |
Finding::DimensionError { .. }))`) proves with "some element of `self.findings`
is one of `Finding::Overrun`, `Finding::DimensionError`"; the variants compare as
a sorted set, and a guard, a leading `_`, or a wrong variant refuses. The
contract report rises **119 -> 120 proofs**, `plain_description` 1,180 -> 1,179;
the corpus **w41** variant substitution is red (a `trap`). The other 92
`body_dump` rows are dispatch/validation bodies, not lets-tails.

**The default gate is green and honest** (`scripts/gate.sh`, 2026-12-10):
**498 targets, 3:36**, `--no-fail-fast`, exit 0. `sketch_scan`'s candidate gate
now accepts a structural cluster with **no caller in the census** (the caller
overlap is an in-product landing rule, not a structural one); `round_trip` names
its 20th lossy body (`translate_ts`, `implies`) with `wrong = 0`; `normalize`
joins a wrapped hyphen. Three corpus golds are published refusals with causes
(`bohm_gold` 8/21, `hiley` layout, `prompts_holdout` 45/46); `--strict` fails on
them. No gold was fitted.

## The priority ladder (2026-12-10)

> **The one number to move:** admitted claims covered by a *checkable* contract,
> with **false proofs = 0** — not the judged count. The ledger is the product;
> the ladder widens what it can judge.

1. **Value term algebra (ACTIVE, next).** A term for the returned value
   (`count(x) * 2`, `(out, count)`, `self`, `values.iter().sum()`) with a
   `returns <term>` clause and a proof rule. First slice: the declared value
   mechanisms (sum/count/product/min/max) worded "returns the sum of `X`" and
   proved against the body's chain, with a positive-control fixture and wrong
   mechanism/collection refusals. First real conversion:
   **Landed:** `Roll::total` (body `self.faces.iter().sum()`) gains
   `Returns the sum of `self.faces`.` and proves with two citations (`roll.rs:26`
   doc, `:28` body); callers `roll.rs`/`plugin.rs`/`lib.rs` and tests make the row
   **judged**; report proofs 120 -> 121, refusals 10. The seeded test was not a
   mutant killer (sum == product on its one sample), so a concrete `[2,3,4]`
   test was added: corpus **w42** (sum -> product) is red, the search refuses
   (trap). Falsifier for wider reach: a natural doc whose value phrase is a
   declared mechanism and whose body is that chain, with 0 false proofs.
   Measured today: 49 value-worded docs, **0** noun→symbol bindings, **0**
   production packs; the pack-bound law is a bounded positive control.
2. **Effect/description reader (NEXT).** A plain description's verb/object
   against the body's composed effects. Control: guide composition 1/13; no
   positive control yet, so it is refused until one exists.
3. **Test-oracle healing at product scale (NEXT).** Finding + red test + edit +
   covering scope, wired to `--fix`; no test → refusal (already law).
4. **Product target for the 25–50% code core (BLOCKED on a user/product).**
   `../dzog3d` is read-only; canonical crates are already minimal.
5. **Prose compaction as the minimal basis (ONGOING).** Authored closed corpora
   41.9%, natural prose 0%; the lossy render is labelled, the lossless witness
   is the gate.

**Stop:** call-rename atoms, judged-count chasing, ratio-chasing compaction,
superintelligence claims from a benchmark.

## Priority 11 — Judgment over the whole (ACTIVE, top priority)

> **Thesis (Bohm, *The Undivided Universe* §15.6/§15.8).** Order is *similar differences and
> different similarities*; a structure is where orders have points of contact; every mirror
> abstracts only some features. The engine owns the algebra of order (`Body::key` → `CoreIR`)
> but judges the doc in a different currency (text atoms, `is_echo` equality), so it can only
> ask whether the doc quotes the body. A judge is not a comparator: it is one contradiction law
> over one pack in which every artifact — body effect, caller use, test witness, doc claim — is
> a claim with a span. Agreement is a proof; disagreement is a two-citation finding; silence is
> `Unknown`. The unit is the **feature** (P11.4), not the function.

"Judge every row" means **no silent omission and no unnamed refusal** — a status and a citation
for every row — not a doc proof on every row. Two levers, both doc-side: **engagement** (silent
→ independent) and **independence** (echo → independent); `judged` is their intersection and
falls out of the partition.

- [x] **P11.1 Whole visibility — closed 2026-12-10 as a measured boundary.** The exact query runs
  for **every decided contract** (133 engaged of 1,311 rows), so visibility is not the limit:
  every unjudged row lacks a caller or a naming test, not a query. The protocol's granularity is
  one `textDocument/references` per symbol (≈1.4 s; the full pass is ≈5 min including indexing),
  and the host already builds the document-symbol table once per file; there is no batch request
  to exploit. One real defect was found and fixed on the way: the symbol lookup preferred a
  **field** over a method of the same name, so a method's "exact callers" were the field's reads
  (`choose_symbol` now ranks callable kinds first, unit-tested on the collision). Falsifier held:
  a comment or another type's method is never a caller — the server does not cite doc lines, and
  the receiver check rejects a foreign owner.
- [x] **P11.2 Domain-pack lexicon — closed 2026-12-10 as landed.** Bindings, single and
  disjunctive membership proofs (`bound_membership_proof`, `bound_disjunction_proof` — every
  disjunct set must be bound and named), the closure pack (`domain-pack.txt`, digest-pinned, CLI
  loading via `$RHEO_DOMAIN_PACK`). The standing rule replaced the "remaining rows": an echo row
  converts only when a doc names the referent in prose and an organ proves it two-sided with
  `is_echo == false`; that process is the P11.6/organ line, measured row by row, not a checklist
  item. Falsifier unchanged: an undeclared term resolves, or a converted doc still quotes the
  body.
- [x] **P11.3 Material: the essential-operation product — closed 2026-12-10: mechanism
  measured, prevalence refused by design.** `tmpagent/perfection-crate` holds one feature (the
  page-1 and stale counts over one slice) with **three lawful realizations** — two filtered
  passes, one pass with two counters, and a per-event rescan — a differential witness that all
  three agree on every grid case, and `feature::choose`, which selects **`one_pass` (1 traversal,
  6 cases)** and refuses a faster body with no witness. That instantiates the first two clauses
  of the definition on a real (authored) program. What remains blocked is the *prevalence* claim:
  no scanned product has a redundant feature with a green suite. Needs (a) a `../dzog3d` worktree
  authorization, (b) a named product, or (c) acceptance of the synthetic bound. Gate unchanged:
  propose, read back, apply, mutant-kill, judge in context. Falsifier: a fold that preserves the
  grid but drops the feature, or a line count called a code core.
  *Prevalence measured 2026-12-10:* over `tmpagent` — **80 crates · 381 accepted
  bodies · 3 with a selection site (3.75%)**, from `crates/rheo-rust/examples/prevalence.rs`
  (duplicate groups within one artifact plus fusion sites). The three-clause
  selection therefore has a real site in three authored crates (the fixture is one);
  prevalence beyond authored demos remains unmeasured and refused.
- [x] **P11.4 Feature-directed realization — closed 2026-12-10 as a measured boundary.** `feature::choose` selects by witnesses, drops dominated
  candidates, and extracts the declared minimum; `histogram_body_from_spec` synthesizes from the
  Spec (676-case grid, asymmetric mutant dead). **Boundary measured 2026-12-10:** there is no
  remaining real selection site in `crates/` — 64 production sort sites, **0** head-selects;
  `oracle.rs`'s sort+first is the role-refused differential reference; multidoc's sort is
  load-bearing for ordering. Reopening trigger: a feature whose alternative realization is not
  the present body. The `first`/argmin replay is *already* recorded (rule 141: the rewrite
  landed with `check` exact and its covering test green) and is not new evidence.
- [x] **P11.5 The telos ledger — closed 2026-12-10.** `telos::{role, status, partition,
  classify}`, the oracle-refusal law (private helper, test-only callers, equality assertion
  against the public implementation; the 38 loose false positives retired), the private-file
  scan, and the four-kind corpus at **22 rows, precision 1.00**. `report` prints the seven-class
  partition and, with `RHEO_PARTITION=1`, `{status} {row} · role {role}` for every function — so a
  row states both what was judged and what the function is for. A refusal is a judgment; the
  oracle is refused by name with both sides cited.
- [x] **P11.6 The witness leg — closed 2026-12-10: all 17 rows witnessed.** Seventeen proved
  rows had an exact caller and no naming test. Each now has a discriminating test in its owning
  crate (assemble ×5, reader question shapes ×2, engine predicates ×2, `is_fitted`,
  `is_searchable`, `is_generation`, `install`, `claims`, `is_callable`, `complementary`,
  `alias_token`), and each was proven live by a **mutant kill** — eight bodies were reverted and
  the named test went red, then restored green. Two blockers were healed at the cause: the LSP
  symbol lookup preferred a **field** over the method of the same name (`choose_symbol` now ranks
  callable kinds first), and a patch had displaced `exact_callers`' doc block, silently dropping
  a partition row (restored; the row count is measured, never assumed). `examples/unjudged` is
  the lister; `examples/lsp_probe` is the symbol/reference probe used to root-cause the field
  collision. Falsifier held: a test that passes before and after a revert would have been
  refused.

**Order.** Every P11 item is closed. The standing line is the echo frontier
(`examples/unjudged` lists every echo row whose caller and test edges are already exact): one
organ per conversion, each with refusal cases and a corpus row. P11.3 reopens only on a
user-named product; its mechanism is measured and its prevalence is a stated refusal.

**Named refusals, not backlog.** More text-atom laws (the mapped candidates are the measured
set), more duplicate shapes (semantic groups refused by name), a "judged %" target that
privileges the doc mirror, a fold chosen by line count without a feature, and mass-generated
docs (they convert silent → echo, and echo is explicitly not a judgment).

## Priority 12 — The repair benchmark (the bridge to demonstration)

> A capability is not a demonstration. It needs an **external oracle**, a **held-out corpus**,
> and a **refusal class**. The strongest available is *repairing its own history*: revert a past
> fix, keep its test, make the test pass.

- [x] **P12.1 Mine the corpus — closed 2026-12-10.** `scripts/repair_bench.py`: worktree at the
  parent, the child's test as oracle, red required, source diff applied, green required, a
  receipt; a green-before candidate is refused `not-a-repair`; a compile failure is excluded
  (the fix must be behavioral). History supplies few such rows — this repository adds features
  with tests, not fixes with tests — so the frozen mutation corpus is the denominator:
  `scripts/mutation_corpus.py` + `scripts/mutation-corpus.tsv`, **44 red faults**, each file
  restored byte-for-byte.
- [x] **P12.2 The repair loop — closed 2026-12-10.** `rheo_host::repair` (single-token search:
  comparison, boolean, integer ±1) with the **whole covering scope** as the oracle: a
  single-test filter was measured to admit a degenerate green (`==→!=` with no pair emitted).
  The engine's own repair of an injected `external_public` flip is green (4 passed); the
  historical API-adding fix is refused (`NoCandidate`).
- [x] **P12.3 The score — closed 2026-12-10.** `scripts/repair_score.py` +
  `scripts/repair-score.tsv` over the 44 faults: **23 repaired-exact, 21 refused** (all string /
  identifier faults — correct), **0 false-repair, 0 not-red**. Witnesses are shape-classified
  (`scripts/witness_gen.py`, fourteen shapes) and every blind round scored with zero false
  repairs; the blind rounds found and fixed real generator bugs (cross-file callee resolution,
  enclosing-impl lookup, multi-disjunct set bodies). Zero false repairs is corpus-scoped, not
  general.
- [x] **P12.4 Closed-spec prose trial — closed 2026-12-10 at `UDR = 0`.** Three scales: pinned
  Rust Reference sections (expressions 70/1, boolean 19/0, `checked`), the authored closed
  taxonomy (265 admitted / 111 entailed / 111 removed), the fetched Koragraph page (75/1).
  Natural books state no closure (Undivided 18/2,533, all identity pairs; whitepaper 2). The
  mechanism is exact where the spec states its conclusion; coverage follows stated closure.
- [x] **P12.5 Production folds — closed 2026-12-10.** In-tree: `docdrift::count_kinds` (two
  filtered counts → one pass, `rheo-host` lib 132 green at landing). dzog3d: the owner landed
  the provenance fold (commit `6d68ba0`, `dzog-play` 100 passed, independently re-verified).
  Bounded claim: a pass fusion on tested helpers, not a feature-level cut.

## The dream (acceptance)

Closed dream items (`D1`–`D4`, `D6`, `P0`, `P1.1`–`P1.10`, `AA`–`CC`, `5.1`, `6.1`, `7.1`,
C7.527/C7.529/C7.525/C7.526, the core-distinction measure, real-world usability, dropped
losers) are archived at [`2026-12-04`](./docs/archive/tasks-2026-12-04.md),
[`2026-12-05`](./docs/archive/tasks-2026-12-05.md), and
[`2026-12-06`](./docs/archive/tasks-2026-12-06.md). No open dream item is carried here.

## Closed priorities (pointers)

- **S0–S5 (the triad)** — decisions 0183/0185/0186/0187/0188/0190/0192/0194/0195/0196; receipts
  in the 2026-12-05/06 archives.
- **P1–P3, Stage 12, P4, P5, P6** — closed with their measured boundaries or landings; the
  full narratives are in [`2026-12-10`](./docs/archive/tasks-2026-12-10.md) and earlier
  archives. Live contracts they landed remain under *Live contracts* below.
- **P7 (self-folding), P8 (superintendent assessment), P9 (normalization/composition/cascades),
  P10 (super-compression)** — closed 2026-12-09/10 with recorded refusals; narratives in the
  same archive. Their triggers are unchanged: a chosen corpus or a new interface, not another
  slice at the same wall.

## Live contracts

- **Crawl, service attachment, unified diff** (C7.137/C7.139/C7.140): `report <dir>` reads the
  guide → entry points → src; an uploaded code document is a read-only diff; `--write`/`--yes`
  applies.

The standing review laws live in [`AGENTS.md`](./AGENTS.md); the active design contracts this
file tracks:

- **One condition grammar** — decision [0160](./docs/decisions/0160-condition-and-loop-grammar.md):
  a body is a clause list with a value tail; a condition is one grammar (code expression | prose
  comparison | pattern membership), normalized once; the writer's form is part of the law.
- **Copy forms are stated, not guessed.** `keeps each cloned x` carries the form; an owned
  collect with no stated form refuses by name.
- **A clause is read whole.** A reduction cue follows at most one owner name; a binary return's
  trailing words are a destination or a refusal. A truncated reading is a wrong program, even
  when it compiles.
- **A value mechanism may be a sequence's tail.** A filter or a map after a binding is the
  body's value, and the clauses before it travel with it as the transform's prefix.
- **A quote is certified by its text.** A fenced value is restated verbatim; a quote with no
  declared signature infers the mechanism's header, and an opaque quote still refuses.
- **A question mark inside a fence is code.** A construction prompt with `??` in a quoted span
  is authoring, not an interrogative.
- **Learned structure keeps its tier.** A user-taught fact or pack rule is `Declared` with its
  citation forever; a discovered rule carries its counterexample scan. No admission path
  upgrades provenance, and a tampered pack refuses by digest.
- **A value in statement position is a statement.** A terminated call or `return` is a step; a
  branch that ends in an exit is bracketed; one scan (`split_clauses`) decides where a clause
  ends.
- **An arm belongs to its owner.** `try … else …` and `for … else …` are the construct's own
  arms, parsed inside its clause; a sibling `otherwise` attaches to whatever `when` is open,
  which is a measured bug, not a design.
- **The sentence is a projection, and it re-reads.** `sentence::of_block` must emit a sentence
  `project_prose` accepts back to the same `Block` (decision 0176: closure compares structure,
  layout is canonical; lost structure is a regression).

## Parked

- **Subterm fold beyond the probe (measured 2026-12-07, lens extended).** The AST lens projects
  fold heads mid-block and the scan finds three candidates — all refused on landing economics
  (std combinators, one-line sites). Reactivate when a product shows repeated domain subterms
  above the gates.
- **The 25–50% essential-operation cut (0197)** — blocked on a user-named product with a
  redundant feature and a green suite. Reactivate on that trigger, or on explicit authorization
  for the bounded `axe` Go package claim.
- **The move calculus (Phase 0–6, Phase 2/3 repair search, `MoveLedger`)** — archived at
  [`2026-12-04`](./docs/archive/tasks-2026-12-04.md); reactivate only with a named consumer and a
  frozen-span falsifier.
- **P5.7 the definitional lift** — parked; activates only when a frozen span and a real lift
  fixture exist.

## Pointers

Super-intelligence architecture proposal (Carmack/Hiley/Data): [`tasks.md`](../../tasks.md) (2026-12-04
pivot entries). Task-order decision:
[`docs/brainstorming/2026-12-04-task-order.md`](./docs/brainstorming/2026-12-04-task-order.md).
Design and laws: [`docs/whitepaper.md`](./docs/whitepaper.md). Decisions:
[`docs/decisions/`](./docs/decisions/). Method: [`docs/brainstorming.md`](./docs/brainstorming.md).
Measurements and losers: [`tasks.md`](../../tasks.md). Test plan: [`docs/testing.md`](./docs/testing.md).
Second opinions: [`skills.md`](./skills.md). `audit`/`explain`/`check`/`optimize` are the four
verbs this file measures; a failure in any of them over this repository is an engine gap, not a
special case. Inquiry review basis: Williams & Huckle, *Easy Problems That LLMs Get Wrong*,
[arXiv:2405.19616v2](https://arxiv.org/abs/2405.19616v2).
