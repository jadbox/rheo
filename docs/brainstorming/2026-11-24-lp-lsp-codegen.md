# LP + LSP for code generation

**Status:** brainstorming. The useful combination is not “LP solves code.” It is:

> **LSP is the hard structural oracle. LP is the soft choice oracle.**

LSP answers *what compiles and what is connected*. LP answers *which verified
choice is best under budgets*. LP must never overrule a type, borrow, or
visibility error.

## Pipeline

```text
request
  -> LSP/source graph: symbols, types, refs, imports, diagnostics, tests
  -> candidate fragments (book listings, existing functions, templates)
  -> assemble + LSP type-check each candidate
  -> verified candidate pool           (hard filter: no errors)
  -> LP/ILP: choose under budgets      (soft: lines, deps, time, risk, coverage)
  -> certificate: graph hash, candidate ids, budgets, dual/slack
  -> plan + explanation
```

A candidate with a hard error is **excluded**, not penalized by a score.

## Four concrete uses

1. **Composition under budgets.** The server base, handler variants, templates,
   and imports form a candidate pool. LSP verifies each assembly. LP picks the
   set that fits line/dependency/latency budgets and maximizes attested content
   and test coverage. The dual says which budget binds.

2. **Repair planning.** A rename or signature change produces an LSP reference
   set. ILP chooses the repair set — rename, wrapper, overload, deprecate —
   minimizing weighted edit count, public-API breaks, and call-site churn, with
   all references covered. Hard type errors are excluded.

3. **Test and review budgets.** LSP maps changed symbols to covering tests and to
   risky call sites. LP selects the tests/reviewers that cover the changed
   symbols under a time budget; the dual is the marginal minute.

4. **Incremental fragment scheduling.** Book patches have precedence: imports
   before use, base before patch, dependency before dependent. LSP supplies the
   symbol edges; LP solves the precedence-constrained order that minimizes
   recompiles and conflicts.

## Why this is robust

- **Two-tier truth.** LSP is exact structure; LP is preference over verified
  candidates. A float score never upgrades a compile error.
- **Verified pool.** Only type-checked assemblies enter the LP.
- **Certificate.** Source hashes, symbol-graph hash, diagnostics, candidate ids,
  budgets, duals/Farkas. `check` replays the selection without re-running the
  search.
- **Intervals, not points.** Costs and coverage are ranges; robust LP asks
  whether the plan holds for every value, or names the interval that breaks it.
- **Deterministic.** Stable candidate order, exact rational costs, fixed pivot
  and tie-breaking; the same inputs yield the same certificate hash.
- **Refusal.** No type-correct candidate → refuse. LP infeasible → name the
  conflicting budgets. No hidden model in the answer.

## First slice

- Use the existing Rust book + rust-analyzer.
- Candidate pool: the server assemblies already verified by `merge_patch` and
  `bind_symbol`.
- LP: choose between line-count and dependency budgets, maximizing attested
  content; one dual and one infeasible case.
- Certificate: graph hash + candidate ids + budget slack; tamper test.

**Falsifier:** LP selects a candidate with a type error; a dual has no budget;
a plan lacks a certificate; a cost has no source or measurement.

## Do not

- Encode types as linear constraints; they are not linear.
- Score unverified code and hope the best score compiles.
- Let an estimated latency or coverage override an LSP diagnostic.
- Use an LLM judge as a coefficient.
