fn {render}({state}: &{state_ty}) {
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize * 24 + 128);
    out.push_str("\x1b[H");
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let (color, ch) = if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                ("\x1b[38;2;33;33;246m", '#')
            } else if {state}.player == at {
                ("\x1b[1;38;2;255;220;0m", 'C')
            } else if let Some(index) = {state}.ghosts.iter().position(|ghost| *ghost == at) {
                let color = match index % 4 {
                    0 => "\x1b[38;2;255;0;0m",
                    1 => "\x1b[38;2;255;184;255m",
                    2 => "\x1b[38;2;0;255;255m",
                    _ => "\x1b[38;2;255;184;82m",
                };
                (color, 'M')
            } else if {state}.pellets.iter().any(|pellet| *pellet == at) {
                let power = matches!((x, y), (1, 3) | (26, 3) | (1, 23) | (26, 23));
                ("\x1b[38;2;255;255;180m", if power { 'o' } else { '.' })
            } else {
                ("\x1b[38;2;16;16;32m", ' ')
            };
            out.push_str(color);
            out.push(ch);
            out.push_str("\x1b[0m");
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "\x1b[1;38;2;255;220;0mSCORE {:04} | {controls}\x1b[0m\n",
        {state}.score
    ));
    print!("{out}");
    let _ = std::io::stdout().flush();
}
