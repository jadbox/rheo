# Phase 10 Neon prompt — Super-Compiler Codegen

Read-only design review for Phase 10 in the Rheo project. The measured
`report ./crates` (the changelog the phase must turn into proposals) finds:

- bodies **5,126 accepted, 39 operations (0.76%)**, 0 fusion sites;
- 1 architecture contradiction: `docs/whitepaper.md:555` ("the engine does
  not link a plugin") vs `crates/rheo-read/Cargo.toml:16` (`rheo-read ->
  plugin-lsp`);
- 168 missing public tests; 3 duplicate groups; 1 cross-owner duplicate
  (`rheo-read` `reason_code` x3); 0 contract pairs, 4 refusals;
- `docs/whitepaper.md` is the spec; `rheo-read` uses
  `plugin_lsp::tested::scan_workspace` at `crates/rheo-read/src/ops.rs:1136`
  for the `public_tested` structural check. `plugin-lsp` depends only on
  `plugin-api`; `tested.rs` is 335 lines and uses `constants::scan`,
  `json::Value`, and `search::source_files`.

Two questions (answer exactly these, cite the source/paths you rely on):

1. For the `rheo-read -> plugin-lsp` contradiction, which is the smallest
   sound fix: (a) move the pure `tested::scan_workspace` scanner into the
   engine (`rheo-reason`) and have both `plugin-lsp` and `rheo-read` use it;
   (b) move the `public_tested` structural check to the CLI/host where plugin
   linking is allowed; or (c) declare the finding a scope false positive
   because the whitepaper's rule binds `rheo-reason`, not `rheo-read`? Give
   the exact spec sentence you rely on and the one test/oracle that would
   falsify your choice.
2. For Phase 10's proposal IR, is the smallest sufficient row
   `{id, kind delete|update|generate, spec citation, code citation, unified
   diff, basis}` with preview-first `and save`/`--yes` and per-change accept,
   or does the proposal need a `Complex` pack from the start? Name the first
   falsifier that would force the pack.

Attachments: `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`,
`docs/plantools.md`, `docs/decisions/0201-smart-personality.md`.
