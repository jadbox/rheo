# 0027 — Explicit closure for negation-as-failure

**Status:** Accepted (semantic gate, 2026-11-21).
**Context:** Stratified NAF treated a missing lower-stratum atom as false, while
a strong negative fact (`!p(...)`) is explicit negative evidence. The two share
a sign but not an epistemic act. An open corpus must not infer from silence.

## Rule

A rule-body negative literal requires an explicit closure declaration:

```prolog
closed blocked/1.
rule allowed(?x) :- user(?x), !blocked(?x).
```

- `closed predicate/arity.` is a schema declaration. The predicate must be
  declared, the arity must match, and duplicates are refused.
- A negative literal in a **rule body** whose predicate/arity is not closed is
  refused at the rule line. There is no implicit closed-world default.
- A strong negative **fact** (`!p(...)`) is explicit evidence and does not
  require closure.
- A negative **query** (`query !p(a)`) asks for explicit negative evidence; it
  is not NAF and does not require closure.
- `.rheom` format carries the closure set (`closures N`, `closed p/n`); it is v3
  after the hypothesis labels in `0029`.
  The certificate checker refuses a negative rule whose predicate is not in the
  set.

## Evidence

```text
$ cargo test --test closure
test closed_naf_is_inferred_and_open_absence_is_unknown ... ok
test naf_without_closed_is_refused_at_the_rule_line ... ok
test strong_negative_facts_do_not_require_closure ... ok
test certificate_requires_the_closure_declaration ... ok
```

The refusal fixture reports the rule line:

```text
line 7: negative literal `!blocked/1` requires `closed blocked/1.`
```

The `.rheom` mutation test removes the `closed blocked/1` line and its count;
the snapshot parses but `verify_certificate` refuses the negative rule.

Parser refusal coverage grows to **57 cases over 53 `ParseError` sites**,
including malformed, undeclared, wrong-arity, and duplicate closure
declarations.

## Boundary

- Closure is static source schema, not a runtime toggle. There is no
  `open`/`close` command in v0.1.
- NAF remains stratified and global to completed lower strata; closure makes
  the closed-world assumption explicit, not interval-local.
- Existing NAF fixtures and `examples/strata.rhl` declare closure. The R0 gold
  corpus answers are unchanged.
- The translator must declare closure when it emits a negative rule; a refusal
  is better than a silent open-world negation.

## Falsifiers

- A NAF rule on an unclosed predicate parses or evaluates.
- A strong negative fact is refused for lack of closure.
- A closure declaration names an undeclared predicate or the wrong arity.
- A `.rheom` negative rule verifies without its closure declaration.
- A diagnostic reports the wrong source line.

## Consequences

- The first proposed semantic gate in
  `docs/brainstorming/2026-11-21-logic-llm-review.md` is met.
- Absence is now an explicit schema decision, not an accidental default.
- Canonical proof roots followed in `0028`; hypothesis versus prediction in
  `0029`; translator admission in `0030`. Remaining proposed work: the small
  argument corpus.
