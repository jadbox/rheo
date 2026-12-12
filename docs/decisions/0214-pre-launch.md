# 0214 — The pre-launch state: a clean-clone smoke, a bounded MCP server, and two probes

Status: accepted. The launch gate is `scripts/release-gate.sh`; the clean-clone
proof is `scripts/smoke.sh`.

## What is proved

- **One command, six acts.** `rheo demo examples/demo` runs observe, verify,
  compact, summarize, heal, and generate on a committed crate: `acts: 6/6`,
  heal admitted, generate ok, crate suite green. The demo canonicalizes its
  `--root`, so a relative path works.
- **The MCP server cannot hang.** A request line over 8 MiB is a JSON-RPC
  error; a child gets a 300s wall-clock budget (`RHEO_MCP_TIMEOUT_SECS`
  overrides), drains both pipes on threads, and is killed and reaped on the
  deadline. A timeout is a tool result with `isError: true` and the reason.
  Test: a fake `RHEO_BIN` that `exec sleep 60` returns in ~1s.
- **The prose write gate is a frozen table.** `prose_write_gate` 9:
  contradiction and same-scope refused; different guard scope, quote,
  duplicate, pre-existing pair, and replace-removes admitted; fragment refused;
  write persists.
- **A clean clone passes.** `scripts/smoke.sh` creates a sibling worktree,
  builds the CLI to a storage target, runs the demo, and initializes the MCP
  server. The engine's `../dzog3d/crates/rheo-algebra` path dependency requires
  the worktree to be a sibling of the repo.

## The two probes

- **Natural-prose reader.** The measured floor is **0 / 2,579** derived claims
  over *The Undivided Universe*; the D1 audit is **0/100**, with modus tollens
  the strongest near-miss at **1%**. A 200-sentence audit with the existing
  rule set is the next measurement; **<5%** is the pre-declared refusal. The
  positive control remains the authored closed corpora at **41.9%**. This is a
  post-launch probe, not a launch claim.
- **Feature-level code cut.** No verified small-to-medium public target: the
  two-call Perplexity search (2026-12-11) found `rust-lang/rust` (too large)
  and `mhambre/deprecate` (unverified suite), not a product with a redundant
  feature and a green suite. The cut stays a named refusal until a user names
  a target; the census already finds candidates, and the covering test is the
  oracle.

## Process-timeout research

The standard library pattern is a `try_wait` poll against an `Instant`, then
`kill` and `wait`; the `wait-timeout` crate wraps exactly that. `fastmcp-rust`
exposes a request timeout but warns that a non-cooperative handler can exceed
the process-exit drain. `run_bounded` is the same poll-then-kill pattern,
dependency-free, with the pipes drained on their own threads so a chatty child
cannot deadlock them and be mistaken for a timeout.
