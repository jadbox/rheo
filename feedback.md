# Feedback — 2026-12-12

## Valid issues

### 1. MCP `rheo_ask` builds an argument shape the CLI rejects

`rheo_ask` with a `source` spawns:

```text
rheo ask <source> <question>
```

The CLI treats the second positional as another source, so the question is
reported as a missing file:

```text
rheo: this WGSL file. Focus on pulse_air ... is not a file or a directory
```

This happens before the WGSL adapter is reached; the adapter itself works.

Repro without MCP:

```bash
rheo ask crates/rheo-dzog-render/src/room.wgsl "Audit this WGSL file."
# -> the question is reported as a missing file
```

The one-string audit form works:

```bash
rheo ask "audit crates/rheo-dzog-render/src/room.wgsl" --root .
# -> 214 functions, 214 explained, 0 refused
```

Suggested fix in `crates/rheo-cli/src/mcp.rs`: for `rheo_ask` with a source,
build the form the parser accepts, e.g. one prompt `"audit <source>"` for
audit/review/explain, or the source as the sole positional plus a correctly
parsed `-p` question. This is the only issue that blocks the MCP tool entirely.

### 2. `rheo ask <source> -p "<question>"` also treats the question as a source

Even with the source as the first positional and the question after `-p`, the
same error appears:

```bash
rheo ask crates/rheo-dzog-render/src/room.wgsl \
  -p "Audit this WGSL file. Focus on pulse_air."
# -> "Audit this WGSL file..." is not a file or a directory
```

`--help` documents the source-plus-question form, so this is either a parser
bug or the help is wrong. Either way, the error should name the accepted order
rather than calling the question a file.

### 3. Source paths resolve against the cwd, not `--root`

Running from `rheo-lde`:

```bash
rheo ask "audit crates/rheo-dzog-render/src/room.wgsl" \
  --root /home/jdunlap/github/jadbox/implicate_order/dzog3d
# -> crates/... is not a file or a directory
```

Running the same command from the repo root works. Either resolve the source
against `--root`, or say in the error that the source is cwd-relative.

### 4. Audit is a census, not a dead-code or semantic check

The WGSL audit explained the flat-water function that was no longer called; it
did not flag it as unused. That is acceptable for a census, but a
`shadow`/unused verdict would have caught the dead path. The same limit means
the WGSL explanation cannot see that static level panels never reach
`hit.synth`; that semantic fact had to come from the renderer.

### 5. No image input

Rheo cannot read rendered frames or contact sheets yet, so visual defects
(flicker, a gray cloth sheet, a water orb that reads as glass) remain outside
the engine. This is a known scope limit, not a parser bug.

## What works

- WGSL adapter: `214 functions, 214 explained, 0 refused` on
  `crates/rheo-dzog-render/src/room.wgsl`, including `pulse_air`,
  `pulse_response`, `material_form_height`, and `glass_shade_for_hit`.
- Rust audits: `pavilion.rs` 5/5, `play.rs` 153/153, 0 refused.
- The one-string audit form and `--root .` from the repo root are reliable and
  fast.

## Requests

1. Fix the MCP `rheo_ask` argument shape (issue 1).
2. Make the documented source-plus-question form work, or update `--help` and
   the error to say one string / one positional is required (issue 2).
3. Resolve source paths against `--root`, or state the cwd rule (issue 3).
4. Add an unused/dead-function verdict to the audit (issue 4).
