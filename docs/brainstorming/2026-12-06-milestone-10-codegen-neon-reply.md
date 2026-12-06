### 1. The `rheo-read -> plugin-lsp` contradiction: choose **(b)**

**Recommendation: (b) Move the `public_tested` structural check to the CLI/host (`rheo-host` / `rheo-cli`) and drop `plugin-lsp` from `crates/rheo-read/Cargo.toml`.**

#### Exact spec sentence relied on (plus one factual correction to the prompt)

The prompt's parenthetical conflates line 553 with line 555 of [whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L553-L555):

- Line 553 states the engine rule: `"The dependency rule is strict: **the engine does not link a plugin.**"`
- Line 555 — the exact line cited by `report ./crates` and matched verbatim by `NO_LINK` in [arch.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L15-L27) — explicitly binds `rheo-read`:
  > ``The CLI package owns tool integration; the reader package owns document extraction and query. `rheo-read` does not build the LSP or bash clients.`` ([whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L553-L555))

This is reinforced by:
- The architecture table at [whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L535), which lists `rheo-read`'s dependencies as `engine, plugin-api, calc/LP, math` (no `plugin-lsp`).
- Law 3 and the falsifier in [0120-composition-root-and-sandbox.md](file:///tmp/opencode/rheo-crossowner/docs/decisions/0120-composition-root-and-sandbox.md#L18-L20) and [L56](file:///tmp/opencode/rheo-crossowner/docs/decisions/0120-composition-root-and-sandbox.md#L56): *"`rheo-read` may use `plugin-api`, `plugin-calc`, and `plugin-lp`; it does not build `plugin-bash` or `plugin-lsp`"* — falsified whenever `cargo tree -p rheo-read` transitively builds `plugin-lsp`.

#### Why (b) beats (a) and (c)

- **(c) is unsound / false on the spec.** Line 555 binds `rheo-read` by name, not `rheo-reason`. Even [0184-reader-scanner.md](file:///tmp/opencode/rheo-crossowner/docs/decisions/0184-reader-scanner.md#L16-L40), which tried to narrow "LSP client" to `plugin_lsp::client`, never updated [whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L555), cannot satisfy Decision 0120's `cargo tree -p rheo-read` gate (Cargo still builds all of `plugin-lsp`), and conceded that dropping `plugin-lsp` from `rheo-read` is cleaner.
- **(a) violates three core boundaries.**
  1. **Language neutrality** ([whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L104-L110), `AGENTS.md` rule 13): [tested.rs](file:///tmp/opencode/rheo-crossowner/crates/plugin-lsp/src/tested.rs#L100-L206) is a Rust-only token scanner (`"rs"`, `"fn"`, `"pub"`, `"#[test]"`, Rust keywords). Putting a Rust-syntax scanner into `rheo-reason` violates the language-neutral engine law.
  2. **Engine I/O boundary** ([whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L31-L33), [L98-L102](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L98-L102)): `scan_workspace` walks directories and reads files via [search.rs](file:///tmp/opencode/rheo-crossowner/crates/plugin-lsp/src/search.rs#L262-L300) and `std::fs::read_to_string`; `rheo-reason` is the pure library, while CLI/host is the impure boundary.
  3. **Plugin isolation** ([whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L538), [L548](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L548), [crates/plugin-lsp/Cargo.toml](file:///tmp/opencode/rheo-crossowner/crates/plugin-lsp/Cargo.toml#L9-L10)): `plugin-lsp` currently depends **only** on `plugin-api`. Having `plugin-lsp` call `rheo-reason` adds a brand-new `plugin-lsp -> rheo-reason` edge (pulling `rheo-algebra`, `rheo-math`, `unicode-segmentation` into a plugin) and forces moving or duplicating [constants.rs](file:///tmp/opencode/rheo-crossowner/crates/plugin-lsp/src/constants.rs#L1-L40) (`scan`) and [search.rs](file:///tmp/opencode/rheo-crossowner/crates/plugin-lsp/src/search.rs#L262-L300) (`source_files`).
- **(b) is minimal and removes duplicate ownership.**
  - [ops.rs:1136](file:///tmp/opencode/rheo-crossowner/crates/rheo-read/src/ops.rs#L1136) (`plugin_lsp::scan_workspace(root)?`) is the **only** `plugin_lsp` call anywhere in `crates/rheo-read/`.
  - Both [crates/rheo-host/Cargo.toml](file:///tmp/opencode/rheo-crossowner/crates/rheo-host/Cargo.toml#L14) and [crates/rheo-cli/Cargo.toml](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/Cargo.toml#L29) already depend on `plugin-lsp`, and [arch.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L122-L160) (`test_findings`) **already** runs `plugin_lsp::scan_workspace` + `ComplexProgram::missing_tests()` inside `rheo-cli`.
  - No integration test invokes `rheo-read --public-tested` ([rheo-read.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-read/src/bin/rheo-read.rs#L957), [L2135-L2137](file:///tmp/opencode/rheo-crossowner/crates/rheo-read/src/bin/rheo-read.rs#L2135-L2137)), and top-level `policy-check` on `rheo` was already retired ([main.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/main.rs#L112)). Removing `plugin-lsp` from [crates/rheo-read/Cargo.toml](file:///tmp/opencode/rheo-crossowner/crates/rheo-read/Cargo.toml#L16), keeping `core_cpu_only`/`workspace_members` in `ops::check_structural`, making `rheo-read --public-tested` refuse with a `next` pointing to `rheo`, and owning `public_tested` in `rheo-host`/`rheo-cli` flips the contradiction to a satisfied hypothesis in [arch.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L612-L624) (note: [arch.rs:486-503](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L486-L503) will update from expecting the contradiction to expecting it clean, while the seeded regression test at [arch.rs:451-483](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L451-L483) stays live).

#### The one test / oracle that would falsify (b)

- **Executable gate oracle:** Assert together that (1) `cargo tree -p rheo-read` contains **no** `plugin-lsp` and `arch::findings(&workspace_root)` reports **0** `rheo-read -> plugin-lsp` contradictions, **and** (2) the relocated CLI/host `public_tested` check passes all four seeded fixtures currently at [ops.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-read/src/ops.rs#L6545-L6620) (uncovered `pub fn`, covered `pub fn`, backtick-scoped `in \`crates/a\``, invalid-scope refusal) while `rheo-read --public-tested` refuses by name with a concrete `next` rather than exiting 0 silently.
- **Design falsifier of choosing (b):** If a required standalone `rheo-read` consumer (without `rheo-cli`/`rheo-host`) must execute Rust `--public-tested` scans directly, (b) is falsified — though even then the sound fix would be a tiny pure scanner crate or adapter seam, still **not** (a) into `rheo-reason`.

---

### 2. Phase 10's Proposal IR: flat row first (with two small safety fields), **not** a `Complex` pack from the start

**Verdict:** Start with the flat proposal row projected into the shared [Envelope](file:///tmp/opencode/rheo-crossowner/crates/rheo-effect/src/lib.rs#L906-L950) (`Body::Rows` / `Body::Plan`), **not** a `Complex` pack for proposals — **provided** the row carries a content-hash staleness pin and an explicit oracle handle alongside the six named fields.

#### Why no `Complex` pack for proposals from the start

1. **The upstream judgments are already in `ComplexProgram`.** In `report ./crates`, [arch.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/arch.rs#L61-L160) and [project.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/project.rs#L403-L556) already prove `arch_contradiction`, `missing_test`, `contract_pair`, `workspace_orphan`, and `arch_hypotheses` inside [ComplexProgram](file:///tmp/opencode/rheo-crossowner/crates/rheo-reason/src/project_complex.rs#L130) and project them into two-citation [CrossDerivation](file:///tmp/opencode/rheo-crossowner/crates/rheo-cli/src/project.rs#L84-L122) rows. Re-ingesting rendered proposals into a second `Complex` pack with no cross-proposal inference rules duplicates execution models (`AGENTS.md` rule 10) and adds a prerequisite inventory without a modeling obligation ([philosophy.md](file:///tmp/opencode/rheo-crossowner/docs/philosophy.md#L169-L185)).
2. **Same precedent as Milestone 11 and `TransformSpec`.**
   - [0201-smart-personality.md](file:///tmp/opencode/rheo-crossowner/docs/decisions/0201-smart-personality.md#L116-L120) explicitly keeps `ResponseKind` as a flat data table and defers lifting into `ComplexProgram` until a surface needs to *query* cross-row relations.
   - [plantools.md](file:///tmp/opencode/rheo-crossowner/docs/plantools.md#L258-L331) and [crates/rheo-code/src/transform/mod.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-code/src/transform/mod.rs#L45-L73) keep diffs, byte spans, and `before_hash` in typed structs (`Plan` / `Certificate`) rather than function-free Datalog atoms ([whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L360-L364)).
3. **Minimal hardening of the 6-field row (still flat, no `Complex` needed):**
   The six fields `{id, kind: delete|update|generate, spec_citation, code_citation, unified_diff, basis}` with preview-first `and save`/`--yes` ([intent.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-code/src/transform/intent.rs#L51-L58)) and per-change `accept` are almost sufficient, but two existing live contracts require two tiny additions (or bundling `Plan` inside the row):
   - **`before_hashes` (file digest map per touched path):** required by [transform/mod.rs](file:///tmp/opencode/rheo-crossowner/crates/rheo-code/src/transform/mod.rs#L60-L61), [L232-L238](file:///tmp/opencode/rheo-crossowner/crates/rheo-code/src/transform/mod.rs#L232-L238) so a later `accept 3` refuses `stale` if the file changed after preview (and enforces frozen-path digests, `AGENTS.md` rule 30).
   - **`oracle` (declared verification command/postcondition or `Refused` for unproven generation):** required by [whitepaper.md](file:///tmp/opencode/rheo-crossowner/docs/whitepaper.md#L63-L66) and [tasks.md](file:///tmp/opencode/rheo-crossowner/tasks.md#L73) falsifier ("an accepted change that fails its oracle"); plus making `id` deterministic from `(kind, spec_citation, code_citation)` so re-running preview does not shift `accept 3` onto a different edit.
   - Single-finding multi-file edits (like moving `scan_workspace` out of `ops.rs` *and* deleting `plugin-lsp` from `Cargo.toml`) should be **one** proposal with a multi-file `unified_diff`, not two separate rows.

#### The first falsifier that would force a `Complex` pack over proposals

**Cross-proposal semantic conflict or transitive prerequisite across *different* files under selective `accept`:**

> **Falsifier fixture:** A single `report` produces two **separate** proposals from two different laws that edit **disjoint files** (so `before_hash` staleness checks pass for both):
> - `P1` (`delete`, from duplicate/dead-code law): removes `pub fn foo` in `crates/a/src/lib.rs`.
> - `P2` (`generate`, from `missing_test` law): adds `#[test] fn tests_foo()` calling `foo` in `crates/a/tests/foo.rs`.
>
> *(Equivalent prerequisite case from `report ./crates`: `P1` extracts shared `reason_code` helper in one file while `P2..P4` rewrite its 3 cross-owner call sites in other files.)*
>
> When the user runs `accept 1, 2` (or accepts `P1` and leaves `P2` pending, or accepts `P2` without its prerequisite `P1`), every flat row has valid two-sided citations, disjoint file hashes, and a valid individual diff — **yet the accepted subset fails to compile or leaves `P2` live on a deleted symbol.**

As long as Phase 10 either (a) bundles each logical fix as one atomic multi-file proposal and re-runs `report` after each `accept`, or (b) applies one proposal at a time, the flat row + `before_hashes` + `oracle` is sound and sufficient. **The moment Phase 10 supports multi-select `accept 1, 3` or persistent multi-turn proposal queues where distinct proposals can invalidate, subsume, or require one another across files** (or users query *"which proposals conflict with / require `#3`?"*), that falsifier trips and forces lifting proposals into `ComplexProgram` (`proposes`, `deletes_symbol`, `requires`, `conflicts`, checked via closure/retraction/`BranchView` before any write).
