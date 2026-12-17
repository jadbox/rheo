const WAVE_INTERVAL: u32 = {wave_interval};

fn {advance_wave_clock}({state}: &mut {state_ty}) {
    let interval = WAVE_INTERVAL.max(1);
    {state}.wave_clock = {state}.wave_clock.wrapping_add(1);
    if {state}.wave_clock >= interval {
        {state}.wave_clock = 0;
        {state}.wave = {state}.wave.wrapping_add(1);
    }
}
