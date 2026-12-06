# 0202 — Phase 10: Super-Compiler Codegen (spec → proposal changelog)

**Status:** planned and first execution; 10.0/10.0a. The product is a
**preview-first, two-citation changelog** from a prose specification and a
project root. Nothing is written without `and save` or `--yes`.

## The request grammar

| Prompt | Resolution |
|---|---|
| `Using docs/whitepaper.md, suggest improvements to ./` | explicit spec, `./` root |
| `Does the code match whitepaper?` | `the code` = `./`; `whitepaper` = shallow, case-insensitive document search |
| `What can I delete in the code that doesn't follow the whitepaper?` | the same pair; the filter keeps `delete` proposals |
| `Generate code for whitepaper` | spec claims with no body |
| `Make a python script that calls llama.cpp Qwen3VL ...` | prompt-only spec; no document |

A spec name that resolves to no document refuses by name. A name that matches
more than one document is a `Clarify`, never a guess. `./` is the project root;
a bare file is a spec, and a directory is a project.

## The proposal IR

One row is one proposal:

```text
Change {
  id: stable index,
  kind: Delete | Update | Generate,
  spec: Span { file, line, sentence },
  code: Span { file, line, function } | Missing { site },
  diff: unified,
  basis: Observed | Inferred | Declared,
}
```

The list is a git-style changelog. A row without a two-sided citation is a
refusal, not a proposal. A `Generate` row carries the missing body site; an
`Update`/`Delete` row carries the code span. A proposal is read-only until the
request says `and save` or the CLI is launched with `--yes`; then it may accept
one change (`accept 3`), a named set, or all.

## The matching laws (first slice)

- a stated contract/guard with a body outside the stated bound;
- a public function with no test that the spec's test obligation names;
- a code symbol with no spec claim (a deletion candidate);
- a spec claim with no code body (a generation candidate);
- a duplicate operation the changelog reports (delete the copy).

A missing test is a **review item**, not a deletion: the proposal is a test
generation or a named refusal, never a cut.

## The measured changelog

`rheo ask "report ./crates"` at `5b2077b9`:

```text
bodies: 5126 accepted, 39 operations (0.76%), 38 distinct, 0 fusion sites
contracts: 0 proven, 0 pairs, 4 refusals
duplicates: 3 groups, 3 redundant
  rheo-cli: agent.rs:value, route.rs:value
  plugin-api StepKind: is_read_only, needs_verification   (trait defaults; false positive)
  rheo-effect Next: command, question                     (named constructors; false positive)
cross-owner duplicates: 1 group
  rheo-read reason_code x3                                (method aliases; false positive)
architecture: 1 contradiction
  docs/whitepaper.md:555 vs crates/rheo-read/Cargo.toml:16 (rheo-read -> plugin-lsp)
tests: 168 missing
```

## The first executed proposal — the `value` duplicate (C7.539)

`rheo-cli/src/agent.rs::value` was byte-identical to
`rheo-cli/src/route.rs::value`. `route::value` is now `pub(crate)`, `agent.rs`
calls it, and the local copy is deleted. The one-definition oracle is
`crates/rheo-cli/tests/one_value.rs` (red before: two definitions; green after:
one). The measured changelog drops **3 → 2 duplicate groups**; the remaining
two are named false positives. Source cut: `agent.rs` **−8** lines; the test is
the gate, not the reduction.

## The architecture contradiction — resolved (C7.541)

The finding was `docs/whitepaper.md:555` ("the engine does not link a plugin")
against the old `crates/rheo-read/Cargo.toml:16` (`plugin-lsp`), used for the
`public_tested` structural check via the pure `plugin_lsp::tested::scan_workspace`
scanner. The cut is recorded below.

Options:

1. Move the pure `tested::scan_workspace` scanner (`tested.rs` 335 lines,
   `constants::scan`, `search::source_files`) into the engine (`rheo-reason`)
   and let both `plugin-lsp` and `rheo-read` use it.
2. Move the `public_tested` structural check to the CLI/host, where plugin
   linking is allowed.
3. Declare the finding a scope false positive if the whitepaper sentence binds
   `rheo-reason` only.

The choice needs the exact spec sentence and a falsifier; it is not a blind
deletion. Neon's advice is recorded beside this decision.

## Falsifiers

- a proposal without a two-sided citation;
- a write without `--yes`/`and save`;
- an accepted change whose covering test/differential fails;
- a spec-name search that reads a random document;
- a "does it match?" answer with no change list;
- a missing test reported as a code deletion.

## Attachments

Prompt: [`2026-12-06-milestone-10-codegen-neon-prompt.md`](../brainstorming/2026-12-06-milestone-10-codegen-neon-prompt.md).
Reply: [`2026-12-06-milestone-10-codegen-neon-reply.md`](../brainstorming/2026-12-06-milestone-10-codegen-neon-reply.md).

## Neon review (2026-12-06)

Neon chose **(b)**: move the `public_tested` check to the CLI/host and drop
`plugin-lsp` from `rheo-read`. The exact spec sentence is
`docs/whitepaper.md:555` — “the reader package owns document extraction and
query. `rheo-read` does not build the LSP or bash clients” — and the
architecture table lists `rheo-read` as engine/`plugin-api`/calc/LP/math, with
no `plugin-lsp`. Option (a) would put a Rust-only, file-walking scanner into
the language-neutral, I/O-free engine and add a `plugin-lsp -> rheo-reason`
edge; (c) is false by the named sentence. Option (b) is minimal:
`ops.rs:1136` is the only `plugin_lsp` call; the CLI and host already depend on
`plugin-lsp`; `arch.rs::test_findings` already owns the global missing-test
proof; no integration test invokes `rheo-read --public-tested`.

Oracle: `cargo tree -p rheo-read` contains no `plugin-lsp`, the real
architecture findings are 0, the relocated CLI/host check passes the four
seeded fixtures, and `rheo-read --public-tested` refuses with a concrete
`next`.

For the proposal IR, Neon kept the **flat row first**, with two additions:
`before_hashes` (a per-touched-path digest map; a later `accept 3` refuses
`stale`) and `oracle` (a declared verification command/postcondition, or
`Refused` for an unproven generation). The row id is deterministic from
`(kind, spec citation, code citation)`, and a single logical fix that touches
several files is **one atomic multi-file proposal**. A `Complex` pack is forced
only when selective multi-accept lets distinct proposals conflict, subsume, or
require one another across files — the P1 delete `foo` / P2 add `tests_foo`
falsifier, or the real `reason_code` x3 prerequisite.

## Second executed proposal — the architecture contradiction (C7.541)

Neon’s option (b) is landed. `plugin-lsp` is removed from
`crates/rheo-read/Cargo.toml`; the reader’s `public_tested` branch is a named
refusal (`the code scan is owned by the CLI/host; run \`rheo report <dir>\``)
with no scan. The global missing-test proof remains in
`rheo-cli::arch::test_findings`, which already ran `plugin_lsp::scan_workspace`
and the `ComplexProgram` obligation. `cargo tree -p rheo-read` contains **0**
`plugin-lsp`; `report ./crates` now prints `architecture: none` and the
unchanged `tests: 168 missing`. The real `arch::findings` is empty, and the
real cross-derivation test uses the `missing_test` rows instead of the removed
contradiction.

The reader’s scoped `--public-tested` variant is removed with the dependency;
the CLI’s global obligation is the product path. A host-scoped check is a
follow-up, named rather than silently dropped.

Oracle: reader lib **196**, CLI bin **105**, serve **43**, `transform_parity`
**6**, `one_value` **1**, workspace clippy **0**, `cargo tree -p rheo-read`
**0** `plugin-lsp`.
