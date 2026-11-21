> **Archived 2026-11-21.** Agent-phase ledger, preserved for history.
> Current ledger: [`../../tasks.md`](../../tasks.md).

# Tasks — agent phase (2026-11-21)

**Archived ledger:** [`docs/archive/tasks-2026-11-21-pre-agent.md`](./docs/archive/tasks-2026-11-21-pre-agent.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md) §16, “The agent system”.

**Goal.** Build `rheo-agent`: a proof-carrying harness that turns a user request
into a cited plan, executes it in a sandbox, observes the effects, validates the
plan, and folds successful traces into new action laws.

**Plan state:** Phases A–M done. **Phase L done** for the Dune profile:
`rheo-llm ask`, Hiley claims, full `.rhl` narrative corpus, scene order,
candidate gate, end-scoped deaths, and `--against` validation. **Phase M done**:
role-aware events, profile relations, possession patient/agent questions, and
combined intersections. **K0/K1 done**: candidate protocol and WordNet/VerbNet
reader with an 11/11 Hiley gate. K2–K6 remain.

**Thesis.**

```text
law → plan → execution → observation → fold → better law
```

The agent is not the intelligence. It is the hand that tests the law. The model
may propose; the gate and the proof decide.

## Baseline

- **279 tests** (workspace), fmt/clippy/test green.
- `rheo-reason`: exact closure, proof DAG, `.rheom`, branches, intervals,
  scopes, fold view, decision-table optimizer.
- `rheo-llm`: exact translator, admission, cited realizer, CLI.
- `rheo-agent`: cited plans, sandboxed execution, observed effects, trace
  folding, learned-law admission, environment probes.
- The project-setup query was the first consumer:
  “initialize a new folder for a hello-world Rust project.”

## Guardrails

- `rheo-reason` stays CPU-only and never executes a process.
- `rheo-agent` owns the impure boundary: sandbox, tools, timeouts, allowlists,
  confirmation, observations.
- Every plan step cites a source or a controlled experiment.
- Every predicate used for execution is schema-defined; unknown tools refuse.
- No destructive action without explicit confirmation.
- No secret or credential in a trace.
- A model is a proposer; it never admits or executes.
- One planner, one ontology, one proof ledger.

## Phase A — action/effect/planner core (done)

- [x] `src/plan.rs`: `ActionDef`, `PlanStep`, `Plan`, `Catalog`, `Observation`,
      `PlanError`.
- [x] Bounded planner: order by `requires`, `creates`, `deletes`, `before`.
- [x] Plan proof: every precondition is met by an earlier effect, every effect
      is declared, every step cites a span.
- [x] Validation: compare predicted effects with observed effects.
- [x] `tests/gold/project-setup.rhl`: 6 recipes, 10 queries, 53 facts.
- [x] `tests/project_setup.rs`: hello-world init, run, existing-directory
      `cargo init`, missing tool and unknown goal refusals.

**Evidence.** `plan: init_rust_project` is one step (`cargo new`); `plan:
run_rust_project` is three cited steps (`cargo new`, `cd`, `cargo run`).

## Phase B — `rheo-agent` harness (done)

- [x] Workspace member `rheo-agent` with a path dependency on `rheo-reason`.
- [x] CLI: `plan`, `run`, `ask`, `learn`.
- [x] Sandbox: `bwrap --unshare-net`, `timeout 120`, user-provided root.
- [x] Confirmation gate before filesystem-changing plans (`--yes`).
- [x] Observation: files, directories, cwd, exit status.
- [x] Trace format: action, command, effects, span, goal, name, valid.

**Evidence.** `run_rust_project` executes and observes `Hello, world!`,
`Cargo.toml`, `src/main.rs`, cwd, and exit 0. Without `--yes`, no directory is
created. `tests/harness.rs` covers both.

## Phase C — communication boundary (done)

- [x] Task lexicon/parser for ten known phrasings.
- [x] `PlanRequest` with goal and name; missing name clarifies; unknown phrasing
      refuses; unsafe names refuse.
- [x] Plan renderer: each step, precondition, effect, citation.
- [x] Direct answers remain in `rheo-llm`/P2; the agent plan renderer is cited.
- [x] Dialogue state: clarify → plan → confirm → execute → validate → explain.
- **Deferred:** optional model phrasing after the plan is fixed; trigger: a real
  user needs a paraphrase, with a no-new-claims check.

**Evidence.** `known_phrasings_map_to_the_same_request` covers 10/10; missing
name, unknown task, and `../bad` refuse.

## Phase D — trace folding and law admission (done)

- [x] Record successful traces with effects and spans.
- [x] Anti-unify traces into a candidate action schema.
- [x] Gate: source spans, held-out prediction, two distinct names; one trace
      yields no law.
- **Deferred:** keep rejected candidates as hypotheses with the failing trace.
- **Met:** admitted laws enter `FoldView` in Phase F (`FoldView::admit`).

**Evidence.**

```text
law cargo_new_hello: cargo new {name} -> dir:{name}, file:{name}/Cargo.toml,
  file:{name}/src/main.rs  support=2 spans=rust:p12
law cd_hello: cd {name} -> cwd:{name}  support=2 spans=bash:p55
law cargo_run_hello: cargo run -> exit:0  support=2 spans=rust:p14
learn: laws=3 heldout=3/3
```

## Phase E — second task and bridge (done)

- [x] Add `git init` as a second task: `mkdir`, `cd`, `git init`.
- [x] Reuse the same `requires`/`creates`/`deletes` schema; no new predicates.
- [x] Measure schema reuse: Rust and git share the action vocabulary.
- [x] Bridge test: `run_rust_project` uses cargo + bash `cd`; the plan verifies
      with no false derivation.

**Evidence.** `tests/gold/git-setup.rhl` plans and executes `git init`; the
agent observes `git_demo/.git` and reports `plan valid`.

## Phase F — learned action admission (done)

- [x] `tests/gold/python-seed.rhl`: hand-authored once; `venv_py` =
      `python3 -m venv .venv`.
- [x] `tests/gold/python-base.rhl`: no `venv_py` action; base planning refuses.
- [x] `rheo-agent learn ... --admit <base> --out <catalog> --action venv_py`
      writes the learned action, requires, creates, and observe facts.
- [x] Plan and execute the admitted action in a fresh sandbox; observe `.venv`.
- [x] `tests/gold/html5-video-seed.rhl` / `-base.rhl`: HTML5 Cookbook Native
      Video recipe as the third book-backed corpus.
- [x] Learn `write_video` from two traces, held-out 4/4, admit into the base.
- [x] `FoldView::admit(law)` records the learned action, instances, support, and
      spans; `tests/fold_view.rs` verifies it.

**Evidence.**

```text
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into python-learned.rhl
plan: init_python_venv
  1. python3 -m venv .venv  [python:cli]
observe c_venv_py (dir .venv): yes
plan valid: all predicted effects observed
venv: yes
```

HTML5 Cookbook:

```text
law write_video: printf '<video controls src=movie.mp4></video>' > index.html
  -> file:site/index.html  support=2 spans=cookbook:p103
learn: laws=4 heldout=4/4
admitted write_video into html5-learned.rhl
plan: html5_video_page
  1. mkdir site [cookbook:p103]
  2. cd site [cookbook:p103]
  3. printf ... > index.html [cookbook:p103]
  4. grep -q '<video' index.html [cookbook:p103]
observe c_file_index (file site/index.html): yes
observe c_has_video (exit 0): yes
plan valid: all predicted effects observed
```

FoldView action fold:

```text
fold view action: write_video instances=2 support=2
```

Records: `docs/decisions/0054-learned-action.md` and
`docs/decisions/0053-agent-system.md`.

- **Deferred:** folded `.rheom` section — trigger: a real explanation needs it.
- **Deferred:** model-proposed recipes — trigger: a real task needs a law the
  trace gate can admit.
- **Met:** broader books — the HTML5 Cookbook added `write_video` with held-out
  4/4. Further books add instances under the same schema; they are not a phase.

## Phase G — environment grounding (done)

- [x] Add `probe(condition, kind, value)` facts to the catalogs:
      `path_absent`, `dir`, `file`, `tool`, `cwd`.
- [x] Agent `probe_initial` builds the observed state before planning.
- [x] Agent `run` plans from probes; no `catalog.initial` assumption.
- [x] Empty root → `cargo new`; occupied root → `cd` + `cargo init`.
- [x] Trace records the observed initial conditions.
- [x] Unknown probe kind refuses; an absent tool probes `no` and planning
      refuses.
- [x] Tests: empty and occupied roots; trace contains initial facts.
- [x] One bounded replan after a failed command; no retry loop
      (`tests/gold/replan.rhl`).

**Evidence.**

```text
probe c_dir_hello (dir hello_world): yes
probe c_absent_hello (path_absent hello_world): no
plan: init_rust_project
  1. cd hello_world  [bash:p55]
  2. cargo init      [rust:p12]
observe c_manifest_hello (file hello_world/Cargo.toml): yes
plan valid: all predicted effects observed
```

Bounded replan, with a fault-injection fixture where the first command mutates
the root and exits 7:

```text
1. touch flag; exit 7  [test:replan]
   exit: 7
   observe c_flag (file flag): yes
replanning from the observed state
plan: finish
  1. test -f flag && touch checked  [test:replan]
   exit: 0
   observe c_checked (file checked): yes
plan valid: all predicted effects observed
```

The failed step executes once; the trace records the revised initial `c_flag`
and the new step. There is no retry loop.

Refusals:

```text
$ rheo-agent run catalog.rhl --goal done --root /tmp/probe --yes
rheo-agent: unknown probe kind `nonsense`

$ rheo-agent run tool.rhl --goal done --root /tmp/probe --yes
   probe c_tool_missing (tool rheo-agent-absent-tool-xyz): no
rheo-agent: no plan within the search bound
```

Record: `docs/decisions/0055-environment-grounding.md`. Design:
`docs/brainstorming/2026-11-21-environment-grounding.md`.

## Phase H — execution boundary (done)

The harness said "sandbox" while `--dev-bind / /` gave commands the whole host
read-write, and `cwd` was parsed from command text. The boundary is now real and
observed.

- [x] bwrap: read-only host, private `/dev` and `/proc`, writable workspace,
      no network, clean environment, host cargo/rustup read-only.
- [x] Remove `cd ` string parsing; apply `cwd` observations to the harness
      state.
- [x] Workspace-relative path helper; reject absolute and `..` paths in
      `dir`, `file`, `cwd`, and probes.
- [x] Safe tool probe: pass the name as `$1`, never interpolate it into a shell
      string.
- [x] Tests: outside write blocked; quoted cwd works; `..` cwd refused;
      absolute observation refused; tool-probe injection inert; existing tasks
      green.
- [x] Docs: whitepaper §16, decision 0056, testing, tasks.

**Evidence.**

Before the change, the host write escaped and the plan was declared valid:

```text
1. touch /tmp/opencode/rheo-sandbox-escape  [audit:escape]
   exit: 0
   observe c_done (exit 0): yes
plan valid: all predicted effects observed
```

After the change:

```text
1. touch /tmp/rheo-agent-sandbox-escape  [test:sandbox]
   stderr: touch: cannot touch '/tmp/rheo-agent-sandbox-escape': Read-only file system
   exit: 1
   observe c_done (exit 0): no
plan invalid: predicted effects were not observed
```

Quoted cwd is now a declared effect:

```text
2. cd "my site"  [test:cwd]
   exit: 0
   cwd: /tmp/.../my site
   observe c_cwd_site (cwd my site): yes
plan valid: all predicted effects observed
```

`cwd` and absolute observations refuse:

```text
rheo-agent: path `..` escapes the workspace
rheo-agent: path `/etc/passwd` is absolute; expected workspace-relative
```

A tool probe value `cargo; touch /tmp/rheo-agent-probe-injection` probes `no`
and executes nothing.

**Gate:** all current tasks validate under the new sandbox; an outside write is
refused and the host file is absent; a quoted cwd plans and validates; `..` and
absolute paths refuse; a tool probe containing shell syntax executes nothing.

**Falsifier:** a command writes outside the workspace; a quoted cwd fails; a
`..` cwd is accepted; an absolute observation reads outside; a tool probe
executes a shell fragment; an existing task fails. Record:
`docs/decisions/0056-execution-boundary.md`. Design:
`docs/brainstorming/2026-11-21-execution-boundary.md`.

## Phase I — checked admission (done)

`learn --admit` appended facts as text. A conflicting re-admission silently
wrote two commands for one action; `Catalog::from_knowledge` then picked one by
atom order. Admission is now a checked transaction.

- [x] `Catalog::from_knowledge` refuses conflicting `command`, `observe`, and
      `probe` values with distinct `PlanError` variants.
- [x] `learn --admit` refuses an action already declared in the base, builds the
      candidate catalog in memory, and optionally plans `--goal` before writing.
- [x] Refuse incomplete option groups: `--admit`/`--out`/`--action`/`--goal`.
- [x] Tests: conflicting re-admission writes nothing; identical re-admission
      refuses; duplicate catalog keys refuse; valid Python/HTML5 admission still
      plans and executes.
- [x] Docs: whitepaper §16 admission boundary, decision 0057, testing, tasks.

**Gate:** the conflicting audit below exits 3, names the existing action, and
writes no output; the valid Python and HTML5 admissions still plan and execute;
the plan uses the learned command, not the base's old command.

Audit before the phase:

```text
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into learned.rhl
$ grep 'command(venv_py' learned.rhl
command(venv_py, "python3 -m venv .venv2").
command(venv_py, "python3 -m venv .venv").
$ rheo-llm plan learned.rhl --goal init_python_venv
  1. python3 -m venv .venv2  [python:cli]
```

After the phase:

```text
$ rheo-agent learn one.trace two.trace --heldout held.trace \
    --admit base.rhl --out learned.rhl --action venv_py --goal init_python_venv
rheo-agent: action `venv_py` already exists in base.rhl
$ test -f learned.rhl || echo "no output"
no output
```

Duplicate catalog keys refuse:

```text
action `make` declares more than one command
condition `c_done` declares more than one observation
condition `c_done` declares more than one probe
```

A bad goal refuses after the catalog builds:

```text
rheo-agent: admitted catalog does not plan `missing_goal`: unknown goal `missing_goal`
```

Incomplete option groups refuse:

```text
rheo-agent: `--admit` and `--out` must be used together
```

Record: `docs/decisions/0057-checked-admission.md`. Design:
`docs/brainstorming/2026-11-21-checked-admission.md`.

**Falsifier:** admission succeeds with two commands; the plan uses the base
command; an invalid or unplanned catalog is written; a duplicate observation
silently overwrites.

## Phase J — user-facing CLI (done)

The CLI is the product surface for manual/book questions and audits. It now has
a root wrapper, a real help surface, deterministic PDF extraction, and sharper
input handling.

- [x] `./rheo-llm` wrapper: resolve the repository root, honor
      `RHEO_LLM_BIN`, support `RHEO_LLM_RELEASE=1`, and exec the binary.
- [x] Help: grouped `--help`, `help [command]`, `--version`, examples, PDF
      notes, and exit codes.
- [x] `pdf` subcommand: invoke `scripts/pdf-to-text.sh`; support `--out`
      (default `<input>.txt`, `-` for stdout), `--first`, `--last`, `--engine`,
      `--dpi`, `--lang`, `--psm`, `--force-ocr`, `--json`, and
      `RHEO_PDF_SCRIPT`.
- [x] Robustness: repeatable `-p`; `--lexicon` requires `--say`; a `.pdf`
      input suggests `rheo-llm pdf`; `--` ends options; clear dependency
      errors.
- [x] Tests: help/version; wrapper with `RHEO_LLM_BIN`; PDF forwarding with a
      fake script; stdout, JSON, default output, and refusals; multiple
      queries; PDF input suggestion.
- [x] README: `rheo-llm` and `rheo-agent` examples side by side.
- [x] Docs: whitepaper CLI boundary, decision 0058, testing, tasks.

**Evidence.**

```text
$ ./rheo-llm --version
rheo-llm 0.1.0
$ ./rheo-llm help pdf
usage: rheo-llm pdf <file.pdf> [options]
...
$ ./rheo-llm pdf spec.pdf --first 1 --last 1 --out /tmp/spec.txt
engine=text pages=1..1 dpi=300 output=/tmp/spec.txt bytes=2146 elapsed=0s
$ head -3 /tmp/spec.txt
=== page 1 ===
Hermes Kanban
Multi-Agent Profile Collaboration for Hermes Agent
$ ./rheo-llm pdf spec.pdf --engine tesseract --first 1 --last 1 --out /tmp/spec-ocr.txt
rendering pages 1..1 at 300 DPI
engine=tesseract pages=1..1 dpi=300 output=/tmp/spec-ocr.txt bytes=2159 elapsed=2s
```

```text
$ ./rheo-llm pdf spec.pdf --first 1 --last 1 --out /tmp/spec.txt --json
{"bytes":2146,"engine":"auto","first":1,"input":"...","last":1,"ok":true,
 "output":"/tmp/spec.txt","report":"engine=text pages=1..1 ..."}
```

```text
$ cargo test --test cli
15 passed
$ cargo test --workspace
249 passed
```

**Gate:** `./rheo-llm --help` works from the repository root; `./rheo-llm pdf`
on a real PDF emits page-marked text with the tesseract script; a missing
script or dependency refuses clearly; existing tests stay green.

**Falsifier:** the wrapper fails outside the root; PDF progress mixes with text;
JSON is malformed; a query or existing test regresses; `--help` omits a
supported command. Record: `docs/decisions/0058-cli.md`. Design:
`docs/brainstorming/2026-11-21-cli.md`.

- **Deferred:** PDF-to-`.rhl` candidate generation. Trigger: a book plus
  lexicon pipeline that passes the translation gold.
- **Deferred:** a `rheo-agent` wrapper. Trigger: a user needs the agent outside
  a checkout.
- **Deferred:** `--keep`/`--work-dir` in the PDF CLI. Trigger: a user needs OCR
  page images; use the script directly for now.

## Phase K — fuzzy reader (planned, not started)

The reader is allowed to be uncertain; the ledger is not. Candidates are
`Hypothesized` and carry a span and a source. The exact gate admits only what
the schema, a book definition, or a source-attested pair supports. WordNet and
VerbNet are candidate resources, not truth. Plan:
`docs/brainstorming/2026-11-21-fuzzy-reader.md`.

- [x] **K0 — candidate protocol and Dune event gate.** `Candidate`,
      `CandidateSource`, `GateDecision`, and `gate` in the library
      (`src/candidates.rs`); text event candidates are gated against source
      attestations; admitted/refused/out-of-scope counts are reported.
- [x] **K1 — WordNet/VerbNet reader.** `rheo-read` loads WordNet 3.1 and
      VerbNet 3.3; seed relation cues expand through synsets and VerbNet classes;
      noun-phrase n-grams become candidates; the exact gate admits only
      source-attested rows. Hiley held-out pages 6–10: **11/11 recall**,
      admission precision **1.0000**, spans **12/12**, candidate precision
      **0.0094**. Sources: pattern 783, WordNet 41, VerbNet 452.
- [ ] **K2 — predicate/role mapping.** Use VerbNet frames/roles to map verbs to
      schema arity/sorts, not only cue membership. Trigger: a held-out claim
      needs a role distinction that n-grams cannot express.
- [ ] **K3 — pattern grammar.** Definitions, claims, relations, and explicit
      negation; keep multiple parses/senses; disable patterns that produce false
      accepts.
- [ ] **K4 — optional parser/model.** Only after a measured recall gap; gated,
      ablated, never the default.
- [ ] **K5 — review loop.** Accept/reject candidates with spans; accepted entries
      become lexicon/gold; re-read and measure coverage per page.
- [ ] **K6 — second book.** Repeat on a chapter of *The Undivided Universe* or
      *Counterexamples in Topology* to test transfer.

**Gate (met for K1):** Hiley pages 6–10 held-out; 11/11 candidate recall;
admission precision 1.0000; spans 12/12; zero false accepts. The reader uses
WordNet/VerbNet; the gate remains attestation-based.

**Falsifier:** any false accept; a candidate without a span or evidence; a
WordNet/VerbNet/pattern candidate admitted without book attestation; gold
authored by the same reader; a model enabled by default; a reader that works on
only one book.

## Phase L — end-user ask (pilot done)

The user points at a document and asks a question. The command compiles the
question into a small intent plan, reads the document into cited rows, and
returns explicit unknown. It is not a free-form RAG answer. Plan:
`docs/brainstorming/2026-11-21-end-user-ask.md`.

- [x] **L0 — ask contract.** `rheo-llm ask <document> "<question>"` with
      `--explain`, `--json`, `--refresh`, `--cache-dir`, `--profile`,
      `--limit`, `--through-page`, `--through-scope`, `--lexicon`; supported
      question plans; refusal messages; no model-written answer.
- [x] **L1 — manual/book claims pilot.** Hiley pages 1–5; 13 source-attested
      claims; `corpora/lexicon/hiley.lex`; claims mode and term filter; rows
      carry `@src`.
- [x] **L1+ — K1 held-out reader.** Hiley pages 6–10; WordNet/VerbNet candidate
      reader; 11/11 recall; admission precision 1.0000; spans 12/12. See
      `docs/decisions/0060-wordnet-verbnet-reader.md`.
- [x] **L2 — narrative pilot.** *Children of Dune*; entity/alias TSV;
      event attestations; profile salience proxy; fixed question tests;
      real-PDF smoke; open-world event caveat.
- [x] **L2 full — narrative corpus.** `corpora/profiles/dune/narrative.rhl`:
      mention counts, **63 scenes**, coverage counts; ask validates against it
      with `--against` (and automatically via the profile), including
      `--through-page` and `--through-scope` scopes. Phase M extends it to 327
      facts, **18 entities**, and **7 role-aware events**.
- [x] **L3 — salience view.** The profile declares `mentions`; method and
      counts are printed; importance is never claimed as objective.
- [x] **L4 — temporal/coverage (pilot).** Attested event rows are labeled
      admitted; absence is not evidence of absence; coverage is the subset.
- [x] **L5 — renderer.** Cited table plus short prose; `--json`; no free-form
      model paragraph.
- [x] **L6 — evaluation (pilot).** `tests/ask.rs` covers profile relations,
      entity/event rows, JSON, scope controls, refusals, missing profiles, and
      bad attestations; the real Dune PDF is a manual smoke.
- [x] **L2+ — scene order and end scope.** `corpora/profiles/dune/scenes.tsv`
      has 63 ordered scenes with page bounds; `--through-page` and
      `--through-scope` scope events; the answer includes scope/order and gate
      counts.

**Evidence.**

```text
$ ./rheo-llm ask children-of-dune.pdf     "who are the main characters and who died by the end?"
main characters (mentions proxy):
  1. Leto II — 759 mentions
  2. Alia — 601
  3. Lady Jessica — 493
  4. Paul Atreides — 426
  5. Ghanima — 403
  6. Farad'n — 329
  7. Duncan Idaho — 282
  8. Stilgar — 282
explicit deaths (source-attested):
  Namri p151; Duncan Idaho p167; Javid p167; Agarves p180;
  Paul Atreides p183; Alia p185
in both: Duncan Idaho, Paul Atreides, Alia
caveats: main is a mention proxy; death coverage is the attested subset;
absence is not survival.
```

```text
$ ./rheo-llm ask children-of-dune.pdf "who died by the end?" --through-page 160
plan: ... scope: through p160 (scene s53)
explicit deaths:
  - Namri — p151 — scene s51 (order 51) — "Namri's body hit him"
```

```text
$ ./rheo-llm ask tests/gold/hiley-claims.rhl \
    "what does it say about process?" --lexicon corpora/lexicon/hiley.lex
claims:
  - The text asserts that process is the primitive notion.  [@src("hiley:p1")]
  - The text asserts that process is structured into orthogonal and symplectic groupoids.  [@src("hiley:p1")]
  - The text asserts that process relations constitute the holomovement.  [@src("hiley:p3")]
  - The text asserts that the process algebra is a Brandt groupoid.  [@src("hiley:p5")]
```

```text
$ cargo test --test dune_narrative -- --nocapture
dune narrative: entities=18 scenes=63 events=7 roles=7 facts=327
$ cargo test --test ask
24 passed
$ cargo test -p rheo-read --test hiley -- --nocapture
hiley reader: pages=5 sentences=75 gold=11 candidates=1276 recall=11/11
  candidate_precision=0.0094 admitted_candidates=12 admitted_claims=11
  admission_precision=1.0000 spans=12/12 span_coverage=1.0000
$ cargo test --workspace
279 passed
```

**Gate:** one command works end to end on a real PDF; every answer row has a
span; unsupported questions refuse; “main” is a declared proxy; “died by the
end” is an explicit event list with open-world unknown; the answer text adds no
claim absent from the rows.

**Falsifier:** an unsupported question gets a fluent answer; a death row lacks a
citation; a “main” list lacks a method; a complete-sounding list hides missing
coverage; a closed-world narrative answer is produced without a complete roster;
the reader grades its own gold. Record: `docs/decisions/0059-end-user-ask.md`.

## Phase M — role-aware dynamic questions (done)

The refusal of “who was possessed in the story?” was a profile gap: the profile
declared entity salience and one-patient death events, not a possession relation
with patient/agent roles. Events now carry roles, and questions compile from
the profile relation lexicon. See
`docs/decisions/0062-role-aware-questions.md`.

**Acceptance answer:** *Alia was possessed by Baron Vladimir Harkonnen*, PDF
page 79, quote:

```text
Alia had been overwhelmed within, possessed by that cahueit of evil,
the Baron Vladimir Harkonnen.
```

- [x] **M0 — role-aware event schema.** `event_role(event, role, entity)` in
      `.rhl`; profile `relation` lines with label, cues, and roles; `roles.tsv`;
      narrative validation checks every role, and coverage is role-aware.
- [x] **M1 — Dune possession corpus.** `baron_harkonnen` joins the roster;
      `e_alia_possession` has patient Alia, agent Baron Harkonnen, page 79,
      scene `s24`/order 24, and the quote; coverage is **18 entities / 63
      scenes / 7 events**; `narrative.rhl` carries **327 facts**.
- [x] **M2 — question compiler.** Profile-driven patterns:
      `who was <cue>` → patient; `who <cue> <entity>` → agent; `who was <cue>
      by <entity>` → patient filter; `who was <a> and <b>` → same-role
      intersection; page/scene scope and `--explain`. Mixed-role combinations
      refuse.
- [x] **M3 — candidate/gate.** Possession cue candidates are pre-admission;
      the exact gate admits only an attested kind, page, and quote; roles come
      from the attestation. Acceptance run: 1 admitted, 13 refused.
- [x] **M4 — tests/docs.** Possession patient/agent, filter, possessed∧died,
      scope boundaries, missing-agent-role refusal, corpus completeness,
      decision 0062.

**Evidence.**

```text
$ ./rheo-llm ask children-of-dune.pdf "who was possessed in the story?"
possession events (source-attested; role: patient):
  - Alia — p79 — scope s24 (order 24) — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen" [agent=Baron Harkonnen, patient=Alia]
validation: ok

$ ./rheo-llm ask children-of-dune.pdf "who possessed Alia?"
possession events (source-attested; role: agent; patient=Alia):
  - Baron Harkonnen — p79 — ... [agent=Baron Harkonnen, patient=Alia]
validation: ok

$ ./rheo-llm ask children-of-dune.pdf "who was possessed and died?"
explicit deaths: ... Alia p185 ...
possession events: Alia p79 ...
in both: Alia
validation: ok

$ ./rheo-llm ask children-of-dune.pdf \
    "who was possessed in the story?" --through-page 78
possession events (source-attested; role: patient):
  (no attestations)
validation: ok
```

```text
$ cargo test --test ask
24 passed
$ cargo test --test dune_narrative -- --nocapture
dune narrative: entities=18 scenes=63 events=7 roles=7 facts=327
$ cargo test --workspace
279 passed
```

**Gate (met):** the acceptance question returns Alia with the p79 citation;
“who possessed Alia?” returns Baron Harkonnen; “who was possessed and died?”
returns Alia; the profile defines the relation and roles; no hard-coded CLI
concept; unsupported relations refuse.

**Falsifier:** “possessed” still refuses; the patient/agent roles are swapped;
the answer lacks a citation; a possession row is admitted without attestation;
a role is hard-coded as a CLI flag.

## Definition of done

A user can ask for a hello-world Rust project; the agent clarifies the name if
needed, shows a cited plan and predicted effects, asks for confirmation, executes
in a sandbox, observes the files, validates the plan, and reports success or a
specific failure. A successful trace can be folded into a general action law
that predicts held-out tasks.

**Status:** met for the project-setup, git, Python venv, and HTML5 Cookbook
slices, with environment probes, an observed execution boundary, and checked
admission. The ask → probe → plan → confirm → execute → validate → learn →
admit → plan loop is working; 279 workspace tests pass.

## Do not

- Build a general autonomous agent.
- Let a model write or execute a command without a proof.
- Add a second planner or ontology.
- Claim “valid” without observed effects.
- Learn from a single trace or from correlation alone.
- Put execution in `rheo-reason`.
- Commit sandbox traces containing secrets.
