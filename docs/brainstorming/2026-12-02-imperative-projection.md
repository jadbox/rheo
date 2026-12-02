# 2026-12-02 — A statement names its operator: the imperative projection

## Question

`mechanism_summary` answers `a statement` for **465 of 980** explained bodies in
the 210-file real-TypeScript sweep (47.4%). The `explain` prose is right; only
the one-line summary is empty. Is there one general law that names these
shapes without a per-phrase table?

## Evidence

- `LoadingUtils.show`: a guard and two receiver calls
  (`sessionStorage.setItem`, `overlay.classList.remove`).
- `RoomManager.connect`: guarded call, bindings, receiver calls
  (`this.disconnectUser`, `this.sendToClient`).
- The effects are `stmt`, which is the grammar's own "restated statement": it
  has the statement's span but no operator. `value_summary` already classifies a
  quoted *value* lexically (literal, comparison, call); a statement has the same
  kind of surface and no classifier.

## Law

**A restated statement is summarised by its operator, read from its own span.**
Two shapes are general across languages:

1. a **call**: `recv.name(args)` → ``calls `name` on `recv` `` (a bare call is
   ``calls `name` ``);
2. an **assignment/update**: `place = value`, `place += value` → ``assigns to
   `place` ``.

The classifier is lexical and closed: a control keyword in head position (`if`,
`for`, `while`, `switch`, `catch`) is not a call, `await` is stripped, a
trailing `;` is the statement terminator, and a name is an identifier. It adds
no method-name list: `setItem`, `push`, `disconnectUser` all read the same way.
Anything else keeps a named remainder (`a statement`), never a guess.

This lives in `rheo-code::code_reader` beside `value_summary`, because both
classify a span the clause grammar declined to decompose; the clause IR is
unchanged, so no round-trip or writer path moves.

## Falsifiers

- The summary names a receiver that is not in the statement, or a name that is
  not the callee.
- An `if (x) {` is read as a call to `if`.
- A body whose only difference is the summary changes its `explain` prose or its
  canonical body. (It must not: only the summary line is read.)
- The statement bucket does not fall, or a non-statement summary changes.

## Measurement

Before: **465/980** (47.4%) `a statement` on 210 real `.ts` files. After:
**10/980** (1.0%) with the same sweep and inputs — a 455-body drop. Samples:
`LoadingUtils.show` → `calls `setItem` on `sessionStorage``;
`RoomManager.ensureLoop` → `calls `set` on `this.loopVersions``;
`RoomManager.sendEntryGreetings` → `a guarded attempt`. The ten remaining are
bodies whose only statement is control with no operator (`break`, `continue`,
a bare call the reader kept inside a prompt string). The Rust corpus is
unchanged (4424 exact, 0 wrong). Tests: `a_statement_summary_names_its_operator`,
`the_audit_line_states_the_contract_not_the_clause_echo`.

Two refinements the first measurement forced: a block (`try { … }`) is not a
call even though it contains one (the callee head must be a dotted identifier
path), and a bare `return`/`break` `stmt` must not shadow a later call — the
scan reads every `stmt` and falls through to the guard/binding laws when none
classifies.