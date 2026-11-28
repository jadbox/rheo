fn {render}({state}: &{state_ty}) {
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize + 64);
    out.push_str("\x1b[H");
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let ch = if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                '#'
            } else if {state}.player == at {
                '@'
            } else if {state}.ghosts.iter().any(|ghost| *ghost == at) {
                'M'
            } else if {state}.pellets.iter().any(|pellet| *pellet == at) {
                '.'
            } else {
                ' '
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out.push_str(&format!("score {} | {controls}\n", {state}.score));
    print!("{out}");
    let _ = std::io::stdout().flush();
}
