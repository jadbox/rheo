# 0120 — One composition root and an explicit sandbox

**Status:** Accepted (2026-11-23, measured).
**Context:** `0119` left two structural issues: the engine package linked every
plugin, so `rheo-read` transitively built the LSP and bash clients it never
used; and `run_sandboxed` silently fell back to plain `bash` when `bwrap` was
absent. Both are boundaries, not features. This decision moves the CLI out of
the engine and makes the sandbox a declared policy.

## Law

1. **The engine is a library.** `rheo-reason` depends on `rheo-algebra` and
   nothing else. It has no CLI bin and no plugin dependency.
2. **`rheo-cli` is the composition root.** It owns `ask`, `agent`,
   `plugin_host`, `cmd_help`, `library`, `repair`, `plugins`, the `rheo-llm`
   binary, and the CLI integration tests. Plugin registration and answer
   routing live here.
3. **The reader is a query library with its own binary.** `rheo-read` may use
   `plugin-api`, `plugin-calc`, and `plugin-lp`; it does not build `plugin-bash`
   or `plugin-lsp`.
4. **The sandbox is a policy.** `SandboxPolicy::{Bwrap, None}` is carried by
   `StepHost` and `Verifier::check`. `Bwrap` is the default and refuses when
   `/usr/bin/bwrap` is missing. `None` is reachable only through the explicit
   `--allow-unsandboxed` flag.
5. **The policy is reported.** Text approval prints `sandbox: bwrap|none`;
   execution, read-only, and confirmation JSON carry `sandbox`; the verifier
   uses the same policy.
6. **No silent downgrade.** A missing sandbox is an error, not a different
   execution model. A plan that ran under `none` is labelled as such.

## Measurement

| check | result |
|---|---|
| `cargo tree -p rheo-reason` | `rheo-algebra` only |
| `cargo tree -p rheo-read` | no `plugin-bash`, no `plugin-lsp` |
| `cargo build --workspace` | clean |
| `cargo test --workspace` | 120 suites, 0 failures |
| strict gate (`RHEO_REQUIRE_INPUTS=1`) | passes |
| `cargo clippy --workspace` | clean |
| `./rheo-llm version` | `rheo-llm 0.1.0` (wrapper points at `crates/rheo-cli`) |
| `sandbox_policy_is_explicit` | default JSON `"sandbox":"bwrap"`; `--allow-unsandboxed` JSON `"sandbox":"none"` |

## Consequences

- `rheo-reason` can be built and tested without a Rust toolchain client.
- New action, pre, fallback, or verifier plugins have one home: `rheo-cli`.
- The standalone `rheo-read` binary still answers document and math questions;
  it is not the composition root.
- `scripts/install.sh` and the `rheo-llm` wrapper address the CLI package.
- `AGENTS.md` and `README.md` name `rheo-cli` in the build and crate maps.

## Falsifiers

- `rheo-reason` depends on any plugin crate.
- `rheo-read` transitively builds `plugin-bash` or `plugin-lsp`.
- A missing `bwrap` runs `bash` without an explicit flag.
- An action plan reports no `sandbox` field.
- The verifier uses a different policy than the plan.
- A new CLI surface lands in `rheo-reason` instead of `rheo-cli`.
