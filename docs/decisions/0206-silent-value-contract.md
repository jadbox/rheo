# 0206 — The silent class is the boolean-return boundary; value and effect laws are refused until a positive control

## Decision

**The 1,176 silent ledger rows are not a missing reader. They are the contract
fragment's boundary, measured.** The fragment judges a proposition about a
*boolean* return. Most functions return a value, and most docs state a job, not
a proposition. Two wider laws — a **value-contract** law and a
**description→effect** law — are named and refused **now**, each with the
falsifier that would admit it. No phrase table is added to buy coverage.

## Context

The contract report over `./crates` (`report_with_pack`, 2026-12-10) locates
public docs and reports them as proved, refused, or disengaged with a cause:

```
proofs 119 · refusals 10 · findings 0 · disengaged 1,198
  plain_description 1,179
  nonboolean_return    13
  prose_condition       6
```

The partition's 1,176 silent rows are the same mass: 1,066 contain **no return
word at all** ("Parse a feasibility or preference prompt", "Append answers to
the ledger … Returns the count"), 91 state a non-boolean return, 14 a
return-guard shape, and 4 have no doc. A doc is engaged only when it contains a
boolean return cue (`returns \`true\`|the value when/if`); a plain description
is correctly disengaged, not refused.

Every conversion to date (all-field, split-all, last-segment, digest, mixed
disjunction) widened the **boolean** atom table. Each is a distinct mechanism
with a writer/reader inverse. The silent mass offers no such atom: it offers
values and jobs.

## Candidate laws and their refusals

### Value contract

A doc states the returned value: `Returns the merged source.`,
`Returns the count.`, `Returns \`(rewritten, count)\`.` The body is a term
(`self.rewrite(...)`, `self.answers.len()`, `(out, count)`).

**Landed as a bounded law, 2026-12-10: `bound_value_proof`.** A doc that states
`returns the <prose>` proves when the pack declares `<prose> -> <symbol>` and the
body's tail is exactly the bound call. The two sides are independent: the
binding is domain data with a span, so the engine never guesses the noun.
Precision is explicit:

```
doc "Returns the canonical name." + body canonical_name(token)       proves
doc "Returns the canonical name and the token."                      refuses
body canonical_name(token).to_string() / canonical_name(token) + "!" refuses
without the pack / with a different symbol                           refuses
```

The *general* value contract (a doc noun with no declared binding) stays
refused: `Spec`/`CoreIR` carry effects and a boolean predicate, and matching
prose to a body expression would be a similarity guess (rule 2, rule 13). A
value equality also needs a term theory the fragment does not have
(function-free v0.1, rule 6).

**Reach:** the workspace declares **0 value bindings** (8 class bindings, no
production pack), so the ledger is unchanged: `part-66` = judged 61 ·
independent 20 · echo 43 · contradicted 0 · refused 12 · silent 1,177 ·
1,313 rows. The law is proven on a fixture; its prevalence is refused until a
real corpus declares a value binding with a covering test.

### Result condition (refused, with its shape denominator)

A `Result` body states its Ok condition as the negation of its guard exits. The
176 `result_reader_missing` docs (loop- and match-free, after the C7 loop
heal) split by body shape:

```
no_ok_tail           122
question_tail_ok      23   (?-propagation, then Ok(..))
question_and_guard    14
guard_err_tail_ok      8   (if C { return Err(..) } .. Ok(..))
tail_ok_only           5   (Ok(expr), no condition)
guard_err_no_ok        4
```

Refused for now. The clean guard-exit class is **8 of 176 (4.5%)**; the 37 `?`
rows need a second law (`expr.is_ok()`, not `is_some()`); 122 state no Ok tail.
The 8 would require widening the shared `body_return_predicate` Option branch
(the one carrying the measured `return None`/`Some(..)` semantics) and the
writer's single-atom sentence path, putting the 61 judged / 43 echo rows at risk
for 8 rows of reach.

**Falsifier:** a two-guard Result fixture (`if a { return Err(..) }
if b { return Err(..) } Ok(v)`) whose derived sentence wordifies and proves
(`Returns `Ok` when it is not the case that `a`; it is not the case that `b`.`),
with a `?` body and a one-guard body refusing. Until then the partition above is
the refusal, not a missing measurement.

### Description → effect

A doc states the job: `Parse a feasibility or preference prompt.`,
`Execute a routed simplify/condense or code-audit request.` The body's calls are
the effect (`resource_quantities`, `task_quantities`, `whatif_answer`).

Refused because mapping the doc's verb to the body is a per-word table until
the shared clause grammar carries the verb as an operation class. The
guide-composition control measures the ceiling: 1 law of 13 compositions on the
whitepaper (rule 190), 0 claim laws / 1 finding on the real guide (rule 189). A
code-doc version has **no positive control** at all, so it would be a guess.

**Falsifier:** one code doc whose leading verb is an operation class the reader
already names, and whose body's composed operations are exactly that class,
proved with two citations; plus a near-miss (same verb, different operations)
that refuses. Until then the drift reader (5 proven / 1 finding / 1,612
skipped) is the measured frontier, not a law.

## The empty-pair search (2026-12-10)

The value-contract falsifier was searched for in this workspace, not assumed
absent. Every `Binding` literal (prose -> symbol) was enumerated:

```
identifier   -> is_ident / is_identifier
pronoun      -> PRONOUNS / DETERMINERS
auxiliary    -> AUXILIARIES
interrogative-> INTERROGATIVES
determiner   -> DETERMINERS
preposition  -> PREPOSITIONS
wash my car  -> wash_car
```

All of them bind a **class** term to a boolean membership predicate (or, for
`wash my car`, an action symbol). None binds a value noun. No production pack
compiles a binding at all: every `bindings:` site is a test fixture
(`domain_pack.rs`, `contract.rs`, `contracts.rs`, `pack_symbols.rs`,
`inquiry.rs`). The pair the law needs — a doc whose *returned value* is a
declared binding and a body that returns that symbol — is therefore **empty**.

The refusal stands. The falsifier is reachable only with a user/product corpus
that declares a value binding, and the law lands then, with its near-miss.

## The fulfil lever is proof-gated and nearly empty (2026-12-10)

`derived_contract_cause` over the same **1,213 plain docs** (every located doc
with no return cue) measures what the writer can state:

```
not_option_bool_or_result 610   loop_body            202
result_reader_missing     176   match_body            73
value_is_not_a_condition   69   body_dump             58
no_readable_guard           3
writable (engaged + proved)  1   (docdrift::complete)
```

The writer now emits a sentence only when `check_in_file_with_pack` returns
`Satisfied`. Before that gate, 4 sentences passed the engagement filter; one did
not prove, and two were mis-derived garbage (`differential_reference`,
`contains_outside_fences`) because `body_return_predicate` read a loop's early
return as the function's condition. The loop/dispatch check now runs **before**
the condition read, which reclassifies **202 loop** and **73 match** bodies (and
removes the garbage at the source). Reach falls to **1 of 1,213 (0.08%)**.

That is the honest "fulfil a missing doc" capability: sound, cited, and small,
because a doc contract needs a boolean condition, and the tree mostly returns
values. The value/effect laws remain the lever; the writer is not.

## Consequences

- The silent count is stable and honest. It is reported beside its causes, not
  hidden in a score.
- Per-row atoms continue only on the boolean-return frontier. A conversion that
  merely renames a call (`is_code_request` → "is a code request") is not
  admitted: it adds no distinction.
- The next lever is a value or effect theory with a positive control, not
  another phrase list. The author of such a law must land it with a refusal, a
  mutant kill, and a measured partition delta, as every other atom did.
