# 2026-12-06 — Receipt: a HUD plate shorter than its glyphs

## Finding

`implicatemodel/crates/rheo-hd/src/hud.rs:104` documents:

> Create a renderer. Panics if a field does not fit the plate.

The body (`:105-112`) asserts `rows > 0 && rows <= height` and the **horizontal**
fit only. The renderer draws a five-row glyph from
`y0 = height - rows + 3` (`:156`) and indexes `y * width + x` (`:178`). For
`rows < 3 + 5 = 8`, `y0 + 4 >= height`, so the render panics out of bounds
instead of `new` refusing the plate. Doc and body disagree; the failure moves
from the constructor to the render.

## Red before the fix

Test added to `crates/rheo-hd/tests/hud_state_render_hd.rs`
(`new_rejects_a_plate_short_of_its_glyphs`, fields `[4, 20, 36]` are valid
horizontally, `rows = 1`):

```
$ cargo test -p rheo-hd --test hud_state_render_hd new_rejects_a_plate_short_of_its_glyphs
---- new_rejects_a_plate_short_of_its_glyphs stdout ----
note: test did not panic as expected at crates/rheo-hd/tests/hud_state_render_hd.rs:113:4
test result: FAILED. 0 passed; 1 failed
```

The missing assertion is the cause: the constructor accepted the plate.

## Fix

```rust
assert!(
    rows >= 3 + HD_FONT[0].len(),
    "HUD rows must fit the digit glyphs"
);
```

Green:

```
$ cargo test -p rheo-hd --test hud_state_render_hd
running 2 tests
..
test result: ok. 2 passed; 0 failed
$ cargo test -p rheo-hd
test result: ok. 2 passed; 0 failed
```

The existing 12-row tests stay green; the threshold is the glyph height
(`HD_FONT[0].len() = 5`) plus the 3-row offset.

## Receipt

| Field | Value |
|---|---|
| Doc citation | `implicatemodel/crates/rheo-hd/src/hud.rs:104` |
| Body citation | `:105-112`, render `:156` |
| Pre-fix file digest | `c759402a1a866f30` (SHA-256 prefix) |
| Test file digest | `13b2888f2c76de63` |
| Worktree branch | `rheo/hud-rows` (detached worktree at `/tmp/opencode/rheo-hd-fix`) |
| Commit | `3e0b5d54` |
| Diff | +14 lines (6 source, 8 test) |
| Red→green | `should_panic` failed → 2/2 green |
| Merged/pushed | **no** — local branch only, pending authorization |

## Boundary

- The engine’s contract checker returned `Satisfied` for the constructor because
  it saw the existing `assert!`; it did **not** auto-locate this mismatch. The
  finding is manual, from the P1 survey, and the receipt is the test.
- The authoritative side is the doc (the plate must fit its glyphs); the fix
  enforces it rather than rewriting the doc to promise an out-of-bounds panic.
- Falsifier: a `rows = 7` plate constructs, or a valid `rows = 8` plate is
  refused.

## P0 measurement (same session)

The `definitional-subsumption` index (conclusions keyed by subject/verb/head)
was measured on the Undivided: **106.4 s** versus the current **107.7 s** —
within noise, not a win. The 23.5 s earlier baseline used a **stale
`target/debug/rheo-read`**; the current code is ~107 s. The scan is not the
dominant cost; profile before rewriting. The patch was reverted.
