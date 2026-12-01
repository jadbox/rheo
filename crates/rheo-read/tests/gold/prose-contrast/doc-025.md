The full decomposition, invariants, concrete deletion lists, falsifiers, and gate-preserving 6-phase migration plan are in [implementation_plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/c32ef751-cdc7-4735-ae8a-93a8cf4aaa1d/implementation_plan.md).

Two decisions to confirm before execution:

1. **Cross-family `PlayerPos` projection (Falsifier B — grid-body + adversary):**
   - **Recommended:** Generate a read-only projection method `fn player_pos(&self) -> (i32, i32)` on `Game` provided by whichever actor component is present (`self.body[0]` for grid-body, `self.player` for maze), avoiding dual-state sync hooks.
   - **Alternative:** Add a separate `player: (i32, i32)` field synced by grid-body on every step.

2. **Nested guards in `code_prose` (Phase 3):**
   - **Recommended:** Make the `Block` IR recursive (`Tail::Branch` holding `Block`s) now, while keeping `code_prose` refusing undelimited nested `if`/`match` until a parenthesized sub-clause grammar is gated by an injectivity test in Phase 3b.
   - **Alternative:** Ship the delimited nested-guard prose grammar alongside the IR migration.

Let me know your call on those two (or any changes to the migration order), and I'll proceed with Phase 1.
