# Tool calling plan — OpenAI service, OpenCode tools, MCP, and the transform IR

**Status:** Proposed (2026-11-29). No implementation yet.
**Scope:** `rheo-serve` OpenAI/MCP tool calling, OpenCode's native tools, external
MCP servers, and the transform plan shared with `rheo ask`.
**North star:** generalized intelligence over Rust, code, and prose; one
effect/contract representation; deterministic synthesis; no model in the answer
path.

## 1. Decision

**Plan B: the service owns tool selection and execution.** OpenCode can call the
`rheo` CLI as a shell executable, so a rheo-as-MCP-only integration (Plan A) is
not needed. The OpenAI endpoint is the model surface; it must accept OpenCode's
tools, select a deterministic plan, and call or return the right tool.

This is bounded by a hard fact: **`rheo-serve` is not an LLM.** It selects tools
from explicit requests, a small capability grammar, and operator-configured MCP
tools. It does not choose arbitrary tools from arbitrary prose. That refusal is
part of the contract, not a temporary gap.

**`rheo transform` is out.** The operation is an `rheo ask` shape
(`replace …`, `rename …`, `find … and update …`). The transform intent parser
is shared in `rheo-code`; the service and the CLI use one grammar.

### 1.1 Relationship to `archive/tasks-erg.md`

This plan runs **after** the ergonomics/artifact seams, and reuses them:

- **A1–A4**: the shared `Target`/`Intent`/`Request` and envelope. Add
  `Intent::Transform` (or an action sub-intent) and a `plan|certificate`
  result variant; do not create a second request parser or envelope.
- **A3/B4/R1/R3**: `rheo-code::transform` is the shared source-edit IR.
  `replace`, `rename`, `find/update`, and the R1/R3 text edits use
  `TransformSpec`/`Match`/`TextEdit`/`Certificate`. R2’s counter prune is a
  code-reader/use-def pass that emits `TextEdit`s and a certificate, not a
  grep matcher. Prose is textual; Rust identifiers use the language
  adapter/LSP, never text replacement.
- **F1–F3**: document slots (`readme project name`, library answer) use the
  fragment/slot resolver with a `Basis` and span. The readme → Perplexity
  chain does not invent a slot.
- **C1–C3/R**: local apply uses the source session, backup, diff, and approval;
  the service returns a patch or a client tool call and never writes project
  files directly. MCP writes are an operator policy, separate from project
  writes.
- **A9/E9**: `Basis` carries declared/observed/library/external; external
  results are labelled and never admitted.
- **Tool capabilities are not effect classes.** Keep the live tool policy
  (`file_read`, `web_fetch`, …) separate from the generated-code effect policy
  (`StdOnly`, `NoNetwork`, `State`); share vocabulary only where it is the
  same concept.

Do **not** use the effect catalog (E) for tool selection. Effects compose
artifacts; tools act on the world. Share provenance and policy vocabulary, not
the catalog.

## 2. Current state

- `POST /v1/chat/completions` supports OpenAI tool calls and SSE.
- Tool selection is a fixed rheo catalog: `rheo_query`, `rheo_check`,
  `rheo_read_resource`, `rheo_list_resources`, `rheo_help`, `rheo_build`,
  `rheo_plan`, `rheo_join`, `rheo_connect`.
- `declared_tools()` keeps only names; `detect_tool()` knows only rheo shapes;
  `tool_base()` truncates foreign names.
- `ask_user_question` proves the continuation pattern: tool call → `role: tool`
  result → next reply.
- `/mcp` is an MCP **server** for rheo tools. There is no MCP client and no
  aggregator.
- There is no webfetch, file-write, grep/patch, or URL/path policy.
- `last_documents` already carries attachments across turns; do not regress it.
- `rheo-reason::spec` already has `Spec`, `Effect`, and `Span`.
- `rheo-code` is the assembly layer above the adapters and is currently clean.
- Another agent is active. At the last check only
  `crates/rheo-reason/src/code_ts.rs` was modified; re-check `git status` before
  editing.

## 3. Vocabulary

| Term | Meaning |
|---|---|
| `ToolSpec` | A callable tool: name, description, exact input schema, origin, capability |
| `CallableTool` | A tool the model/planner may select (`tools/list`, OpenAI `tools[]`) |
| `Resource` | App/user-controlled data (`resources/list`); never auto-called as a tool |
| `Capability` | A semantic operation: `file_read`, `file_write`, `file_edit`, `glob`, `grep`, `shell`, `code_execute`, `web_fetch`, `web_search`, `ask_user`, `skill`, `subagent`, `todo`, `image_generate` |
| `Plan` | `SingleCall`, `Chain`, `Transform`, `Clarify`, or `Refuse` |
| `Slot` | A value a plan needs: URL, path, glob, query, content, command, project name |
| `Match` | An observed occurrence with an exact span and quote |
| `TransformSpec` | Scope + matcher + replacement + matches + edits + postcondition |
| `Certificate` | The checkable proof: matches, spans, hashes, edits, postcondition |

## 4. Tool catalog

### 4.1 Sources and control

| Source | Control | Planner may call? |
|---|---|---|
| OpenAI `tools[]` from the client | Model-controlled | Yes |
| MCP `tools/list` from a configured server | Model-controlled | Yes, server-side |
| MCP `resources/list` | App/user-controlled | **No**; read only on an explicit app/user action |
| Native service capabilities | Operator-controlled | Yes, under policy |

The planner never promotes a resource to a tool. A local readme is a `read`
tool; an MCP readme is a resource the app/user must select.

### 4.2 OpenCode default tools

Known tools get capability tags. Unknown tools are **exact-name only**; never
infer a capability from a description.

| Tool | Capability |
|---|---|
| `read` | `file_read` |
| `write` | `file_write` |
| `edit`, `patch` | `file_edit` |
| `glob` | `glob` |
| `grep` | `grep` |
| `shell`, `bash` | `shell` |
| `execute` | `code_execute` (sandbox, not shell) |
| `webfetch` | `web_fetch` |
| `websearch` | `web_search` |
| `question` | `ask_user` |
| `skill`, `subagent`, `todowrite`, `image_generate` | exact-name / configured capability |

### 4.3 MCP tools

- Discovery: `initialize`, `notifications/initialized`, `tools/list`.
- Namespacing: `server__tool`; preserve the original name in the mapping.
- Known MCP tools may be tagged by operator config (e.g.
  `perplexity_search → web_search`). Unknown MCP tools are exact-name only.
- A tool result is text, JSON, or bytes; normalize it and label external content.

Example:

```json
{
  "name": "perplexity_search",
  "inputSchema": {
    "type": "object",
    "properties": { "query": { "type": "string" } },
    "required": ["query"]
  }
}
```

Capability `web_search` fills `{query}`; no special-case code.

### 4.4 Visibility and precedence

The service sees only:

1. OpenAI `tools[]` sent by the client;
2. MCP servers configured in the service.

It does **not** automatically see OpenCode's or another harness's MCP servers.
To use Perplexity, either declare `perplexity_search` in the OpenAI `tools[]`
or configure the Perplexity MCP server for `rheo-serve`.

Precedence:

1. explicit tool name in the prompt;
2. client-declared tool (client executes);
3. service-configured MCP tool (server executes);
4. capability fallback;
5. refuse.

Do not call both the client and MCP implementer for one step.

## 5. Plans

### 5.1 Shapes

```text
SingleCall   one tool
Chain        read → extract slot → search → final
Transform    grep → match spans → patch → verify
Clarify      missing or ambiguous slot
Refuse       no capability, no tool, unsupported shape
```

Slots come from the prompt, a previous tool result, a **document query** (the
reader/reasoner, with a span), config/default, or `ask_user`.

### 5.2 Selection order

1. Explicit JSON `{ "tool": "...", "arguments": {...} }` → exact declared tool.
   Unknown/undeclared → refuse.
2. Capability grammar (see §6) → capability → declared/MCP implementer.
3. Exact MCP tool name.
4. Exactly one unambiguous declared tool for the verb.
5. Refuse with the missing capability and available tool names.

Argument names come from the declared schema: `url/uri/href`,
`filePath/path/filename`, `content/text/data`, `pattern/query`,
`glob/include`. Required argument missing → clarify/refuse.

### 5.3 Continuation

- The service returns one tool call at a time.
- On `role: tool`, inspect the last assistant tool call and the original prompt;
  emit the next call or the final.
- The `ask_user_question` path is the existing precedent.
- Bound the steps; no infinite tool loop.
- Mixed chains are allowed: a client `read` result can feed a server-side MCP
  `perplexity_search`.

## 6. Capability grammar

| Shape | Capability | Implementers |
|---|---|---|
| `download/fetch <url> [as\|to] <path>` | `http_get` + `file_write` | `webfetch` + `write`; `bash curl`; MCP fetch/filesystem |
| `read <path>` | `file_read` | `read` |
| `write <path> <text>` | `file_write` | `write` |
| `run <command>` | `shell` | `bash`/`shell` (approval) |
| `grep for <text> [in <scope>]` | `grep` | `grep`, `bash grep` |
| `find files named <pattern>` | `glob` | `glob` |
| `search the web for <text>` | `web_search` | `websearch`, `perplexity_search` |
| `read <doc> and search ... for <slot>` | chain | `read` → reasoner slot → `web_search` |
| `replace/rename/find ... and update ...` | `transform` | `grep`/`search` → `patch`/`edit` |

### 6.1 The download request

Client-executed:

1. `webfetch {url}` (or `fetch`) tool call.
2. On result: if bytes/base64 + image content type → `write` with the bytes.
3. If text → **do not** write text as `.png`. Use `bash` with
   `curl -L --fail --max-filesize … -o <path> <url>`, or an MCP fetch that
   returns bytes, or refuse with the missing binary capability.
4. Verify with `read`/`stat`; answer `observed: saved … (content-type, bytes)`.
   A client-reported write is labelled until verified.

Server-executed (MCP): call `fetch` → bytes, then `filesystem.write_file` →
path, verify, final.

### 6.2 The readme → Perplexity request

```text
1. file_read README.md
2. slot project_name := document_query(README.md, "what is the project name?")
3. web_search { query: "<project_name> project information" }
4. final: cited readme span + external results
```

- Step 2 is where `rheo-reason` participates: the readme is an observed document;
  the reasoner returns the project name with a page/span, or `Unknown`. If it
  cannot, the chain asks or refuses; it does not invent a name.
- Step 3 binds to `perplexity_search` with exactly `{query}`.
- Step 4 returns two sections:
  `readme: project "X" — README.md p1 [Observed]` and
  `external: perplexity_search results, with URLs [external, not admitted]`.

If the client is an LLM harness, it can synthesize those. If `rheo-serve` is the
model, it cannot; it is not an LLM. The service must not pretend to summarize
external results.

## 7. Transform plan

### 7.1 The IR

Shared in `crates/rheo-code/src/transform/`:

```rust
pub struct TextSpan {
    pub source: String,
    pub start: usize,     // byte offset
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

pub struct Match {
    pub id: String,
    pub span: TextSpan,
    pub quote: String,
}

pub struct TextEdit {
    pub file: String,
    pub span: TextSpan,
    pub before: String,
    pub after: String,
    pub basis: String,    // Match id
}

pub struct TransformSpec {
    pub claim: String,
    pub scope: Glob,
    pub matcher: Matcher,   // exact / word / regex / lexicon
    pub replacement: String,
    pub matches: Vec<Match>,
    pub edits: Vec<TextEdit>,
    pub postcondition: Postcondition,
}
```

The current `rheo_reason::spec::Span` is line-level. For v1, keep it line-level
and carry the exact `TextSpan` in the certificate. Extending `Span` with a byte
range is a later engine change, not a prerequisite.

### 7.2 Projection and judgment

Project the transform into the existing `Spec`:

```text
Spec {
  claim: "replace word `dogs` with `cats` in *.md",
  effects: [
    Effect { kind: "replace", subject: "a.md", relation: "<span id>",
             object: "cats", span: Span { source: "a.md", line: 3, ... } },
    ...
  ]
}
```

Every edit has a `basis` match. The certificate carries the old quote, exact
span, file hash, edit, and postcondition. The reasoner checks support and the
postcondition; it does not write files.

Datalog shape:

```text
scope(F)       :- glob(F, "*.md").
match(F, S)    :- scope(F), span(F, S), word(S, "dogs").
edit(F, S, T)  :- match(F, S), replace_text("cats", T).
post_old(F, S) :- scope(F), span(F, S), word(S, "dogs").   // must be empty
```

For small sets the service may materialize this ledger and run `rheo_query`. For
large repos, grep yields the observed spans, the `TransformSpec` is the IR, and
the certificate proves the same law.

### 7.3 The tool sequence

```text
grep/search { pattern:"dogs", glob:"*.md", output:"content" }
  → read (if exact spans/columns are missing)
  → TransformSpec
  → patch/edit per file
  → grep old = 0, new = N
  → read/stat + hashes
  → Certificate
```

Prefer `patch`/`edit` over `write`; never rewrite a whole file to change spans.

### 7.4 `rheo ask`, not `rheo transform`

The operation keywords are an `ask` shape:

```bash
rheo ask 'find all references to dogs in *.md and update them to cats'
rheo ask 'replace dogs with cats in *.md'
rheo ask 'rename dogs to cats in *.md'
```

- `rheo-code::transform::intent` parses the operation; `rheo ask` and the
  service share it.
- `rheo ask` uses a local grep/patch executor; the service binds the same intent
  to OpenAI/MCP tools.
- Whether `ask` prints a plan, asks for approval, or applies follows existing
  `ask`/agent policy; the plan does not add a new subcommand.
- A read-only certificate check may remain as an `ask` flag or a small
  `check-transform`; it is not a planner.

### 7.5 Ambiguity rules

| Prompt | Default | Boundary |
|---|---|---|
| `references to dogs` | exact word `dogs` | Does not match `dog`, `Dogs`, `hotdogs`, `dogsdogs`. A WordNet/lexicon expansion is a separate matcher, labelled inferred. |
| `Dogs` | case-sensitive by default | State case-insensitive if declared; replacement casing policy is explicit. |
| `*.md` | explicit glob | No glob → ask or refuse; do not scan the repo silently. |
| `update them to cats` | replace matched spans only | No whole-file rewrite; no changing other occurrences. |
| matches in code fences/links | included in a textual matcher | Prose-only needs a Markdown filter; do not guess. |
| grep truncated | refuse to edit unseen matches | Narrow the scope. |
| overlapping matches | non-overlapping word spans | Define and test. |

Absence of a match is “no edits”, not “done”.

### 7.6 Code vs prose

- **Markdown:** observation is `grep`/`read`; edits are text spans; application is
  `patch`.
- **Rust:** observation is the LSP references/symbol adapter; edits are
  `CodeEdit` ranges; application is the LSP/edit tool. Never text-replace an
  identifier.
- The `TransformSpec` and certificate are language-neutral. Only the observation
  and apply adapters change.

## 8. What `rheo-reason` does — and does not do

**It judges:**

- document slots (the project name with a span);
- `Spec`/effect support (every replace has a match);
- span validity, hashes, and the postcondition;
- certificates.

**It does not:**

- choose MCP tools;
- decide to browse;
- synthesize Perplexity results;
- admit external content as a fact.

Letting the reasoner choose tools would turn the exact engine into an agent and
destroy the audit boundary. The planner chooses; the reasoner judges the
preconditions, support, and proof.

## 9. Policy and provenance

- URL: `http`/`https` only; block loopback, private, link-local, metadata;
  re-check redirects; max bytes; timeout.
- Path: canonicalize under `--root`; reject `..`, absolute outside, symlink
  escape; explicit overwrite policy.
- `shell` and `file_write` require a declared tool or explicit approval; no
  arbitrary execution.
- MCP servers are operator-owned; no user-supplied command, env, or URL.
- Fetched content is external/observed; never admitted to the ledger.
- A write is an action; verify it with read/stat.
- No secrets in logs; redact auth headers.
- No model in the default selection path. An opt-in planner model, if ever
  added, proposes only; it is validated against the catalog and policy.

## 10. File layout

```text
crates/rheo-serve/src/tooling/
├── mod.rs
├── catalog.rs       ToolSpec, CallableTool, Resource, origins
├── capabilities.rs  OpenCode + MCP capability table
├── plan.rs          SingleCall | Chain | Transform | Clarify | Refuse
├── chain.rs         step state, slot sources, continuation
├── slots.rs         URL, path, glob, query, document slot
├── results.rs       text/json/bytes, external label
├── executor.rs      client calls vs MCP server-side, verification
├── transform/
│   ├── mod.rs
│   ├── bind.rs      TransformIntent -> grep/patch/edit/MCP calls
│   └── continue.rs  tool result -> Match/TextEdit -> certificate
└── mcp/
    ├── mod.rs
    ├── config.rs
    ├── client.rs    initialize, tools/list, tools/call, namespacing, timeouts
    └── transport.rs

crates/rheo-code/src/transform/
├── mod.rs
├── span.rs          TextSpan, TextEdit, Match
├── matcher.rs       exact/word/regex/lexicon
├── intent.rs        ask keywords -> TransformIntent
├── plan.rs          TransformIntent + observations -> TransformSpec
├── certificate.rs   support, hashes, postcondition
├── diff.rs          unified diff / old-new edits
└── apply.rs         local grep/patch executor
```

Tests:

```text
crates/rheo-serve/tests/tooling/
├── catalog.rs       OpenCode schemas, capability mapping
├── download.rs      webfetch/write, binary refusal, policy
├── chain.rs         readme -> reasoner slot -> perplexity_search
├── mcp.rs           fake stdio server, discovery, call, collision
└── fixtures/
crates/rheo-code/tests/transform.rs  matcher, spans, certificate
```

No `rheo-cli` tool planner. The CLI remains shell-callable and uses the shared
transform intent/plan.

## 11. Phases and gates

### Phase 0 — shared seams

- Consume `archive/tasks-erg.md` A1–A4, F1–F3, C1–C3, R1–R3.
- Add `Intent::Transform` and a `plan|certificate` envelope variant there.
- Gate: the same transform request has one parser and one envelope on CLI and
  service; no second router.

### Phase 1 — catalog and explicit calls

- Full `tools[]` parse; exact names; explicit `{tool,args}`; schema check.
- `tools/list` vs `resources/list` separation.
- Use the shared request/envelope; do not add a second parser.
- Gate: every OpenCode schema accepted; unknown tool refuses; no name mangling.

### Phase 2 — capability grammar and download

- `http_get`, `file_write`, `file_read`, `glob`, `grep`, `shell`.
- URL/path policy; binary rule; download chain.
- Gate: 10 URL/path variants; no unsafe fetch/write; text-as-PNG refusal;
  missing tool refusal.

### Phase 3 — MCP client and aggregator

- Stdio client: initialize, tools/list, tools/call, namespacing, timeout.
- Optional `/mcp` aggregation of configured tools/resources.
- Gate: 5 tools across 2 servers; collision handled; resources never in
  `tools/list`.

### Phase 4 — transform

- `rheo-code::transform` intent/plan/certificate; local apply.
- `rheo ask` operation keywords; service binds the same intent.
- This phase provides the shared source-edit IR consumed by `archive/tasks-erg.md`
  B4/R1–R3; land it before or with them, not as a parallel implementation.
- Gate: exact `*.md` matches; `dog`/`Dogs`/`hotdogs` excluded; patch only
  spans; certificate valid; stale/truncated/binary refusal.

### Phase 5 — readme → Perplexity chain

- Reasoner slot with span; `perplexity_search {query}`; external results.
- The readme slot uses the F1–F3 fragment/slot resolver; it does not invent a
  value.
- Gate: project name cited; search query correct; no synthesis if the service
  is the model.

### Phase 6 — end-to-end

- OpenCode download and transform prompts; MCP prompt.
- Strict workspace gate and clippy.
- Measured report in `tasks.md`.

## 12. Bounded claim and falsifiers

**Claim:** the service can call declared client tools and operator-configured MCP
tools for explicit requests and recognized capability shapes. It can plan a
read→slot→search chain and a grep→patch→verify transform. It does not select
arbitrary tools from arbitrary prose.

**Falsifiers:**

- a prompt outside the grammar gets a tool call;
- an undeclared tool is called;
- a path escapes the root;
- a private URL is fetched;
- text is written as a PNG;
- a client-reported write is trusted unverified;
- an MCP name collision routes wrongly;
- `resources/list` appears as a callable tool;
- a term query answers `no` when the term occurs;
- a transform edits without a match or changes bytes outside the spans;
- a model appears in the default selection path;
- the service synthesizes Perplexity results without a model.

## 13. Coordination and open questions

**Coordination:** another agent is active. At the last check only
`crates/rheo-reason/src/code_ts.rs` was modified; earlier changes may have
landed in `rheo-serve`, `rheo-host`, `rheo-cli`, `rheo-reason`, or `rheo-rust`.
Re-check `git status` before editing. Add `crates/rheo-code/src/transform/` first
(clean crate), then the `tooling/` modules, then the one hook in
`chat()`/`intent()`. Use a worktree if needed. Do not edit the engine,
`rheo-cli`'s planner, or `rheo-host` for this.

**Open questions:**

1. Does `rheo ask` apply a transform or only return a plan? Follow existing
   approval policy; the shared intent does not decide it.
2. Is the certificate check an `ask` flag or a small read-only command?
3. Do we extend `rheo-reason::spec::Span` with byte ranges in v1, or keep exact
   spans in the certificate? Recommendation: certificate first.
4. Does the service expose an MCP aggregator, or only consume configured MCP
   tools server-side? Aggregator is optional.
5. Streamable HTTP MCP: stdio first; HTTP only when a required server has no
   stdio transport.

