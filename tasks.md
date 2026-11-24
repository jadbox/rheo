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

## A2. General state consistency (temporal + status + contrast)

The first slice handles explicit positive/negative pairs. A document can also be
inconsistent in its states and events: `Mary died in 1995` then `Mary married in
1999`, or `Bob never had a job` then `Bob worked at the coal mine`. These are one
law, not a hard-coded death branch.

**Law:**

1. A claim is a **state attribution**: a subject is (or is not) in a state, where
   a state is an adjective lemma. `X is A` and `X <verb>` both reduce to it.
2. A predicate projects to its **result state** through the state lexicon
   (`state.rs`): participle-as-adjective (`married`), suppletive (`die → dead`,
   `work → employed`), phrasal (`have a job → employed`). The engine never
   branches on an event kind.
3. The **pre-state** is the result's WordNet antonym (`married → single`,
   `dead → alive`). Every event ends its pre-state and requires it; every
   assertion presupposes one existence state, `alive`.
4. **Contradiction is one law:** a subject required to be in a state a prior
   event ended (no restart), or asserted in a state and its negation. Times are
   explicit years (1900–2099); a yearless claim is not ordered. Conflicts are
   `inferred`, never `Observed`, and cite both claims, both years, and the state.
5. Narrative contrast is **not** inconsistency: same subject, different state,
   contrast marker. It never turns `logical` into `no`.

- [x] State lexicon in `state.rs` (phrasal/suppletive/participle); no per-event
      branch.
- [x] WordNet antonymy (`!`) loads into `WordNet::antonym_of`; pre-state and
      existence derive from it.
- [x] State algebra in `query/consistency.rs`: polarity pairs, requirement
      conflicts, restart, terminal `dead`, contrast notes.
- [x] `TemporalConflict` in the `Consistency` verdict; display separates pairs,
      temporal conflicts, and contrasts; `inferred: declared state profile`.
- [x] Gold: death/marriage; double marriage; no-rule pair; Betty contrast; Bob
      status; CLI.
- [x] Document the state model, inference label, and boundaries (0129).

**Gate:** death/marriage, double-marriage, and Bob status return `no` with the
state basis and both claims; a no-rule pair is not a hard `no`; the Betty contrast
is a note, not an inconsistency; no yearless claim is ordered.

**Measured:** `rheo-read/tests/consistency.rs` 9 tests and
`rheo-cli/tests/consistency.rs` 3 tests pass; 136 suites, strict gate, clippy
clean. Death→marriage (`ends alive … requires alive`), marriage→marriage (`ends
single … requires single`), and Bob (`employed` pair) return `no: 1
inconsistency`, both quotes cited. The no-rule pair and Betty contrast return
`yes`; Betty adds one narrative-contrast note.

**Falsifier:** a hard-coded death branch; a page-order guess; a contrast counted
as `no`; a temporal conflict without the rule basis; a no-rule pair called
illogical.

## B. Coding-development robustness

**Question:** does the coding path survive a real, end-to-end task: a Rust HTML
web server with endpoints under `tmpagent/rust`?

**Law:** the agent plans, the LSP edits, the build verifies. The book in the
global library is the source; the code is constructed, not observed.

- [x] Use the Rust book in the global library: `rust_book.pdf.txt` p595 “Web
      Server … listen for TCP connections … parse HTTP requests … create a
      proper HTTP response”; p597 “The standard library offers a `std::net`
      module … listen at the local address 127.0.0.1:7878 for incoming TCP
      streams.”
- [x] Create `tmpagent/rust` as a dependency-free Rust HTTP server (`std::net`),
      with `/`, `/health`, `/list`, and `/echo?message=` endpoints returning
      HTML/JSON.
- [x] `cargo check` clean; `test.sh` starts it on loopback `:18080` and `curl`s
      every endpoint, asserting status, body, and content type; prints
      `web server: ok`.
- [x] Exercise the agent/build/LSP path: the build plugin once overwrote
      `src/main.rs` with a single constructed function, destroying the entry
      point. Fix: a `Rust::Function` is a fragment, so writing it over an
      existing non-empty file now refuses. The LSP `create` parser also accepts
      `named`/`called` names.
- [x] Regression test for the overwrite: `a_rust_function_refuses_to_overwrite_an_existing_file`
      asserts the refusal and that `main.rs` is unchanged.
- [x] Document limits: loopback only, no dependencies, no TLS, no thread pool.

**Gate:** `cargo check` is clean; every endpoint returns the expected status and
body (`web server: ok`); a second run is idempotent; the agent/LSP path leaves the
project compiling.

**Measured:** `test.sh` → `web server: ok`; `cargo test -p rheo-cli --test build`
5 tests pass including the overwrite guard; the full workspace stays green.

**Falsifier:** the server works only by hand; an endpoint returns the wrong
content type; the agent edit leaves the project broken; a test depends on a
network package.

## Order

A is complete (explicit pairs, `0129`). A2 generalised it to a state-consistency
engine (temporal, status, contrast) without a per-event branch. B is complete:
the coding exercise is a dependency-free Rust web server, with the one real
failure — a constructed function overwriting `main.rs` — guarded and regression
tested.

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
