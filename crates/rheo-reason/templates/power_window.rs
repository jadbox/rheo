const WINDOW_TICKS: u32 = {window_ticks};

fn {open_window}({state}: &mut {state_ty}) {
    {state}.mode_window = WINDOW_TICKS;
    for index in 0..{state}.modes.len() {
        {transition_mode}({state}, index, "special");
    }
}

fn {advance_window}({state}: &mut {state_ty}) {
    if {state}.mode_window == 0 {
        return;
    }
    {state}.mode_window -= 1;
    if {state}.mode_window == 0 {
        for index in 0..{state}.modes.len() {
            if {state}.modes.get(index).copied() == Some(MODE_EVADE) {
                {transition_mode}({state}, index, "window_expire");
            }
        }
    }
}
