# 2026-12-14 — WGSL optimize: current state and research

## Current state

The WGSL adapter is **Read-only** (`rheo-code/src/code_reader.rs`):
`optimize`, `simplify`, and `condense` refuse by name with
“optimize has no WGSL write pass yet; WGSL reads; use `summarize` for a
read-only summary or `audit` for the structural review.” `summarize` and
`audit` do work: the adapter reads functions, entry points, bindings, and
structural review facts.

`tmpagent/optimize-probe/shader.wgsl` confirms:

```text
$ rheo optimize tmpagent/optimize-probe/shader.wgsl
rheo: optimize has no WGSL write pass yet; WGSL reads; ...
$ rheo summarize tmpagent/optimize-probe/shader.wgsl
code summary: ... (2 functions, 2 explained, 0 refused)
```

## Perplexity findings

Runtime and compilation are separate problems; neither has a universal WGSL
win. Measure both, preserve output, and keep only changes that win on the
target GPU.

**Runtime**

1. Profile first; tune workgroup size empirically (64/128/256 for 1D,
   8×8/16×16 for image work). Occupancy, wave width, registers, and workgroup
   memory decide the winner.
2. Reduce register/workgroup-memory pressure before chasing instruction count.
3. Make accesses coalesced and regular; use uniforms for small shared values
   and storage for large/indexed data.
4. Treat WGSL layout as a contract: `vec3<f32>` is 16-byte aligned but 12-byte
   sized; uniform and storage layouts differ. Do not compact by guessing
   `std140`/C layout.
5. Use vectors when they are the real work, not as a presumed speed hack;
   scalarization and register growth can lose.
6. Avoid unnecessary divergence, but do not flatten every branch; branchless
   code can execute both sides.
7. Do not lower precision without an image-quality and device test; FP16 is not
   universally faster.
8. Use `override` only for genuine pipeline-time choices; every value may add
   a pipeline variant and compilation/cache cost.
9. Keep bind-group/pipeline layouts stable and explicit; bind frequently
   changing groups at higher indices where the spec allows.

**Compilation/pipeline**

1. Time shader-module creation, pipeline creation, validation, and GPU
   execution separately; cold and warm caches differ.
2. Create likely pipelines asynchronously during loading, not on a frame.
3. Bound pipeline variants; share modules/layouts where valid.
4. Use pipeline caching where exposed, but do not rely on persistence.
5. Validate offline through Naga/wgpu and target backends in CI; it catches
   syntax/layout/uniformity errors but does not make driver compilation fast.
6. Keep modules focused; do not split solely to reduce source size—only the
   selected entry point is compiled and unused helpers are stripped.
7. Render bundles reduce CPU command encoding, not shader execution.

**Anti-patterns:** assuming one workgroup size/vector width/precision is best;
unconditional branch flattening; excessive workgroup memory/barriers/atomics;
per-frame `override` permutations; rebuilding pipelines every frame; guessed
layout padding; “optimizing” by lowering resolution, samples, filtering, or
effects.

Sources from the Perplexity answer: WGSL specification
(https://gpuweb.github.io/gpuweb/wgsl/), WebGPU specification
(https://www.w3.org/TR/webgpu/), NVIDIA *Advanced API Performance: Shaders*
(https://developer.nvidia.com/blog/advanced-api-performance-shaders/), and
Naga/wgpu validation guidance.

## Recommendation

Do **not** add source rewrites yet. Workgroup size, precision, vectorization,
and pipeline variants need a target-GPU benchmark and an output differential;
a static rewrite would violate the “no sound rewrite without an oracle” rule.
The safe first slice is a read-only WGSL report over the existing `review`
facts (unused helpers, dynamic indexes, struct copies, workgroup size and
binding layout) plus a benchmark harness. A write pass lands only with a Naga
validation + GPU differential oracle and a named falsifier: output differs, or
p95 regresses on the target.
