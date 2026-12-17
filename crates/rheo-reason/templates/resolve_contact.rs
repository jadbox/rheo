fn {resolve_contact}({state}: &mut {state_ty}) {
    for index in 0..{state}.adversaries.len() {
        if {state}.adversaries[index] == {state}.actor {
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
