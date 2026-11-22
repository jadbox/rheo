# 0072 — The agent interface is rows, not prose

**Status:** Accepted (2026-11-22).
**Context:** [`brainstorming/2026-11-22-agent-integration.md`](../brainstorming/2026-11-22-agent-integration.md).

`ask --json` returned one `answer` string with the rows inside it. An agent that
needed a page had to scrape the text it was told not to trust, and a refusal
carried no reason field at all.

## Schema

```json
{
  "question": "how many view events",
  "status": "answer | unknown | refused",
  "reason": null,
  "count": 2,
  "rows": [
    {"page": 17, "quote": "…", "id": "e_view_…", "proof": null}
  ],
  "value": {"expression": "5 / 2", "num": 5, "den": 2},
  "threshold": {"compare": ">", "limit": 2, "holds": true},
  "notes": [],
  "document_hash": "2859e9f7e2d2c734",
  "roster": false,
  "answer": "the human transcript"
}
```

Rules:

- `rows` is empty unless `status` is `answer`. A refusal cannot be mistaken for
  an answer by a parser.
- `reason` is set exactly when `status` is `unknown` or `refused`.
- `id` is the ledger id when one exists; `proof` is the checkable support.
- `value` and `threshold` appear only for those shapes.
- `answer` stays for humans and debugging. It is **not** the agent contract.

Both paths obey it. The profile path adds the same `status`, `reason`, and
`rows` on top of its existing profile keys, and a refusal is JSON there too —
before this, `ask --json` on a profiled document printed a sentence.

## Alias

`./rheo` is a shell alias for `./rheo-llm` while the rename is pending
(`0026` is the naming rule; a rename decision is separate). It resolves the
checkout, so it works from any directory.

## Deferred

`rheo-agent plan/run --json`. Trigger: an agent driving the plan/run loop; today
the agent shell is better than the catalog.

## Falsifier

An agent with this payload still parses `answer`, or accepts an empty `rows`
with status `unknown` as an answer. Then the interface is wrong and the next
move is a protocol the agent cannot misread — not more capability.
