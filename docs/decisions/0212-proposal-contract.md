# 0212 — The proposal contract: LLMs propose; Rheo heals and admits

Status: accepted (vision). The goal/change comparison, the read-only heal
preview, the write/admit path, the goal↔complex check, the proposal ledger,
the key recomputation, the prose slice, and the ten-case table are landed; the
six-act demo and a second real repair are open.

## Context

An LLM is a strong proposer of explicate forms: a function body, a diff, a
paragraph. It is not a witness. A proposal arrives with two parts that are
rarely checked against each other:

- a **stated goal** — what the proposer says the change does;
- a **change** — the code or prose it actually wrote.

Validation is binary: a checker says yes or no. That is too weak. A real
proposal is often *almost* right: the return value is wrong for the stated
guard, the test is missing, the doc still states the old contract, the diff
also touches an unrelated file, or the goal matches the change but contradicts
the repository. Rejecting it throws away the useful draft; accepting it ships
a mismatch.

The engine already has the pieces: `Spec`/`Body` keys, contract proofs,
two-citation findings, red→green covering tests, frozen paths, and a repair
ledger. The missing contract is the one that binds a proposer's **goal** to its
**change**.

## Decision

**A model may propose; Rheo heals the proposal against its own stated goal and
the attested complex; the gate admits; the proof decides.**

```text
Proposal = (goal, change)
Heal(Proposal) -> Admitted | Healed(Proposal') | Refused(reason, next)
```

The **goal is the authority**. Rheo heals the change, never the goal. If the
goal is unreadable, ambiguous, or contradicts the complex, the answer is a
named refusal with a typed question — not a silently chosen intent.

Two comparisons, both required:

1. **Goal ↔ change.** The goal projects to a `Spec`; the change projects to a
   `Body`/`Spec`. The change is admitted only when it is the same operation as
   the goal: one `Spec`/`Body` key, the same laws, the same effects. A return
   of `0` for a goal that says `None` is a two-citation finding, not a pass.
2. **Goal ↔ complex.** A change can match its goal and still violate an
   attested contract, definition, interval, or frozen path. The goal is then
   refused with the contract's span and the goal's span; the proposer must
   revise the goal, not the repository.

## The healing taxonomy

A healing is a labelled edit with a witness, never an unrecorded rewrite.

- **Complete** — add the missing covering test, doc span, contract, or guard
  that the goal requires.
- **Align** — change the return, guard, effect, or subject so the change
  unfolds from the goal.
- **Narrow** — remove an unrelated file, hunk, or claim that the goal does not
  license.
- **Repair** — fix a contradiction with the complex, using the contract proof
  or the attested law.
- **Clarify** — an ambiguous goal returns a typed question; the proposer must
  state the missing term. Rheo does not choose it.
- **Refuse** — the goal is unreadable, outside the fragment, or contradicts the
  complex. The refusal names the missing link and one next step.

Each repair carries: the diagnosis (goal span, change span), the before/after
edit, the witness (a green covering test, a zero-diff re-read, a checked
contract), and the original proposal. The original is never lost; the healed
proposal is a new artifact with provenance.

## The boundary

Healing is not intent invention. A proposal outside the fragment is refused,
not "healed" by a guess. A goal that is a question, a hedge, or a contradiction
is a typed question, not a rewrite. A green test that does not name the change
is not a witness. A heal that edits a frozen path refuses by digest.

A goal that contradicts the complex is refused with both spans. Rheo may offer
a **counter-proposal** for the goal, labelled `Hypothetical`, with the
contradiction and a next step; it never silently substitutes the goal.

## First slice

**Landed 2026-12-11.** `receipt --assess FILE:FN --goal CLAIM` projects the
goal and the body, compares `Body::key`, and prints `proved`, a two-citation
`finding`, or a named refusal. `--heal` synthesizes the goal's body and derived
test, re-reads it to the goal key, and prints it read-only.

The witness is `tmpagent/left-right-heal`: a `dedup` whose doc says "first
occurrence" and whose body keeps the last. The covering test is red
(`[2, 1]` vs `[1, 2]`); the assess is a finding at `file:2` vs `file:3`; the
heal re-reads to `keeps the first occurrence...`; `rheo heal --write` applies
the healed function, runs the crate suite, and admits on green. A test that
expects the old behavior is red after the heal, so the source is restored and
the command exits nonzero.

The goal↔complex check is landed: a goal that contradicts the function's own
doc is `contradicted` with the goal and doc citations, and `heal` refuses
without writing. The witness is a doc `Returns 0 when x is empty; otherwise
x[0]` and a goal `returns None...`; the body matches the doc and is kept.

The proposal ledger is landed: `heal --write` records `heal/v1` with the
original and healed digests, the goal/body keys, the citations, the diagnosis,
the test, and the restore flag; `receipt --ledger` verifies the file digest,
recomputes the goal/body keys from the source, and prints `admitted` or
`restored`. A digest-valid receipt with a tampered key refuses.

The prose slice is landed: `receipt --assess FILE --prose --goal CLAIM` splits
the paragraph with the discourse reader, projects the goal and each sentence to
`Spec::key`, and prints `proved`, a two-citation `finding`, or a named refusal.
`--heal` uses the goal's own sentence and re-projects it. The witness is "The
cat is black." vs "the cat is white."; a matching dog sentence is proved; a
question refuses. The ten-case table is landed: dedup last-vs-first, group_by `% 2` vs `% 3`,
doc contradiction, prose cat-black vs cat-white, quantifier any-vs-all, first
vs last, empty default, prose no-claim, prose subject, and a non-operation
goal. Code cases heal and admit; contradictions and non-operations refuse;
the prose heal is the goal's own sentence. The six-act demo and a second real
repair are the next slices.

## Consequences

- The engine gains a `Proposal` object, a `heal` loop, and a proposal ledger;
  the six acts are unchanged, but heal gains its inverse: a proposer's draft.
- The LLM stays outside the answer path: it proposes explicate forms; Rheo
  keeps the implicate goal and checks the unfoldment.
- The benchmark scores **healed proposals**, not raw answers: how many
  proposals are admitted, how many are healed, how many refuse, and whether
  every admission has a witness.
- The claim becomes: *an LLM can write the draft; Rheo makes it lawful.*

## Falsifier

A heal that changes the goal; an admission with a surviving goal/change
mismatch; a proposal outside the fragment that is "healed" by a guess; a green
test that does not name the change; or a healed proposal that loses the
original or its citations.
