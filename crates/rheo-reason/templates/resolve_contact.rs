fn {resolve_contact}({state}: &mut {state_ty}) {
    for index in 0..{state}.adversaries.len() {
        if {state}.adversaries[index] != {state}.actor {
            continue;
        }
        let mode = {state}
            .modes
            .get(index)
            .copied()
            .unwrap_or(MODE_PURSUE);
        if mode == MODE_EVADE {
            {transition_mode}({state}, index, "contact");
            {state}.score += {score}(2);
        } else if mode != MODE_RETURN {
            if {lose_life}({state}) {
                {state}.over = true;
            } else {
                {respawn_actor}({state});
            }
            return;
        }
    }
}
