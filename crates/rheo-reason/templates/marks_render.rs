fn render(board: &[char; 9]) -> String {
    let mut out = String::new();
    for row in 0..3 {
        for col in 0..3 {
            let cell = board[row * 3 + col];
            out.push(if cell == ' ' { '.' } else { cell });
            if col < 2 {
                out.push(' ');
            }
        }
        out.push('\n');
    }
    out
}
