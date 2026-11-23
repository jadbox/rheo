# 0117 — Post-edit compiler gate and repair round

**Status:** Accepted (2026-11-23, measured).
**Context:** An edit could be applied and reported `ok` without the project
compiling. rustc's JSON diagnostics include machine-applicable spans (and
`help` children such as "make this binding mutable" or "use std::fs;"), so the
compiler can drive a bounded repair plan instead of leaving the user to read
the errors.

## Law

1. **The gate follows code edits.** After a plan with at least one `Edit` step,
   if the workspace has a `Cargo.toml` and `--no-verify` is absent, the host
   runs `cargo check --message-format=json` in the same sandbox as the shell
   steps.
2. **Only errors fail the gate.** Warnings are ignored. `cargo` must be on
   `PATH`; a non-zero check with no compiler diagnostics is a hard verification
   error, not a silent pass.
3. **Suggestions become a repair plan, never an automatic guess.** A span is
   applied only when rustc marks it `MachineApplicable`, or when it is a
   `help` child with no applicability field (the E0384 `mut` insertion and the
   E0433 `use std::fs;` shape). Other suggestions are ignored. The repair edit
   is printed with `- old` / `+ new` and needs approval; `--yes` applies it.
4. **Bounded rounds.** At most two repair rounds. Each round re-runs
   `cargo check`. If a check has no applicable suggestion, or the bound is
   reached, the remaining errors are printed and the plan exits 1.
5. **One oracle.** The compiler's JSON byte offsets (`byte_start`/`byte_end`)
   become UTF-16 positions; edits are grouped per file and overlap is resolved
   first-wins. No second parser and no model-invented fix.
6. **Language-server quick fixes are the second source.** When rustc offers no
   applicable suggestion, the host asks the language server for
   `textDocument/codeAction` at the primary span, with the compiler diagnostic
   and `only: ["quickfix"]`. Actions with edits are ranked: the server's
   `isPreferred`, then `Import …` actions, then the shortest edit that mentions
   the unresolved identifier (`std::fs` before `std::os::linux::fs`). The
   request is standard LSP; only the diagnostic producer is Rust-specific.
7. **A gate that cannot run is failed, not skipped.** A missing `cargo`, a
   non-zero check with no compiler diagnostics, or an unavailable code-action
   server produces `status: failed` with a note; `skipped` is reserved for a
   plan with no edit or `--no-verify`.
8. **The surface is explicit.** Text mode prints `verify: cargo check: …`, the
   diagnostics, and `repair:`. JSON carries
   `"verification":{"status":"ok|failed|aborted|skipped","rounds":N,"errors":[…]}`;
   accepted repair edits also appear in `edits`. `--no-verify` skips the gate.

## Measurement

| check | result |
|---|---|
| replace `add` with an immutable reassignment | `verify: cargo check: 1 error` E0384; repair inserts `mut `; re-check ok; exit 0; file has `let mut total` |
| same replacement followed by an explicit `cargo check` | the check step fails, but the gate still runs, repairs, and re-checks; exit 0 |
| replace `add` with `fs::write` without an import | E0433; repair inserts `use std::fs;` from the compiler's help span; re-check ok |
| replace `add` with `1 + true` | E0277 with no applicable fix; errors printed, `no compiler-suggested fix`, exit 1 |
| synthetic E0433 with no rustc suggestion | rust-analyzer returns `Import std::fs`; the repair applies it, `cargo check` passes (module test) |
| `--no-verify` on the same broken edit | no check, exit 0, file left broken |
| `--json --yes` repair | `verification.status=ok`, `rounds=1`, both the edit and repair in `edits` |
| `cargo test -p rheo-reason --bin rheo-llm` | 34 passed, including diagnostic parsing, quick-fix ranking, and the live LSP fallback |
| `cargo test --test cli` | 36 passed, including repair, import repair, no-suggestion failure, and `--no-verify` |

## Boundary

- Verification runs only for plans that contain an LSP edit and only for a
  project with `Cargo.toml` at the root.
- The compiler suggestion path is rustc-specific. The fallback uses standard LSP
  quick fixes, so another language server can supply them when its compiler
  diagnostics are wired in; the gate itself is still cargo/Rust, and a
  `Verifier` capability is deferred in `0118`.
- Fixes that need semantics beyond both sources (wrong type, missing method)
  stop at the errors.
- Warnings never fail; a warning-only change is `ok`.
- Repair edits are not re-planned through the LSP clause grammar; they are
  compiler suggestions with a preview and approval.
- The sandbox blocks network; a dependency fetch failure surfaces as a
  verification error with cargo's stderr.

**Falsifiers:** a check that passes with compiler errors; a non-machine
suggestion applied automatically; a repair without a preview/approval; more
than two repair rounds; a warning failing the gate; a failed check exiting 0.
