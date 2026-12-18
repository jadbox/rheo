# MCP codegen workflow — observation and plan (2026-12-17)

## Observation: writing a small Rust project

Created `tmpagents/mcp-codegen-monitor` as a standalone std-only Rust crate
(`Cargo.toml` with `[workspace]`, `src/lib.rs`, `src/main.rs`): case-insensitive
word counts and a sorted `top_words` CLI.

| step | action | result / observation |
|---|---|---|
| 1 | wrote `Cargo.toml`, `src/lib.rs`, `src/main.rs` with native shell/write | No Rheo MCP call was natural: `rheo-help` did not exist, and the advertised names were prose/library-oriented. |
| 2 | `cargo test` | failed first run (`top_words` sorted ascending); **0.19s** cold compile/test. |
| 3 | fixed the comparator with the native `edit` tool | one-line change; no clean-tree/witness ceremony needed for an untracked bootstrap file. |
| 4 | `cargo test` + `cargo run` smoke | **3/3 pass in 0.11s** warm; CLI printed `c: 3 / a: 2 / b: 1`. |
| 5 | Rheo MCP review on the finished file | `ask "explain src/lib.rs"` and `ask "audit src/lib.rs"` returned the same 3-function mechanism summary; `ask "check src/lib.rs:top_words"` returned `exact` even though the unit test had just failed (it checks doc/body contract, not tests); `summarize src/lib.rs` returned the same contract digest compactly; `optimize src/lib.rs` said `already canonical`. |

## Friction found

1. **Discovery was absent in-band.** The tool existed but nothing told the
   coding agent to consult it; `tools/list` had no help/readme tool and
   `initialize.instructions` led with "use ask only when an answer must cite a
   local file…", not with a coding loop.
2. **Names were generic.** Unprefixed `ask` reads like a prose/Q&A tool, not
   `audit/explain/check`; `edit` collides semantically with the native edit
   tool and is much more constrained; `generate_code` sounds app-scaffold-only.
   A coding agent naturally reaches for shell `cargo test` + native `edit`
   first.
3. **The write gate fits deliberate changes, not bootstrap.** `edit` requires a
   clean tree and a discriminating test; an untracked new crate or quick
   in-place repair is outside that path. The instruction was missing that
   boundary.
4. **Check output is contract-only.** `check` says `exact` while tests fail;
   the agent must still run `cargo test`. There is no test-result receipt or
   code-task recipe in the MCP output.
5. **Aliases/prefix guesses failed.** The raw stdio server advertised `ask`
   etc.; a client trying `rheo-help` got unknown tool, and hyphenated variants
   were not accepted.

## Adjustments landed in this slice

- Added **`rheo-help`** (stdio MCP and service `/mcp`): returns
  `git <build-hash>\nrheo <version>\n\n<README.md>`. The hash is embedded from
  `git rev-parse HEAD` at build time by `crates/rheo-host/build.rs`.
- Listed `rheo-help` first in `tools/list`; rewrote MCP `initialize`
  instructions to start with `rheo-help` and give an explicit coding loop:
  native edit for scaffolding → `ask audit|explain|check|report` for review →
  `summarize` for a contract digest → `optimize` for previews → `edit` only for
  clean-tree gated changes → `generate_code` for Feature docs.
- Made `ask` and `summarize` descriptions code-first while keeping their prose
  roles; documented `edit`'s clean-tree/red-before boundary in instructions.
- Accepted hyphenated operation aliases (`rheo-ask`, `rheo-edit`,
  `rheo-optimize`, `rheo-summarize`, `rheo-generate-code`,
  `rheo-inspect-media`, `rheo-change`, `rheo-undo`, `rheo-verify`,
  `rheo-gate`, `rheo-help`) alongside existing names.

Test evidence: stdio MCP integration `the_mcp_server_lists_and_calls_rheo_tools`
(asserts `rheo-help` first, git hash/version header, README body), service
integration `openai_chat_and_mcp_tools_and_resources` (asserts `/mcp` exposes
and answers `rheo-help`), and `operations::tests` pass. Raw stdio probe:
`git 9a264c824c66e7507dc527d093fcdbda4529890e` / `rheo 0.1.0` followed by the
README. After `scripts/restart-mcp.sh`, the live Rune MCP catalog exposed
`rheo-help` alongside `ask` and returned the same hash/README body.

## Second slice landed: typed review, honest check scope, bootstrap refusal

- Added **`review`** as a typed facade over the existing `ask` code prompts:
  `path`, `mode` (`audit|explain|check|report`), optional `function` for
  `explain`/`check`. It builds the same prompt (`check src/lib.rs:top_words`)
  and calls the same dispatcher; no second logic. It is listed after `ask`,
  aliases resolve (`rheo-review`, `rheo_review`, `code_review`), and `review`
  verdicts exit like `ask` (a contract finding is an answer, not `isError`).
- **`check` now states its scope.** Text reports print
  `scope: round-trip fidelity only; tests not run` (or `round-trip and
  documented contract only; tests not run` for a named body), and JSON
  envelopes carry the same scope row. This fixes the recorded misreading of
  `exact` as "tests passed".
- **Bootstrap refusals name the route.** A whole-file Rust write on an
  existing workspace file now refuses before worktree creation when the file is
  not tracked in `HEAD` ("commit it first … for bootstrap scaffolding, use your
  native editor and run the suite"). A dirty tree says the same and points a
  working diff at `rheo gate` / `rheo heal --diff --check`.
- Live stdio probe on `tmpagents/mcp-codegen-monitor` (`src/lib.rs`):
  `review audit` 35.1 ms, `review explain top_words` 23.9 ms, `review check
  top_words` 27.2 ms, `ask audit` 28.3 ms (one warm process, local machine).
  The check output ended with `scope: round-trip and documented contract only;
  tests not run`. Tests: `cargo test -p rheo-cli --test mcp` (26 passed),
  `--test content_gate` (12 passed), `--test check_named`, `--test check_json`
  pass; `operations::tests` covers mode validation and prompt mapping.

## Write-tool self-test (same day)

Probed `change`/`edit` through raw stdio MCP on a committed scratch crate in
`/tmp/opencode/rheo-write-probe` (baseline `total = len`, target `total = sum`
with a red-before test).

- **What I normally send:** for a single-file function change, a whole-file
  `content` + `path` is easier and less error-prone than hand-writing a unified
  diff. For multi-file changes or when I already have a working diff, I send
  `git diff` output (`diff --git` or `---`/`+++`) as `content` with `path`
  omitted.
- **Findings before fixes:** `change` with `content` and `write: false` ignored
  `write` and wrote immediately; its default was not a preview despite the
  schema/README. The whole-file success output labelled the plan JSON as
  `backup` and printed `restore: cp -a <plan.json> <file>` (wrong—the actual
  before-image lives under `.rheo/undo/<session>/<plan_id>/before-0`). The
  output also omitted the test command, plan receipt, and goal/docs summary.
  Patch preview (`heal --diff`) only printed file/status/scope and a temp path,
  not the test/witness result.
- **Fixes landed:** `change` previews edit content by default (`write: false`)
  and only adds `--write` when `write: true`; `edit` stays immediate (`write`
  always true). Patch preview now runs `heal --diff --check` and reports
  `status: witnessed|weak|compile`, test, and function. Successful whole-file
  writes report `test:`, goal/docs rows, the actual undo backup directory,
  `restore: rheo undo --root <root>`, and both plan and heal receipts. Successful
  patch writes also report the plan receipt. `PlanApplied` carries the real
  `backup` directory.
- **Live result after fixes:** whole-file `change` preview printed the real
  diff, `test: cargo test --manifest-path Cargo.toml --lib`, planned assert-red,
  and `status: preview`; the file stayed unchanged. `change` with `write: true`
  then printed `status: written (suite green; red-before: assert)`, the actual
  `.rheo/undo/default/plan_…` backup, `restore: rheo undo --root …`, and the
  plan receipt. Patch preview printed `status: witnessed (red-before: assert)`,
  test, and function without writing; patch write applied with `red: assert`
  and the plan receipt.
- **Tests:** `cargo test -p rheo-cli --test operations` covers default preview,
  unchanged file, real backup directory, restore command, and plan receipt;
  `operations::tests` covers preview/`--write`/`--check` CLI flag mapping for
  whole file and patch; `--test mcp` (26) and `--test content_gate` (12) pass.

## Intent metadata + follow-up prototype, and subagent dogfood

Prototype landed on the write path:

- Optional `intent` metadata on `change`/`edit` (CLI `--intent`), echoed in
  preview/write output, stored in `content/v1` and `diff/v1` receipts; missing
  value records `intent: unset`. `goal` stays the checked claim.
- `suggest` (default true, opt-out false) runs a read-only `optimize` preview
  over changed paths after a successful write. It appends a `follow-up
  (read-only, not applied):` block and `structuredContent.follow_up`; it never
  applies the rewrite or changes write success.
- Subagent dogfood in `/tmp/opencode/rheo-intent-dogfood` (isolated committed
  crate, script `/tmp/opencode/rheo_mcp_call.py`): previewed and wrote
  `sum_positive` with an explicit loop + test via `change` (`intent` supplied),
  committed, then inspected the optimize follow-up. It got:
  `follow-up (read-only, not applied): src/lib.rs: proposed (1 edits, 0 folds,
  0 refused)` with the rewrite from loop to `values.iter().copied().filter(
  |value| value > 0).sum()`.
- **Feedback and follow-ups:**
  1. `intent` echoed and indexed under the changed function; useful as an audit
     label, but it has no semantic effect on gate decisions (as designed).
  2. `goal` free text remained `unread: the goal is not a claim`; a goal-less
     preview still printed `docs: sum_positive unread: the goal is not a claim`,
     which is misleading. Fixed below: clearer rejection reason, schema note,
     and suppression of the stray no-goal doc line.
  3. Follow-up text originally hid the proposal (`edit: sum_positive (applies:
     true)`); fixed to print the unified diff, `covering test`, and an
     `apply: rheo optimize <path> --write (preview only; applying runs its own
     gate)` hint. Structured `apply_hint` added.
  4. The proposed rewrite preserves behavior, so applying it as whole-file
     `change` content was refused by the red-before gate (`UnknownWeakOracle`);
     refactors need the optimize write path or an equivalence gate. Testing
     `rheo optimize src/lib.rs --write` on the proposal reached the oracle and
     failed compile: `filter(|value| value > 0)` receives `&i64` after
     `.copied()`; the gate restored the file. Fixed below in `optimize.rs`;
     follow-up remains advisory and requires its own oracle.
  5. The original preview diff was clear; manual review before gate was
     possible. Plain-text clients need the diff fix above to review without
     inspecting structured JSON.
- **Evidence:** `cargo test -p rheo-cli --test operations` updated to assert
  `intent` echo in preview/receipt, `follow_up` structured `applied: false`,
  and preview/write flag mapping; `--test mcp` (26) and `--test content_gate`
  (12) pass. Live raw stdio probe confirmed follow-up diff text and apply hint.

## Post-dogfood fixes: optimizer fold, goal wording, prose library context

- **Optimizer filter closure fixed** (`crates/rheo-reason/src/optimize.rs`):
  a guarded accumulator with `.copied()` kept `|value| value > 0`, which fails
  to compile because `Iterator::filter` passes `&Item`; it now keeps the
  source's `*value` and, for a destructured `for &value`, binds
  `|&value| value > 0`. Unit tests:
  `a_guarded_copy_sum_keeps_the_copied_element` and
  `a_guarded_destructured_sum_binds_the_filter_reference`; live
  `rheo optimize src/lib.rs --write` now produces
  `values.iter().copied().filter(|value| *value > 0).sum()` and the crate suite
  stays green.
- **Goal/doc unread wording fixed:** an explicit goal outside the grammar now
  says `goal text did not parse as a claim or mechanism` instead of
  `the goal is not a claim`; the `goal` schema descriptions state the grammar
  expectation. A goal-less preview whose derived doc prose is outside the
  grammar skips the stray `docs: … unread` line and leaves the body unchecked
  (the suite/red-before is the witness). Test:
  `a_goal_less_preview_does_not_report_a_doc_claim_as_an_unread_goal`.
- **Prose markdown writing + Clifford subagent dogfood:** new markdown files
  (including a new `papers/` parent) are accepted (`prose_content` tolerates
  NotFound and uses `existing_dir`); test
  `a_new_markdown_paper_is_written_and_re_read`. Prose preview/write includes
  bounded, advisory global-library context via `library::passages_for` when
  books exist. Subagent wrote a 3039-byte `papers/clifford.md` through MCP
  `change`:
  - Preview/write returned `intent`, cited library context, and
    `contradictions: none introduced`; write succeeded with backup/restore/plan
    receipts and `follow-up ... none` (no optimize edits). A preview with an
    internal contradiction was refused with exit 2 (`the content contradicts an
    attested claim`).
  - **Feedback:** write response was mechanical; library context was noisy on
    the first implementation (whole-body query returned unrelated books, an OCR
    typo, a bibliography line) and did not check claims against the book;
    suspicious false library claims passed with `contradictions: none
    introduced`. The advisory label was accurate.
  - **Fixes:** query the document title/first line instead of the whole body
    (live preview now returns Hiley p1 and 1984 book p2 instead of unrelated
    books); label scope explicitly (`contradictions_scope: internal claims
    only`, `status: written (re-read: no internal contradiction)`); follow-up
    with zero edits/folds displays `none` instead of `ok`. Library prose
    contradiction checking remains unimplemented (M7); the tool does not claim
    it. JSON carries `library_checked`/`library`.

## P0 prose write quality and library-conflict gate (checklist solved)

- **Library-conflict law:** candidate prose specs go through the same
  `read_document`/`signed_claim` path, then compare exact normalized
  `(subject, predicate, condition, modality)` against signed claims parsed from
  retrieved library sentences; opposite polarity is a conflict. Refusal cites
  candidate line + library document/page/quote and a `next` step; JSON includes
  `conflicts` and `library_comparison`. No LLM or fuzzy comparison.
- **Citation quality:** `page_sentences` joins wrapped lines and hyphenated
  lowercase breaks, splits complete sentences, avoids bibliography-like and
  lowercase OCR fragments; title/first-line query replaces whole-body query;
  `passages_for_many` syncs and loads the 158MB ledger once for all queries.
  Live Clifford preview now cites Hiley p1 and the 1984 book p8 complete
  sentences instead of unrelated books/OCR fragments.
- **Informative markdown write:** preview/write show `intent`, library
  citations, `claims: N parsed, M skipped`, internal-only contradictions,
  `library comparison: claims/compared/conflicts/unknown`, unified diff, and
  receipts; refusals include candidate/library spans and `next`; markdown
  optimize follow-up is skipped.
- **Goal honesty:** intent remains metadata; goal remains checked grammar with
  clearer rejection wording and schema note.
- **Prose write bank:** `crates/rheo-cli/tests/prose_write_bank.rs` runs
  supported/internal/library-conflict/unknown rows with a temp library and
  checks denominators, citations, diff, and no write on preview. Live cold
  Clifford preview ~6–8s per MCP call (ledger load/BM25 dominates; down from
  10–15s after batch/single-load).
- **Second Clifford subagent check:** valid paper preview/write succeeded with
  intent, citations, diff, denominators, and receipts; feedback noted skipped
  lines lacked a cause/text, denominators cryptic, and false
  `Clifford algebra is commutative.` was `unknown`. Fixes: skipped lines now
  show line/reason/text (up to 3, JSON rows), library notes explain zero
  comparisons, and a token-level subject/predicate negation fallback detects
  `non-commutative` / `not commutative` in a retrieved sentence when exact
  signed-claim parsing misses it. Live preview now refuses the false claim:
  `library comparison: 1 candidate claims, 1 compared, 1 conflicts, 0 unknown`
  citing `books/procress clifford algebra-hiley-paper.pdf p1`; citations skip
  long/hyphen/truncated and bibliography fragments. Global-library false claim
  is refused with `isError: true`; valid associative claim remains unknown (no
  matching retrieved sentence) rather than falsely refused.

## H1 change-anchored, applyable write hints

- **Anchored scan:** changed functions come from the heal receipt; optimize
  preview scans the file but only rewrites whose function changed are kept;
  duplicates from `census::duplicate_groups` are kept when a changed function
  is a member (partner functions are shown explicitly, untouched functions are
  never rewritten). Markdown/prose paths skip hints.
- **Structured candidates:** each hint has stable `id` (`h_<digest>`), `kind`
  (`rewrite|duplicate|finding|coverage`), `file`, `function`,
  `before_hash`/`after_hash`, `diff`, `covering_test`, and rewrite `apply`
  arguments (`change` with `target`, `write: true`, `expect_hashes`, `root`).
  `expect_hashes` is validated before any MCP write; mismatch returns
  `stale_hint` and writes nothing. `optimize FILE:FN` now builds `FN in FILE`
  (the rejected `fn ` prefix broke the apply target).
- **Families:** optimize rewrites, anchored duplicate groups, contract
  findings from typed `review check` (`contract: violated`), and Rust coverage
  findings from `covering_test` (no hot-path test names it). No optional
  verified preview; budget 3s, max 12 changed functions, max 16 hints, skip
  law-pack recorded losers, dedupe by id.
- **Falsifier/measurement:** `cargo test -p rheo-cli --test operations
  write_follow_up_is_change_anchored_and_apply_hashes_refuse_stale_hints`
  passes: old unchanged function has no rewrite hint, duplicate group includes
  old+new, rewrite apply has expect_hashes, stale tamper refuses before write,
  and successful apply rewrites only `new` (old keeps its loop). Existing
  operations/MCP/content tests pass; hints remain advisory and
  `follow_up.applied` is always false.

## Plan for natural codegen improvement

1. **Discoverability first (landed).** `rheo-help` + code-first instructions +
   hyphen aliases. Measure adoption with the existing `~/.cache/rheo/mcp-usage`
   log (tool, duration, error) on a codegen prompt bank.
2. **Code-action facade (landed).** Typed `review` over `ask`; no prompt-string
   guessing and schema validation on `path`/`mode`/`function`. Keep `ask` for
   compatibility and prose/library questions.
3. **Bootstrap-safe mutation and informative write (landed refusal + preview +
   intent/follow-up prototype).** The refusal names native writes for untracked
   scaffolding and `gate` for a working diff. `change` previews edit content by
   default (diff + planned red-before for a whole file; read-only gate check for
   a patch); `edit` applies immediately; success output reports test, backup,
   restore command, and plan receipt. Writes accept optional `intent` metadata
   (receipt/echo; missing = unset) and `suggest` (default true) appends a
   read-only optimize preview with diff + apply hint; subagent feedback above
   flags the optimizer proposal bug (`filter` closure type) and the misleading
   goal-unread line. A future named create/scaffold through `ChangePlan`
   (absent before-image, test oracle required) still needs a bounded plan.
4. **Test-aware review (open).** Keep `ask check` / `review check` as the
   labelled round-trip and contract verdict. If a distinct test result is
   useful, add a read-only `gate`/suite path that reports red/green and the
   failure span; do not make `check` imply it ran tests. For tiny crates the
   shell suite is faster than an MCP round trip (0.11s warm vs 24–35ms for
   read-only review, plus compile time).
5. **Larger naming decision.** Do not rename the existing `ask`/`edit` names in
   place (they are namespaced by clients as `rheo.ask` etc. and are in saved
   configs); keep aliases and make `rheo-help` canonical first. Revisit a
   `rheo-*` major surface only with a parity test for both old and new names.
6. **Acceleration target.** For a small crate, expect one `rheo-help` call,
   one `review` audit/explain, one `summarize`, and native `cargo test`; for a
   repository change, add `review check` + `optimize` preview + `edit` gated
   write. Record call latency and whether the tool changed the action; do not
   force Rheo into sub-0.2s compile loops where shell is faster.
