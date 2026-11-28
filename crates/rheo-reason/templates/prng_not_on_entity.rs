fn {spawn_fn}(seed: &mut u64, width: i32, height: i32, {body}: &[{point}]) -> {point} {
    loop {
        *seed = seed
            .wrapping_mul({multiplier})
            .wrapping_add({increment});
        let x = ((*seed >> 33) as i32).rem_euclid(width);
        let y = ((*seed >> 17) as i32).rem_euclid(height);
        let at = (x, y);
        if !{body}.contains(&at) {
            return at;
        }
    }
}
