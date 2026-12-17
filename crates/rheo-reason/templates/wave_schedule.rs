const WAVE_INTERVAL: u32 = {wave_interval};
const WAVE_EVADE_TICKS: u32 = {wave_evade_ticks};

fn {advance_wave}({state}: &mut {state_ty}) {
    let interval = WAVE_INTERVAL.max(1);
    {state}.wave_clock = {state}.wave_clock.wrapping_add(1);
    if {state}.wave_clock >= interval {
        {state}.wave_clock = 0;
        {state}.wave = {state}.wave.wrapping_add(1);
    }
    let evading = WAVE_EVADE_TICKS > 0 && {state}.wave_clock < WAVE_EVADE_TICKS;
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
