# 2026-12-06 — Where does the 9.x tool contract live, and is 9.0 closed too early?

## Question

Should the 9.x harness put `ToolSpec`/`ToolCall`, the catalog, the schema validator,
and the URL/path policy in the **service** (`rheo-serve/src/tooling/`, as the 9.1/9.2
scopes say), or in a **neutral contract** consumed by both `rheo-cli` (9.5) and
`rheo-serve`? And is 9.0 honestly `[x]` before the transform/tool-plan parity gate
it names?

## Evidence

- 9.0's request seam is in `crates/rheo-effect/src/request.rs` (`Target`, `Request`,
  `Flags`, neutral `Intent`); the CLI and service call it (`route::shared_request`,
  `rheo_serve::shared_request`). The parity test covers one document prompt.
- The 9.0 task text (`tasks.md:89`) also requires `Intent::Transform`,
  `ToolSpec`/`ToolCall`, and a `plan`/`certificate` envelope, with the gate “identical
  transform or tool-plan prompt parses to one `Request` and one `Envelope` across CLI
  and service.” That gate is **not** met: `Intent::Transform` has no classifier, the
  tool contract is absent, and the plan envelope is absent. The checkbox is a slice,
  not the task.
- The 9.1 scope (`tasks.md:90`, `log.md` C7.466) puts the catalog, schema, and policy
  in `rheo-serve/src/tooling/`; 9.2 (`log.md` C7.467) adds `rheo-serve/src/tooling/mcp/`.
- 9.5 (`tasks.md:94`) refactors the CLI to the **same** catalog, tools/list, tools/call,
  and transform. `rheo-cli` cannot depend on `rheo-serve` (a service binary), so a
  service-owned catalog cannot be the one catalog the CLI uses.
- The existing service tool path is a hazard the harness must not copy:
  `declared_tools` keeps names only and discards `function.parameters`
  (`crates/rheo-serve/src/lib.rs:2899`), `tool_base` suffix-mangles foreign names
  (`:2923`), and `pick_tool` suffix-matches (`:2916`). The MCP **server** side reuses
  this catalog (`:2564`).
- `rheo-effect` is dependency-light: `plugin-api` only (`Cargo.toml`), and it already
  owns the envelope (`Basis`, `Envelope`, `Next`) and the request normalizer.
- `plugin-api` owns capability traits (`Plugin`, `SandboxPolicy`, `ActionPlugin`,
  `StepKind`), not tool schemas; `plugin-*` are clause planners, not catalog rows.

## Constraints

- One parser, one envelope, no second router; the CLI and service must share the
  contract.
- A tool result is `Basis::External`, never `Observed`/`Attested`; never a ledger or
  `.rheom` write.
- No LLM in selection; an undeclared tool, a private URL, a path escape, a
  `resources/list` name in `tools/call`, and a name collision refuse by name.
- The 8.1 profile subprocess stays; `rheo-effect` stays contract-only; no second
  execution path; the existing reader/profile parity stays green.

## Voices

### Carmack

A catalog the CLI cannot import is not a shared catalog; it is a service layer with a
second implementation waiting in 9.5. The smallest thing that ships is one
`ToolSpec`/`ToolCall` + validator + policy function in `rheo-effect` (it already
depends on `plugin-api` for `Json`), with `rheo-serve` as the first consumer and
`rheo-cli` as the second. Keep the schema subset small (object, string/integer/
number/boolean, required) and the policy one function. Do not build a `rheo-tool`
crate until a second non-effect consumer proves it. The 9.0 checkbox is premature:
the gate names a transform/tool-plan prompt and a plan envelope that do not exist;
a green request-parity test is a slice, not the task. The 9.1 `webfetch` test is a
stub; that is fine for the provenance/policy gate, but do not report a network fetch
as measured. Falsifier: a CLI tool call that needs `rheo-serve` to resolve a name.

### Hiley

The whole is **one harness**: input (`Request`), capability (`ToolSpec`), safety
(policy), selection (planner), edit (transform), output (`Envelope`). The 9.x phases
are projections of that whole, not five subsystems. A service-owned catalog is a
second chassis; the CLI and service would wear the same name on different parts. The
`server__tool` name is a **renaming** (a groupoid alias), not a new identity: the
catalog keeps the original name and the `External` source cites both server and tool.
The `Request`/`Options` split is two parsers wearing one name; the 9.0 seam must
absorb the flags in 9.5 or remain a formal projection with one source. The plan
envelope is the shadow that displays the chain and the `External`/`Hypothetical`
tier; it is not a second response contract. Falsifier: two call paths that need a
manual sync hook, or a tool name whose identity changes when it crosses a server.

### Data

Evidence: the request-parity test is one document prompt, not the transform or
tool-plan prompt the 9.0 gate names; `Intent::Transform` is a variant with no
classifier; the plan envelope is absent. The 9.1/9.2 scopes put the contract in the
service while 9.5 requires the CLI to use it — that is a dependency direction that
cannot compile. The existing service catalog discards schemas and suffix-matches
names; copying it would make the same collision in the new harness. The 9.2
`server__tool` collision test and the `resources/list` separation are mandatory, not
optional. A tool result labelled `Observed`/`Attested`, or a stub `webfetch`
reported as a live fetch, is a confabulation. Falsifier: a fluent tool answer with
no `Basis::External` citation, or a name that resolves to two servers.

## Dialectic

Agreement: the contract must be neutral; the CLI and service must share it; a tool
result is `External`; the policy runs before the call; the 9.0 gate is not met by a
request-only test.
Disagreement: whether `rheo-effect` is the right neutral home or a thin `rheo-tool`
crate is warranted. The evidence settles it only when the 9.5 CLI is the second
consumer: if `rheo-cli` can call `rheo-effect` without pulling a service or a
language adapter, `rheo-effect` is the one; otherwise a `rheo-tool` crate is the
named boundary.

## Critique

Both voices missed the **9.0 task text is overloaded**: it claims the request, the
tool contract, the transform intent, and the plan envelope, so closing it on the
request slice is a false green. The 9.1 scope's `webfetch` has no real fetch
executor, so the “External” evidence is a stub until 9.3. And the existing MCP
**server** suffix-match is the collision seed the client must not inherit.

## Decision

**Move the tool contract to a neutral module** — start in `rheo-effect`
(`ToolSpec`/`ToolCall`, catalog, schema, policy) because it already owns `Basis`/
`Request`, and make `rheo-serve` the first consumer. Keep `Basis::External` in
`rheo-effect`. Re-open 9.0 as a **state** (request seam) rather than `[x]`, or split
its text: 9.0a request, 9.0b tool contract/plan envelope. The 9.1 slice is the tool
contract, not a service-only tooling folder. The 9.2 client keeps the original tool
name and cites the server; the 9.3 planner abstains on no exact/capability match.

## Tasks

- [ ] **P0** `ToolSpec`/`ToolCall` + a subset schema + `guard_url`/`guard_path` in
  `rheo-effect` (or a named `rheo-tool` crate); `rheo-serve` and `rheo-cli` consume
  it; `Basis::External { tool, uri }`. Gate: a declared tool is exact-name selected,
  schema/policy checked, and its result is `External`; a CLI call resolves without
  `rheo-serve`. Falsifier: a CLI tool call needs `rheo-serve`.
- [ ] **P0** Re-open 9.0’s gate: one transform/tool-plan prompt parses to one
  `Request` and one `Envelope` across CLI and service; `Intent::Transform` has a
  classifier or a named refusal. Falsifier: a transform prompt yields two routes.
- [ ] **P1** One policy law: the tool’s capability and policy are checked before
  emission; no per-tool branch for URL/path/binary. Falsifier: a new tool adds a
  guard branch.
- [ ] **P1** MCP `server__tool` keeps the original name; a collision, an empty
  `tools/list`, a malformed frame, and a timeout refuse by name; the client never
  suffix-matches. Falsifier: a collision routes to the wrong server.
- [ ] **P2** Planner exact/capability selection, `max_steps`, `Unknown`/`Refuse`; no
  LLM. Falsifier: a chain step without a cited tool row.
- [ ] **P3** A real `webfetch` execution with content-type/byte caps and a redirect
  re-check; the 9.3 download chain; the 9.6 end-to-end gate.

## Loser

The service-owned catalog (`rheo-serve/src/tooling/` as the one catalog) and the
premature 9.0 `[x]` are recorded losers; the request seam is retained as 9.0a.

## Falsifier

A CLI tool call that cannot resolve a name without `rheo-serve`, a tool result
labelled `Observed`/`Attested`, a collision that routes to the wrong server, or a
transform/tool-plan prompt that yields two different `Request`s.

## Sources

`tasks.md:89–95`; `log.md` C7.466–C7.468; `docs/plantools.md` §4, §9, §11;
`crates/rheo-effect/src/request.rs`; `crates/rheo-serve/src/lib.rs:2564,2899,2916,2923`;
`crates/rheo-cli/src/route.rs`; `docs/brainstorming.md`.
