# Tasks — rheo-llm: the integration phase

> **Keep this file under 1000 lines.** An index, not a ledger. The pre-integration
> list (S0–S5, P1–P12, the measured refusals) is archived at
> [`2026-12-10-integration`](./docs/archive/tasks-2026-12-10-integration.md);
> the measurement narrative stays in [`log.md`](./log.md).
>
> **North star.** One complex, two projections, one order, one ledger. A program
> is a complex of promises, realizations, oracles, and claims; the engine is the
> implicate order, the language adapters are explicate projections. Repair,
> optimization, and generation are lawful projections of the one complex, each
> with a certificate and a green-suite gate. No LLM in the answer path.
>
> **Gate.** `RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh` over the
> package list, plus `cargo clippy --workspace --all-targets`, from a clean
> checkout (AGENTS.md rule 14). Format by explicit `-p` list.
>
> **Legend.** `[x]` landed with a test and a gate, or a measured boundary/refusal;
> `[~]` a first slice landed, the rest open; `[ ]` open.

## The vision: the one complex is the product

The engine, not the linter, must own the morphogenic acts:

- **Surface.** A program's promise grammar (CLI flags/verbs, HTTP routes, public
  signatures) against its realizations (code), with `coherent`, `gap`, `hidden`,
  `contradicted`, `inert`, `duplicate`, each row two citations or a named
  refusal. A tombstone is a maintained refusal, not a hidden surface.
- **Oracle.** One reference/proof interface — compiler dep-info, LSP references,
  `go list`, the project's suite — that every cut and rewrite must satisfy.
- **Cut.** The interior is removed only when the surface/oracle ledger is
  unchanged; a per-cut receipt (two citations, the oracle, the invariance).
- **Inverse.** A prose claim lowers to the same `Spec` a body projects to; the
  same complex runs both ways. The cue grammar is the seed, not the authority.
- **Gate.** The six-step held-out test is the only demo. A per-ecosystem receipt
  is evidence of a part, never the claim.

**The adapter rule.** A language is a lexer, a block splitter, and a statement
table. No new law in an adapter; no surface reader that the engine does not own.
The one fact type (`BodyFact`/`Spec`/`Law`) lives with the engine.

## The ladder

### I0 Archive and plan — [x]
Archive the pre-integration ledger; write this ladder. No code claim.

### I1 One complex — [~]
**Goal.** Code and prose lower into one `CoreIR`/`Spec`/`Law`; the string-held
IR modules retire; the census fact type moves from `rheo-rust::census` to the
engine (or a shared crate) so Rust, TS, Go, and Python produce one fact.
**First slice [x].** `BodyFact`/`Class`/`Effects`/`Summary`, the duplicate
quotients, `artifact_of`, `crate_root`, and `summarize` live in the new
`rheo-census` crate (`rheo-reason` only). `rheo-rust::census` re-exports them
and keeps the Rust reader; the CLI builds the shared type for the TS and Go
facts. Evidence: `rheo-rust` 150 lib + 5 duplicate-group tests, `rheo-cli`
`ts_census` 3 tests, clean builds.
**Next.** Lower the code and prose `Spec`/`Law` into the one `CoreIR`; retire
the string-held IR modules; the adapter ratchet scans for a second fact type.
**Acceptance.** One fact type; the four adapters compile against the engine; a
paired prose↔code fixture has one `Spec` key; the `adapter_ratchet` scans for
engine names outside the thin API.
**Falsifier.** An adapter defines the fact type; a per-language law remains in
the host; the paired fixture differs.

### I2 The surface law — [~]
**Goal.** One project surface ledger: promises from the guide, realizations from
the code, tombstones from hidden/disabled markers; the six classes; two
citations.
**First slice [x].** `rheo-host::surface::CliSurface` reports `flags_hidden`
(realized Go flags with no promise) beside `flags_missing` (a promise with no
realization). `report` prints the three-class ledger:
`{documented} documented · {implemented} implemented · {missing} missing ·
{hidden} hidden`, and the JSON carries `flags_hidden`. On the held-out glow:
**3 documented · 3 implemented · 0 missing · 10 hidden** (`--all`, `--config`,
`--debug`, `--line-numbers`, `--mouse`, `--pager`, `--preserve-new-lines`,
`--style`, `--tui`, `--width`). A Go fixture pins the hidden class.
**Second slice [x].** The TS/JS HTTP surface: `rheo_code::surface::ts_routes`
resolves same-file mounts by fixpoint (a nested mount may precede its parent),
and `ts_project_routes` resolves the mount graph across files through imports.
`rheo-host::surface::routes` reads the guide paths as promises and reports
`coherent` (a promise cite and a realization cite), `hidden` (a realization no
guide names), `mount` (a promised prefix, not a leaf), `missing` (a promise no
route answers), and test-witnessed routes. The namespace filter (a guide path
whose first segment is not the program's own route namespace is a file path,
not a promise) excludes deployment prose. On the held-out etymology backend:
**91 routes · 3 coherent · 88 hidden · 1 mount · 0 missing · 0 test-witnessed**
— the three coherent rows are `POST`/`GET`/`DELETE /api/mcp`
(`README.md:38` vs `src/mcp.ts:256/273/274`), the mount is `/api`
(`README.md:66`), and the nested admin endpoints resolve to
`/api/admin/entries/...` (was `/admin/...`). Tests: `rheo-code` `surface_routes`
3, `rheo-host` `surface` 3 (the route classes and a test witness).
**Third slice [x].** The ledger repaired a real drift on this repo: the
whitepaper promised `--rebuild`, the code implements `check`. The bullet now
names no stale surface; `report ./crates` is **40 documented · 40 implemented ·
0 missing** (was 1 missing) and the capability partition is **19 supported ·
7 partial, all prose** (was 8 with one drift). The ignored census
`cli_surface_net_census` and the pinned `capability-partials.tsv` record the
repair.
**Fourth slice [x].** A clap derive is a realization: `#[arg(long)] json`
declares `--json` even though the literal never appears. `clap_long_flags`
resolves the field (snake_case to kebab-case, or an explicit `long = "name"`),
and a documented flag whose every guide occurrence sits in install prose for an
external package manager is `foreign`, not missing. On the held-out cockpit:
**6 documented · 5 implemented · 0 missing · 1 foreign · 0 hidden (0.00%)** —
`--json`, `--instance`, `--launch`, and `--refresh` resolve to
`crates/cockpit-cli/src/main.rs:16` and `automation.rs`; `--no-quarantine` is a
Homebrew flag (`README.md:413` near the `brew install` block). Tests:
`rheo-host` surface 5.
**Fifth slice [x].** A short flag and its long form are one surface: a Go
`*VarP` declaration pairs `-p` with `--pager`, and a guide naming either form
promises the flag. `MarkHidden("name")` is a maintained refusal, not a hidden
surface, and the built-in `help` is not a leak. Glow moves from
**3 documented · 3 implemented · 9 hidden** to
**6 documented · 6 implemented · 0 missing · 5 hidden** (`--all`, `--config`,
`--line-numbers`, `--preserve-new-lines`, `--tui` are genuinely undocumented).
Test: `a_documented_short_flag_promises_its_long_form`; `rheo-host` surface 6.
**Next.** Add Rust verbs; the tombstone marker; the
`contradicted`/`inert`/`duplicate` classes with two citations.
**Acceptance.** The held-out glow ledger names the hidden flags; the etymology
backend names 88 hidden route endpoints and 3 coherent two-citation rows; a row
with two citations or a refusal.
**Falsifier.** A documented flag is reported hidden; a realized flag is dropped;
a tombstone is reported hidden.

### I3 The oracle trait — [~]
**Goal.** One `ReferenceOracle`/`ProofOracle` used by every cut and rewrite:
compiler dep-info, LSP references, `go list`, the project suite. A cut without
an oracle refuses.
**First slice [x].** The behavior-oracle gate: a proven cut may preview freely,
but a **write** is lawful only with a named suite. All four cut paths
(`--ts-cut-dead`, `--ts-cut-function`, `--ts-cut-duplicate`,
`--rust-cut-dead`) now refuse a write with no `--suite`
(`no behavior oracle names this cut`), and the suite runs before and after with
a restore on red. The proof (an import census, a body key, compiler deadness)
is not a behavior oracle by itself. Evidence: the new lint test
`a_write_without_a_behavior_oracle_refuses_every_cut` covers all four paths and
asserts every source is untouched; the existing suite-gated cuts stay green;
`rheo-lint` is green.
**Second slice [x].** `rheo_reason::reference::ReferenceVerdict` is the one
deadness form: `Dead { oracle, definition, evidence }`, `Live`, `Unknown`.
`proved()` requires evidence, and every dead cut prints
`oracle: <name> proves <file> dead (...)`: the compiler (`cargo dead_code`), the
TypeScript import census, and the name census are the same verdict. A `Live`
or `Unknown` verdict refuses the cut. Tests: `rheo-reason` reference 2;
`rheo-lint` green.
**Next.** An LSP/`go list` oracle behind the same verdict; the reference count
is the fact, the verdict is the form.
**Acceptance.** The dead module and the argmin carry the oracle verdict; a cut
with no oracle is a named refusal.
**Falsifier.** A cut with no oracle; a second oracle per language.

### I4 Proof-carrying cuts — [~]
**Goal.** The interior partition: dead, duplicate, and unobserved bodies cut
only with the surface/oracle ledger unchanged; a per-cut receipt and the suite.
The file-level >25% target is open: no whole dead TS/Go file exists in the held-out
corpus; a platform-specific target needs the user's decision.
**First slice [x].** The three dead cuts carry the reference verdict
(`oracle: cargo dead_code | import census | name census`) and the behavior
oracle (a named suite, green before and after, restored on red), plus the
measured reduction. Live targets refuse (`still imported by`, `referenced
by`). The live proof is the cockpit `qoder_native_profile.rs` cut: 227 lines,
**100%** of the file, 6 compiler dead items, suite green before/after
(`docs/experiments/2026-12-11-six-step.md`). The TS dead body and the
duplicate-interior cut carry the suite and the body key; their file-level
percentage is the named open target.
**Acceptance.** Each cut names both citations, the oracle, the suite, and the
measured reduction; a live target refuses.
**Falsifier.** A cut without the oracle or the suite; a dead target invented.

### I5 The generation inverse — [ ]
**Goal.** A claim lowers to the same `Spec` a body projects to; the inverse
writes the body/route from the `Spec`, not from a cue table.
**First.** The `sum of <field>` route moves behind the `Spec`; the writer reads
the `Spec`; the projected body has the same key as the sentence.
**Acceptance.** A spec-to-body test with the project's suite; a paired
body/spec key; a refusal where the spec is outside the fragment.
**Falsifier.** The generator invents a body; the cue table is the authority.

### I6 The six-step gate — [~]
**Goal.** On a fresh TS+Go+Rust held-out, one run: (1) surface map, (2) a defect
or law with two citations, (3) a red→green repair, (4) an interior cut with
proved cuts, (5) the ledger, (6) the second domain. The claim is earned only if
all six pass; otherwise the named missing premise is the next law.
**First run [~].** The measured state is
[`docs/experiments/2026-12-11-six-step.md`](./docs/experiments/2026-12-11-six-step.md):
surface map glow `6/6/0/5`, cockpit `6/5/0/1`, etymology `91/3/88/1/0`; defect
glow `main.go:486` (binding vs the `main.go:468-479` flag block); red→green
`rheo-lint --fix` with `binding_test.go` red before and green after; cut
cockpit `qoder_native_profile.rs` 227 lines, **100%**, suite green before/after;
ledger the reports; second domain TS routes + Rust clap. **The composite is not
one project**, the cut is Rust only, and the repair is one line (0.02%), not a
25% behavior change. Those are the named refusals, not hidden.
**Next.** A single held-out project with all six (or the explicit composite
decision) and a TS/Go file-level cut target.
**Acceptance.** The ledger; the suites; the file-level cut; the generation.
**Falsifier.** A per-ecosystem receipt is called the claim.

## The discourse master (D)

The dream: a book is a question space, not a database. The engine keeps the
author's relations — definition, argument, contrast, example, question — with
the span that carries them, and answers by cited assembly or by a named
refusal. The book is the authority; the graph is an **explicate** index, the
answer an explicate unfoldment. The implicate order is the text's generative
whole, not the graph (Bohm, *The Undivided Universe*, pp. 354, 361).

### D1 The discourse graph — [~]
**Goal.** `read` a text into its relations; `ask` the five question shapes
(define, compare, why, example, retrieve); every quote is a span; an
unanswered question is a refusal. No generated claim.
**First slice [x].** `rheo_read::discourse` and the
`rheo-discourse <file> <question>` binary. The relations are definition,
argument (`because`/`since`, `therefore`/`thus`/`hence`/`so`), contrast
(`but`, `however`, `unlike`, `distinction between A and B`, ...), example,
question, claim. OCR page furniture is filtered by a line-preserving blank.
Six hermetic tests (definition, comparison, argument, example, refusal, no
invented quote); `rheo-read` lib **255 passed, 2 ignored**. Live on
`docs/philosophy.md`: a two-citation comparison (`philosophy.md:37`), a
holomovement passage (`:37`, `:228`), and an honest refusal. On a 551-line
*Undivided Universe* section: a cited quantum-potential passage; the
comparison refuses because the OCR does not state a clean two-term contrast.
Ledger: [`docs/experiments/2026-12-11-discourse.md`](./docs/experiments/2026-12-11-discourse.md).
**Next.** Paragraph-window arguments; the claim reader's definitional cues
(`we call`, apposition, the glossary); a why-matcher on claim identity, not
keyword overlap; a gold set of supported subgraphs; the minimality rule.
**Falsifier.** An invented quote; an answer with no cite; a refusal reported
as an answer.

## Current measured state (2026-12-11)

The pre-integration receipts remain evidence of parts: the Rust
`qoder_native_profile.rs` 100% compiler-dead module cut; the certified
`cockpit` argmin; the TS `getMailLog` 4-line dead body; the `daysBetween`
duplicate interior; the Go 2092 bodies/2 operations; the `sum of w` route; the
Go tag-aware dead bodies (platform-live, no whole file). The six-step test
refuses at the TS/Go file-level >25% cut and the general generation claim.
The integration slices are landing: the one census fact (`rheo-census`), the
hidden CLI flags (glow 3/3/0/10), the HTTP route surface (etymology 91 / 3
coherent / 88 hidden / 1 mount / 0 missing), the clap/foreign CLI classes
(cockpit 6 documented / 5 implemented / 0 missing / 1 foreign), the
behavior-oracle gate for every cut write, and a UTF-8 reader repair found by
the held-out cockpit report (red: a Chinese body panicked at
`code_prose.rs:2976`; green: the report completes, `rheo-rust` 60 suites).
The discourse slice is the first step beyond the integration ladder: a text's
definitions, arguments, contrasts, and examples answer `define`, `compare`,
`why`, `example`, and retrieval questions with exact cites, or refuse. It is a
seed, not a domain master: arguments are still single-sentence, definitions are
still copular, and the metric (a gold set of supported subgraphs) is open. The
open integration slices are I2's Rust verbs and tombstones, I1's deeper
Spec/Law lowering, I3's LSP/`go list` oracle, I4's TS/Go file-level cut target
(a user decision), and I5's route `Spec` pairing. The six-step composite is
measured; a single-project six-step is the falsifier still refused.
