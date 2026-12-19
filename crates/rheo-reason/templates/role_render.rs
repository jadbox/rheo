fn {render}({state}: &{state_ty}) {
    let plain = std::env::var_os("NO_COLOR").is_some();
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize * 20 + 128);
    if !plain {
        out.push_str("\x1b[H");
    }
    let actor_glyph = match {state}.dir {
        (0, -1) => '{actor_up_glyph}',
        (0, 1) => '{actor_down_glyph}',
        (-1, 0) => '{actor_left_glyph}',
        (1, 0) => '{actor_right_glyph}',
        _ => '{actor_glyph}',
    };
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let (color, ch) = if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                ("\x1b[38;2;{wall_r};{wall_g};{wall_b}m", '{wall_glyph}')
            } else if {state}.actor == at {
                ("\x1b[1;38;2;{actor_r};{actor_g};{actor_b}m", actor_glyph)
            } else if let Some(index) = {state}.adversaries.iter().position(|adversary| *adversary == at) {
                let mode = {state}.modes.get(index).copied().unwrap_or(MODE_PURSUE);
                let glyph = match mode {
                    MODE_EVADE => '{adversary_evade_glyph}',
                    MODE_RETURN => '{adversary_return_glyph}',
                    _ => '{adversary_pursue_glyph}',
                };
                ("\x1b[38;2;{adversary_r};{adversary_g};{adversary_b}m", glyph)
            } else if {state}.sparse.iter().any(|cell| *cell == at) {
                ("\x1b[38;2;{collectible_r};{collectible_g};{collectible_b}m", '{collectible_special_glyph}')
            } else if {state}.collectibles.iter().any(|pellet| *pellet == at) {
                ("\x1b[38;2;{collectible_r};{collectible_g};{collectible_b}m", '{collectible_glyph}')
            } else {
                ("\x1b[38;2;16;16;32m", ' ')
            };
            if plain {
                out.push(ch);
            } else {
                out.push_str(color);
                out.push(ch);
                out.push_str("\x1b[0m");
            }
        }
        out.push('\n');
    }
    if plain {
        out.push_str(&format!(
            "SCORE {:04} LIVES {} | {controls}\n",
            {state}.score, {state}.lives
        ));
    } else {
        out.push_str(&format!(
            "\x1b[1mSCORE {:04} LIVES {}\x1b[0m | {controls}\n",
            {state}.score, {state}.lives
        ));
    }
    print!("{out}");
    let _ = std::io::stdout().flush();
}
