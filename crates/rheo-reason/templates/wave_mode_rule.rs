const WAVE_EVADE_TICKS: u32 = {wave_evade_ticks};

fn {apply_wave_mode}({state}: &mut {state_ty}) {
    let evade_ticks = std::env::var("RHEO_WAVE_EVADE")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(WAVE_EVADE_TICKS);
    let evading = evade_ticks > 0 && {state}.wave_clock < evade_ticks;
    if {state}.mode_window > 0 {
        return;
    }
    for index in 0..{state}.modes.len() {
        let mode = {state}.modes[index];
        if evading && mode == MODE_PURSUE {
            {state}.modes[index] = MODE_EVADE;
        } else if !evading && mode == MODE_EVADE {
            {transition_mode}({state}, index, "window_expire");
        }
    }
}
