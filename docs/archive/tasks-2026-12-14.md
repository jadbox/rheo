# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-11.** The previous six-act ledger is archived at
> [`docs/archive/tasks-2026-12-11-six-acts.md`](./docs/archive/tasks-2026-12-11-six-acts.md).
> The measurement narrative lives in this file.
>
> **The category.** Rheo is a **Language Derivation Engine (LDE)**: a partial
> function from a prompt to `(answer, support, status)` over one attested
> complex of prose and code. It predicts the derivation, not the token. No
> language model is in the answer path.
>
> **The six acts.** Observe, verify, compact, summarize, heal, generate. One
> engine, one epistemic contract: every claim a span, every inference labelled,
> every act a witness, every unanswered question a named refusal.
>
> **Gate.** `RHEO_REQUIRE_INPUTS=1 cargo test --workspace`, plus
> `cargo clippy --workspace --all-targets`, from a clean checkout (AGENTS.md
> rule 14). Format by explicit `-p` list, never `cargo fmt --all`.
>
> **Legend.** `[x]` landed with a test and a gate, or a measured boundary;
> `[~]` a first slice landed, the rest open; `[ ]` open.

## Public release

- [x] Derived lexicons are local (`scripts/install-lexicons.sh`) and gated by
  the `derived-lexicons` feature.
- [x] Book-derived gold is local under `tests/golds/untracked/` and gated by
  `derived-gold`; `scripts/install-golds.sh` links it back.
- [x] History purged of the derived lexicons, Dune profile, `web/`, `tmpagent/`,
  the old measurement log, tracked `target/`, and the 46 derived gold files; force-pushed.
- [x] `THIRD_PARTY.md` covers the Rust Reference, forallx, and Rust ownership
  claims.
- [x] `AGENTS.md` is 282 lines and has no personal paths.
- [x] `.cargo/config.toml` uses the default linker; `scripts/local-cargo.sh`
  keeps the author's lld and test-thread settings.
- [x] `experiments/` and `docs/experiments/` review: no long verbatim passages;
  the remaining book material is short cited quotes.
- [x] `librechat.sh` is kept and guarded; it exits 2 with a clear message when
  the author-only sibling is absent.
- [x] Sample cue tables carry an authored-sample header.
- [x] `rheo-read` `missing_conclusion` and `rheo-cli` `check_json` are green.
- [x] README leads with the strong capabilities; the whitepaper is compacted
  to 832 lines of high-level architecture, philosophy, and the key designs
  (triad, packs, CEGIS/join/math, oracles, signed claims, library default).
- [x] P1: `rheo-rust` `code_prose_transfer` flagged the WGSL `return;` as
  "return nothing" (not source-attested). Fixed 2026-12-13: a bare `return;`
  reads as `return`, the attested keyword; the round-trip is 0 wrong.
- [ ] P1: measure the all-library reader default's p95 and precision on a
  multi-book library; `--reader NAME` is the scoped opt-in.

## The contract

- **Answer:** `A(prompt) = (answer, support, status)`, with the claim status
  `status ∈ {proved, supported, hypothetical, refused}`. The wire envelope has
  its own status (`ok`, `unknown`, `refused`), and a contradiction is a
  `reason_code` with exit `2`; see decision 0215.
- **Support:** spans, premises, a proof, an oracle verdict, or a ledger diff.
  An answer without support is a hypothesis.
- **Refusal:** `Unknown` names the missing link and one typed next step. A
  prompt outside the declared domain is refused, not guessed.
- **Witness:** a cut, a rewrite, a repair, or a generation is lawful only with
  its witness (a zero-diff re-read, a green suite, a compiled differential, a
  red→green covering test, a paired `Spec`/`Body` key).

## The wager

An LLM is an **explicate-order** predictor: it samples the unfolded surface,
token by token, and its confidence is a magnitude. Rheo is an **implicate-order**
derivation engine: it keeps the enfolded distinctions — spans, premises, rules,
intervals, proofs — and unfolds one answer for one query. The two are not the
same kind of thing, so “superior” has to be measured on the axis where
derivation matters: a claim with two citations, a refusal with the missing
link, a repair with a red→green test, a cut with a zero-diff ledger. On
fluency and breadth the LLM wins; on auditability, refusal, and cost Rheo can
win. The world-facing proof is a benchmark that scores the latter, not a claim
about the former. The higher claim is not "Rheo admits"; it is **"Rheo heals
the proposal and admits"**: the LLM supplies the explicate draft, Rheo
reconciles it with the stated goal and the complex, repairs the mismatch, and
admits only the healed form with its witness. The LLM is the right brain:
pattern, breadth, the candidate. Rheo is the left brain: structure, derivation,
the witness. Together: **propose, heal, admit**.

## The six acts

### O1 Observe — [x]
Prose and code read into one attested complex: claims, events, numbers,
definitions, contracts, surfaces, spans. A public Rust function's name verb is
its promise and its body the realization (two citations); a glossary table row
is a structural skip; a subject appositive is a modifier.
**Boundary:** the verb/effect classes are a closed lexicon; the sentence reader
still quotes a nested `filter_map` (the AST lens pairs it).

### V1 Verify — [x]
`check` re-reads a body exactly; a contract proof names doc and body spans; a
cut certificate names its oracle and suite; an `Unknown` names the missing
link. The `go list` oracle is on hold with the Go adapter.

### C1 Compact — [x]
The lossless render is the invariance witness; the reading condensation is
labelled lossy. A duplicate operation cut has two citations, a frozen digest,
and a green suite; the cockpit `qoder_native_profile.rs` is a 100% cut, the
focused six-step fixture a 49.0% proved cut.
**Dogfood:** `tmpagent/left-right-toy` has `dedup` and `group_by_mod3` written
by Rheo (2 tests green); `receipt --assess --core` names both mechanisms, where
the table previously said `none`.
**Boundary:** a 25–50% feature-level code core is not yet measured on a
canonical product.

### S1 Summarize — [x]
The reading render keeps paragraphs, headings, and antecedents; the six-question
gold is 6/6; the Undivided book gold is 4/4. The paired table is **36 equal, 0
mismatches: 21 accepted operations covered, 1 named gap, 3 tested
refusals**.
**Boundary:** the natural-prose derived core is **0%**; the authored closed
corpora are **41.9%**. The open gap is `json_pairs`; `recover`, `path_tail`,
and `guarded_join` are tested refusals; `filter_map` is paired by the AST lens,
`fold_by` by the Rust fold reader, and `scan` by the Rust scan reader.

### H1 Heal — [x]
The miniflux `parseItemIDsFromRequest` defect: a frozen covering test, the
attested `ParseForm` fix, `changed: 1`, tests passed, live red-before and
mutant killed. A repair without a covering test refuses by name.

### G1 Generate — [x]
The quantifier (`any`/`all`), `first`, `group_by`, and `dedup` shapes write the
function and a derived covering test in a new module or an existing file; the
group-by property is key-general (`% 2`, `% 3`, `/ 10`); the applied fixture is
green.
**Boundary:** one shape per request; a composite request is not yet written.

## Required next

### P0 — The world-facing proof

1. **The proposal contract: propose → heal → admit.**
   A `Proposal` is `(goal, change)` (decision
   [`0212`](./docs/decisions/0212-proposal-contract.md)). Read the goal as a `Spec` and the change
   as a `Body`/`Spec`; require one key and the same laws. A mismatch is a
   two-citation finding: **complete** a missing test or contract, **align** a
   return or guard, **narrow** an overbroad diff, **repair** a contradiction,
   or **refuse** with the missing link. The goal is the authority; Rheo never
   invents it. Admission needs both comparisons (goal↔change, goal↔complex),
   the laws, and a green oracle; the ledger keeps the original, the diagnosis,
   each repair, and the admission proof.
   **Landed (2026-12-11).** `receipt --assess FILE:FN --goal CLAIM` projects
   the goal and the body, compares `Body::key`, and prints `proved`, a
   two-citation `finding`, or a named refusal. `--heal` synthesizes the goal's
   body and derived test, re-reads it to the goal key, and prints it read-only.
   `rheo heal FILE:FN --goal CLAIM` previews the diff; `--write` applies the
   healed function, runs `cargo test -q`, restores on red, and admits on green.
   The `tmpagent/left-right-heal` dedup is the witness: the preview writes
   nothing; the write is admitted with the covering test green; a test that
   expects the old behavior restores the source and exits nonzero. Tests:
   `receipt_goal_compares_the_goal_and_the_body`,
   `receipt_goal_heals_a_mismatch_read_only`,
   `heal_previews_and_writes_a_goal_mismatch`,
   `heal_restores_when_the_covering_test_is_red`; `rheo-cli` 69, bin 115.
   **Goal↔complex [x].** The assess and heal read the function's contiguous
   `///` doc, project it to a `Body`, and refuse a goal that names a different
   operation: `goal: contradicted` with the goal and doc citations, and
   `heal: refused` with no write. Witness: doc `Returns 0 when x is empty;
   otherwise x[0]` vs goal `returns None...`; the body matches the doc and is
   not rewritten. Test:
   `receipt_goal_refuses_a_goal_that_contradicts_the_doc`.
   **Proposal ledger [x].** `heal --write` records
   `.rheo/heal/heal_<stamp>.json` (`heal/v1`): original and healed digests,
   goal/body keys, citations, diagnosis, `test`, and `restored`.
   `receipt --ledger` verifies the file digest and recomputes the goal/body
   keys from the source; a stale file or a digest-valid receipt with a wrong
   key refuses. The heal tests assert both receipts and the tampered-key
   refusal.
   **Prose slice [x].** `receipt --assess FILE --prose --goal CLAIM` splits the
   paragraph with the discourse reader, projects the goal and each sentence to
   `Spec::key`, and prints `proved`, a two-citation `finding`, or a named
   refusal. `--heal` uses the goal's own sentence and re-projects it; the
   preview is read-only. Witness: "The cat is black." vs "the cat is white.";
   the dog sentence is proved; a question refuses. Test:
   `receipt_prose_goal_compares_a_claim_and_heals_it`; `rheo-cli` 70, bin 115.
   **Next.** A second adversarial case (guard-return or `group_by`) and the
   ten-case table.
   **Gate:** a real diff, a red-before digest, a green covering test, and two
   citations per row.
   **Falsifier:** a heal that changes the goal; an admission with a surviving
   mismatch; a proposal outside the fragment "healed" by a guess.

2. **The dual-agent loop on a toy project.**
   **Landed (2026-12-11).** `tmpagent/left-right-heal` is the draft: the goal
   says "first occurrence", the body keeps the last, and the covering test is
   red. The assess is a two-citation finding; `heal --write` admits with the
   covering test green and a `heal/v1` receipt; a test that expects the old
   behavior restores the source. The assistant is the proposer; the test is
   the oracle.
   **Second case [x].** `group_by_mod3` with a `% 2` body and a `% 3` doc/test:
   the assess is a finding; `heal --write` writes `x % 3`, the covering test
   passes, and the receipt is admitted. Test:
   `heal_writes_a_group_by_key_mismatch`.
   **Next.** The six-act demo.
   **Falsifier:** the heal changes the goal, or the original draft is lost.

3. **Ten adversarial `(goal, change)` cases.**
   The proposer (the assistant) writes each case before running Rheo: a goal,
   a change with a deliberate flaw, and a covering test. Rheo diagnoses and
   heals; the test decides. No external model, no precision/recall; the table
   records the raw test, the finding, the heal, and the final test. The first
   cases are `left-right-heal` (dedup last-vs-first) and the doc contradiction
   (`Returns 0` vs `returns None`). **Gate:** ten cases, each with a
   red-before or a named refusal, a two-citation diagnosis, and a green-after
   or a restore; the table is reproducible from the commands.
   **Ten-case table [x].**

   | # | case | goal vs change | result |
   |---|---|---|---|
   | 1 | dedup | first occurrence vs last | finding; heal admitted; an old-behavior test restores |
   | 2 | group_by | `% 3` vs `% 2` | finding; heal writes `% 3`; test green |
   | 3 | doc contradiction | `Returns 0` vs `returns None` | contradicted; heal refused; body kept |
   | 4 | prose cat | cat black vs cat white | finding; heal is the goal sentence; dog sentence proved |
   | 5 | quantifier | any vs all | finding; heal writes `.any`; test green |
   | 6 | first | first vs last | finding; heal writes `.find`; test green |
   | 7 | empty default | empty `String` vs `String::from("x")` | finding; heal writes `String::default()`; test green |
   | 8 | prose no claim | "Hello there." | refused: the paragraph states no claim |
   | 9 | prose subject | cat black vs dog white | finding; heal is "the dog is white." |
   | 10 | non-operation | `the area is nonnegative` | refused: the goal is not an operation |

   Tests: `heal_previews_and_writes_a_goal_mismatch`,
   `heal_restores_when_the_covering_test_is_red`,
   `heal_writes_a_group_by_key_mismatch`,
   `receipt_goal_refuses_a_goal_that_contradicts_the_doc`,
   `receipt_prose_goal_compares_a_claim_and_heals_it`,
   `heal_writes_the_remaining_code_cases`,
   `receipt_prose_refuses_no_claim_and_finds_a_different_subject`,
   `receipt_goal_refuses_a_non_operation_goal`; `rheo-cli` 74, bin 115.
   **Falsifier:** a case is tuned after the run, or a heal changes the goal.

4. **A second real product repair.**
   **Landed (2026-12-11).** The public `jadbox/clifford` crate's seven safe
   `new_unchecked` constructors claimed a `# Safety` contract the body does not
   enforce. The covering `crates/clifford/tests/api_safety.rs` is red before
   (lines 139, 378, 606, 761, 905, 1055, 1203) and green after the headings
   become `# Invariant`. The `repair/v1` receipt
   (`.rheo/ledger/plan_1797021242043.json`) reports `changed: 1
   (wrappers.rs:139)`, `frozen: 1 (api_safety.rs, 30965e70948bfe46)`, `tests:
   passed`, `live: red before; mutant killed`. A clean clone at `df9cf6f` is
   green: **1630 + 236 doctests**. Branch `rheo/safety-doc`; worktree
   `~/github/clifford-safety`; clean clone `~/github/clifford-clean`.
   **Next.** The six-act demo.
   **Falsifier:** a fix with no covering test, or a receipt that cites one side.

5. **A one-command six-act demo.**
   **Landed (2026-12-11).** `rheo demo <DIR>` reads `demo.json` (file,
   function, goal, generate), runs the shipped binary for each act, and prints
   one ledger with a citation per act. The current fixture's ledger:
   `observe: ok` (2 bodies, 0 operations: the pinned `total` body is `0`),
   `summarize: ok`, `verify: finding`, `compact: canonical`,
   `heal: admitted`, `generate: ok`, `unsupported: 0`, `acts: 6/6`. The verify
   is the `total` goal (`sum`) vs body (`0`) mismatch; the heal fixes it with
   the crate suite; the generate adds `has_positive`; the fixture suite is
   green. The fixture is written only in the scratch copy (the first run
   copies `examples/demo`). Tests: `demo_runs_the_six_acts_on_a_pinned_repo`.
   **Next.** P1 and P2.
   **Falsifier:** the demo hides a refusal, or an act is a canned transcript.

**MCP server [x].** `rheo mcp serve` is the stdio MCP server over the shipped
CLI (`crates/rheo-cli/src/mcp.rs`). Three unprefixed tools (renamed 2026-12-14;
the server is already named `rheo`): `ask` (read-only questions; the CLI routes
report, audit, explain, check, simplify, and prose), `edit` (the one mutation:
`content` is a whole file or a unified patch, detected by shape;
prose/code/JSON/YAML by extension; the gate reads each changed function's doc,
runs the changed crates' suites, and keeps a backup), and `inspect_media`
(local image or short video through Gemma-4-12B; advisory). `demo` is no longer
advertised; the pre-rename names are accepted for one release. `rheo_heal` is
gone: one write tool, no mode matrix. Tests:
`the_mcp_server_lists_and_calls_rheo_tools`,
`rheo_write_refuses_a_contradicting_prose_claim`,
`rheo_write_attests_a_doc_that_arrives_with_the_body`,
`the_transport_refuses_bad_input_and_a_notification_has_no_response`,
`a_missing_argument_is_invalid_params_not_an_unknown_method`; `rheo-cli` mcp
12, cli 79. The server bounds a request at 8 MiB and a child at 600s
(`RHEO_MCP_TIMEOUT_SECS` overrides); a missing tool argument is `-32602`, an
unknown method is `-32601`, and a hung child is a tool result with `isError`
and a named reason, never a hung server. The 300s default was shorter than
the project report it advertises (`report ./` cold 261s), so it was raised.
The OpenCode config adds `mcp.rheo` as `rheo mcp serve`; no second
binary.

**Image assessment [x].** `rheo ask "assess <image.jpg|png>"` (also
`inspect`, and the source-first `ask image.png "assess this"`) runs a local
Gemma-4-12B: overall impression, every object/region with approximate boxes, and
oddities. The prompt is general-purpose; output is labelled **advisory, not
attested**, and boxes are estimates. The default backend is a shared
`llama-server` on 8936: first request 5.9–7.9s cold, second 3.4–3.7s on the same
server; a detached reaper stops it after 120s idle or when the MCP session
lease dies. The server starts the MTP draft head (`--spec-type draft-mtp`,
`--spec-draft-n-max 2`), keeps one slot, and reuses the KV cache; generation
moves 62 -> 121 tok/s and the 4-panel sheet 44.1s -> 22.1s. `RHEO_VISION_URL`
uses an external server; `RHEO_VISION_SERVER=0`
keeps the one-shot `llama-mtmd-cli` fallback (tests use a fake binary).
Missing pieces are named with overrides: `RHEO_VISION_SERVER_BIN`,
`RHEO_VISION_BIN`, `RHEO_VISION_MODEL`, `RHEO_VISION_MMPROJ`,
`RHEO_VISION_DRAFT` (`off` disables speculation),
`RHEO_VISION_PORT`, `RHEO_VISION_IDLE_SECS`, `RHEO_VISION_TIMEOUT`.
MCP adds `rheo_inspect_img { path, question?, panels?, rows?, root? }`: no
question is the default review; a question focuses it; `panels` is the column
count and `rows` adds rows.
No engine change, no writes, and no image in the prose/code answer path.
A source image plus **any question** is the focused form: the question is
prepended and mapped into the three sections; `assess <path> for clipping`
works too. Every box is checked against the frame (`box check: …`), and a
question asks for a per-item `FOCUS CHECK`. `--panels N` splits a contact sheet
into N equal columns (`COLSxROWS` makes a grid); the 4-panel One Wave sheet exposed the floating wood shards
(22.1s, boxes still estimates). The MTP output is not byte-identical to the
non-draft path; the checklist findings are the same on the four test images.
Tests `image` 4 (fake binary, missing binary, non-image refusal, panel split),
`mcp` 14. Falsifier: a missing model falls back to prose, a second request
reloads the model, a killed MCP leaves the server alive, or the output is
called attested.

**dzog3d feedback 2026-12-12 [x].** The source-plus-question form was
broken: `ask <source> "Audit this file."` parsed the question as a second
target, and `-p` did the same; a code source under `--root` was cwd-resolved
only. Fixed in the front door: with a source positional, a code verb in the
question applies to the source when its object is deictic ("this file", "the
shader"); a focus clause after the first sentence ("Focus on pulse_air.") is
not a target, and a named path after the verb still wins. `absolutize_documents` now
resolves code sources under `--root`. MCP `rheo_ask` keeps
`ask <source> <question>` and is tested end to end. The audit's `unused`
verdict is now **reachability from the stage entry points** (a helper called
only by a dead helper is dead), printed as `unused (unreachable from an entry
point)`. Tests: `wgsl` 5 (source+question, `-p`, `--root`), `mcp` 14. The fifth
item (image input) is a named scope limit, not fixed.

**Pre-launch [x].** `scripts/smoke.sh` proves a clean sibling worktree:
build the CLI, `rheo demo examples/demo` (`acts: 6/6`), and `rheo mcp serve`
initialize/tools-list. `scripts/release-gate.sh` is build, clippy
`-D warnings`, the strict workspace suite, the demo, and `doctor`. Decision
0214 records the launch state and the two probes (natural-prose 542 arguments /
18 stated / 0 cuttable, code-cut named refusal).

**Pre-launch ergonomics [x].** The stranger audit's blockers and the high
confusions are fixed. A missing bare path refuses (exit 3) instead of answering
from the global library; the write gate is honest (a foreign goal variable
refuses, a duplicate `--replace` refuses, a write prints its re-read); the
status contract is one closed enum with exit codes `0 ok / 1 unknown-refused /
2 contradiction / 3 input` (decision 0215), and a self-contradicting answer is
exit 2 with a machine `contradictions` row. Code routes reject an unknown flag
(exit 3), and `help receipt|heal|demo|doctor|mcp|undo` works. Tests:
`a_missing_bare_path_refuses_before_the_library`,
`heal_refuses_a_goal_that_binds_another_variable`,
`a_self_contradicting_answer_is_exit_2`,
`a_code_route_rejects_an_unknown_flag`, `help_knows_every_listed_command`,
`a_duplicate_replace_is_refused_not_guessed`;
`receipt_assesses_a_function_read_only` (refused goal, exit 1),
`receipt_goal_compares_the_goal_and_the_body` (finding, exit 2),
`receipt_goal_is_a_prose_contract`. `report ./` is **393.6s -> 261.4s** cold
(drift 143s -> 32s, prose 203s -> 181s; drift is scanned per file and the
top-level prose documents in parallel) and **63.2s** warm; the ledger is
unchanged. clippy 0.

**Read-only diff receipt [x].** Decision 0216. `receipt --diff PATCH|-
[--root DIR] [--base REV] [--scope PATH]... [--strict] [--json]` parses the
patch, applies it with `git apply` in a detached worktree at the base, and
removes the worktree on every exit. The user's tree is never written. It
checks only the changed files: contracts (two-citation doc/body), arch
(no-link, missing test), frozen paths, proved prose contradictions, and the
declared scope (`narrow`, or `refused` with `--strict`). Exit `0/2/1/3`.
The same read-only receipt is available as `receipt --diff`; the write is
`heal --diff`. Tests
`diff_receipt` 7 (one-file clean, doc/body finding, frozen, out-of-scope +
strict, prose contradiction, stale patch, dirty tree), `mcp` 14. Real commits:
`9f6ae6fd` **clean** (the first run found five pre-existing missing tests in
`spec.rs`; a finding is now the patch's only when it lands on an added line or
in a function that contains one), `8220fee6` **finding** (2 missing tests for
the new `contradicted`/`contradictions`; cross-document prose `unknown`).

**Whole-file content gate [x].** The mode a model naturally produces:
`heal FILE --content NEW [--goal CLAIM] [--write]`. `.rs`: the changed
production functions are the goal targets; a goal that contradicts the doc
refuses (2), a body the reader cannot match is `unknown`, the crate suite runs
in a sibling worktree, and the **red-before** keeps the test module, reverts
the production, and requires the suite to fail. A test that passes on the
reverted production is `UnknownWeakOracle`; a test-only content is
**coverage**, not a production repair. `.md`: the claim pack refuses a new
contradiction. `.json/.yaml`: the structured gate. The user's tree is copied
only on green with a `.rheo/proposal/<digest>/` backup and a `content/v1`
receipt; the worktree symlinks `training/lexicons` and `corpora/text` so a
refusal is the change, not a missing lexicon. `rheo_write` takes `path` +
`content` (or a patch) and an optional `goal`; `--from -` reads the proposal
from stdin. **Dogfood:** the gate admitted the `reply.rs` test-only
coverage change (`a_contradiction_note_is_contradicted`) that names
`contradicted`/`contradictions`, the two functions the `8220fee6` receipt
found without a covering test. Tests `content_gate` 5 + unit 3, `mcp` 14,
`cli` 79. **Pac-Man dogfood [x].** Built `tmpagent/pacman` (seven core functions + a
terminal bin, 5 lib tests + 1 bin test) with three content-gate writes; the
suite/red admitted the core (`step` goal) and the bin (`parse_move` goal).
Reads: `explain` says `new` "sets `maze[ghost.y][ghost.x]`", `step` "sets
`self.player`", `main` "a quoted loop"; `check` is **exact** for both; the
census is **9 bodies / 0 operations** while the report's operation graph says
"8 operations (8 fn)". The goal check refuses the state/loop goals; the suite
is the only witness. The whole-file goal names one function and leaves the
other six unchecked. The gate's first run refused because the goal's object
(`wall`) also named a changed function; the first-word/backtick subject rule
fixed it (`content_gate` 5 + unit 4). **Next:** a state/effect summary and goal
law for guard/assignment/loop bodies; a compile-red vs assert-red red-before; a
file-level goal that lists every changed function; a state-run/dispatch/loop
census class; the diff write for lib+bin.

**Read-side state run [x].** Decision 0217. `mechanism_summary` reports the
effect signature of a state run (`binds N; guards …; loops over …; sets …`), a
boolean quote as "a boolean expression", and an opaque quote as quoted; the
report prints the non-operation `shapes` and labels the context graph as
functions. Pac-Man `step` is the witness: the old "sets `self.player`" became
the guard/set signature. A goal the reader cannot project is `unread`, not
`refused`; the suite is the witness.

**Diff write [x].** `heal --diff PATCH [--goal CLAIM] --write` is the
multi-file write: the read-only receipt is the gate; the apply is in a sibling
worktree; each changed crate's suite runs; the red keeps the tests and reverts
the production (assert for an existing function, compile on a new surface; an
existing function on a compile-red refuses; a test-only diff is coverage); the
copy is hash-pinned with a `.rheo/proposal/<digest>/` backup, a `restore:`
line, and a `diff/v1` receipt. `.rs` and `.md`/`.txt`; JSON/YAML/TOML refuse
by name. **Slice 1c:** the subject is every changed function that has a doc
claim, and `--goal` only narrows; a goal naming no changed function is still a
clarify. A doc that arrived in the same patch is **`self-attested`**, not
`documented`; a doc unchanged from the base is `documented`. Tests `diff_write`
8 (adds the no-goal two-doc write), `content_gate` 8 (the doc is the goal),
`mcp` 14; the Pac-Man `tests/smoke.rs` was added by the diff write (coverage).

**WGSL adapter [x].** `rheo-wgsl` is the thin adapter: a lexer (line and
nested block comments), a `fn … { … }` block splitter, and the entry-point
table (`@vertex`, `@fragment`, `@compute`). `Language::Wgsl` advertises
`Read` only; `check`, `optimize`, `rebuild`, and `synthesize` refuse by name
(`WGSL reads`). The body sentence is the shared Rust reader on a Rust-like
dialect; the declaration contract prints the `fn` header's return verbatim.
Measured on `dzog3d/crates/rheo-dzog-render/src`: **14 files / 261 functions /
0 refused**; `room.wgsl` **214 / 214**, 1.05 s. Tests: `rheo-wgsl` 4,
`rheo-code` 1, `rheo-cli` `wgsl` 7; clippy 0. The manual is the Tour of WGSL
(BSD-3, commit `cffb757`) assembled to 48 KB and added once to the global
library (`rheo add tour-of-wgsl.md --name tour-of-wgsl`); the library answers
`rheo ask tour-of-wgsl "what is an entry point?"`. **Compile-time review:**
`audit` prints unused helpers, the five largest/deepest functions, dynamic
index reads, `array<>` uses, `textureSample` calls, and by-value struct copies
when notable. Corpus findings (`../dzog3d`, 15 files / 261 functions): **8
unused** (7 in `room.wgsl`: `ray_aperture`, `plane_t`, `in_rect`,
`thin_transmitted`, `dielectric_reflected`, `water_shade_for_hit`,
`capture_normal`; 1 in `room_observed`), **`room::shade` 286 lines / depth 8**,
**`observed_comp::fs` 264 / depth 9**, `room::surface_split_mode` 262,
`fs_base` 196, `observed_glass` 166, `gi_cascade_sparse` 120; **38 by-value
struct params, largest `Hit` 23 fields**; 221 dynamic reads in `room`, 90 in
`observed_comp`. Not guarded, because the compiler or the language owns them:
derivative/sampling uniformity, barriers, dynamic indexing, bounded loops. The
100-line/7-depth/8-copy thresholds are review heuristics, not measured limits;
Perplexity found no universal 10x construct (the defensible factors are source
size, unused helpers, struct copies, array copies, dynamic indexing). The audit
also cross-checks a global `array<T, N>` binding whose comment names a `MAX_*`
constant against that const in the sibling `.rs`: real `room.wgsl` `spheres` 512
vs `MAX_SPHERES = 512` (`room.rs:129`) match; the other six array bindings are
unknown. Decision 0218.

**Content gate honesty [x].** The red-before is `assert` or `compile`: a
changed function needs an assert-red (Pac-Man ghost chase), a new surface's
compile-red is labelled and not claimed as a behavioral witness (Breakout
core). The receipt lists every changed function (`goal`/`unchecked`) and the
preview shows the goal function and the test module, not the whole file. Tests
`content_gate` 6 (incl. `an_existing_function_with_a_compile_red_refuses`).

**Breakout dogfood [x].** A second game (`tmpagent/breakout`, 4 lib + 1 bin)
built by the gate; the state summary reads the paddle/ball/bricks, the report
`shapes: control 1, loop 2, sequence 2`. The second shape found no new gate
defect.

**Next:** the real-commit corpus (a seeded doc threshold, a natural-prose
`Unknown`), a prose goal outside the function's doc (still `unread`), a
multi-crate write fixture, and `report`'s lexical untested line (which is a
plan, not the LSP law).

**Prose write gate [x].** `heal FILE --claim SENTENCE [--replace OLD]
[--write]` is the prose half of the write gate (`crates/rheo-cli/src/receipt.rs`
`prose_heal`). The claim is admitted by the same reader as `check`; the
candidate document is read through `claim_pack`, and a contradiction the
document did not already prove refuses the edit with its two citations
(`doc:line:order`). A write is re-read; a regression restores the original.
The code path and the prose path share one receipt (`status`, `reason`,
`citations`) and one refusal rule: a mismatch is a two-citation finding, and a
file is untouched on a refusal. Measured: `prose_write` 5 tests (contradiction,
consistent, fragment, refused replace, written replace) plus `prose_write_gate`
9 (guard scope, quote, duplicate, pre-existing pair, replace-removes); `mcp` 6;
`demo` 1; the door
fixture refuses `doc:1:0` / `doc:2:1` and writes the consistent claim.

**Structured write gate [x].** `heal FILE.json|FILE.yaml --content DOC|--from
PATH [--write]` is the JSON/YAML half (`structured_heal`). The proposed text
must parse for the extension; a syntax error refuses with the parser's line and
column. The shape is compared to the existing document (keys added/removed,
types, array lengths); a write is re-read and restored on a failed re-parse.
`serde_yml` is the YAML parser; JSON is `serde_json`. MCP `rheo_write` carries
`content` through a temp `--from`. Measured: `structured_write` 6, `mcp` 6; a
trailing comma refuses at `line 1 column 28`, a bad YAML at `line 3 column 1`;
a shape change reports `$.version: removed`. Clippy 0.

**Class/property closure [x].** `class_closure` gains `properties` and
`property_derived`: a class edge `A is B` and a class-level property `B is P`
derive `A is P` (`explicate order is universal via implicate order`). The
property gate is a closed `CLASS_PROPERTIES` table; a subjective adjective is
not inherited. The case cue adds `particular/special/limiting case of`; a
reduction (`X is important as a particular case of Y`) is the class relation
`X is Y`, admitted even when the comment is modal. Measured: `compact_render`
3 new tests (clean, subjective, modal); the Undivided book direct **67 -> 68**
(the `explicate -> general` reduction is admitted), properties 0 because "the
general order" is a description, not the named implicate order. The description
resolution is the next general law, not a domain pack. Clippy 0.

**Description alias [x].** A definite description (`the <modifier> <head>`,
the object of a definition and not a named subject) resolves to the nearest
preceding same-head subject on the same page whose claim carries the modifier;
exactly one candidate, else refused; a candidate modifier makes the alias
hypothetical; the alias is read-only. `ClosureReport.aliases`/`refused_aliases`
and the `core.closure` JSON carry it. Measured: the clean fixture derives
`explicate order is universal via general order`; the isolated book passage
derives it as `hypothetical` (the modifier "will have general necessity" is a
candidate); the full book's paragraph is a **reader coverage** gap (the
modifier sentence is a reporting-frame candidate), so `properties` stays 0
there. `compact_render` 4 new tests; clippy 0.

**Reportative frames + candidate-tier closure [x].** A frame's complement is
the claim: `we say`/`it is clear`/`it follows` admit S; `we propose`/a
third-person report/a passive source are candidates; a relative postmodifier is
stripped, and a `while`/`whereas` clause is its own claim. A proposed class
edge and property are hypothetical premises; the closure derives from them with
a `(hypothetical)` suffix; the stated closure and the cut core do not change.
Measured: `compact_render` frames, proposed reduction, ambiguous description;
the Undivided book **direct 69**, a **hypothetical** property
(`explicate order is universal via general order`), alias
(`general order = implicate order`), arguments 542 / 18 stated. Clippy 0.

2. **The Phase 1 benchmark: candidate → gate.**
   **Landed (2026-12-13).** `bench/run.py` (via `scripts/bench-phase1.sh`) and
   `bench/candidate.py` run the same 7 authored contract tasks through
   `rheo ask "check FILE:FN"` and through a local `llama-server`
   (`gemma-4-12B` QAT Q4, greedy). Both score **6/7**; the errors differ.
   `wrong-threshold` is a two-citation finding after the pilot exposed a
   one-sided admission; `conjunction-wrong` stays a named refusal (the
   changed-atom conjunction) and the candidate loops 25 s to no verdict on
   `conjunction`. Engine p50 **0.008 s**; candidate p50 **4.5 s**. The candidate
   has no receipt and can abstain only by truncation.
   **Law.** A worded threshold doc and a body threshold on the same subject
   with the same operator and a different number are a finding
   (`return-predicate`); a different subject or operator stays a refusal.
   Witness: `wrong_threshold` cites doc line 16 and body line 18; the authored
   corpus moved from 1 finding / 2 refusals to 2 findings / 1 refusal, matching
   its own header. Tests:
   `a_worded_threshold_with_a_different_bound_is_a_two_citation_finding`,
   `the_authored_corpus_judges_each_side_as_labelled`.
   **Real rows (2026-12-13).** `scripts/bench-mutations.sh` seeds one literal
   body change in a real function and leaves the doc: 12 rows, **10 mutants
   detected, 2 equivalent rewrites preserved, 0 false verdicts**. Seven rows
   are harvested from the 77 condition proofs on this tree
   (`scripts/bench-harvest.sh`); the funnel is 77 proofs -> 7 mutable -> 7
   detected, so most proven pairs admit no one-token contradiction. The
   harvest found and fixed two checker soundness bugs: a float bound split
   (`> 1.0` read as `> 0`) and a substring bound. The false-proof audit
   (`scripts/bench-audit.sh`) covers all 76 condition/guard proofs: **76
   checked, 76 withdrawn, 0 false, 0 unmutable**. It found two more:
   `is_code_path`'s "A is present and its language is present" still proved
   with the first changed to "absent" (a negative presence phrase now refuses),
   and `cluster_arms`'s Option doc still proved with `None` moved first or
   joined by `and` (both now refuse). The census is 113 proofs: **76 judged + 37 echo** (the report now names
   both, so an echo never counts as "proven"). The audit
   rejects its own commutative swaps (an `or` list, a swapped `!=`) as
   non-contradictions. Echo integrity: a mutated body withdraws the label
   (`page_has` -> `violated`, `command_on_path` -> `refused`); an echo is not a
   false proof. The 5 prose-part refusals are incomplete Option docs (one
   guard stated, several present); proving them would be unsound, so the
   derived writer must state every guard. The detector exposed two one-sided admissions.
   A partial-doc threshold (`contains_word_ci`, doc `> 0`, body seeded to
   `> 1`) now compares the worded pair. A flipped conjunction atom
   (`exclusive::contains`, `!=` → `==`) and a swapped membership set
   (`is_determiner`, `DETERMINERS` → `INTERROGATIVES`) are now two-citation
   findings; a paraphrase or a different atom count still refuses. Two
   equivalent rewrites (literal on the left, swapped inequality) also refused
   and now hold: the comparison normalizes to the subject on the left, and
   `==`/`!=` operands are ordered. The authored pilot is **7/7**.
   **Boundary.** 7 authored functions + 3 real rows, one model, one prompt: a
   pilot, not the benchmark. Missing: 30–50 real tasks pinned by revision and
   seed, a digest, and the candidate → `check` admission path.
   **Write-gate slice (2026-12-13).** On a real crate (`dashmap`), a seeded
   wrong-variant bug in `TryResult::is_present` plus a proposed fix and test is
   **written** with `red-before: assert` and a receipt carrying the failing
   assertion on the reverted production. The weak twin (a test that passes on
   the bug) is **refused** as `UnknownWeakOracle` and writes nothing. The
   doc/body check is `documented`; the suite is the witness. With
   `gemma-4-12B` as the proposer (enum + buggy body + failing test in the
   prompt), the candidate returns `matches!(self, TryResult::Present(_))` and
   the gate admits it; a wrong candidate (`Locked`) is refused because the
   suite fails on the content. End to end: a model proposed, the gate admitted
   only the witnessed change.
   **Falsifier.** A task whose doc and body agree is reported `violated`, or a
   correct sighting is admitted without two citations.
   **Adjacent reds (fixed 2026-12-13).** The write gate ran the worktree's
   suite with the real root's absolute `--manifest-path`, so the reverted
   production was never compiled and every new-surface write refused as
   `UnknownWeakOracle`; the command now rewrites the root prefix into the
   worktree. The front-door guard ignored `--root` for a bare target
   (`update --root DIR src/lib.rs` refused a file that exists); it now resolves
   against it. The gold row `code_file_query_refusal` contradicted the later
   survey law and is now `code_file_query_no_match` (`matched.empty`); the
   focus envelope names `target_kind` and `intent`.
   **Gate triage (2026-12-13).** Seven red suites resolved.
   *Code gaps:* the construct writer refused an absolute target under `--root`
   (`relative_under` now strips the root); a spec prompt that names a file
   (`… to a.py`, rewritten absolute) was read as a root and refused
   (`root_cue` keeps the root); the front-door guard read a URL or a glob as a
   missing path; the WGSL bare `return;` was explained as "return nothing"
   (now `return`, the attested keyword — the P1). *Stale rows:* the `image`
   message, the `surface` `doctor` ratchet (documented, so no longer hidden),
   and `structured_write` `.txt` (prose now has a gate; the row pins `.csv`).
   Nested fixture crates now compile into their own `target/`: the shared host
   dir let a concurrent build decide a probe's oracle (`lookup_apply`,
   `verify_crate`).

### P1 — Close the measured gaps

6. **The `last_segment` escaped-separator lexer.**
   **Landed (2026-12-11).** The both-separator source
   `path.rsplit(['/', '\\']).next().unwrap_or("")` reads; the earlier
   `unclosed block` was a fixture with a single backslash (`'\'`, not a valid
   Rust char literal), not a lexer gap. The regression test
   `a_rsplit_with_an_escaped_separator_reads` pins `function_body`; the paired
   table keeps `last_segment` (the `/` form) and adds `last_segment_both`.
   `paired_spec` **34 equal, 0 mismatches; 19 operations, 6 gaps**;
   `round_trip` 2. The 6 named gaps are unchanged.
   **Next.** The paired gaps, the composite G1, the toy projects.

7. **The paired table's named gaps.**
   **First gap closed (2026-12-11).** `filter_map` is now an AST row: the real
   `exclusive::discover` nested loop is read by `core_ast::body_from_ast`, and
   the authored sentence shares one `Body` key.
   **Second gap closed.** `fold_by` is a Rust fold row:
   `values.iter().fold(0, |acc, item| acc + *item)` reads as
   `folds ... from ... with ... giving ...`, and the authored sentence shares
   one `Body` key. The Rust writer still refuses `FoldBy`
   (`synth_rust_body`); that is a separate round-trip refusal, not a paired
   gap.
   **Third gap tested.** `recover` is a tested named refusal: the prose
   sentence projects to `Body::Recover`, the Rust writer refuses it by name,
   and `REFUSALS` carries the reason plus a falsifier (a Rust reader/writer for
   `Recover` would close the pin). Test: `a_recover_is_a_tested_refusal`.
   **Fourth gap closed.** `scan` is a real Rust pair: the writer's
   `match_indices` body reads as `counts the ...` and the prose sentence shares
   one `Body` key. The parser now finds the cue boundary instead of
   `strip_owner`, which had read the delimiter's backtick (`"```"`) as the
   owner's fence.
   **Fifth gap tested.** `path_tail` is a tested named refusal: the prose
   sentence projects to `Body::Leaf(PathTail)`, the Rust writer refuses it by
   name, and `REFUSALS` carries the reason plus a falsifier (a Rust
   reader/writer for a normalized path name would close the pin). Test:
   `a_path_tail_is_a_tested_refusal`.
   **Sixth gap tested.** `guarded_join` is a tested named refusal: the prose
   sentence projects to `Body::Leaf(GuardedJoin)`, the Rust writer refuses it
   by name, and `REFUSALS` carries the reason plus a falsifier (a Rust
   reader/writer for a guarded list join would close the pin). Test:
   `a_guarded_join_is_a_tested_refusal`.
   **Seventh gap tested.** `json_pairs` is a tested named refusal: the prose
   sentence projects to `Body::Leaf(JsonPairs)`, the Rust writer refuses it by
   name, and `REFUSALS` carries the reason plus a falsifier (a Rust
   reader/writer for JSON key-value pairs would close the pin). Test:
   `a_json_pairs_is_a_tested_refusal`.
   **Complete.** The paired table is **36 equal, 0 mismatches; 21 operations
   covered, 0 open gaps, 4 tested refusals**. The refusals are `recover`,
   `path_tail`, `guarded_join`, `json_pairs`; every accepted operation is
   either paired or a tested refusal. `paired_spec` 11, `round_trip` 2.
   **Boundary:** the `fold_by` row uses `item`; a one-letter binder (`x`) is
   unfenced by `harmonize`, so `fold_clause` refuses that spelling. The pair is
   real; the one-letter spelling is a named parser boundary.
   **Next.** The composite G1 and the toy projects (P1.8–9); P2.
   **Gate:** the table's coverage assertion; a closed gap fails until unpinned.

8. **A composite G1 request.**
   **Landed (2026-12-11).** `total_negative(items: &[i64]) -> i64` combines
   filter, map, and sum; the request writes the body and two derived tests:
   `sums_the_mapped_negatives` (`-10`, `-4`) and `excludes_the_positive`
   (`0`), in `total_negative_composite_tests`. The expected values are
   evaluated from the body, not hard-coded. The crate suite is green. Test:
   `a_composite_request_writes_two_derived_tests`; `write_rs` 21, `rheo-cli`
   75, bin 115, `rheo-rust` lib 159.
   **Next.** P1.9 toy projects; P2.
   **Falsifier:** the generator invents a body, or a cue table is the authority.

9. **Three toy projects, Rheo-first.**
   **Landed (2026-12-11).**
   - `tmpagent/toy-codegen`: two `rheo -y --root ... -p "add ..."` requests
     wrote `dedup` and `group_by_mod3` plus their tests; `cargo test` **2
     passed**; `report` **3 bodies / 2 operations**; `receipt --assess dedup
     --core` is **88.4%**, mechanism `keeps the first occurrence...`.
   - `tmpagent/toy-simplify`: `count_kinds`'s two filtered counts;
     `rheo ask "simplify ..."` previewed the fusion, `and overwrite` applied
     **1 rewrite** (two passes -> one loop), and `cargo test` is green.
   - `tmpagent/toy-report`: README + `score` with the doc quote; `report`
     shows `guide: README.md` and **1 body**; `receipt --assess --goal` is
     **`goal: proved`**; `--core` is **`a call`** (48.1%); `cargo test` is
     green.
   The toys are local and gitignored; each suite is green. **Gate:** the
   commands and receipts above; no hand-written body where Rheo can write it.
   **Falsifier:** a toy is hand-written and called dogfood, or a Rheo write is
   accepted without its suite.

### P2 — Deepen the engine

10. **A feature-level code core.**
   **Named refusal (2026-12-11).** Target: the public `jadbox/clifford` crate
   (green: 1630 lib + 236 doctests). `report crates/clifford` shows **22
   duplicate groups, 24 redundant, 0 cuts, 5 cross-owner groups**; the groups
   are API seams and cross-type duplicates (`as_inner`/`as_ref` on eight
   wrappers, `norm`/`norm_squared`, `from`/`from_*` conversions,
   `distance`/`dot`/`compose` across dim2/dim3 types, generated
   `e_origin`/`e_infinity`). No redundant feature exists to delete; a 25–50%
   cut would remove a public API, not a feature. The target for a real
   feature-level cut is a product with a redundant feature; the prior
   generated-code cuts (sandwich −15.8% lines, wrapper delegation −20,581
   lines) are already landed and are not this claim.
   **Falsifier:** a peephole is sold as a feature deletion.

11. **Natural-prose derivation.**
   **Frozen at 0% (2026-12-11).** `rheo-read --compact --text
   /mnt/storage/opencode/rheo-llm/undivided/implicate.txt --json --wordnet
   training/lexicons/wordnet-3.1/dict`: **admitted 2913, entailed 0, roots
   2913, closure derived 0, status unknown, UDR 0, unparsed frontier 3915**;
   the lossless render is sound (claims 2792/2792, events 257/257, numbers
   127/127). The natural-prose derived core is **0%**; the book states
   definitions but not their closure. The authored closed corpora (41.9%
   class/property/cue) remain the positive control. The claim stays frozen
   until a natural corpus states its closure.
   **Falsifier:** an identity pair is counted as an entailment, or a natural
   text with a stated chain derives 0.

12. **The remote rename** — **done (2026-12-11).** GitHub `jadbox/rheo-llm` →
   `jadbox/rheo`; `origin` is `https://github.com/jadbox/rheo.git`.
   **Gate:** `git remote -v` shows the new URL and `main` is pushed.

## Polish for the dzog3d agent (2026-12-12)

- [x] **Code focus packet.** `ask <file.rs> "<question>"` no longer refuses a
  free-form question. It prints the named functions (or the file's functions)
  with line, stated contract, body, and mechanism, plus a `focus` line that
  semantics are unattested. A `review <fn>...` question on the AuditLogic route
  focuses too, and a body over 1200 chars is truncated with a pointer to
  `explain`. The spec resolver no longer steals a "for a …" question from a
  code source. Tests `explain_code` 2.
- [x] **Line spans.** `audit` rows and `explain <file>:<fn>` print the start
  line; the binding review cites the host `file:line`. Test `wgsl` 8.
- [x] **WGSL prose focus.** A WGSL source plus a question returns the named
  function's line, body, and mechanism, and names the missing contract reader;
  it no longer returns the whole audit. Test `wgsl` 8.
- [x] **Patch `path` and `.rheo/`.** A redundant `path` on a patch is ignored;
  the first receipt/backup creates `.rheo/.gitignore` containing `*`, so the
  tree stays out of `git status`. Tests `mcp` 16, `diff_write` 14.
- [ ] **MCP structured payload.** `structuredContent` is deferred: the
  client displayed the bare status object and hid the packet text. Text content
  is the payload; a structured result needs a client-compatible shape.
- [x] **Port held by a text-only server.** A `llama-server` without
  `--mmproj` on 8936 made every image call return a raw model 500. The shared
  server now probes `/props` and refuses by name: "the server at … has no image
  support … stop it or set RHEO_VISION_PORT". Reproduced with a text-only
  server; the shared server answers once the port is free.
- [x] **Image region.** `--region x1,y1,x2,y2` (MCP `region`) scopes the
  focus; panels and out-of-frame regions refuse by name. Tests `image` 8.
- [x] **Panel roles and the two-panel limit.** `--panels 2` is the supported
  form; more than two refuses by name. `--roles a,b` (MCP `roles`) labels the
  two panels left to right. The panel prompt names left/right, says to assess
  only the crop, and treats a `photo` role as not a render; MCP docs say a 4x2
  sheet is reviewed as single frames. Tests `image` 8.
- [x] **Panel comparison is a named refusal.** The two crops are independent,
  so a comparison question now exits 3 ("a pairwise comparison is not
  supported") instead of forwarding an unanswerable question to each crop.
  Fallback: one question per panel, or the full sheet. Tests `image` 9
  (`a_panel_comparison_is_refused_by_name`, red before the guard),
  `image::tests` 9.
- [x] **Write base and integration tests.** MCP `edit` (formerly `rheo_write`) takes `base`
  (dirty tree allowed against a named base). A `tests/*.rs` change is a
  coverage write gated by the suite; a new test file under a missing `tests/`
  is created. Tests `mcp` 16, `diff_write` 14.
- [x] **Refusal next steps.** Write refusals end with `next: …` (JSON `next`):
  `UnknownWeakOracle` names the test fix, a test-only patch names the coverage
  route, and a corrupt/stale patch names the base. Tests `content_gate` 10,
  `diff_write` 14.
- [x] **Patch tolerance.** `git apply --recount` and a supplied final newline
  accept a stale hunk count; a genuine context mismatch still refuses. Test
  `diff_write` 13.
- [x] **Scoped witness suite.** A changed integration test runs `--test stem`;
  a `src` file runs `--lib`/`--bins`; an unrelated timing test is not the red
  oracle. Test `diff_write` 13.
- [x] **Python write gate.** A whole-file `.py` write is syntax-gated by
  `ast.parse` with a backup and receipt (`red: none (syntax)`); the diff write
  still refuses `.py`. Tests `content_gate` 10.
- [x] **Struct layout/stride — closed as host-owned.** The binding check is
  count-only; the host `naga` layout test (FieldChart has one, Sphere does not)
  is the right oracle. A Rheo static checker would need address-space layout
  rules and manual-packing awareness, and could give false confidence.
- [x] **Semantic code questions — closed by boundary.** A focus packet is
  evidence; a claim without a stated contract is `Unknown`, not an LLM answer.

**Falsifier:** a free-form code question still reaches `spec_not_found`, a
semantic claim is reported as attested, a patch with `path` is refused, `.rheo`
appears in `git status`, an out-of-frame region is sent to the model, a stale
hunk count refuses a valid context, or an integration test needs an inline
witness.


## Standing rules

- **Every claim has a gate.** No "fast", "tiny", or "instant" without a
  machine, a corpus, and a percentile.
- **A refusal is a result.** `Unknown` with the missing link is stronger than a
  plausible answer.
- **No superlatives.** State the measured fragment and the named boundary.
- **One law, many projections.** A new language is a lexer, a block splitter,
  and a statement table; the mechanism lives in the engine.
- **Clean checkout.** A commit is validated from a checkout with no other
  agent's work; stage only files you own end-to-end.

**Real-commit replay (2026-12-14).** Ten merged uuid commits through
`heal --diff`, pinned in `bench/replay.json`: **5 written, 5 refused with
causes, 0 false admits**; p50 ≈ 6 s. Written: `285967d`, `34ec102`, `4639d67`
(assert), `50d44ad`, `6dfb4b1` (compile, new surface). Refused: `97eceffa`
(weak), `c2d313f`/`02c404f`/`6888837` (compile-red on an existing function),
`fda00eb` (file shape). The replay found four gate bugs: production below an
early `#[cfg(test)]` counted as coverage; the red kept only a tail test
module; feature-gated tests were invisible; a derive/trait-impl change with a
test counted as coverage. Fixed by the library-name filter removal,
`revert_production`, `--test CMD` (CLI) / `suite` (MCP `edit`), and a coverage
check on `without_tests` (a structural change refuses). Tests `diff_write` 16,
`content_gate` 10, `mcp` 17.

**Gate workflow (2026-12-14).** An agent experiment (`tmpagent/gate-experiment`,
note in `docs/experiments/2026-12-14-gate-workflow.md`) showed the write path
does not fit the loop: MCP `edit` is fast (0.9–1.0 s) but needs a clean tree;
the preview is policy-only; `--write` refuses a dirty diff and mixed files. The
read-only `heal --diff --check` landed: it runs the suite and the red-before on
the working diff, reports `witnessed`/`weak`/`compile`, and writes nothing.
Tests `a_check_witnesses_without_writing`, `a_check_refuses_a_weak_patch`
(`diff_write` 18). A no-context subagent built a standalone crate and used **no
Rheo tool**: the task had no verification moment. Consequence: the trigger is
the commit/PR, not the agent's memory. Mixed files are now `unchecked`:
`--check` returns `partial` with a digest per file, `--write` refuses the mixed
diff (tests `a_mixed_diff_is_a_partial_check`, `a_mixed_diff_write_refuses`;
`diff_write` 20). Next: a `rheo gate` verb and the CI wrapper.

## The claim we can defend

On a closed domain — code, manifests, specs, and prose that states its
definitions and conclusions — Rheo answers with spans, proves or refuses, and
repairs with a covering test. Its paired table covers every accepted operation
or names the gap; its cut, repair, and generation receipts are reproducible on
a clean checkout. The round-trip reader transfers to real code: **756/759
functions exact** across uuid, once_cell, dashmap, semver, and heck, with 0
wrong re-emissions and 3 named refusals (2026-12-13). The doc/body checker does not
transfer broadly: 0 proofs on semver, heck, and itertools (almost no section
headings), and 8 proofs of 225 documented functions (3.6%) across uuid,
once_cell, and dashmap. Precision is high (0 findings, 2 named refusals);
coverage is low. It is a specialist for code that states conditions, not a
default pass over a crate.

## The claim we cannot defend

General open-world prose reasoning; a natural-prose derived core; a 25–50%
feature-level code core on a canonical product; "superior to an LLM" on
fluency or breadth. Those are hypotheses until the benchmark in P0 exists.

## Vision: short video (2026-12-13)

`rheo ask "assess <clip.mp4|webm>"` sends the clip to the shared server, which
decodes it at **6 fps** with **1024 image tokens** and a **32k context**. The
one-shot fallback samples up to four frames. A clip longer than **4 s** refuses
before the model starts. MCP exposes the same path as `inspect_media`.

- Clips: 3 s 640x360 MP4, 2 s 320x240 WebM, 4 s 640x360 MP4, 5 s MP4.
- Direct 6 fps, 1024 tokens: 3 s **9.752 s** (18 frames, 18,655 prompt tokens);
  4 s **13.275 s** (24 frames, 24,859 tokens).
- The current 1 fps/per-frame path before the switch: 3 s 12.259 s, 4 s 14.307 s.
- 5 s MP4: **0.050 s**, refused with `video is 5.00s; the maximum is 4.00s; trim it to 4 seconds or less`.
- 4.02 s MP4: refused; 4.00 s is accepted. The limit is strict, not a 0.05 s tolerance.
- Shared `llama-server` + Gemma-4-12B; 6 fps and 32k are server settings shared
  with images (1024 tokens). Direct video drops the per-frame box check. The
  test pattern is static; the output is advisory.
- Tests: `rheo-cli --test mcp
  rheo_inspect_video_samples_a_short_clip_and_refuses_a_long_one` (1 s sample,
  5 s refusal) and `image::tests` (extensions, frame prompt, strict limit).

### Direct video (landed)

llama.cpp accepts video: the server takes a `video_url` content part at
`--video-fps 6`; `llama-mtmd-cli` takes `--video`. The server runs 1024 image
tokens and `-c 32768` for both images and videos. Direct video describes motion
and the changing timecode; the previous 1 fps per-frame path described each
still independently. The one-shot fallback keeps the four-frame sampler.
