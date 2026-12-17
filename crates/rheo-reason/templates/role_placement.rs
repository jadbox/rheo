fn {place_adversaries}({state}: &mut {state_ty}, count: i32) {
    {state}.adversaries.clear();
    {state}.modes.clear();
    {state}.released.clear();
    for i in 0..count {
        let seed = ADVERSARY_STARTS[(i as usize) % ADVERSARY_STARTS.len()];
        {state}
            .adversaries
            .push(nearest_free({state}, seed.0, seed.1));
        {state}.modes.push(MODE_PURSUE);
        {state}.released.push(false);
    }
}
