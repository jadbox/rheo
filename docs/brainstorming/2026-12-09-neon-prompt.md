# 2026-12-09 — Neon prompt: is term binding the bottleneck, or the doc form?

Repo: `~/github/jadbox/implicate_order/rheo-llm`. Attach:
`docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`,
`docs/brainstorming/intelligence-12-9-2026.md`.

## Measured state (all on `crates/`, production only, this machine)

- Understand faculty (judge a doc claim against an operation's meaning): **unbuilt**.
- Caller-guarantee composition (`requires(f) = own_guards(f) ∧ guarantees(g at f)`):
  **0 production caller guarantees** on 325 files (only test fixtures). Exact
  guard-to-guard implication law exists.
- Doc-side, a hand-labelled sample of the first 20 `extract_scoped_no_law`
  citations: **predicate 11 · rule 3 · purpose 5 · cite 1**. The 11 state
  conditions the body computes.
- Binding those 11 to their bodies with a lemma tier and a 50% bag-of-words
  rule: **3 of 11 bind**, one solid (`accepted` — "every obligation is proved
  and the after profile dominates" vs `after.dominates(before) && obligations.all(Proved)`).
- Of the whole scoped class, **8 of 59 docs carry a backticked identifier that
  appears in the body**; the identifiers name **parameters**, not predicates.
- The one doc-side judgment proven on real code is the **contract locator on
  code-shaped guards** (Clifford: 5 proven, 7 pairs, 8 refusals).
- Cost-directed search just landed: the census masked each file once per
  function; fixed, `report ./crates` 91.4s -> 78.2s (-14.5%).

## Constraints

One complex, one ledger; observed never upgrades; unknown abstains with a
named cause and a typed next step; no LLM in the answer path; no abstraction
without a consumer or a falsifier; every gate measured with its denominator.

## Questions (two)

1. **Which is the real bottleneck: term binding, or the doc's form?** The docs
   state purposes and values in domain vocabulary (`member`, `re-derived`,
   `refused`) while the bodies use identifiers (`table`, `covered`,
   `refusals`). Is a declared/induced term pack the lawful bridge, or is the
   finding really that *purpose-shaped docs are not predicates at all* and the
   corpus must be filtered to docs that state conditions? **Name the
   measurement that would distinguish these two explanations**, and say which
   one you would bet on with the numbers above.
2. **Rank the next capability** toward a system that turns prose into checked
   code and code into its contract, with a reason each: (a) composed operation
   meaning (L2), (b) active inquiry / choosing the next experiment, (c)
   cost-directed optimization, (d) a corpus whose docs speak the body's own
   language. Say what each would buy that the others would not, and which one
   you would do first with the numbers above.

Advisory only; every claim will be checked against a local gate before it is
called evidence.
