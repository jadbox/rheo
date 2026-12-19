fn {render}({state}: &{state_ty}) {
    let plain = std::env::var_os("NO_COLOR").is_some();
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize + 64);
    if !plain {
        out.push_str("\x1b[H");
    }
    let piece = shape({state}.kind, {state}.rot);
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let cell = {state}.cells[(y * {state}.width + x) as usize];
            let active = piece
                .iter()
                .any(|(px, py)| {state}.px + px == x && {state}.py + py == y);
            let ch = if cell != 0 {
                '#'
            } else if active {
                '@'
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out.push_str(&format!("score {} | {controls}\n", {state}.score));
    print!("{out}");
    let _ = std::io::stdout().flush();
}
