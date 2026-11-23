# 0116 — A concise answer before the ledger projection

**Status:** Accepted (2026-11-23, measured).
**Context:** `How did Namri die?` printed the plan and the `explicit deaths`
projection, but the user had to read the ledger to find the answer, the origin,
and the page. A relation label is not an answer.

## Law

Every text answer opens with a concise block before the detailed projection:

- **Single row:** `answer: <entity> — p<page>`, then one line for the relation
  and quote, and — when the question was a manner question — the origin entity
  and its context sentence.
- **Several rows or a count:** `answer: <n> <relation label>`, then up to six
  `Entity (pN)` entries and `(+N more)`.
- **Entities:** `answer: <n> <entity label>`, then the first three displays.
- **No rows:** `answer: no attestation for <label>`.
- The block is text-only; `--json` already carries `relations[].events[]` and
  `origin`. The detailed projection, caveats, and certificate fields are
  unchanged below it.

## Measurement

| check | result |
|---|---|
| `Who died in Dune?` | `answer: 6 explicit deaths` + six `Name (pN)` entries, then the cited rows |
| `How did Namri die?` | `answer: Namri — p151`, `death: "The Fremen ... fell."`, `origin: Gurney Halleck — p151 — "…knife…"` |
| `Who are the main characters and who died by the end?` | entity count block, relation count block, then the intersection |
| workspace | **500 tests**, strict-green; daily 25/25 |

## Boundary and falsifiers

- The summary is a projection of the same rows; it adds no fact.
- A multi-row answer never prints only its first row as if it were the answer.
- JSON does not gain a second, divergent answer.

**Falsifiers:** a summary says one entity when the ledger has several; a
summary line cites no page; the detail block changes.

## Sources

- `src/bin/rheo-llm/ask.rs` (`print_text`).
- `tests/ask.rs` (profile answers, intersection).
