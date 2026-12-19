fn {render}({state}: &{state_ty}) {
    let plain = std::env::var_os("NO_COLOR").is_some();
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize + 64);
    if !plain {
        out.push_str("\x1b[H");
    }
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let ch = if at == {state}.{spawn} {
                '{spawn_glyph}'
            } else if at == {state}.{body}[0] {
                '{head_glyph}'
            } else if {state}.{body}.contains(&at) {
                '{body_glyph}'
            } else {
                '{empty_glyph}'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out.push_str(&format!("score {} | {controls}\n", {state}.score));
    print!("{out}");
    use std::io::Write;
    let _ = std::io::stdout().flush();
}
