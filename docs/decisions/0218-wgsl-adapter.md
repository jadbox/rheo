# 0218 — WGSL is a read-only adapter with a manual

Status: landed 2026-12-12.

The dzog3d agent asked for `rheo ask "audit crates/…/room.wgsl"`. WGSL is
Rust-shaped for the statements the engine already reads (`fn`, `let`, `if`,
`for`, `return`), so the cheapest correct projection is a **syntax adapter**,
not a shader compiler and not a second law.

## The boundary

- `rheo-wgsl` owns three things: a lexer (line comments and **nested** block
  comments), a block splitter (`fn name(…) { … }` through the matching brace),
  and an entry-point table (`@vertex`, `@fragment`, `@compute`). It has no law.
- `rheo-code::Language::Wgsl` advertises **`Read` only**. `check`, `optimize`,
  `rebuild`, and `synthesize` refuse with the true capability: `WGSL reads`.
  A shader rewrite has no oracle here, so claiming one would be a guess.
- The body sentence is the shared Rust reader applied to a Rust-like dialect:
  the adapter supplies the slice, the engine supplies the mechanism. A body
  the reader does not know is a named refusal, never an invented sentence.
- The declaration contract parses the `fn` header and prints the return type
  verbatim (`vec4<f32>`, `f32`); it does not map a shader type to a guessed
  Rust kind.

## The manual

The Tour of WGSL (Google, BSD-3-Clause, commit `cffb757`) is assembled into one
48 KB markdown and added once:

```bash
rheo add tour-of-wgsl.md --name tour-of-wgsl
rheo ask tour-of-wgsl "what is an entry point?"
```

The library is global (`~/.config/rheo-llm/library`), not committed. The W3C
specification is the normative reference, but it is HTML with no canonical
PDF; the Tour is the practical markdown manual.

## Measured

- `dzog3d/crates/rheo-dzog-render/src`: **14 WGSL files, 261 functions, 0
  refused**; `room.wgsl` **214 / 214**, 1.05 s.
- `check …:pulse_response` → `check` has no WGSL pass yet; WGSL reads.
- Tests: `rheo-wgsl` 4 (nested comments, slices, entry points, a brace in a
  comment), `rheo-code` 1 (adapter + audit), `rheo-cli` `wgsl` 2 (audit,
  check refusal); clippy 0.

Falsifier: a `fn` inside a nested comment is read as a definition, a body is
explained as a mechanism it does not contain, or `audit` reports a shader
function as refused with no named cause.
