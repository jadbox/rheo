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
  comment), `rheo-code` 1 (adapter + audit), `rheo-cli` `wgsl` 7 (audit,
  binding cross-check, check refusal, write refusal); clippy 0.

## The compile-time review

Perplexity's answer was blunt: there is no universal WGSL construct that
reliably costs 10x across Tint, Naga, and drivers. The defensible factors are
source size, **unused generated helpers**, array copies, and dynamic indexing;
long functions and deep nesting are hypotheses to measure.

`audit` now prints a review census for WGSL when it is notable (an unused
helper, a function >= 100 lines, or depth >= 5):

```text
review (compile-time factors): 214 functions, 6 unused, max 286 lines, max depth 8
  unused (unreachable from an entry point): ray_aperture, plane_t, in_rect, thin_transmitted, dielectric_reflected, capture_normal
  largest: shade 286, surface_split_mode 262, fs_base 197, observed_glass 166, resolve_shade_out 117
  deepest: shade 8, fs_base 6, gi_coarse_update 6, glass_shade_for_hit 6, holon_bevel_normal 6
  dynamic index reads 219 · array<> 11 · textureSample 14
  structs by value 37 · largest Hit 23 fields
  a review list, not a measured 10x; benchmark the pipeline
```

`unused` means **unreachable from a stage entry point**, not merely "no direct
caller": a helper called only by a dead helper is dead too. The 100-line,
depth-7, and 8-struct-copy thresholds are **review heuristics**, named in the
code; they are not measured limits and the census never refuses a file. The review is a worklist: remove an unused helper, split the 286-line
`shade`, pass only the fields a helper needs instead of the 23-field `Hit`, then
measure the pipeline cold-cache on the target.

The full `../dzog3d` corpus (15 files, 261 functions) has **8 unused**,
`room::shade` **286 / depth 8**, `observed_comp::fs` **264 / depth 9**,
`gi_cascade_sparse` 120, and **38 by-value struct params** (largest `Hit`, 23
fields). Those are the review list.

**What is not guarded, deliberately.** A derivative or `textureSample` in
divergent control flow, and a barrier in a non-uniform path, are rejected by
the WGSL uniformity analysis; a lexical guard would duplicate the validator and
false-positive on uniform conditions. Dynamic indexing is proper WGSL (and
often necessary), so it is counted, never warned. The two `while` loops in the
corpus are bounded by a stack depth; an `if`-free lexical "unbounded loop"
warning would be noise. No `const` array tables and no barriers exist in the
corpus.

**Binding windows are cross-checked when declared.** `audit` reads each
`var<uniform|storage> name: array<T, N>` binding. When the comment above it names
a `MAX_*` constant (the shader's own statement of the host relation), the audit
resolves that constant in the sibling `.rs` and prints `match` or `MISMATCH`
with the file and line. A binding with no named constant is reported `host
unknown`; the audit never invents the relation. Real `room.wgsl`: `spheres`
`array<Sphere, 512>` against `MAX_SPHERES = 512` at `room.rs:129` is a match;
the other six array bindings name no host cap. Fixture: 32 against 128 is a
`MISMATCH`, 128 is a match. The check is **count-only**; per-element size,
alignment, and upload stride belong to the host's `naga` layout test (FieldChart
has one, Sphere does not), not to this audit.

Falsifier: a `fn` inside a nested comment is read as a definition, a body is
explained as a mechanism it does not contain, or `audit` reports a shader
function as refused with no named cause. For the review: a function called only
from a dead helper is reported used (the scan is not a reachability proof), or
an unused helper is missed because a call sits in a comment (the mask prevents
that). For a binding: a comment above a previous binding is stolen, or a
mismatch is printed as a match.
