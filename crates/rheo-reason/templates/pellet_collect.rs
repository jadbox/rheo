fn {collect}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .pellets
        .iter()
        .position(|cell| *cell == {state}.player)
    {
        {state}.pellets.remove(at);
        {state}.score += {score}(1);
        return;
    }
    if let Some(at) = {state}
        .special
        .iter()
        .position(|cell| *cell == {state}.player)
    {
        {state}.special.remove(at);
        {state}.score += {score}(2);
        {state}.mode_window = WINDOW_TICKS;
        for mode in {state}.modes.iter_mut() {
            if *mode == MODE_PURSUE {
                *mode = MODE_EVADE;
            }
        }
    }
}

fn {won}({state}: &{state_ty}) -> bool {
    {state}.pellets.is_empty() && {state}.special.is_empty()
}
