# Tasks — live plan (2026-11-24, session 2)

**Archived ledger:** [`docs/archive/tasks-2026-11-24-query-scope.md`](./docs/archive/tasks-2026-11-24-query-scope.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0125-typed-construction.md`](./docs/decisions/0125-typed-construction.md),
[`docs/decisions/0126-construction-source-scope.md`](./docs/decisions/0126-construction-source-scope.md),
[`docs/decisions/0127-query-scope.md`](./docs/decisions/0127-query-scope.md),
[`docs/decisions/0128-scope-certificate.md`](./docs/decisions/0128-scope-certificate.md).

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state.** The prior plan is archived. Construction is frozen at `0126`;
query scope, the branch bridge, the Bohm gold (21/21 exact), and the scope
certificate are complete. **134 workspace suites**, strict gate, clippy clean.
This session starts with document-level logical consistency (explicit pairs,
`0129`), then its temporal/contrast extension (A2), then coding-development
robustness (B).

## A. Document logical consistency

**Question:** can a user ask “What logical inconsistencies are in this?”, “Is
this document logical?”, or “Is this doc illogical?” and get a cited answer?

**Law:**

1. A logical answer is about the **attested claims**, not the prose. No model,
   no summary, no “sounds logical”.
2. An inconsistency is an **explicit positive/negative pair** with the same
   normalized subject, verb, and object: `X is Y` vs `X is not Y`, or
   `X <verb> Y` vs `X did not <verb> Y`.
3. State change is not contradiction. A later `X died` does not contradict an
   earlier `X is alive`; intervals and pages are separate.
4. No formalizable claims means `Unknown`, not “logical”. The answer names the
   checked claim count.
5. The answer cites both pages and quotes. A `no` lists every pair; a `yes`
   names the checked count and the caveat that silence is not a proof of
   global consistency.

- [x] Test the three phrasings against the current reader: all three were
      `Unknown` (authorship refusal or “no attested doc event”).
- [x] Add a document-consistency shape and a typed `Consistency` verdict.
- [x] Detect copula negation (`X is not Y`) and relation negation
      (`X did not <verb> Y`) against their positive counterparts.
- [x] Cite both sides; return `Unknown` when there are no claims.
- [x] Gold: a contradictory document (1 pair), a consistent document (2
      checked), a no-claims document (`Unknown`); CLI tests for all three
      phrasings.
- [x] Document the boundary: “no explicit contradiction” is not a theorem
      (`0129`).

**Gate:** the contradictory document returns `no` with both spans; the
consistent document returns `yes` with a checked count; the no-claims document
returns `Unknown`; no false `no`; every row has a page and quote.

**Falsifier:** a state change is reported as a contradiction; a single attested
claim is called inconsistent; a no-claims document is called logical; an
inconsistency has no cited pair.

## A2. Temporal consistency and narrative contrast

The first slice handles explicit positive/negative pairs. A document can also be
temporally inconsistent: `Mary died in 1995` then `Mary married in 1999`. That is
not a positive/negative pair, and it must not be a hard-coded death branch.

**Law:**

1. Temporal rules are **data**, not `if verb == "die"`. A `TemporalProfile`
   declares, for an event lemma and role, the states it starts, ends, and
   requires. `die` ends `alive`; `marry` starts `married` and requires `single`;
   `divorce` ends `married` and starts `single`; `graduate` requires `alive`.
   The table is a const, extensible in code; a document-supplied profile is not
   in this slice.
2. Times are **explicit years** (1900–2099). Claims without a year are not
   ordered; no page-order guess.
3. A temporal conflict is an event whose required state was ended earlier, or a
   state started after it was ended with no restart. The conflict cites both
   events and the rule basis.
4. A temporal conflict is **inferred under the declared profile**, so it is
   labelled `Inferred`, never `Observed`. If no rule covers the events, no hard
   conflict is claimed; the answer says the timeline is not checked.
5. Narrative contrast is **not** inconsistency: same subject, different object,
   and a contrast marker (`but`, `however`, `yet`, `instead`). The note is
   labelled “narrative contrast, not a contradiction”; it never turns `logical`
   into `no`.
6. The hard count is explicit pairs plus temporal conflicts; contrasts are
   notes only.

- [x] `TemporalProfile` data table and rule lookup; no per-event branch.
- [x] Extract explicit years and dated events; apply starts/ends/requires.
- [x] `TemporalConflict` with generic fields (event, state, rule, earlier,
      later) in the `Consistency` verdict; display separates hard pairs,
      temporal conflicts, and contrasts.
- [x] Contrast note: same subject, different object, contrast marker; not hard.
- [x] Gold: `Mary died 1995` / `Mary married 1999`; `Mary married 1995` /
      `Mary married 1999`; a no-rule event pair; the Betty contrast; CLI.
- [x] Document the inference label and the profile basis.

**Gate:** the death/marriage and double-marriage documents return `no` with the
rule basis and both events; a no-rule pair is not a hard `no`; the Betty contrast
is a note, not an inconsistency; no yearless claim is ordered.

**Measured:** `rheo-read/tests/consistency.rs` 8 tests and
`rheo-cli/tests/consistency.rs` 2 tests pass. Death→marriage and
marriage→marriage return `no: 1 inconsistency` with `inferred: declared
temporal profile`, both quotes, the ended state, and the required state. The
no-rule pair and the Betty contrast return `yes`; Betty adds one narrative
contrast note and no hard count.

**Falsifier:** a hard-coded death branch; a page-order guess; a contrast counted
as `no`; a temporal conflict without the rule basis; a no-rule pair called
illogical.

## B. Coding-development robustness

**Question:** does the coding path survive a real, end-to-end task: a Rust HTML
web server with endpoints under `tmpagent/rust`?

**Law:** the agent plans, the LSP edits, the build verifies. The book in the
global library is the source; the code is constructed, not observed.

- [ ] Use the Rust/HTML book in the global library to answer the how-to
      question; record the cited pages/quotes.
- [ ] Create `tmpagent/rust` as a dependency-free Rust HTTP server (`std::net`),
      with `/`, `/health`, and `/echo` endpoints returning HTML/JSON.
- [ ] Run `cargo check`, start the server on loopback, and `curl` every
      endpoint; assert status, content type, and body.
- [ ] Exercise the agent/build/LSP path on the project: create/edit a function,
      format, and verify. Record any failure and fix it.
- [ ] Add a regression test for every failure found; keep the server runnable.
- [ ] Document the limits: loopback only, no dependencies, no TLS.

**Gate:** `cargo check` is clean; every endpoint returns the expected status and
body; a second run is idempotent; the agent/LSP path leaves the project
compiling.

**Falsifier:** the server works only by hand; an endpoint returns the wrong
content type; the agent edit leaves the project broken; a test depends on a
network package.

## Order

A is complete. A2 is the temporal/contrast extension: a data-driven temporal
profile, not a death branch. Then B: the coding exercise uses the reader for
how-to evidence and exercises the agent, build, and LSP on a real project.

## Guardrails

- No model in the default path; no summary, no “sounds logical”.
- Every answer keeps rows, spans, and the proof obligation.
- Unknown abstains: no claims, partial coverage, and ambiguity are `Unknown`.
- The web server is local, loopback-only, dependency-free, and git-ignored under
  `tmpagent/`.

## Definition of done

A user asks a document-level consistency question and gets a cited `yes`, `no`,
or `Unknown`; and `tmpagent/rust` serves a working HTML/JSON endpoint set that
`cargo check` and a curl test accept.
