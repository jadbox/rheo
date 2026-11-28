I'll start by reading the required project docs and locating the reader, sequence projection, and synthesis modules so the plan is grounded in the exact current code.
I've read the core project docs; next I'm inspecting `code_prose.rs`, `sequence.rs`, `block.rs`, `synth_body.rs`, `spec.rs`, and `round_trip.rs` to trace the exact current reader/projector/emitter boundary.
I've reviewed the core reader and block lowering; next I'm inspecting `spec.rs`, `prose.rs`, `code_source.rs`, `code_ts.rs`, and `code_py.rs` to check fencing, projection frames, and cross-language emitters.
I've finished analyzing the reader (`code_prose.rs`, `code_ts.rs`, `code_py.rs`), the projection (`sequence.rs`, `spec.rs`), the IR (`block.rs`, `synth_body.rs`), and the round-trip/transfer tests. I'm writing the full design and implementation plan to `implementation_plan.md` now.
The full design, injective grammar, disambiguation rules, concrete deletion list, and verification plan are in [implementation_plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/0ad48406-fe40-41c2-80a1-8fef02db7fc1/implementation_plan.md).

Two decisions to confirm before I start editing:

1. **Legacy `block_then_tail` (`if`/`else` block bodies) — Slice 1 vs Slice 2:**
   - **Option A (Recommended):** Keep Slice 1 strictly without projection widening: delete `block_then_tail`, convert `a_loop_block_then_tail_explains` to bracketed `[ … ]`, and update the 3 legacy `if`/`else`-block tests ([code_prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_prose.rs#L1513-L1538), [code_prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_prose.rs#L1674-L1681)) to expect named refusals until Slice 2 adds `when … [ … ] otherwise [ … ]` (`when`/`else`/`endwhen`).
   - **Option B:** Add `when … [ … ] [otherwise [ … ]]` and `Stmt::IfElse` in this same pass so all 4 tests convert directly to injective bracketed prose and round-trip now.

2. **Two legacy non-projectable binding tests ([code_prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_prose.rs#L1558-L1576), [code_prose.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_prose.rs#L1643-L1649), [spec.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L5154-L5158)):**
   - **Option A (Recommended):** Route `let y = x + 1; if y > 10 { return 3; } 1` through `explain_block` (`when `y > 10`, then `return 3`; returns `1``) so it round-trips, and either quote `let m = if c { 1 } else { 2 }; m` verbatim (making it round-trip too) or keep the one `control_value` hook if you want [spec.rs:5154](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/spec.rs#L5154-L5158) untouched.
   - **Option B:** Keep both as top-level fast paths so all three existing assertions stay unchanged.

Let me know your call on those two and I'll proceed with the implementation.

## Decision (engine, 2026-11-28)

1. **Keep `block_then_tail`, add nothing.** Its sentence is a read-only
   explanation (the projection refuses it by name); deleting it would lower
   coverage now, and the bracketed `when … [ … ] otherwise [ … ]` grammar is a
   later slice, measured before it is widened.
2. **The composer already covers the second class.** `let y = x + 1; if y > 10
   { return 3; } 1` composes as ``binds `y` to `x + 1`; when `y > 10`, then
   `return 3`; returns `1` ``; a control-valued binding keeps its own law and
   is not restated. No legacy fast path is removed.

Measured after the composer: round trip exact 1251 → 1282, explanations 1920 →
1611, `wrong = 0`.
