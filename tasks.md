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

### I1 One complex — [ ]
**Goal.** Code and prose lower into one `CoreIR`/`Spec`/`Law`; the string-held
IR modules retire; the census fact type moves from `rheo-rust::census` to the
engine (or a shared crate) so Rust, TS, Go, and Python produce one fact.
**First.** Move `BodyFact`/`Class`/`Summary` to the engine; every adapter
returns the engine type; the host consumes only it.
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
**Next.** Add TS/JS routes and Rust verbs; the tombstone marker; the
`contradicted`/`inert`/`duplicate` classes with two citations.
**Acceptance.** The held-out glow ledger names the hidden flags; the report
prints the classes; a row with two citations or a refusal.
**Falsifier.** A documented flag is reported hidden; a realized flag is dropped;
a tombstone is reported hidden.

### I3 The oracle trait — [ ]
**Goal.** One `ReferenceOracle`/`ProofOracle` used by every cut and rewrite:
compiler dep-info, LSP references, `go list`, the project suite. A cut without
an oracle refuses.
**First.** The trait in the engine/host; the Rust dead-module cut and the
certified argmin consume it; a second per-language oracle is refused.
**Acceptance.** The dead module and the argmin carry the oracle verdict; a cut
with no oracle is a named refusal.
**Falsifier.** A cut with no oracle; a second oracle per language.

### I4 Proof-carrying cuts — [ ]
**Goal.** The interior partition: dead, duplicate, and unobserved bodies cut
only with the surface/oracle ledger unchanged; a per-cut receipt and the suite.
The file-level >25% target is open: no whole dead TS/Go file exists in the held-out
corpus; a platform-specific target needs the user's decision.
**First.** Route the Rust dead module, the duplicate-interior cut, and the TS
dead body through I3; measure the file and project percentages.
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

### I6 The six-step gate — [ ]
**Goal.** On a fresh TS+Go+Rust held-out, one run: (1) surface map, (2) a defect
or law with two citations, (3) a red→green repair, (4) an interior cut with
proved cuts, (5) the ledger, (6) the second domain. The claim is earned only if
all six pass; otherwise the named missing premise is the next law.
**Acceptance.** The ledger; the suites; the file-level cut; the generation.
**Falsifier.** A per-ecosystem receipt is called the claim.

## Current measured state (2026-12-10)

The pre-integration receipts remain evidence of parts: the Rust
`qoder_native_profile.rs` 100% compiler-dead module cut; the certified
`cockpit` argmin; the TS `getMailLog` 4-line dead body; the `daysBetween`
duplicate interior; the Go 2092 bodies/2 operations; the `sum of w` route; the
Go tag-aware dead bodies (platform-live, no whole file). The six-step test
refuses at the TS/Go file-level >25% cut and the general generation claim.
The first integration slice is landed: the surface ledger names the hidden
classes (glow 3/3/0/10) and the report prints them. The next slices are I1 (one
fact type), I2 (TS routes, tombstones, the other surface classes), and I3 (the
oracle trait).
