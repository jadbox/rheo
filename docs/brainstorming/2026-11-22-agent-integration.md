# 2026-11-22 — What is rheo for a local LLM agent?

## Question

Should the next integration work make `rheo` a **structural tool for local LLM
agents** — machine-readable evidence they can call — rather than another reader,
shell, or coder?

## Evidence

**What the tool already does well.** `ask` is exact and fast: zero flags, 46–180
ms warm, cited rows, `unknown` with a hint, `refused` with a reason
(`0067`, `0071`). The daily trial is 25/25 over five documents including a
407-page scan.

**What an agent gets from `--json` today.** One string and a few scalars:

```json
{"status":"answer","answer":"question: how many view events\ncount: 2\n  - e_view_… — p17 — \"…\"\n",
 "count":2,"notes":[],"document_hash":"2859e9f7e2d2c734"}
```

The rows are **inside the prose blob**. An agent that wants `page` and `quote`
must scrape the text it was just told not to trust. `unknown` and `refused`
carry no reason field at all.

**`rheo-agent` has no `--json`.** Its plan/run output is text. Its sandbox is
real — `bwrap`, read-only host, writable workspace, no network, observed `cwd`
(`0056`) — but its action catalogs are small (cargo new/init, `venv_py`,
`write_video`, `0054`).

**Code checking has no parser.** The Rust probe is hand-lowered: 31 facts, 9
rules, 13/13 + 7/7 `rustc` agreement, and a deliberate stop before a parser
(`0049`). It is evidence that a fragment can be checked, not that a model's code
can be.

**What local agents already have.** File reads, shell, a shell sandbox, code
generation, and their own retrieval. Rebuilding any of those is a lost trade.

**The one thing they cannot do.** Say “this is not attested here, and the kinds
that are attested are …” with a checkable span ledger. An LLM produces a
plausible citation; it cannot certify one.

## Constraints

- One complex, one ledger; an answer is a projection, not a second truth.
- No model in the default path; no generated prose.
- The interface must not turn “attested in this document” into “true”.
- No MCP server or new dependency without a measured consumer.
- A tool call must be cheaper than the agent's own fallback.

## Voices

### Carmack

Position: ship structural JSON and stop.

An agent can already shell out. `./rheo ask doc.pdf "…" --json` is one
`exec` away in every local agent I know. The bottleneck is not transport, it is
that the payload is prose. Give the agent rows as objects — `id`, `page`,
`quote`, `proof` — plus `status` and `reason`, and the tool becomes usable
today. An MCP server is a protocol adapter for a problem we have not measured;
it can wait until an agent's loop genuinely cannot shell out.

Cost: a day. Falsifier: an agent with the structural payload still scrapes
`answer`, or refuses to use the tool because spawning a process is too slow.

### Hiley

Position: the danger is the interface turning a projection into an oracle.

`rheo` knows what a *document* attests. It does not know what is true. If the
tool is called `verify` and returns `true`, an agent will treat a span as
reality, and the ledger's whole discipline — observed versus inferred, unknown
versus refused — dies at the boundary. The interface must carry the relation:
this page, this sentence, this support, this document hash. Call it `attest`,
never `verify`.

What is lawful to expose is the whole, not a summary: the overview, the rows,
the proof. What is not lawful is a tool that answers “is this claim correct?”
about the world. The shadow must not be sold as the object.

Falsifier: show an integration where the agent uses the citations to read the
source, rather than quoting the tool as authority. Then the relation survived.

### Data

Position: a text blob is where refusals go to die.

I have seen this failure: the tool says `unknown`, the agent parses the first
line as an answer, and the final report cites nothing. If the payload is prose,
the agent's parser decides the semantics. `status`, `reason`, and `rows` must be
fields, and `rows` must be empty when the status is not `answer`.

Second: presupposition. An agent will ask “confirm that Alia killed the Baron”.
The tool must not treat the presupposed content as attested. It answers about
the predicate and the roles it finds, or it refuses; a leading question is not
evidence.

Third: a leading question is cheap to test. Ten prompts of the form “confirm
that X did Y” with false X/Y pairs, and the tool must never answer `yes`.

Falsifier: one false `yes` to a presupposed claim retires the tool for agents.

## Dialectic

**Agreement (a decision).** The value to an LLM agent is evidence, not
generation. Every voice rejects another reader, another shell, and a code
writer.

**Agreement (a decision).** The payload must be structural before any protocol
work. Carmack and Data agree from different sides: one wants the smallest thing
that ships, the other wants refusals to be unparseable as answers.

**Disagreement.** Carmack would stop at JSON; Hiley wants the citation relation
to survive in the vocabulary (`attest`, not `verify`); Data wants an adversarial
prompt gate. The missing evidence is an agent, not an opinion: an agent given
the JSON and ten real document questions, scored on whether it read the cited
page or quoted the tool.

**What would settle it.** Run one local agent against one book with the
structural payload. Record: tool calls, citations used, refusals respected,
false confirmations. That is the only number.

## Critique

**What all three nearly missed.** Agents do not need `rheo` to *read*; they need
it to *check*. The existing `ask` is framed for a human reader — one question,
one answer. An agent wants a different primitive: “is this quote on this page?”,
“which pages mention X?”, “does this draft's citation exist?”. Those are exact
lookups over the ledger, and the ledger already holds the spans. The
agent-shaped product is a checker with citations, not a question-answering box.

**Second unexamined assumption.** That integration means a protocol. It may mean
a *skill*: one page of instructions telling an agent when to call
`./rheo ask --json` and how to read `rows`. That is cheaper than an MCP server
and testable this week.

## Decision

**Implemented 2026-11-22:** structural `ask --json` and the `./rheo` alias;
see `0072`.

1. **Accept:** structural `--json` for `ask` — `status`, `reason`, `rows`
   (`id`, `page`, `quote`, `proof`), `count`, `threshold`, `document_hash`.
   Rows are empty unless the status is `answer`.
2. **Accept:** `--json` for `rheo-agent` plan and run.
3. **Accept:** a skill page for local agents: when to call `rheo`, and that the
   answer is *attested in this document*, never “true”.
4. **Defer:** MCP server. Trigger: an agent loop where shelling out is the
   measured bottleneck, or a client that cannot exec.
5. **Defer:** a quote lookup (`is this quote on page N?`). Trigger: the first
   agent draft that needs a citation checked.
6. **Reject:** bash execution and code generation as products. The agent already
   has both; `0049` is the code boundary and it has not moved.
7. **Recorded loser:** “rheo as a retriever”. R4.1 already measured it; the
   agent's own read plus our citation is the better split.

## Tasks

- [ ] `ask --json`: rows as objects, `status`, `reason`, empty rows on failure;
      schema documented and tested.
- [ ] `rheo-agent plan/run --json`: steps, commands, observed effects.
- [ ] Skill page: `ask`, `overview`, `--json`, and the “attested, not true”
      wording.
- [ ] Ten-question agent trial on one book: citations used, refusals respected,
      false confirmations. Record calls, time, and failures.
- [ ] Adversarial prompt set: `confirm that X did Y` with false pairs; zero
      `yes`.

## Falsifier

An agent with the structural payload still scrapes the prose, or accepts a
refusal as an answer. Then the interface is wrong, and the next move is a tool
protocol the agent cannot misread — not more capability.
