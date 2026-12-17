const WINDOW_TICKS: u32 = {window_ticks};

fn {open_window}({state}: &mut {state_ty}) {
    {state}.mode_window = WINDOW_TICKS;
    {on_window_open}({state});
}

fn {advance_window}({state}: &mut {state_ty}) {
    if {state}.mode_window == 0 {
        return;
    }
    {state}.mode_window -= 1;
    if {state}.mode_window == 0 {
        {on_window_close}({state});
    }
}
