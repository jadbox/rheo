fn main() {
    let mut board = [' '; {cells}];
    let mut mark = 'X';
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(cell) = line.trim().parse::<usize>() else {
            continue;
        };
        if !place(&mut board, cell, mark) {
            continue;
        }
        if let Some(won) = winner(&board) {
            println!("{won} wins");
            println!("{}", render(&board));
            return;
        }
        if is_draw(&board) {
            println!("draw");
            print!("{}", render(&board));
            return;
        }
        mark = turn(mark);
    }
    print!("{}", render(&board));
}
