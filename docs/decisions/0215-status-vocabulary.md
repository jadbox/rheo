# 0215 — One status enum, one exit contract, and named projections

Status: settled, 2026-12-12.

## Problem

The tree used `status` for five different questions:

- the claim's provenance: `proved`, `supported`, `hypothetical`, `refused`
  (`A(prompt) = (answer, support, status)`);
- the wire envelope: `ok`, `unknown`, `refused` (`rheo_effect::Status`);
- a receipt verdict: `proved`, `finding`, `contradicted`, `refused`;
- a reader support tier: `supported`, `provenance`, `unknown`
  (`SupportStatus`);
- the semantic core: `checked`, `unknown`.

`tasks.md` named only `{proved, hypothetical, refused}`; the README and the
whitepaper named `{proved, supported, hypothetical, refused}`; the service
emitted `supported`. A reader could not tell which contract a `status` field
belonged to. The pre-launch audit reported the drift as a launch defect
(`docs/decisions/0214-pre-launch.md`, ergonomics item B2).

## Decision

**One envelope, one exit contract.**

- `rheo_effect::Status` is the only wire status: `ok`, `unknown`, `refused`.
  Every JSON answer, refusal, service response, and MCP result uses it.
- The exit code is its projection:
  - `0` — `ok` (an answer, a proved claim, a valid document);
  - `1` — `unknown` or `refused` (no attested answer, a refused goal);
  - `2` — a contradiction: the document asserts and denies the asked claim,
    or a receipt finds the goal contradicts the doc/body;
  - `3` — an input error (a missing file, an unknown option, a usage error).
- The finer cause is `reason_code`, a string on the envelope:
  `answered`, `contradiction`, `no_attested_answer`, `unsupported_request`,
  `stale_reader`, `suggested`, `overview`, `branch`, `syntax`, ... The code is
  data; the status stays in the closed three.

**The claim status is not the envelope.** `A(prompt) = (answer, support,
status)` keeps its own status over provenance:

- `proved` — a checked derivation, an oracle, or a two-span contract proof;
- `supported` — attested spans, not derived (the observation tier);
- `hypothetical` — a proposed premise or edge (a candidate, never admitted);
- `refused` — no admitted claim; the missing link is named.

**A receipt verdict is not an envelope status.** `receipt --assess` prints
`proved`, `finding`, `contradicted`, or `refused`. `finding` and `contradicted`
exit `2`; `refused` exits `1`; `proved` exits `0`. A finding cites both spans;
a refusal cites none.

**A support tier is not a status.** `SupportStatus` (`supported`,
`provenance`, `unknown`) answers whether a row's wording supports its use; it
is not the answer's status. `core.status` (`checked`, `unknown`) answers
whether the core's derivation was checked; it is a core field.

## The rule

A surface does not invent a synonym for the envelope and does not reuse the
word `status` for a second question. A new vocabulary adds a row here, a
`reason_code`, or a field name (`verdict`, `support`, `core`), never a second
`status`.

## Falsifier

A surface emits `status: supported`, `status: finding`, or `status: answer` on
the envelope; a refused goal or a required input error exits `0`; a
contradiction exits `0`; or two surfaces disagree on the same command's exit
code. Tests: `receipt_assesses_a_function_read_only` (refused goal, exit 1),
`a_self_contradicting_answer_is_exit_2`, `a_missing_bare_path_refuses_before_the_library`.
