# 0023 — Parser-refusal coverage

**Status:** Accepted (R0 refusal gate, 2026-11-21).
**Context:** R0 required every invalid clause to be rejected with a diagnostic.
The parser had many `ParseError` sites but no single test proved each path was
exercised.

## Rule

`tests/parse_refusals.rs` holds one case per refusal path. Each case names the
path, gives the source, and asserts both the physical line and a message
substring. The cases cover:

- unknown directives;
- malformed `fact`, `valid`, `alias`, `rule`, `pred`, and query clauses;
- missing `@src`, malformed spans, missing `..`, inverted intervals;
- empty atoms, predicates, arguments, identifiers, and quoted constants;
- invalid identifiers, escapes, and unterminated quotes or spans;
- non-ground facts, assumptions, valids, and queries;
- missing positive body literals, unsafe negation, unbound head variables;
- undeclared predicates and sorts, arity mismatches;
- constant, variable, and alias sort conflicts.

A second test is a tripwire: it counts `ParseError::new(` sites in
`src/syntax.rs` and asserts the expected site count, case count, and unique case
names. Adding an error site without a case fails the gate.

## Evidence

```text
$ cargo test --test parse_refusals -- --nocapture
parse refusals: 51 cases
test result: ok. 2 passed
```

```text
$ cargo test
passed: 139 failed: 0   (64 unit + 75 integration)
```

Coverage cross-check: **47** `ParseError::new(` sites, **45** distinct message
templates, **0** templates without a matching case message.

## Boundary

- The gate covers parser and schema refusals returning `ParseError`. Evaluation
  refusals such as a negative cycle return `Err(String)` and are covered by
  `tests/negation.rs`, not this gate.
- Some sites share one message template; 57 cases cover 53 sites because a
  message can arise from more than one clause context.
- Passing does not prove the message is maximally helpful, only that the clause
  is refused with a line and a diagnostic.

## Falsifiers

- A new `ParseError::new(` site without a case; the count tripwire fails.
- A duplicate case name.
- An invalid clause silently accepted.
- A refusal with line 0 or the wrong physical line.
- A refusal whose message does not name the fault.

## Follow-up (2026-11-21)

Explicit closure (`0027`) adds six refusal paths: malformed, non-numeric,
undeclared, wrong-arity, and duplicate closure declarations, plus a negative
rule body without closure. Coverage is now **57 cases / 53 sites / 51
templates**.

## Consequences

- R0's last open item is met; the R0 ladder row is done.
- Remaining open work was the parked Dzogchen corpus and R3.2b; `0024` meets
  R3.2b for monotone assumptions.
