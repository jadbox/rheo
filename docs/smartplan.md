# SmartPlan: Evolving `rheo ask` into a Logical Compaction Engine for Code and Prose

> **One complex, one order, one ledger — now projected onto compaction.**
> An artifact's essential form is the minimal subset of claims, rules, or code
> that preserves its logical closure and contract. Everything outside that core
> is classified with a checkable witness — never guessed, never silently dropped.

## 1. Empirical Assessment: Live `rheo ask` Probes

Before designing anything, we probed the current `rheo ask` binary against real
prose ([`The_Undivided_universe.md`](../../The_Undivided_universe.md), 906 KB,
20,407 lines, 157,035 words) and real Rust code (`crates/plugin-calc`,
`crates/rheo-read/src/ops.rs`). Every finding below is directly observed.

| Probe | Command | Observed Result | Root Cause |
|---|---|---|---|
| **Prose overview** | `rheo ask The_Undivided_universe.md --overview` | `pages=1 sentences=7647 claims=1936`, all 139 sections reported as `(p1–0)` | `reader::pages()` splits on `\x0c` / `=== page N ===`, not Markdown `<!-- page break -->`; page-break comments also leak into quotes. |
| **Prose compaction** | `rheo ask The_Undivided_universe.md "compact this prose to its essential claims and remove redundant sentences"` | `autocorrect: prose -> prove`; `refused: claims need a .rhl ledger` | (1) Autocorrect runs before intent routing and rewrites command vocabulary (`prose` → `prove`). (2) The word `claims` hits a legacy `.rhl`-only guard even though `rheo-read` extracted 1,936 claims. |
| **Prose consistency / dead prose** | `rheo ask The_Undivided_universe.md "what logical inconsistencies or dead prose are in this document?"` | `9 inconsistency(ies) in 8553 attested claims` — **all 9 are false positives** (`"It is necessary..."` vs `"It is not necessary..."`, `"There is..."` vs `"There is never..."`, `"This is..."` vs `"This is not..."`) | `consistency::check` treats unresolved deictic/expletive subjects (`it`, `this`, `that`, `there`) as one global entity across 400 pages, violating the pronoun abstention rule. |
| **Code crate compaction** | `rheo ask --root crates/plugin-calc "compact dead code and simplify this crate to its essential functions"` | Ignored `crates/plugin-calc`, ran BM25 over PDF books, indexed 670 pages of `rust_book.pdf`, returned `refused: no attested event kind for 'code'` | `ask` has no `TargetKind::CodeWorkspace` route; `--root` falls through to the library/prose discovery path. |
| **Code file compaction** | `rheo ask crates/rheo-read/src/ops.rs "what dead code or complexity can be compacted here?"` | Ran English prose extraction over Rust source (`entities=7, events=19, claims=2`), returned `refused: no attested event kind for 'compact'` | `ask` treats any non-`.rhl` file as English prose instead of inspecting file kind / language profile. |
| **Logic compaction** | `rheo tests/gold/html5-paraphrase.rhl --stats` | Exact: `compaction: 2.16x (fact 1.38x, rule 2.67x, body 2.75x)` in `0.11 ms` | Engine compaction and `ProofGraph::minimal` already work; rule-deletion simplification still lives in `scripts/self-simplify.py`. |

### Diagnosis

Rheo already possesses strong, exact primitives across its crates and lab
scripts (`ProofGraph::minimal`, `self-simplify.py`, `plugin-lsp`, `code-shape.py`,
`dispatch-shape.py`, `rheo-read::ops`, `consistency.rs`, `plugin-lp::prose`),
but **`rheo ask` cannot route a compaction or simplification prompt to any of
them**, and four concrete foundation defects corrupt prose and code inputs
before reasoning even begins.

---

## 2. The Unifying Law (Implicate Order of Compaction)

Rather than bolting separate heuristics onto `ask`, we project **one law** across
all three domains (`.rhl` logic, source code, and prose).

**Law of Exact Compaction:** Given an artifact $A$ with an inspectable
projection $\Pi(A)$ (pointwise closure for `.rhl`, compiler/LSP contract + tests
for code, claim/event/numeric ledger for prose), every unit $u \in A$ belongs to
exactly one of four disjoint, checkable partitions:

| Partition | `.rhl` Logic | Source Code (Rust / LSP) | Prose (`.md` / `.txt` / `.pdf`) | Permitted Action |
|---|---|---|---|---|
| **1. Load-bearing (Essential Core)** | Facts & rules in `ProofGraph::minimal` / closure-changing rules | Reachable items, tested/public API, unique logic | Admitted claims (`definition`, `rule`, `has`, `requires`, `depends_on`), attested events, numeric constraints | **Keep** (cited with span & proof) |
| **2. Duplicate / Subsumed** | Canonical duplicate or subsumed rule (`pointwise_hash` equal) | Compiler-attested unused imports/vars, identical token skeletons | Restatements mapping to an existing canonical claim `(pattern, subject, verb, object)` | **Compact** (retain all spans; form, not magnitude) |
| **3. Dead / Scaffolding** | Redundant rule (fires, but deletion preserves `pointwise_hash`) | `dead_code`, `unreachable_code`, workspace-unreachable `pub` | Zero-claim page furniture (`<!-- page break -->`, OCR headers/footers) and explicit meta-discourse (`"we'll see"`, `"in this chapter"`) | **Prune / Flag** (only with invariance witness) |
| **4. Illogical / Unwitnessed** | Contradiction (`φ` and `!φ` on same interval), or unwitnessed rule (0 instances) | Compile errors, policy/modality violations, unverified `pub` | State contradictions (interval law), numeric/dimensional errors (`Finding::DimensionError`), unparsed declarative prose | **Weed conflicts; Refuse unwitnessed/unparsed** |

### Non-Negotiable Honesty Invariants

1. **Unparsed is never "dead".** In prose, a sentence outside the extractor's
   grammar is labelled `unparsed` (an explicit `Unknown`), never `dead prose`.
   Only proven scaffolding or proven canonical duplicates are candidate cuts.
2. **Unwitnessed is never "redundant".** In `.rhl` and code, a rule with zero
   firings or a `pub` item without whole-workspace reachability proof is refused
   for deletion.
3. **Every compaction is gated by invariance.**
   - Prose compaction re-extracts `claims.tsv`, `events.tsv`, and `numbers` on
     the compacted text and requires **0 diff** against the original ledger
     (the same gate `prose-rename` already enforces).
   - Code compaction requires green `cargo check` / `cargo test` and previewed
     edits with `rheo undo` backup.
   - Logic compaction requires identical `pointwise_hash` and verified
     `ProofGraph::verify()`.
4. **No LLM in the answer path.** Every classification, cut, and conflict cites
   exact file/page/line spans and is reproducible bit-for-bit.

---

## 3. Architecture: One Deterministic Router (`TargetKind × AskIntent`)

Before autocorrect and before library BM25 fallback, `rheo ask` resolves a
typed pair `(TargetKind, AskIntent)`:

```text
Input (args, --root, path, prompt)
   │
   ├─► TargetKind
   │     ├── RhlProgram      (*.rhl)
   │     ├── CodeWorkspace   (--root DIR or directory with Cargo.toml / go.mod / package.json)
   │     ├── CodeFile        (*.rs, *.go, *.ts, *.py, ...)
   │     ├── ProseDocument   (*.md, *.txt, *.pdf)
   │     └── LibraryScope    (no explicit target; global library)
   │
   └─► AskIntent (classified BEFORE autocorrect)
         ├── Compact         ("compact", "distill", "essential", "dead code", "dead prose",
         │                    "redundant", "simplify", "prune", "boilerplate")
         ├── AuditLogic      ("inconsistent", "contradiction", "logical", "illogical", "weed")
         ├── CheckNumbers    (numeric / unit / dimensional audit)
         ├── CheckPolicy     (manifest / spec policy obligations)
         ├── CheckModality   (spec must/should/may vs tests/source)
         └── Query           (existing ask/definition/event/scope/what-if path)
```

- `TargetKind::CodeWorkspace` and `TargetKind::CodeFile` **never** fall back to
  the PDF book library or the English prose reader.
- `AskIntent` keywords are protected from `autocorrect` (so `prose` never
  becomes `prove`).
- Every compaction intent returns one shared output contract (concise human
  summary + `--json` structured report):
  - `essential`: cited core items
  - `compactable`: duplicates, dead code, or scaffolding with invariance proof
  - `conflicts`: contradictions, dimensional errors, policy/modality violations
  - `refused_or_unknown`: unwitnessed rules, unparsed prose, unresolved pronouns

---

## 4. Phased Construction Plan

### Phase 0 — Fix the 4 Measured Foundation Bugs (Prerequisite)

Small, isolated, surgical fixes directly motivated by the live probes:

1. **Markdown page breaks & furniture stripping** (`crates/rheo-read/src/reader.rs`):
   - Split pages on `<!-- page break -->` (in addition to `\x0c` and
     `=== page N ===`), stripping the comment marker from sentence text.
   - **Gate:** `rheo ask The_Undivided_universe.md --overview` reports real page
     counts (>300 pages, valid `pA–pB` section ranges) and zero
     `<!-- page break -->` artifacts in quotes.
2. **Eliminate false pronoun contradictions** (`crates/rheo-read/src/query/consistency.rs`):
   - Reject unresolved expletive/deictic subjects (`it`, `this`, `that`,
     `there`, `they`, `these`, `those`, `we`, `you`, `i`, `here`) in
     `consistency::check` (consistent with `README.md`: a pronoun without an
     explicit antecedent is `Unknown`).
   - **Gate & falsifier:** `The_Undivided_universe.md` drops from 9/9 false
     pronoun contradictions to 0 false positives; all existing `consistency.rs`
     tests (including `pure`/`impure`, `X is Y`/`X is not Y`, interval overlap)
     stay 100% green.
3. **Protect command/meta vocabulary from autocorrect** (`crates/rheo-cli/src/bin/rheo-llm/ask.rs`):
   - Exempt Rheo's intent vocabulary (`prose`, `compact`, `simplify`, `dead`,
     `redundant`, `essential`, `claims`, `code`, `crate`, `module`, `function`,
     `distill`, `prune`, `boilerplate`) from edit-distance rewriting.
   - **Gate:** `rheo ask <doc> "compact this prose..."` never prints
     `autocorrect: prose -> prove`.
4. **Target-kind detection before library fallback** (`crates/rheo-cli/src/bin/rheo-llm/ask.rs`):
   - Detect `RhlProgram`, `CodeWorkspace` (`--root` / manifest dir), `CodeFile`
     (source extension), and `ProseDocument` before invoking BM25 or `rheo-read`.
   - **Gate:** `rheo ask --root crates/plugin-calc "..."` and
     `rheo ask crates/rheo-read/src/ops.rs "..."` never touch `rust_book.pdf` or
     the English prose reader.

### Phase 1 — Prose Compaction Projection (`rheo-read::ops::compact_prose`)

Build an in-memory, ledger-gated prose compactor in `crates/rheo-read/src/ops.rs`,
exposed as `rheo-read --compact` and routed from `rheo ask <doc> "compact..."`:

1. **Sentence classification** over a document or `--chapter N` / `--pages A-B`:
   - `essential`: carries at least one admitted claim (`definition`, `rule`,
     `has`, `requires`, `depends_on`), admitted event, or numeric constraint.
   - `duplicate`: canonical `(pattern, normalized_subject, verb, normalized_object)`
     already attested earlier (cites the first page/span).
   - `scaffolding`: page furniture (running headers, standalone page numbers,
     `<!-- page break -->`) and 1st/2nd-person meta-discourse (`"we'll see"`,
     `"in this chapter"`, `"as we saw earlier"`) carrying 0 claims/events/numbers.
   - `unparsed`: remaining prose outside the extractor grammar (kept intact and
     reported honestly as coverage boundary, never deleted).
2. **Integrated illogicality weed**:
   - Run `consistency::check` (fixed in Phase 0) and `plugin_lp::prose`
     (`numbers` + dimensional type checking) in the same pass so contradictions
     and dimensional errors appear alongside the essential core.
3. **Invariance certificate**:
   - When emitting compacted prose (`--emit` / preview), re-run `index::build`,
     `graph::build`, and `plugin_lp::prose` on the compacted text and verify
     **0 claim diff, 0 event diff, 0 numeric-constraint diff**. Refuse emission
     if any atom changes.
4. **Gates & falsifiers**:
   - On *The Go Programming Language* Ch. 2 (pp. 46–49): essential core retains
     100% of the 29 admitted claims (0 diff on re-extraction), flags page
     furniture and `"We'll see..."` / `"We've seen..."` scaffolding, and refuses
     to call unparsed rules "dead".
   - On `The_Undivided_universe.md` Ch. 15 (`--chapter 15`): extracts cited
     essential claims cleanly, 0 false pronoun contradictions, 0 page-break
     leaks, sub-second warm run.
   - Falsifier: mutating the compacted output to drop one essential claim fails
     the invariance gate (exit 1).

### Phase 2 — Code Compaction Projection (`plugin-lsp` + `rheo-cli`)

Promote the proven lab analyses into Rust and bind them to `rheo ask --root <dir>`
and `rheo ask <file.rs>`:

1. **Compiler-attested dead code** (via `cargo check --message-format=json` /
   `plugin-lsp` diagnostics):
   - Collect `dead_code`, `unused_imports`, `unused_variables`,
     `unreachable_code`, `unused_mut` with exact `file:line` spans and
     machine-applicable fixes.
2. **Workspace-wide unreachable `pub` audit**:
   - Per-crate lints miss `pub` items unused across the workspace (open in
     `tasks.md` §7). Query rust-analyzer `textDocument/references` (or
     cross-crate symbol index) for `pub` items in non-library/internal crates
     and classify: `reachable`, `test-only`, `unreachable`, `unknown` (if LSP
     unavailable — refuse, never guess).
3. **Structural skeleton & dispatch analysis** (Rust port of
   `scripts/code-shape.py` and `scripts/dispatch-shape.py`):
   - Report token-normalized skeletons vs residual, labelling *what* differs
     (`identical`, `names-only`, `literals-only`, `structure`) and refusing
     false merges where literals carry the contract.
   - Report handler-shaped dispatch branches (like `rheo-read::run` before its
     sum-type refactor).
4. **Gated apply (opt-in)**:
   - Default is read-only audit (`--json` or human summary).
   - With `--apply` (or interactive approval), apply only compiler-attested
     machine-applicable removals, verify with `cargo check` + `cargo test`, and
     record a `rheo undo` session snapshot.
5. **Gates & falsifiers**:
   - Scratch crate with a dead private function, unused import, and unreachable
     branch: all 3 reported with exact spans; `--apply` removes them and
     `cargo test` stays green.
   - Falsifier: a live `pub` function called from another workspace crate is
     classified `reachable` and never flagged as dead; a `literals-only` trait
     impl (`Plugin::name`) is explicitly refused for parameterization.

### Phase 3 — Logic Compaction Projection (`rheo-reason::simplify`)

Promote `scripts/self-simplify.py` into `rheo-reason` (CPU-only, zero new
dependencies) and wire it into `rheo ask <file.rhl> "compact..."` and
`rheo-llm simplify <file.rhl> [--json]`:

1. Classify every rule into `duplicate`, `redundant`, `unwitnessed` (refused),
   and `load-bearing` using `pointwise_hash` equality.
2. Combine with `ProofGraph::minimal` when a query (`-p "<q>"`) is given,
   emitting the irreducible core program for that query.
3. **Gates & falsifiers**:
   - Matches `scripts/self-simplify.py` on all 33 `tests/gold/*.rhl` fixtures
     (4 duplicate, 3 redundant, 26 unwitnessed, 63 load-bearing).
   - Falsifier: deleting a load-bearing rule changes `pointwise_hash` and is
     never proposed; deleting an `unwitnessed` rule is refused.

### Phase 4 — Unified Commander Data `rheo ask` Experience & Regression Bank

1. Wire Phases 0–3 behind `rheo ask` so natural user prompts work seamlessly:
   - `rheo ask doc.md "compact this prose to its essential claims"`
   - `rheo ask doc.md --chapter 15 "what is redundant or illogical here?"`
   - `rheo ask --root crates/plugin-calc "find dead code and simplify"`
   - `rheo ask crates/rheo-read/src/ops.rs "what complexity can be reduced?"`
   - `rheo ask program.rhl "compact redundant rules"`
2. Add a dedicated gold table `tests/gold/compaction-prompts.tsv` covering prose,
   code, and `.rhl` compaction prompts plus refusal/falsifier rows (unparsed
   prose, unwitnessed rules, live `pub` functions, unresolved pronouns).
3. Update `docs/whitepaper.md` and `tasks.md` in lockstep with each completed
   phase; keep `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
   `cargo clippy --workspace --all-targets -- -D warnings` green at every step.

---

## 5. Execution Order & Risk Discipline

| Order | Phase | Why First | Primary Risk & Mitigation |
|---|---|---|---|
| **1** | **Phase 0** (4 foundation fixes) | Unblocks truthful prose pages, eliminates 9/9 false pronoun contradictions, stops `prose -> prove` corruption, stops `--root` from reading PDFs. | Changing `pages()` or `consistency.rs` could affect existing reader golds → gate immediately on `RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read`. |
| **2** | **Phase 1** (Prose compaction) | Immediately makes `rheo ask The_Undivided_universe.md "compact..."` useful and honest using the fixed `claims.tsv` (53% recall / 79% precision). | Calling unparsed prose "dead" → enforce the `unparsed` partition and invariance gate as a hard falsifier. |
| **3** | **Phase 2** (Code compaction) | Brings `plugin-lsp`, `cargo check`, and `code-shape`/`dispatch-shape` into `rheo ask` so code and prose share one surface. | False dead-code flags on cross-crate `pub` items → require workspace reference proof or refuse as `unknown`. |
| **4** | **Phase 3** (Logic compaction) | Completes the triangle (`.rhl` + Code + Prose under one law) with pure Rust `rheo-reason::simplify`. | Confusing closure equality on one input with semantic equivalence → label `redundant on this input` and refuse `unwitnessed`. |
| **5** | **Phase 4** (Unified router & gold) | Pins every prompt shape and falsifier in CI so Commander Data's precision never regresses. | Over-broad intent matching stealing normal `ask` questions → run full 30-prompt Dune, 46-prompt held-out, 20-prompt Rust, and 21-prompt Bohm golds as regression gates. |

## 6. Success Criteria (Definition of Done)

- **Zero false contradictions** from unresolved pronouns on `The_Undivided_universe.md`.
- **Real page/section spans** on Markdown books using `<!-- page break -->`.
- **Zero library/prose fallback** when `rheo ask` targets a Rust crate or source file.
- **Ledger-invariant prose compaction**: 0 diff in `claims.tsv` / `events.tsv` / `numbers` on re-extraction, with `unparsed` explicitly separated from `scaffolding` and `duplicate`.
- **Oracle-gated code compaction**: compiler-attested dead code + workspace-checked `pub` reachability + honest skeleton/residual reporting, gated by `cargo check`/`cargo test` and reversible via `rheo undo`.
- **Exact `.rhl` simplification**: parity with `self-simplify.py` + `ProofGraph::minimal` irreducibility.
- **Strict workspace gate green**: `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.

---

## 7. Working Examples Today (`rheo ask` & `rheo simplify`)

All examples below were run against the built workspace (`./target/debug/rheo-llm` / `rheo`) and show the exact observed output.

### 1. Condense a book chapter (prose + invariance + save options)

Natural chapter cue inside the prompt (automatically scopes to chapter 15):

```bash
rheo ask /home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md "simplify chapter 15"
```

```text
compact: /home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md (chapter 15)
  sentences: 1052 total (essential=180, duplicate=0, scaffolding=24, unparsed=848)
  weed: 0 findings
  invariance: claims 185->185, events 7->7, numbers 0->0 (sound)

--- compacted ---
=== page 358 ===
Chapter 15 Quantum theory and the implicate order

15.1 Introduction

Throughout this book we have thus far been concerned mainly with showing
that a consistent ontological interpretation of the quantum theory as it now
stands is possible.
...
save options: overwrite `/home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md` (--overwrite) | save condensed `/home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.condensed.md` (--save-condensed)
```

Explicit `--chapter 15` flag with a general overview prompt (plus `--save-condensed` or `--json` for non-interactive runs):

```bash
rheo ask /home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md --chapter 15 "Give me a condensed overview of this chapter"
```

```text
compact: /home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md (chapter 15)
  sentences: 1052 total (essential=180, duplicate=0, scaffolding=24, unparsed=848)
  weed: 0 findings

┌─ condensed prose (2712 lines) ─
│ === page 358 ===
│ Chapter 15
│ Quantum theory and the implicate order
│ 15.1 Introduction
│ Throughout this book we have thus far been concerned mainly with showing
│ that a consistent ontological interpretation of the quantum theory as it now
│ stands is possible.
│ ... (2696 more lines; pass --emit for full output)
└────────────────────────────────────────
save options: overwrite `../The_Undivided_universe.md` (--overwrite) | save condensed `../The_Undivided_universe.condensed.md` (--save-condensed)
```

In an interactive terminal, `rheo` prompts `[o]verwrite / [s]ave as <file.condensed.ext> / [c]ancel`; in scripts/CI, pass `--save-condensed`, `--overwrite`, `--out <FILE>`, or `--json`.

### 2. Condense prose and write `<stem>.condensed.<ext>`

```bash
rheo ask "Condense notes.md" --save-condensed --json
```

Writes `notes.condensed.md` only when the 0-diff ledger invariance gate passes, and returns `"status": "ok"` plus `"save_options": { "overwrite": "notes.md", "condensed": "notes.condensed.md", "saved": "notes.condensed.md" }`.

### 3. Audit a Rust crate for dead code, cross-crate `pub` reachability, and dispatch shape

```bash
rheo ask --root crates/plugin-calc "compact dead code and simplify"
```

```text
Code compaction (workspace): crates/plugin-calc
  dead_code: 0 | compile_errors: 0 | pub_items: 2 (lsp=true) | functions: 9 (0 skeletons, 9 residual)
Public item reachability:
  - src/calculation.rs:10 `pub struct Calc` -> reachable (refs=8, 8 non-test reference(s))
  - src/calculation.rs:22 `pub function parse` -> reachable (refs=15, 3 non-test reference(s))
Handler-shaped dispatch functions:
  - src/calculation.rs:parse — 4 branches, 3 handler-shaped
  - src/calculation.rs:parse_unit_sum — 4 branches, 1 handler-shaped
  - src/calculation.rs:normalize — 2 branches, 1 handler-shaped
```

### 4. Inspect a single source file (without falling back to the PDF library)

```bash
rheo ask "Condense crates/rheo-simplify/src/save.rs"
```

```text
Code compaction (file): crates/rheo-simplify/src/save.rs
  dead_code: 0 | compile_errors: 0 | pub_items: 0 (lsp=false) | functions: 4 (0 skeletons, 4 residual)
Handler-shaped dispatch functions:
  - save.rs:offer_or_save_condensed — 6 branches, 4 handler-shaped
```

### 5. Simplify a `.rhl` program via natural `ask` or `rheo simplify`

```bash
rheo ask "Please simplify tests/gold/html5-paraphrase.rhl"
```

```text
8 rules, engine subsumed 2
  duplicate    witnesses=1 line 32: rule @src("html5:p15") link_element(?e) :- element(?e), attr(?e, href).
  duplicate    witnesses=1 line 33: rule @src("html5:p15") link_element(?x) :- attr(?x, href), element(?x).
  unwitnessed  witnesses=0 line 34: rule @src("html5:p15") link_element(?e) :- element(?e), element(?e), attr(?e, href).
  unwitnessed  witnesses=0 line 35: rule @src("html5:p15") link_element(a) :- element(a), attr(a, href), category(a, flow_content).
  redundant    witnesses=1 line 38: rule @src("html5:p15") interactive_element(?e) :- element(?e), category(?e, interactive_content).
  unwitnessed  witnesses=0 line 39: rule @src("html5:p15") interactive_element(a) :- element(a), category(a, interactive_content).
  duplicate    witnesses=0 line 42: rule @src("html5:p15") violates(?parent, ?child) :- element(?parent), element(?child), interactive_element(?child), contains(?parent, ?child).
  duplicate    witnesses=0 line 43: rule @src("html5:p15") violates(?p, ?c) :- contains(?p, ?c), interactive_element(?c), element(?p), element(?c).
4 duplicate, 1 redundant, 3 unwitnessed, 0 load-bearing
save options: overwrite `tests/gold/html5-paraphrase.rhl` (--overwrite) | save condensed `tests/gold/html5-paraphrase.condensed.rhl` (--save-condensed)
```

For an irreducible query-specific core:

```bash
rheo simplify tests/gold/html5-paraphrase.rhl -p "link_element(a)" --json
```
