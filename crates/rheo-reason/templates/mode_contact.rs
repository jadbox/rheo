fn {on_mode_contact}({state}: &mut {state_ty}, index: usize) -> bool {
    let mode = {state}
        .modes
        .get(index)
        .copied()
        .unwrap_or(MODE_PURSUE);
    if mode == MODE_EVADE {
        {transition_mode}({state}, index, "contact");
        {state}.score += {score}(2);
        true
    } else if mode == MODE_RETURN {
        true
    } else {
        false
    }
}
