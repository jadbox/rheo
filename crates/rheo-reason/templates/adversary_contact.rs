fn {contact}({state}: &mut {state_ty}) {
    for index in 0..{state}.ghosts.len() {
        if {state}.ghosts[index] == {state}.player {
            let mode = {state}
                .modes
                .get(index)
                .copied()
                .unwrap_or(MODE_PURSUE);
            if mode == MODE_EVADE {
                {state}.modes[index] = MODE_RETURN;
                {state}.score += {score}(2);
            } else if mode != MODE_RETURN {
                {state}.over = true;
            }
        }
    }
}
