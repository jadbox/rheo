fn main() {
    let mut board = [' '; 9];
    let mut mark = 'X';
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(cell) = line.trim().parse::<usize>() else {
            continue;
        };
        if !place(&mut board, cell, mark) {
            continue;
        }
        if has_winner(&board) {
            println!("{mark} wins");
            println!("{}", render(&board));
            return;
        }
        mark = turn(mark);
    }
    print!("{}", render(&board));
}
