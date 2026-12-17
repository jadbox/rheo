fn {on_window_open}({state}: &mut {state_ty}) {
    for index in 0..{state}.modes.len() {
        {transition_mode}({state}, index, "special");
    }
}

fn {on_window_close}({state}: &mut {state_ty}) {
    for index in 0..{state}.modes.len() {
        if {state}.modes.get(index).copied() == Some(MODE_EVADE) {
            {transition_mode}({state}, index, "window_expire");
        }
    }
}
