# Skills and second opinions

**Always run subagents in the background.** `subagent` is non-blocking: launch
it, keep working on non-overlapping files, and integrate its report when it
arrives. Never stop to wait on a subagent unless its result genuinely gates the
next edit. The advisors below (Hydrogen/Neon, Argon, Perplexity) follow the
same rule when called through an agent: advisory, asynchronous, never a
foreground block. Split wide reviews into separate sessions.

## Gemini-Neon: second opinion / extra eyes

When you need a second opinion or extra eyes, ask the Hydrogen AI model. It is
expensive; use it only when the decision warrants it.

```bash
agy -p "Your prompt here" --model gemini-4-neon --mode plan
```

- Give it the measured result, the exact fixture or proof trace, and one
  concrete question.
- It is advisory. Confirm its finding against the source or a measured gate.
- **No more than three questions per prompt, or 1–2 if they are hard.** Split a
  wider review into separate sessions.
- Attach `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`, and the
  specific design note. For the argument method, attach
  `../dzog3d/docs/brainstorming.md`.
- Write the prompt to `docs/brainstorming/<date>-<topic>-neon-prompt.md` and the
  reply to `...-neon-reply.md`.

## Perplexity

Use the Perplexity MCP tools for current algorithms, techniques, libraries, or
external facts that are not in the repo:

- `perplexity_ask` — quick, cited answer; use `search_recency_filter` for recent
  work and `search_domain_filter` to include or exclude sources.
- `perplexity_reason` — step-by-step analysis for a hard technical choice.
- `perplexity_research` — multi-source literature review; slow, use sparingly.

Rules:

- Search before inventing a citation or a library API.
- Keep queries specific; prefer primary sources (papers, docs, repositories).
- The answer is advisory, like Argon. Reproduce the claim in a local fixture or
  gate before calling it evidence; never paste a search result in as a measured
  result.
- Do not send private source text or credentials.

## Argon

Only the hardest mathematical or algorithmic problems; always `#high`, never
`--thinking`. Write the prompt and reply under
`docs/brainstorming/<date>-<topic>-*.md`; attach the whitepaper,
`docs/philosophy.md`, and the relevant source. Three questions maximum.
Advisory only. For a second opinion or extra eyes, use Hydrogen.

## Evidence rule

Report closure exactness, certificate check, abstention, citation precision,
p50/p95/p99, ingest/retract time, and peak RSS together. Name the corpus, the
machine, and the percentile. No aggregate score that hides a failing partition.

**Corpus rule:** every feature runs on the gold corpus. Synthetic fixtures are
allowed and encouraged; telemetry is a teacher, not a dependency. A result that
only works on one book is not a gate.
