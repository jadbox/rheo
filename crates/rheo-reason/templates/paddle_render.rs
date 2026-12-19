fn {render}({state}: &{state_ty}) {
    let plain = std::env::var_os("NO_COLOR").is_some();
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize + 64);
    if !plain {
        out.push_str("\x1b[H");
    }
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let ch = if y == {state}.height - 2
                && x >= {state}.paddle_x
                && x < {state}.paddle_x + {state}.paddle_w
            {
                '='
            } else if at == {state}.ball {
                'o'
            } else if {state}.bricks.contains(&at) {
                '#'
            } else {
                ' '
            };
            out.push(ch);
        }
        out.push('\n');
    }
    let status = if {state}.won {
        "won"
    } else if {state}.over {
        "over"
    } else {
        "playing"
    };
    out.push_str(&format!(
        "score {} {} | {controls}\n",
        {state}.score,
        status
    ));
    print!("{out}");
    let _ = std::io::stdout().flush();
}
