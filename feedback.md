# Feedback — 2026-12-12

## MCP call path

`rheo_ask` from OpenCode still fails before reaching the adapter:

```text
Error: rheo: No such file or directory (os error 2)
```

The likely cause is the `mcp.rheo` command resolving to a missing binary
(`target/release/rheo` is absent; `target/debug/rheo` exists). The MCP server
should report the attempted path and fall back to the workspace debug binary,
or the config should name the built path explicitly. A bare `No such file or
directory` is indistinguishable from a missing source file.

## WGSL works (CLI)

After rebuilding `rheo-lde`, the CLI audits WGSL:

```text
rheo ask "audit crates/rheo-dzog-render/src/room.wgsl" --root .
crates/rheo-dzog-render/src/room.wgsl: 214 functions, 214 explained, 0 refused
```

It explains `pulse_response`, `material_form_height`, and `glass_shade_for_hit`
with their mechanism calls. This was useful as a structural census of the
shader. The flat water function it also explained was removed after the test;
the audit did not flag it as unused, which is a limitation of the census act.

Rust audits were also clean: `pavilion.rs` 5/5, `play.rs` 153/153, 0 refused.

## Small friction

- Running from `rheo-lde` with `--root <dzog3d>` and a relative source
  (`crates/...`) reported `not a file or a directory`; the source resolves
  against the cwd, not `--root`. Running from the repo root fixed it. Either
  resolve source against `--root` or say so in the error.
- `audit` is a census, not a semantic contradiction check: it explained the
  dead flat-water function without flagging it as unused. That is acceptable
  for the stated act, but a “shadow”/unused verdict would have caught it.
- The WGSL adapter is read-only; it does not parse shader semantics (e.g. that
  a panel material path never reaches `hit.synth`). The function explanation is
  still a useful index.

## Request

Keep the WGSL adapter. Make the MCP binary path self-diagnosing, and expose
the same WGSL audit through `rheo_ask` once the server starts.
