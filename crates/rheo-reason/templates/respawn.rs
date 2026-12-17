fn {respawn_actor}({state}: &mut {state_ty}) {
    {state}.actor = nearest_free({state}, ACTOR_START.0, ACTOR_START.1);
    {state}.dir = (0, 0);
    {state}.mode_window = 0;
    for mode in {state}.modes.iter_mut() {
        *mode = MODE_PURSUE;
    }
}
