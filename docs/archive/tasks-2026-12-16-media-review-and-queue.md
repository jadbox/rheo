# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-16.** The completed learning-ledger and user-testing
> ledger is archived at
> [`docs/archive/tasks-2026-12-16-learning-ledger-and-user-testing.md`](./docs/archive/tasks-2026-12-16-learning-ledger-and-user-testing.md).
> Laws live in [`docs/whitepaper.md`](./docs/whitepaper.md), settled choices in
> [`docs/decisions/`](./docs/decisions), and the prior measurements in that
> archive.
>
> **Focus: ordinary prose questions and one prose→code→proof transaction.**
> Both stay inside the one-ledger / attested-evidence law: a frame or contract
> is a projection of one IR, never a second engine; an LLM may propose outside
> the answer path, but the gate and the oracle decide.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when a
> cited witness, a gated write, and an oracle agree.

## Starting point (evidence, not tasks)

- **Prose reader boundary.** The attached/library reader answers definition
  and comparison registers, but an ordinary prose question such as `What does
  the liver store?` on a note that says "The liver stores glycogen." refuses
  with `no attested event kind for store`. That is a missing clause-frame
  question path, not an attachment leak.
- **One service reader.** `rheo` embeds `rheo-read`; the OpenAI service, MCP,
  and CLI all resolve the same reader, and image assessment has its own
  advisory path. Cross-surface parity is a test obligation, not a new
  subsystem.
- **Code/change pieces exist separately.** `plan`, code reader
  (`explain`/`audit`), typed construction, the named-file gate, `heal`, and
  `gate`/receipt verification each work; they are not yet one transaction from
  request to `Spec`/`Effect` contract to patch to fresh oracle receipt.
- **Baseline caveat.** The local library/model measurements in the archived
  ledger remain the reference until this list re-measures them; no claim in
  this list inherits an unverified number.

## 1. Make the prose reader answer ordinary questions — BIG WIN 1 `[x]`

**Requirement.** Add a lexicon/pack-driven clause-frame layer over the
existing relation/clause IR so attached notes and library prose answer
ordinary questions across definitions, event roles (agent/patient/theme),
properties/values/states, yes/no, temporal `as-of`, and multi-document
contradiction. Every answered row cites a span; every miss names the missing
frame, lexicon entry, entity, or predicate. No LLM in the answer path and no
similarity/stemming fallback.

**Why.** This is the largest user-visible capability gap: ordinary questions
about an attached note currently fail even when the document states the fact
directly, while stricter query registers already work.

**Landed (2026-12-16).** `crates/rheo-read/tests/fixtures/natural/questions.tsv`
is a 25-row prompt bank over note/contradiction/state-change/attribute fixtures
and repo prose. Reader test `natural_questions` measures **20
answered-with-support, 1 clean consistency check, 4 named refusals** (baseline
before frames: 8 answered; event-role, value, and property rows missed). The
same bank passes CLI+MCP (`natural_questions_match_across_cli_and_mcp`) and
OpenAI service (`natural_questions_answer_through_the_openai_service`).
Unresolved attributes now name the missing property
(``no attested property `color` for subject `liver`; attested properties: ...``)
instead of a generic event-kind refusal. Explicit attribute clauses
(`The liver's color is brown.`, `The weight of the liver is 1.5 kg.`) project
to attribute frames and answer `What color is the liver?` /
`What is the color of the liver?`; the lacking-attribute refusal stays.
`query::frames` projects admitted claims/events and explicit negative clauses
into clause frames with subject, predicate, object, attribute, polarity,
sentence/proof span, page, and year; ordinary `what does ...`,
`what ... like`, state/property, weight, negative-polarity (`What does the
liver not store?`, `Is the liver not brown?`), and attribute questions resolve
with WordNet inflections only. Cross-document contradiction folds scope frames:
a shared subject/predicate value with conflicting polarity (or one attribute
with conflicting values) cites both documents' spans as `Observed`; mismatched
years are state transitions, and an unindexed or frameless member is `Unknown`.
CLI autocorrect no longer rewrites valid WordNet content words (`store`,
`weight`); measurement adds metric mass/length units and `what does X weigh?`.
The service lets consistency questions reach the reader instead of compaction.

**Slices.**

- [x] **1.1 Natural-question baseline and prompt bank.** Add a fixture prompt
  bank over attached notes and library prose covering all target frames
  (definition, event role, property/value/state, yes/no, temporal `as-of`,
  multi-document contradiction), with per-question expected answer or named
  refusal cause. Record the denominator: answered-with-support and each
  refusal cause per frame; run the same bank through CLI, MCP, and the OpenAI
  service. Fix the numeric acceptance target before implementation.
- [x] **1.2 Clause frames from the existing IR.** Project typed clause frames
  (subject/predicate/roles, property/value/state, polarity, interval, spans,
  provenance) from the existing clause/relation IR. One parser projection, no
  parallel grammar; a frame without a source span is not constructed.
- [x] **1.3 Question-shape routing and named misses.** Map WH, auxiliary, and
  polar question shapes onto frames, including `what does <subject> <verb>?`
  with inflection resolved through declared lexicon/WordNet entries (not
  stemming or similarity). `What does the liver store?` resolves to subject
  `liver`, predicate `store`, and the attested sentence span. An unresolved
  subject, predicate, or frame returns the named missing link instead of a
  passage-list guess.
- [x] **1.4 Temporal and cross-document contradiction.** Carry intervals and
  `--as-of` through frame lookup; state change is a transition, not a
  contradiction. Multi-document contradiction requires a shared predicate,
  cites both spans/sources, and stays `Unknown` when the support is incomplete;
  never last-writer-wins.
- [x] **1.5 Surface parity and gate.** CLI `ask`, MCP `ask`, and the OpenAI
  service document sessions return the same status, answer projection, and
  support spans from the same reader result; no adapter-only frame logic.
  JSON envelopes stay shared; every test is measured against the 1.1 bank.

**Gate.** Natural-question prompt bank over attached notes and library prose:
report answered-with-support vs every named refusal cause; each accepted
answer has a cited span; zero unsupported upgrades to `Observed`/definition;
per-frame precision does not regress existing reader suites (`rheo-read`
parser/scope, service reader, CLI/MCP).

**Falsifier.** Any answer has no cited span; an answer upgrades an inference
without support; a miss falls back to a passage list or guesses; state change
is reported as contradiction; a surface invents its own frame/refusal; or the
same question changes verdict across CLI, MCP, and service.

## 2. Close the prose→spec→code→proof loop for real repositories — BIG WIN 2 `[x]`

**Requirement.** Unify today's separate pieces — plan, code reader, typed
construction, generated-file gate, `heal`, and `gate` receipts — into one
deterministic transaction: request → `Spec`/`Effect` contract → planned patch
with target spans → compiler/test oracle → `Observed` receipt or named
refusal; a red oracle restores the exact before tree. Expose the reverse
projection: code → contract + explanation with spans. Start Rust-only on this
repo and fixtures, then extend by adapter. No second writer and no LLM in the
answer path.

**Why.** This is the north-star promise: users should be able to ask for a
change, see the contract and patch evidence, and trust the verified receipt;
and read a function back as its contract without changing surfaces.

**Landed (2026-12-16).** `crates/rheo-cli/tests/change_request_bank.rs` is a
fixed Rust bank with 4 rows plus reverse explain and MCP preview parity:
successful patch (fresh-oracle receipt verified, bytes matched, gate
`witnessed`, reverse explanation cites `count_positive:<line>`), preview/no-op
(`confirmation_required`, no write, no receipt), red oracle (`restored`
receipt, `fresh_oracle: true`, `oracle_passed: false`, file byte-identical),
and ambiguous owned-filter request (named `cloned` refusal, no write, no
receipt). `crates/rheo-serve/tests/serve.rs` runs the same 4 rows through the
OpenAI service (preview, applied receipt, restored receipt, ambiguous refusal)
and audits a declaration line. Every `change-plan/v1` receipt now carries
`fresh_oracle`, `oracle_passed`, `preconditions`, `postconditions`,
`workspace_snapshot`, target spec/code spans, oracle/witness digests, and
policy digest; `receipt --verify` refuses an applied receipt without a fresh
passed oracle and `gate --plan` verifies the witness. The agent edit path
records the same receipt schema and suppresses non-JSON output in JSON mode.
Three surfaces share the transaction/envelope: CLI, MCP, and service.

**Slices.**

- [x] **2.1 One change transaction and receipt schema.** Define the shared
  transaction over `rheo-effect` `Spec`/`Effect`/`Envelope` and the existing
  plan/receipt types: workspace snapshot, target spans, pre/postconditions,
  proposed bytes, oracle command/digest, fresh-oracle flag, atomic
  apply/revert, and `Observed` or named refusal. All surfaces call this one
  transaction.
- [x] **2.2 Rust request→contract→patch and reverse projection.** Route a
  natural change request through the code reader and typed spec; supported
  shapes synthesize or propose only through existing code/build adapters;
  preview is the default and writes stay behind the gate. Unsupported shapes
  refuse by name. The same contract yields code → explanation with declaration
  spans.
- [x] **2.3 Fresh oracle and red-revert law.** Run the named compiler/test
  oracle for every apply; a failure restores the exact before bytes, records a
  refusal receipt naming the red oracle, and never reports `updated`. Replay
  verifies file digests/spans/oracle record without re-running closure.
- [x] **2.4 Fixed Rust change-request bank and surface parity.** Build a fixed
  request bank over this repo and fixtures: successful patch, preview/no-op,
  red oracle, unsupported/ambiguous request, and reverse explain. Run it
  through CLI, MCP, and the OpenAI service; require identical status, receipt,
  and refusal projection.
- [x] **2.5 Dogfood gate.** Apply the transaction to real Rheo changes; record
  the receipt per change and retain the failing cases as named refusals. No
  hand-edited generated artifact is counted as a pass. This ledger and
  `README.md` were written through `rheo heal --from --write` change-plan
  receipts under git-ignored `.rheo/plans/default/`; failures stay the named
  bank refusals above.

**Gate.** Fixed Rust change-request bank: success means a fresh oracle receipt
is present, files match the receipt bytes/spans, and reverse explanation
matches the contract; intentional red/unsupported/ambiguous cases leave the
tree unchanged with a named refusal; all three surfaces return the same
status/receipt. Report counts and refusal causes, not a summary claim.

**Falsifier.** A request reports success without a fresh oracle receipt; a red
oracle mutates a file; the receipt disagrees with file bytes or spans; a
surface uses a different writer/plan; code→contract explanation lacks spans;
or an unsupported request receives a guessed patch.

## 3. Next level: lexicon closure and compiler-grade provenance `[x]`

**Requirement.** Lift both wins one level without adding a second engine or
writer: prose frames gain a declared attribute/role lexicon, reverse lookup,
sentence-level temporal lookup, alias-aware cross-document conflicts, and a
holdout bank; change transactions lose the remaining second executor, verify
historical receipts by touched-file lineage instead of whole-workspace
snapshots, carry the `Spec`/`Effect` contract digest and declaration spans,
and dogfood a real source change.

**Landed (2026-12-16).** `corpora/packs/frames.tsv` is
the declared frame lexicon (`brown -> color`, `weigh -> weight`, role aliases,
`hepatic -> liver`, `organ` memberships) loaded through `frame_pack.rs`; no
similarity fallback. Natural bank now has **60 rows**: dev 37 (29 answered, 1
checked, 7 named refusals) and holdout 23 (18 answered, 1 checked, 4 refusals),
reported per frame in `natural_questions` and run through CLI/MCP/OpenAI
service. Reverse kind lookup, `what does X do to Y`, sentence-year lookup on
properties/attributes, alias subject lookup, and alias-aware cross-document
contradiction (both spans cited) are live. Agent edit plans now write through
`ChangePlan` with verification in its oracle callback; `change-plan/v1`
receipts verify historical touched-file digests, carry `parent_plan_hash`
lineage, `contract_digest`, row `contract` projections, and
`declaration_spans`. Extended bank adds update/generate/delete-refusal/
optimize/doc-code diff rows to CLI plus MCP optimize and service update rows.

**Slices.**

- [x] **3.1 Declared attribute and role lexicon.** Add a declared lexicon pack
  for adjective→attribute and verb→role/value mappings (`brown → color`,
  `weigh → weight`, active/passive role aliases) used by clause frames with no
  similarity fallback. `What color is the liver?` answers from `The liver is
  brown.`; missing mappings refuse by name. Falsifier: an answer uses a word
  outside the declared pack.
- [x] **3.2 Reverse lookup and sentence-level temporal frames.** Answer
  `Which <kind> <verb> <object>?` / `What does <subject> do to <object>?`
  from frames, and evaluate `in <year>` on sentences. State change across
  years stays a transition; missing subject/object/year links refuse. Falsifier:
  reverse lookup ignores subject or year bounds.
- [x] **3.3 Alias-aware cross-document contradiction and holdout bank.** Reuse
  declared aliases/synonyms only (no similarity) for cross-document predicate
  identity, cite both documents, and keep incomplete support `Unknown`. Split
  the natural bank into dev and holdout rows and report answered, checked, and
  refusal causes per frame for both. Falsifier: holdout changes verdict by
  surface or a contradiction cites one side.
- [x] **3.4 One change-plan applier for every mutation.** Route agent edit
  plans and `update function` writes through `ChangePlan` as the applier, not
  a backup service used after the fact; approval/sandbox stays orchestration.
  Falsifier: a mutation path can write without a `change-plan/v1` receipt.
- [x] **3.5 Historical receipt lineage and contract digest.** Verify a receipt
  by its own touched-file digests and parent `plan_hash` chain, not by equality
  to the current whole-workspace snapshot, so sequential changes keep earlier
  receipts verifiable. Include the `Spec`/`Effect` contract digest and
  declaration spans in the receipt. Falsifier: one later unrelated write makes
  an earlier valid receipt unverifiable, or a receipt omits its contract.
- [x] **3.6 Extended request bank and real source dogfood.** Extend the fixed
  Rust bank with update, generate, delete-refusal, optimize, and doc↔code diff
  rows across CLI, MCP, and service; apply one real source/test change through
  the transaction and retain its receipt. Falsifier: a surface differs on
  status/receipt or a hand-edited artifact counts as a pass. Dogfood landed
  `crates/rheo-read/tests/frame_pack_pack.rs` through `rheo heal --from
  --write`: coverage test passed in the isolated worktree, `plan_hash
  547579baeadc3d26`, fresh-oracle receipt verified.

**Gate.** Dev+holdout natural banks report per-frame precision and refusal
causes with zero unsupported upgrades; reverse/temporal/alias rows cite spans;
every mutation path emits a verifiable `change-plan/v1` receipt; sequential
receipts remain verifiable after later writes; the extended Rust bank passes
CLI, MCP, and service with one real source dogfood receipt.

## 4. Complex questions and logic riddles with exact linear algebra — BIG WIN 4 `[x]`

**Requirement.** A prompt-only complex question or logic riddle must be bound
to exact semantics before any library/document guess: linear systems, matrices,
and linear word problems through one shared linear-algebra plug-in over exact
rationals; deductive, ordering, and knights/knaves riddles through the one
inquiry engine and declared packs; every solved answer cites its prompt clauses
and every unsupported/malformed case is `Unknown` or a named refusal. No LLM in
the answer path, no parallel reasoner, and CLI/MCP/service parity.

**Landed (2026-12-16).** `rheo-math::linalg` adds exact rational matrix
parse/format, RREF, determinant, rank, inverse, transpose, product, and
`solve` (`Unique`, `Underdetermined`, `Inconsistent`) over a declared 8x8
bound. `plugin-linalg` is the neutral `linalg` pre-plugin over `rheo-math`:
direct systems/material operations plus closed linear word-problem templates
(cost total+difference, sum/difference, consecutive integers, age
relation+total), each premise cited as a prompt span and each unique solution
verified by substitution. It is registered after `calc`/`math-lp` in the CLI
and wired into `rheo-read` (`linalg_reply`) and the OpenAI service. Riddles are
bound in `rheo-reason::logic_question`: deductive prompts compile to facts over
`corpora/packs/logic.rhl`; ordering prompts use the new `corpora/packs/order.rhl`
transitivity pack; knights/knaves prompts enumerate finite truth assignments
(<=8 entities) and check every assertion/speaker type. The CLI routes
prompt-only complex questions before library/document/spec resolution; a
choice inquiry such as the car-wash prompt routes through the existing motion
pack before deduction and accepts `Should I/we/you ... or ...` or bare
`Should ... or ...`; the service preserves a recognised complex prompt from
soft-fact stripping and delegates logic riddles through the same CLI projection;
MCP uses the same ask path.

**Bank.** `crates/rheo-cli/tests/fixtures/complex/questions.tsv` (dev 31:
21 answered, 5 unknown, 5 refused) + `questions_holdout.tsv` (holdout 20: 16
answered, 3 unknown, 1 refused) = **51 rows** across linalg, word, deduction,
ordering, knights/knaves, and calculator non-applicability. All 51 pass CLI
JSON and MCP `ask`; linear/word rows assert `plugin: linalg` and
`kind: linear_algebra`; answered complex rows assert nonempty prompt spans.
`rheo-read` linalg gate: 3 passed; service complex gate: 10 representative rows
across all families passed. Unit gates: `rheo-math` 5, `plugin-linalg` 5,
`logic_question` 6.

**Gate.** CLI/MCP/service answer the same bank rows with cited spans; linear
and word rows are routed through `plugin-linalg`; refusals name the cause
(underdetermined, inconsistent, singular, non-linear, dimension mismatch,
missing premise, divergence, contradiction); normal document/calculation
questions still route to their own surfaces.

**Falsifier.** Any answer lacks a prompt span, a linear word problem bypasses
`plugin-linalg`, a fallacy/unproved riddle is answered yes, a singular or
inconsistent system returns a number, a normal question is captured by the
math/riddle route, or a surface differs on status/answer.

## 5. Critical video and still glitch review — temporal evidence `[x]`

**Requirement.** A clip or frame glitch review must inspect every native frame
for temporal instability, include deterministic pixel telemetry in the model
review, and stop rationalizing obvious popping/reshuffling floor patterns as
intentional low-poly style. Image review must be a skeptical defect check with
an explicit verdict.

**Landed (2026-12-16).** `rheo inspect-media` decodes every native video frame
at 160x90 RGB, computes a 4x4 temporal-delta grid, persistent unstable cells,
and localized per-transition spikes, and includes the telemetry in the server
video prompt and JSON/text output. The fallback per-frame path carries the same
whole-clip evidence. Image/video review-intent prompts require surface-pattern
continuity checks and an explicit `VERDICT:` line; generic reviews still get
the pattern-continuity ODDITIES rule.

**Measured.** On `1000032774.mp4` (2.00s, 24 frames), the scan flags
bottom-center-left at 19.3/255 (2.4x global, peak frames 3->4),
bottom-center-right 14.5/255 (1.8x), top-center-left 13.4/255 (1.7x), and 3
localized spikes. The same generic question that previously said "no visible
flickers, popping, or tearing ... Usable for showcase" now reports temporal
floor/ceiling popping with frame intervals and `VERDICT: critical defects
present`. Still frame `f012.png` reports misaligned/floating floor patches and
`VERDICT: critical defects present`. Trace raw response check confirmed the
prior miss on `q2_720_cand.mp4` (`Flicker: Not visible`, `Popping: Not
visible`). Unit tests: image lib 13 passed, MCP short-video test passed, clippy
`-D warnings` clean. See decision 0223.

**Polish validation (2026-12-16).** Perplexity-sourced screenshots (GTA VI
Launch Gallery `Vice City 15`/`Jason and Lucia 16`, *The Single Player* Elite
Dangerous Asp Explorer, Tomb Raider `Cappadocia`) produced scene descriptions
matching published captions **4/4**. Injected image glitches — floating color
polygons, black cutout + magenta block, horizontal tear band/seams + orange
block, wrong-perspective tile grid + black bar — were reported with
`critical defects present` **4/4**. Three 3-second clips (tile popping, tearing +
flicker, black cutout + patches) were caught with scan/verdict critical; a
clean 3-second pan baseline stayed clean despite scan highlighting coherent tree
motion. Prompt checks now explicitly name hard-edged patches, black cutouts as
holes, straight cuts as tearing/seams, and verdict consistency. Scene-content
validation across five Perplexity-sourced screenshots covered **43/43 expected
visible elements**, with detailed OVERALL/OBJECTS sections retained even for
vibe-only and defect-only questions (unit test locks the section contract).
A file-backed global FIFO queue now caps every llama.cpp image/video call at
two concurrent inspections across processes and queues the rest; four-process
fake-server test observed max concurrency 2 with all calls completing.

**Falsifier.** A glitchy clip/frame review returns clean despite the scan's
unstable regions or obvious patterned-surface breaks; telemetry alone yields a
critical verdict on a static clip; telemetry is missing from prompt/output; or
review intent lacks a verdict.

## Guardrails

- `models/*.rheom` and derived book gold stay out of git (`/models/`,
  `*.rheom`); no source prose or verbatim definitions in models.
- One representation: reuse `Spec`/`Effect`/`Body`/proof/relation laws; no
  second inference engine, no embedding/LLM in the answer path.
- Observed never upgrades; inference is labeled; unknown abstains; every
  answer carries span/source support.
- One law, one writer: CLI, MCP, and the OpenAI service project the same
  engine/transaction; adapter code stays thin.
- Auto-discovered examples stay witnesses; only explicitly normative source
  statements become rules.
- Never modify `../dzog3d`; dogfood on this repo and fixtures first.
