# Tasks — agent phase (2026-11-21)

**Archived ledger:** [`docs/archive/tasks-2026-11-21-pre-agent.md`](./docs/archive/tasks-2026-11-21-pre-agent.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md) §16, “The agent system”.

**Goal.** Build `rheo-agent`: a proof-carrying harness that turns a user request
into a cited plan, executes it in a sandbox, observes the effects, validates the
plan, and folds successful traces into new action laws.

**Thesis.**

```text
law → plan → execution → observation → fold → better law
```

The agent is not the intelligence. It is the hand that tests the law. The model
may propose; the gate and the proof decide.

## Baseline

- **202 tests** (66 unit + 136 integration), fmt/clippy/test green.
- `rheo-reason`: exact closure, proof DAG, `.rheom`, branches, intervals,
  scopes, fold view, decision-table optimizer.
- `rheo-llm`: exact translator, admission, cited realizer, CLI.
- No action/effect/plan layer yet. No `rheo-agent` crate. No execution.
- The project-setup query is the first consumer:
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

## Phase A — action/effect/planner core (active)

**Deliverables**

- [ ] `src/plan.rs`: `Action`, `Recipe`, `Step`, `Plan`, `Precondition`,
      `Effect`, `Artifact`, `PlanError`.
- [ ] Bounded planner: order steps by `before`, `requires`, `creates`, `deletes`.
- [ ] Plan proof: every precondition is met by an earlier effect, every effect
      is declared, every step cites a span.
- [ ] Validation: compare predicted effects with observed effects.
- [ ] `tests/gold/project-setup.rhl`: 6 recipes, 10 queries.
- [ ] `tests/project_setup.rs`: the hello-world plan and a refusal.

**Recipes**

- `cargo new` creates a directory, `Cargo.toml`, `src/main.rs`;
- `cargo init` requires an existing empty directory;
- `cd` requires the directory;
- `cargo run` requires the manifest;
- `mkdir` creates a directory;
- `cargo build` produces a target artifact.

**Gate**

The plan creates the expected files in a temp directory; the order is lawful;
missing `cargo` refuses; an occupied target path refuses `cargo new`; every step
has a citation; 0 contradictions.

**Falsifier**

The plan fails in the temp directory; a step is invented; a precondition is
skipped; a recipe has no source span.

## Phase B — `rheo-agent` harness

**Deliverable:** a workspace member `rheo-agent` with a path dependency on
`rheo-reason`. No engine code in the harness.

- [ ] Add the workspace member and a thin library.
- [ ] CLI: `rheo-agent plan`, `validate`, `explain`.
- [ ] Sandbox: temp directory, allowlisted tools, timeout, no network by default.
- [ ] Confirmation gate before filesystem-changing plans.
- [ ] Observation: files, directories, stdout, exit status.
- [ ] A trace format: action, before, after, stdout, exit, source.

**Gate**

The harness plans and validates the hello-world project; no execution without
confirmation; a failed command yields `Plan invalid`, not a retry loop; the
trace contains no secrets.

**Falsifier**

The harness needs a second planner; execution escapes the sandbox; a plan is
reported valid without observed effects.

## Phase C — communication boundary

- [ ] Task lexicon for a small set of user phrasings:
      “make/create/init a Rust project”, “hello world”, project name.
- [ ] `PlanRequest` with slots; missing slot → clarify; unknown phrase → refuse.
- [ ] Plan renderer: each step, precondition, effect, and citation.
- [ ] Realizer reuse for direct answers; no free-form generation.
- [ ] Optional model phrasing only after the plan is fixed; reject a sentence
      that adds a step or claim.
- [ ] CLI dialogue state machine:
      `Clarify → ProposePlan → Confirm → Execute → Validate → Explain`.

**Gate**

10/10 known phrasings produce the same typed request; unknown phrasing refuses
with the missing term; every rendered step is cited; a model paraphrase cannot
add a step; `Unknown` produces no sentence.

**Falsifier**

A raw user sentence is executed; a missing slot is guessed; a plan is rendered
without citations.

## Phase D — trace folding and law admission

- [ ] Record successful traces with before/after state and effects.
- [ ] Anti-unify traces into a candidate action schema.
- [ ] Gate: source attestation or repeatable experiment; held-out prediction;
      no contradiction; every admitted instance has a span.
- [ ] Keep rejected candidates as hypotheses with the failing trace.
- [ ] Fold the admitted action schema; show one law and its instances.

**Gate**

Three `cargo new` traces yield `creates(cargo_new(P), dir(P))`; the candidate
predicts 5/5 held-out project-setup traces; a single-trace candidate refuses; no
law is admitted from correlation alone.

**Falsifier**

The candidate does not predict held-out traces; a law is admitted from one
trace; a law contradicts a source; the fold does not compress.

## Phase E — second task and bridge

- [ ] Add a second project task: Python `venv` or `git init`.
- [ ] Reuse the same `creates`/`requires`/`before` schema; add no per-task
      predicates without a decision.
- [ ] Measure whether one action law covers both tools.
- [ ] Bridge test: one plan that needs Rust + bash, with 0 cross-domain false
      derivations.

**Gate**

The second task produces a valid plan with the same schema; the fold compresses
across tools; missing tools refuse; a cross-tool plan is cited.

**Falsifier**

The second task needs a new predicate per command; the fold does not compress;
the bridge creates a false derivation.

## Phase F — conditional

- [ ] Folded `.rheom` section — only if a real explanation needs it.
- [ ] Model-proposed recipes — only after Phase D’s held-out gate.
- [ ] Broader books — only if a book adds instances to an existing fold or a
      new law that predicts held-out tasks.

## Definition of done

A user can ask for a hello-world Rust project; the agent clarifies the name if
needed, shows a cited plan and predicted effects, asks for confirmation, executes
in a sandbox, observes the files, validates the plan, and reports success or a
specific failure. A successful trace can be folded into a general action law
that predicts held-out tasks.

## Do not

- Build a general autonomous agent.
- Let a model write or execute a command without a proof.
- Add a second planner or ontology.
- Claim “valid” without observed effects.
- Learn from a single trace or from correlation alone.
- Put execution in `rheo-reason`.
- Commit sandbox traces containing secrets.
