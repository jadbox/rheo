# 2026-11-27 — Is the original test the update oracle, and may the template set grow?

Method: [`docs/brainstorming.md`](../brainstorming.md). Voices are
reconstructions, not quotations.

## Question

Should an `update function …` be accepted when the original test passes, and
should each new dynamic web request add another declared template?

## Evidence

- `update_request(text, source)` → new function + byte range; the prose
  parameter is bound to the declared signature (`xs` → `values`); unit tests
  pass (`an_update_binds_the_prose_parameter_and_returns_a_range`, refusal
  tests).
- The original test encodes the **old** behavior. A request such as “return the
  product” changes behavior; the old test (sum) must fail.
- Production round trip: `exact=0`, `restated=48`, `wrong=0`; the old test is
  the only executable oracle the engine has for a body it did not write.
- Templates: static, counter (`[[label]]` + form), render counter
  (`Page rendered N times`). Generated projects pass `cargo test` 2/2 each.
  The render counter was added because the static template answered
  `hello cats … number of times rendered` **wrongly**.
- Decision 0142: typed callee contracts; the compiler is the missing semantic
  oracle (36 round-trip rows are `unchecked`).

## Constraints

- No LLM in the answer path; the engine does no file I/O and runs no process.
- One law; templates are not intelligence and are never counted as `exact`.
- A wrong artifact is worse than a refusal.
- Every accepted move has a measured gate and a falsifier.

## Voices

### Carmack

Ship the update verb in **refactor** mode now: splice the range, run the old
test, revert on failure. It is the smallest thing that can be measured, and the
old test is the contract for “same behavior, better body”. Freeze the templates
at the three that exist; each has a live test, and every new dynamic prompt is a
new surface with no principle. Next is the compiler oracle, because it is the
only way to check a body the evaluator cannot run. Cost: a behavior-change
request is refused until then; that is cheaper than a wrong edit.

### Hiley

The two cases are different roles, not two settings of one dial. A **refactor**
projects the same contract onto a new body: the old test is the invariant. A
**change** projects a *new* contract; the old test is then evidence about the
old whole, and using it as the oracle either rejects the request or silently
drops the old guarantee. A change must carry a new test derived from the new
mechanism. The templates are a bounded product surface, not a projection of the
law: selecting a template is not deriving code, and the set must not grow
whenever a prompt is inconvenient. The whole is the spec↔code law; a template
is an atom bolted to its side.

### Data

A passing old test is evidence about the old behavior, not proof of the new
one. Reporting “updated” when the old test passes but the new behavior is
unverified is a plausible completion, not an answer. For a change, either cite a
new test derived from the new spec **and** a compiler check, or refuse and say
what is missing. For a refactor, the old test plus the range splice is
checkable; if the test does not exercise the function, say so. The honest output
is an explicit refusal until the oracle exists.

## Dialectic

Agreement: refactor mode with the old test; freeze the template set; the
compiler oracle is next; a behavior change is not admitted on the old test.

Disagreement: whether a new test alone admits a change before the compiler
oracle. Carmack would accept it if it runs; Hiley would accept the test as the
new contract; Data requires an independent check. The missing evidence is a
compiler-verified change with a new test.

## Critique

Both the refactor and the change assume the test suite **exercises** the
function. A passing test is necessary, not sufficient. The update also mutates
by byte range; a mis-resolved span is a syntactic risk the test may not catch.
The missing measurement is coverage: does the original test call this function
on inputs that distinguish the old and new bodies?

## Decision

Accept:

1. **Refactor mode only.** The original test is the oracle; failure reverts and
   refuses.
2. **Change mode refuses by name** until the compiler oracle exists: “a
   behavior change needs a new test and the compiler oracle”.
3. **Freeze the template set** at static / counter / render counter. A new
   template requires an explicit request and a generated live test; no template
   without a test.
4. **Next priority is the compiler oracle**, then service/LSP wiring of the
   update verb.

## Tasks

- [x] Update verb (refactor mode), parameter binding, byte range, refusal tests.
- [x] Render-counter template for the `number of times rendered` prompt; live
      2/2.
- [x] Freeze the template set.
- [ ] Compiler oracle (LSP / `cargo check`) for derived bodies and changes.
- [ ] Service/LSP wiring: splice the range, run the original test, revert on
      failure.
- [ ] Change mode after the oracle, with a new test derived from the new spec.

## Falsifier

- A change request whose new test and compiler check both pass while the old
  test fails ⇒ change mode is admitted.
- A refactor whose old test passes but whose body differs on an uncovered input
  ⇒ the refactor oracle is insufficient; coverage must be measured, not assumed.

## Sources

- `crates/rheo-reason/src/spec.rs` (`update_request`, tests).
- `crates/rheo-build/src/lib.rs` (static/counter/render-counter templates).
- `docs/decisions/0142-typed-callee-contracts.md`.
- Gate: 1,130 tests passed, clippy 0 (2026-11-27).
