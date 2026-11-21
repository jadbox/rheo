# 0026 — Naming: rheo-reason engine, rheo-llm interface

**Status:** Accepted (naming, 2026-11-21).
**Context:** The project was called `rheo-llm`, but the engine is an exact
provenance-native reasoner and the language-model work is a separate translator
and admission layer. One name for both hid the boundary.

## Rule

- **`rheo-reason`** names the engine crate: syntax, canonical complex, closure,
  intervals, retraction, branches, proof DAG, `.rheom`, and the reasoner CLI
  utilities.
- **`rheo-llm`** names the interface: the `rheo-llm` binary, the translator,
  the definitional gate, and the model proposer.
- The repository directory and product remain `implicate_order/rheo-llm`.
- The Cargo package is `rheo-reason`; library imports use `rheo_reason`.
- The binary name and all CLI examples remain `rheo-llm`.
- The translator remains in the same crate for now. A separate `rheo-llm`
  crate is justified only when the interface has its own dependency or release
  boundary.

## Evidence

```text
$ cargo check --all-targets
Checking rheo-reason v0.1.0 ...
$ cargo run --quiet --bin rheo-llm -- tests/gold/schema-line-predicate.rhl
rheo-llm: ... line 4: fact uses undeclared predicate `nope`
```

All tests import `rheo_reason`; the CLI still reports `rheo-llm`.

## Falsifiers

- A library user must import `rheo_llm` to reach the engine.
- Documentation calls the engine `rheo-llm` or the interface `rheo-reason`.
- The package and the binary drift onto two incompatible version histories
  without a released interface crate.

## Consequences

- The name states the architecture: one engine, one interface, one ledger.
- `docs/whitepaper.md` is the `rheo-reason` design; CLI examples remain
  `rheo-llm`.
- A future crate split is an interface concern, not an engine rename.
