fn {collect_at_actor}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .collectibles
        .iter()
        .position(|cell| *cell == {state}.actor)
    {
        {state}.collectibles.remove(at);
        {state}.score += {score}(1);
        return;
    }
    if let Some(at) = {state}
        .sparse
        .iter()
        .position(|cell| *cell == {state}.actor)
    {
        {state}.sparse.remove(at);
        {state}.score += {score}(2);
        {state}.mode_window = WINDOW_TICKS;
        for mode in {state}.modes.iter_mut() {
            if *mode == MODE_PURSUE {
                *mode = MODE_EVADE;
            }
        }
    }
}

fn {goal_met}({state}: &{state_ty}) -> bool {
    {state}.collectibles.is_empty() && {state}.sparse.is_empty()
}
